//! Port of Swift's `MosaicBackgroundTests` (SIDEREA-255): the box statistics, the brightness scales and the level planes.

use std::collections::BTreeMap;

use stack_core::ImageBuffer;
use stack_stacking::mosaic::TileId;
use stack_stacking::mosaic::background::{
    BackgroundModel, BoxIndex, BoxStatistics, MosaicBackground, PairKey, Plane,
};
use stack_stacking::mosaic::grid::PixelRect;

/// Small deterministic generator (Swift: `FieldRandom`), so a failing field can be reproduced.
struct FieldRandom {
    state: u64,
}

impl FieldRandom {
    fn new(seed: u64) -> FieldRandom {
        FieldRandom { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `low..high`.
    fn uniform(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * ((self.next_u64() >> 11) as f64 / (1u64 << 53) as f64)
    }

    fn gaussian(&mut self) -> f64 {
        let u1 = self.uniform(f64::MIN_POSITIVE, 1.0);
        let u2 = self.uniform(0.0, 1.0);
        (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
    }
}

const WIDTH: usize = 448;
const HEIGHT: usize = 384;

fn rect(x: i64, y: i64, width: i64, height: i64) -> PixelRect {
    PixelRect {
        x,
        y,
        width,
        height,
    }
}

fn plane(offset: f64, slope_u: f64, slope_v: f64) -> Plane {
    Plane {
        offset,
        slope_u,
        slope_v,
    }
}

/// A sky image on a mosaic canvas, cut into tiles that each have a level of their own: `tile = (sky - plane) / scale`, so that
/// `scale * tile + plane` brings it back. The sky has a smooth nebula, stars and a little noise.
struct SkyTile {
    id: TileId,
    box_: PixelRect,
    scale: f64,
    plane: Plane,
    image: ImageBuffer,
}

fn sky_stars() -> Vec<(f32, f32, f32)> {
    let mut random = FieldRandom::new(7);
    (0..40)
        .map(|_| {
            (
                random.uniform(10.0, (WIDTH - 10) as f64) as f32,
                random.uniform(10.0, (HEIGHT - 10) as f64) as f32,
                random.uniform(0.1, 0.6) as f32,
            )
        })
        .collect()
}

/// The sky at a canvas pixel, without noise.
fn sky(stars: &[(f32, f32, f32)], x: usize, y: usize) -> f32 {
    let mut value = 0.10_f32;
    // A nebula, big and soft.
    let (dx, dy) = (x as f32 - 250.0, y as f32 - 200.0);
    value += 0.15 * (-(dx * dx + dy * dy) / (2.0 * 40.0 * 40.0)).exp();
    for &(star_x, star_y, peak) in stars {
        let (sx, sy) = (x as f32 - star_x, y as f32 - star_y);
        if sx.abs() < 8.0 && sy.abs() < 8.0 {
            value += peak * (-(sx * sx + sy * sy) / (2.0 * 1.5 * 1.5)).exp();
        }
    }
    value
}

/// A tile of the canvas box `box_`; `noise` is the standard deviation of its own noise in the tile's units.
fn tile(id: &str, box_: PixelRect, scale: f64, plane: Plane, seed: u64) -> SkyTile {
    let noise = 0.002_f32;
    let stars = sky_stars();
    let model = BackgroundModel::new(scale, vec![plane], 1.0, WIDTH, HEIGHT);
    let mut random = FieldRandom::new(seed);
    let (width, height) = (box_.width as usize, box_.height as usize);
    let mut pixels = vec![0.0_f32; width * height];
    for y in 0..height {
        for x in 0..width {
            let (cx, cy) = (box_.x as usize + x, box_.y as usize + y);
            let level = f64::from(sky(&stars, cx, cy)) - model.plane(0, cx as i64, cy as i64);
            pixels[y * width + x] = (level / scale) as f32 + noise * random.gaussian() as f32;
        }
    }
    SkyTile {
        id: id.to_string(),
        box_,
        scale,
        plane,
        image: ImageBuffer::new(width, height, 1, pixels).unwrap(),
    }
}

fn plain(id: &str, box_: PixelRect, seed: u64) -> SkyTile {
    tile(id, box_, 1.0, Plane::default(), seed)
}

fn statistics_of(tile: &SkyTile) -> BoxStatistics {
    MosaicBackground::measure(
        &tile.id,
        &tile.image,
        &vec![1.0; tile.image.pixels_per_channel()],
        tile.box_,
        WIDTH,
        HEIGHT,
    )
}

fn tiles_a_b_c() -> (SkyTile, SkyTile, SkyTile) {
    (
        plain("a", rect(0, 0, 320, 256), 1),
        tile(
            "b",
            rect(192, 0, 256, 256),
            0.7,
            plane(0.02, 0.01, -0.015),
            2,
        ),
        tile(
            "c",
            rect(0, 128, 320, 256),
            1.3,
            plane(-0.015, 0.008, 0.012),
            3,
        ),
    )
}

fn solve(tiles: &[&SkyTile]) -> BTreeMap<TileId, BackgroundModel> {
    let statistics: Vec<BoxStatistics> = tiles.iter().map(|tile| statistics_of(tile)).collect();
    let scales = tiles
        .iter()
        .map(|tile| (tile.id.clone(), tile.scale))
        .collect();
    MosaicBackground::solve(
        &statistics,
        &scales,
        &BTreeMap::new(),
        "a",
        1,
        WIDTH,
        HEIGHT,
    )
}

fn scales_of(entries: &[(&str, f64)]) -> BTreeMap<TileId, f64> {
    entries
        .iter()
        .map(|(tile, scale)| (tile.to_string(), *scale))
        .collect()
}

/// The level planes differ by at most `tolerance` over the box of `tile`.
fn expect_plane(model: Option<&BackgroundModel>, tile: &SkyTile, tolerance: f64) {
    let model = model.unwrap_or_else(|| panic!("no model for {}", tile.id));
    let truth = BackgroundModel::new(
        tile.scale,
        vec![tile.plane],
        1.0,
        model.canvas_width,
        model.canvas_height,
    );
    let b = tile.box_;
    for (x, y) in [
        (b.x, b.y),
        (b.x + b.width - 1, b.y),
        (b.x, b.y + b.height - 1),
        (b.x + b.width - 1, b.y + b.height - 1),
    ] {
        let difference = (model.plane(0, x, y) - truth.plane(0, x, y)).abs();
        assert!(
            difference < tolerance,
            "{} at {x}, {y}: {difference}",
            tile.id
        );
    }
    assert_eq!(model.scale, tile.scale);
}

#[test]
fn recovers_the_level_planes_of_tiles_cut_from_one_sky() {
    let (a, b, c) = tiles_a_b_c();
    let models = solve(&[&a, &b, &c]);
    expect_plane(models.get("b"), &b, 1e-3);
    expect_plane(models.get("c"), &c, 1e-3);
    expect_plane(models.get("a"), &a, 1e-3);
    assert_eq!(models["a"].planes, vec![Plane::default()]);
}

#[test]
fn the_noise_of_a_tile_is_the_noise_of_its_boxes_times_its_scale() {
    // Flat tiles with noise of 0.01 in their own units: after scaling by 0.7 it is 0.007.
    let mut random = FieldRandom::new(3);
    let pixels: Vec<f32> = (0..128 * 128)
        .map(|_| 0.3 + 0.01 * random.gaussian() as f32)
        .collect();
    let image = ImageBuffer::new(128, 128, 1, pixels).unwrap();
    let statistics = MosaicBackground::measure(
        "b",
        &image,
        &vec![1.0; 128 * 128],
        rect(0, 0, 128, 128),
        128,
        128,
    );
    let noise = MosaicBackground::noise(&statistics, 0.7).unwrap_or(0.0);
    assert!((noise - 0.007).abs() < 0.0007, "noise {noise}");
    assert_eq!(MosaicBackground::noise(&BoxStatistics::new("x"), 1.0), None);
    // The model carries it, so the blend weight can be made from it.
    let models = MosaicBackground::solve(
        &[BoxStatistics::new("a"), statistics],
        &scales_of(&[("b", 0.7)]),
        &BTreeMap::new(),
        "a",
        1,
        128,
        128,
    );
    assert!((models["b"].noise - noise).abs() < 1e-12);
}

#[test]
fn boxes_with_a_nebula_or_a_galaxy_do_not_pull_the_fit() {
    let (a, b, c) = tiles_a_b_c();
    let clean = solve(&[&a, &b, &c]);
    // Two of the 22 boxes b shares with the others (about 10 %) hold a bright object only b has.
    let mut spoiled = tile("b", b.box_, b.scale, b.plane, 2);
    for cell in [(3_i64, 1_i64), (4, 2)] {
        for y in (cell.1 * 64)..((cell.1 + 1) * 64) {
            for x in (cell.0 * 64)..((cell.0 + 1) * 64) {
                if x >= b.box_.x && x < b.box_.x + b.box_.width {
                    let index = ((y - b.box_.y) * b.box_.width + (x - b.box_.x)) as usize;
                    spoiled.image.pixels_mut()[index] += 0.3;
                }
            }
        }
    }
    let models = solve(&[&a, &spoiled, &c]);
    for (x, y) in [(192, 0), (447, 255), (320, 128)] {
        let difference = (models["b"].plane(0, x, y) - clean["b"].plane(0, x, y)).abs();
        assert!(difference < 1e-3, "at {x}, {y}: {difference}");
    }
}

#[test]
fn a_narrow_strip_gives_no_slope_across_it() {
    // b is six box columns wide and touches a in one: a sixth, short of the quarter a slope across the strip needs.
    let strip = tile("b", rect(64, 0, 384, 256), 0.7, plane(0.02, 0.0, 0.01), 2);
    let reference = plain("a", rect(0, 0, 128, 256), 1);
    let models = MosaicBackground::solve(
        &[statistics_of(&reference), statistics_of(&strip)],
        &scales_of(&[("a", 1.0), ("b", 0.7)]),
        &BTreeMap::new(),
        "a",
        1,
        WIDTH,
        HEIGHT,
    );
    let plane = models["b"].planes[0];
    assert_eq!(plane.slope_u, 0.0, "slope along u: {}", plane.slope_u);
    // Along the strip the slope is known.
    assert!((plane.slope_v - 0.01).abs() < 1e-3);
    assert!((plane.offset - 0.02).abs() < 1e-3);
}

#[test]
fn a_slope_needs_two_box_columns_of_overlap_even_on_a_short_tile() {
    // b is four box columns wide and touches a in one: a quarter of its width, but a single column cannot tell a slope from the level.
    let short = tile("b", rect(64, 0, 256, 256), 0.7, plane(0.02, 0.0, 0.01), 2);
    let reference = plain("a", rect(0, 0, 128, 256), 1);
    let models = MosaicBackground::solve(
        &[statistics_of(&reference), statistics_of(&short)],
        &scales_of(&[("a", 1.0), ("b", 0.7)]),
        &BTreeMap::new(),
        "a",
        1,
        WIDTH,
        HEIGHT,
    );
    let plane = models["b"].planes[0];
    assert_eq!(plane.slope_u, 0.0, "slope along u: {}", plane.slope_u);
    assert!(
        (plane.offset - 0.02).abs() < 1e-3,
        "offset: {}",
        plane.offset
    );
}

#[test]
fn a_box_counts_only_when_eighty_percent_of_it_has_data() {
    // A tile whose box holds NaN over a third of every box it touches: no box is measured.
    let mut pixels = vec![0.1_f32; 128 * 64];
    for y in 0..64 {
        for x in (0..128).filter(|x| x % 3 == 0) {
            pixels[y * 128 + x] = f32::NAN;
        }
    }
    let image = ImageBuffer::new(128, 64, 1, pixels).unwrap();
    let none = MosaicBackground::measure(
        "t",
        &image,
        &vec![1.0; 128 * 64],
        rect(0, 0, 128, 64),
        448,
        384,
    );
    assert!(none.medians.is_empty());
    // Where the data is complete but the coverage is below one half, a box does not count either.
    let full = ImageBuffer::filled(128, 64, 1, 0.1).unwrap();
    let mut coverage = vec![1.0_f32; 128 * 64];
    for y in 0..64 {
        for x in 64..128 {
            coverage[y * 128 + x] = 0.4;
        }
    }
    let half = MosaicBackground::measure("t", &full, &coverage, rect(0, 0, 128, 64), 448, 384);
    assert_eq!(
        half.medians.keys().copied().collect::<Vec<_>>(),
        vec![BoxIndex::new(0, 0)]
    );
    assert_eq!(half.medians[&BoxIndex::new(0, 0)], vec![0.1_f32]);
}

#[test]
fn a_box_at_the_canvas_edge_counts_by_the_share_of_the_cut_off_cell() {
    // The canvas is 100 px wide: the second column of cells has 36 px, all of them data.
    let image = ImageBuffer::filled(100, 64, 1, 0.2).unwrap();
    let statistics = MosaicBackground::measure(
        "t",
        &image,
        &vec![1.0; 100 * 64],
        rect(0, 0, 100, 64),
        100,
        64,
    );
    assert_eq!(
        statistics.medians.keys().copied().collect::<Vec<_>>(),
        vec![BoxIndex::new(0, 0), BoxIndex::new(1, 0)]
    );
}

#[test]
fn stars_and_noise_do_not_move_the_box_level() {
    // Flat 0.1 with a quarter of the pixels in stars at 0.9 and a little noise: the level is 0.1, the noise is the noise.
    let mut random = FieldRandom::new(11);
    let pixels: Vec<f32> = (0..64 * 64)
        .map(|index| 0.1 + 0.01 * random.gaussian() as f32 + if index % 4 == 0 { 0.8 } else { 0.0 })
        .collect();
    let image = ImageBuffer::new(64, 64, 1, pixels).unwrap();
    let statistics =
        MosaicBackground::measure("t", &image, &vec![1.0; 64 * 64], rect(0, 0, 64, 64), 64, 64);
    let level = statistics
        .medians
        .get(&BoxIndex::new(0, 0))
        .map_or(0.0, |medians| medians[0]);
    let sigma = statistics
        .sigma
        .get(&BoxIndex::new(0, 0))
        .copied()
        .unwrap_or(0.0);
    assert!((level - 0.1).abs() < 0.002, "level {level}");
    assert!((sigma - 0.01).abs() < 0.002, "sigma {sigma}");
}

#[test]
fn each_channel_gets_a_level_plane_of_its_own() {
    // Two channels with different offsets between the same two tiles.
    fn tile(id: &str, box_: PixelRect, offsets: [f32; 2]) -> BoxStatistics {
        let mut statistics = BoxStatistics::new(id);
        for row in (box_.y / 64)..((box_.y + box_.height) / 64) {
            for column in (box_.x / 64)..((box_.x + box_.width) / 64) {
                let index = BoxIndex::new(column, row);
                statistics
                    .medians
                    .insert(index, vec![0.1 + offsets[0], 0.2 + offsets[1]]);
                statistics.sigma.insert(index, 0.01);
            }
        }
        statistics
    }
    let models = MosaicBackground::solve(
        &[
            tile("a", rect(0, 0, 256, 256), [0.0, 0.0]),
            tile("b", rect(128, 0, 256, 256), [0.03, -0.02]),
        ],
        &scales_of(&[("a", 1.0), ("b", 1.0)]),
        &BTreeMap::new(),
        "a",
        2,
        384,
        256,
    );
    // b is brighter by 0.03 in channel 0 and darker by 0.02 in channel 1, so its plane takes that away.
    assert!((models["b"].planes[0].offset - -0.03).abs() < 1e-4);
    assert!((models["b"].planes[1].offset - 0.02).abs() < 1e-4);
}

// MARK: - Scale

/// Fluxes of `count` stars in two tiles, the second tile seeing `ratio` times the flux of the first, with a little scatter.
fn fluxes(count: usize, ratio: f64, seed: u64) -> Vec<(f32, f32)> {
    let mut random = FieldRandom::new(seed);
    (0..count)
        .map(|_| {
            let flux = random.uniform(1.0, 100.0) as f32;
            (
                flux,
                flux * ratio as f32 * (1.0 + 0.01 * random.gaussian()) as f32,
            )
        })
        .collect()
}

/// The matched star fluxes of two tiles, as (flux in the first, flux in the second).
type Fluxes = Vec<(f32, f32)>;

fn pairs(entries: Vec<(&str, &str, Fluxes)>) -> BTreeMap<PairKey, Fluxes> {
    entries
        .into_iter()
        .map(|(a, b, list)| (PairKey::new(a, b), list))
        .collect()
}

#[test]
fn the_scale_of_a_tile_is_the_flux_ratio_to_its_neighbour_along_a_chain() {
    // b sees 1/0.7 of a's flux, and c sees 1/1.3 of b's flux relative to its own: s_b = 0.7, s_c = 1.3 against a.
    let mut bad = fluxes(30, 1.0 / 0.7, 1);
    for entry in bad.iter_mut().take(4) {
        entry.1 *= 3.0; // a few mismatched stars
    }
    let (scales, notes) = MosaicBackground::scales(
        &pairs(vec![("a", "b", bad), ("b", "c", fluxes(30, 0.7 / 1.3, 2))]),
        "a",
    );
    assert_eq!(scales["a"], 1.0);
    assert!((scales["b"] - 0.7).abs() < 0.01);
    assert!((scales["c"] - 1.3).abs() < 0.02);
    assert!(notes.is_empty());
}

#[test]
fn a_scale_needs_ten_stars_and_has_to_be_plausible() {
    let (scales, notes) = MosaicBackground::scales(
        &pairs(vec![
            ("a", "b", fluxes(9, 1.0 / 0.7, 1)),  // too few
            ("a", "c", fluxes(30, 1.0 / 0.2, 2)), // a scale of 0.2
            ("c", "d", fluxes(30, 1.0, 3)),
        ]),
        "a",
    );
    assert_eq!(scales["b"], 1.0);
    assert_eq!(scales["c"], 1.0);
    assert!(notes.contains_key("b") && notes.contains_key("c"));
    // d hangs on c, so it comes out as 0.2 as well and is not believed either.
    assert!(scales["d"] == 1.0 && notes.contains_key("d"));
}

#[test]
fn a_tile_behind_a_refused_scale_keeps_scale_one_too() {
    // b is 2.5 times as bright as a (scale 0.4, refused), c is 0.6 times as bright as b. Fitted with b's refused factor, c would stay at
    // 0.4 / 0.6 = 0.67, which is wrong as b is not 1; it can only be compared through b, so it keeps scale 1 as well.
    let (scales, notes) = MosaicBackground::scales(
        &pairs(vec![
            ("a", "b", fluxes(30, 2.5, 1)),
            ("b", "c", fluxes(30, 0.6, 2)),
        ]),
        "a",
    );
    assert!(scales["b"] == 1.0 && scales["c"] == 1.0);
    assert!(notes["b"].english().contains("out of the usable range") && notes.contains_key("c"));
}

#[test]
fn a_refused_scale_does_not_pull_the_tiles_that_have_another_path_to_the_reference() {
    // b is 2.5 times as bright as a (scale 0.4, refused). c is as bright as a, but its pair with b (0.5 times as bright) says 0.8: fitted
    // together with b, c would be pulled to about 0.93. Without b's pairs it is 1.
    let (scales, _) = MosaicBackground::scales(
        &pairs(vec![
            ("a", "b", fluxes(30, 2.5, 1)),
            ("a", "c", fluxes(30, 1.0, 2)),
            ("b", "c", fluxes(30, 0.5, 3)),
        ]),
        "a",
    );
    assert_eq!(scales["b"], 1.0);
    assert!((scales["c"] - 1.0).abs() < 0.01, "{scales:?}");
}

#[test]
fn the_note_names_the_tile() {
    let (_, notes) = MosaicBackground::scales(&BTreeMap::new(), "a");
    assert!(notes.is_empty());
    let (_, lonely) =
        MosaicBackground::scales(&pairs(vec![("a", "tile-7", fluxes(3, 1.0, 1))]), "a");
    assert!(lonely["tile-7"].english().contains("tile-7"));
    assert!(lonely["tile-7"].english().contains("brightness scale 1"));
}
