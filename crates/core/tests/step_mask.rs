//! Port of `BlendingTests`, `StepMaskTests` and the painted kinds of `PaintedStepMaskTests` (StepMaskTests.swift,
//! PaintedMaskTests.swift).

mod common;

use stack_core::{
    ImageBuffer, ModuleCategory, ModuleError, PaintedMask, ParameterDescriptor, ParameterValues,
    ProcessingModule, StarMask, StepMask, StepMaskKind,
};

/// Multiplies every pixel by `factor`; stands in for any module.
struct ScaleModule {
    category: ModuleCategory,
    factor: f32,
}

impl ScaleModule {
    fn new() -> ScaleModule {
        ScaleModule {
            category: ModuleCategory::Intensity,
            factor: 0.5,
        }
    }
}

impl ProcessingModule for ScaleModule {
    fn id(&self) -> &str {
        "test.scale"
    }
    fn name(&self) -> &str {
        "Scale"
    }
    fn category(&self) -> ModuleCategory {
        self.category
    }
    fn icon(&self) -> &str {
        "sliders"
    }
    fn parameters(&self) -> &[ParameterDescriptor] {
        &[]
    }
    fn apply(&self, image: &ImageBuffer, _: &ParameterValues) -> Result<ImageBuffer, ModuleError> {
        let mut result = image.clone();
        for value in result.pixels_mut() {
            *value *= self.factor;
        }
        Ok(result)
    }
}

/// Returns a smaller image, like a crop.
struct HalveModule;

impl ProcessingModule for HalveModule {
    fn id(&self) -> &str {
        "test.halve"
    }
    fn name(&self) -> &str {
        "Halve"
    }
    fn category(&self) -> ModuleCategory {
        ModuleCategory::Intensity
    }
    fn icon(&self) -> &str {
        "sliders"
    }
    fn parameters(&self) -> &[ParameterDescriptor] {
        &[]
    }
    fn apply(&self, image: &ImageBuffer, _: &ParameterValues) -> Result<ImageBuffer, ModuleError> {
        Ok(ImageBuffer::filled(
            image.width() / 2,
            image.height(),
            image.channel_count(),
            0.0,
        )
        .unwrap())
    }
}

fn no_parameters() -> ParameterValues {
    ParameterValues::new()
}

fn through(module: &dyn ProcessingModule, image: &ImageBuffer, mask: &StepMask) -> ImageBuffer {
    module
        .apply_with_mask(image, &no_parameters(), mask, 1.0)
        .unwrap()
}

// MARK: Blending

#[test]
fn a_mask_of_zero_leaves_the_pixel_bit_for_bit() {
    let original = common::image(2, 1, 1, &[0.1, 0.123_456_79]);
    let processed = common::image(2, 1, 1, &[0.9, 0.9]);
    let result = original.blended(&processed, &[0.0, 0.0]).unwrap();
    let bits = |image: &ImageBuffer| {
        image
            .pixels()
            .iter()
            .map(|v| v.to_bits())
            .collect::<Vec<_>>()
    };
    assert_eq!(bits(&result), bits(&original));
}

#[test]
fn a_mask_of_one_takes_the_processed_pixel() {
    let original = common::image(2, 1, 1, &[0.1, 0.2]);
    let processed = common::image(2, 1, 1, &[0.7, -0.3]);
    assert_eq!(
        original.blended(&processed, &[1.0, 1.0]).unwrap().pixels(),
        processed.pixels()
    );
}

#[test]
fn a_ramp_blends_linearly() {
    let original = common::image(3, 1, 1, &[0.2, 0.2, 0.2]);
    let processed = common::image(3, 1, 1, &[0.6, 0.6, 0.6]);
    let result = original.blended(&processed, &[0.0, 0.25, 0.75]).unwrap();
    assert_eq!(result.pixels()[0], 0.2);
    assert!((result.pixels()[1] - 0.3).abs() < 1e-6);
    assert!((result.pixels()[2] - 0.5).abs() < 1e-6);
}

#[test]
fn the_same_plane_masks_every_channel() {
    let original = common::image(2, 1, 3, &[0.0; 6]);
    let processed = common::image(2, 1, 3, &[1.0, 1.0, 2.0, 2.0, 3.0, 3.0]);
    let result = original.blended(&processed, &[0.0, 1.0]).unwrap();
    assert_eq!(result.pixels(), &[0.0, 1.0, 0.0, 2.0, 0.0, 3.0]);
}

#[test]
fn pixels_without_data_stay_without_data() {
    let original = common::image(3, 1, 1, &[f32::NAN, 0.2, 0.2]);
    let processed = common::image(3, 1, 1, &[0.5, f32::NAN, 0.5]);
    let result = original.blended(&processed, &[1.0, 1.0, 1.0]).unwrap();
    assert!(result.pixels()[0].is_nan());
    assert_eq!(result.pixels()[1], 0.2);
    assert_eq!(result.pixels()[2], 0.5);
}

#[test]
fn a_mask_value_of_nan_leaves_the_pixel() {
    let original = common::image(1, 1, 1, &[0.2]);
    let processed = common::image(1, 1, 1, &[0.8]);
    assert_eq!(
        original.blended(&processed, &[f32::NAN]).unwrap().pixels(),
        &[0.2]
    );
}

#[test]
fn blending_images_of_another_layout_or_a_mask_of_another_size_is_an_error() {
    let original = common::image(2, 1, 1, &[0.2, 0.2]);
    let other = common::image(1, 1, 1, &[0.2]);
    assert!(original.blended(&other, &[1.0, 1.0]).is_err());
    assert!(original.blended(&original, &[1.0]).is_err());
}

// MARK: StepMask

const WIDTH: usize = 160;
const HEIGHT: usize = 120;
const STARS: [(f64, f64, f32, f64); 4] = [
    (30.3, 30.4, 0.5, 2.0),
    (100.6, 40.2, 0.4, 2.4),
    (60.2, 90.7, 0.3, 2.0),
    (130.5, 95.3, 0.45, 1.8),
];

/// A sky of 0.1 with seeded noise and four Gaussian stars (the scene of the star reduction tests).
fn scene(channel_count: usize) -> ImageBuffer {
    let mut state: u64 = 0x2545_F491_4F6C_DD1D;
    let mut noise = || {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((state >> 40) as f32 / (1 << 24) as f32 - 0.5) * 0.01
    };
    let plane = WIDTH * HEIGHT;
    let mut pixels = vec![0.0_f32; plane * channel_count];
    for channel in 0..channel_count {
        for index in 0..plane {
            pixels[channel * plane + index] = 0.1 + noise();
        }
        for &(sx, sy, amplitude, sigma) in &STARS {
            for y in 0..HEIGHT {
                for x in 0..WIDTH {
                    let (dx, dy) = (x as f64 - sx, y as f64 - sy);
                    let squared = dx * dx + dy * dy;
                    if squared > 100.0 {
                        continue;
                    }
                    pixels[channel * plane + y * WIDTH + x] +=
                        amplitude * (-squared / (2.0 * sigma * sigma)).exp() as f32;
                }
            }
        }
    }
    common::image(WIDTH, HEIGHT, channel_count, &pixels)
}

#[test]
fn no_mask_has_no_plane() {
    assert_eq!(StepMask::none().plane_for(&scene(1)), None);
    assert!(!StepMask::none().is_active());
}

#[test]
fn the_star_mask_is_one_on_a_star_and_zero_far_away() {
    let plane = StepMask::of_kind(StepMaskKind::Stars)
        .plane_for(&scene(1))
        .unwrap();
    assert_eq!(plane.len(), WIDTH * HEIGHT);
    assert_eq!(plane[30 * WIDTH + 30], 1.0);
    assert_eq!(plane[60 * WIDTH + 10], 0.0);
}

#[test]
fn the_complement_is_one_minus_the_star_mask() {
    let image = scene(1);
    let stars = StepMask::new(StepMaskKind::Stars, 3.0, 0.7, None)
        .plane_for(&image)
        .unwrap();
    let outside = StepMask::new(StepMaskKind::OutsideStars, 3.0, 0.7, None)
        .plane_for(&image)
        .unwrap();
    for index in 0..stars.len() {
        assert_eq!(stars[index] + outside[index], 1.0);
    }
    assert_eq!(outside[30 * WIDTH + 30], 0.0);
    assert_eq!(outside[60 * WIDTH + 10], 1.0);
}

#[test]
fn the_mask_is_computed_from_the_image_it_is_given() {
    let sky = ImageBuffer::filled(WIDTH, HEIGHT, 1, 0.1).unwrap();
    assert!(
        StepMask::of_kind(StepMaskKind::Stars)
            .plane_for(&sky)
            .unwrap()
            .iter()
            .all(|&v| v == 0.0)
    );
    assert!(
        StepMask::of_kind(StepMaskKind::OutsideStars)
            .plane_for(&sky)
            .unwrap()
            .iter()
            .all(|&v| v == 1.0)
    );
}

#[test]
fn a_step_through_the_star_mask_changes_only_the_stars() {
    let image = scene(1);
    let result = through(
        &ScaleModule::new(),
        &image,
        &StepMask::of_kind(StepMaskKind::Stars),
    );
    assert_eq!(
        result.pixels()[30 * WIDTH + 30],
        image.pixels()[30 * WIDTH + 30] * 0.5
    );
    assert_eq!(
        result.pixels()[60 * WIDTH + 10].to_bits(),
        image.pixels()[60 * WIDTH + 10].to_bits()
    );
}

#[test]
fn a_step_through_the_complement_leaves_the_stars() {
    let image = scene(1);
    let result = through(
        &ScaleModule::new(),
        &image,
        &StepMask::of_kind(StepMaskKind::OutsideStars),
    );
    assert_eq!(
        result.pixels()[30 * WIDTH + 30].to_bits(),
        image.pixels()[30 * WIDTH + 30].to_bits()
    );
    assert_eq!(
        result.pixels()[60 * WIDTH + 10],
        image.pixels()[60 * WIDTH + 10] * 0.5
    );
}

#[test]
fn without_a_mask_the_step_is_the_plain_result() {
    let image = scene(1);
    let plain = ScaleModule::new().apply(&image, &no_parameters()).unwrap();
    assert_eq!(
        through(&ScaleModule::new(), &image, &StepMask::none()),
        plain
    );
}

#[test]
fn a_geometry_module_takes_no_mask() {
    let image = scene(1);
    let module = ScaleModule {
        category: ModuleCategory::Geometry,
        factor: 0.5,
    };
    assert!(!module.supports_mask());
    let masked = module
        .apply_reporting_mask(
            &image,
            &no_parameters(),
            &StepMask::of_kind(StepMaskKind::Stars),
            1.0,
        )
        .unwrap();
    assert_eq!(
        masked.image,
        module.apply(&image, &no_parameters()).unwrap()
    );
    assert_eq!(
        masked.applied_mask,
        StepMask::none(),
        "the history never claims a mask that did not run"
    );
}

#[test]
fn a_color_image_is_masked_in_every_channel() {
    let image = scene(3);
    let plane = WIDTH * HEIGHT;
    let result = through(
        &ScaleModule::new(),
        &image,
        &StepMask::of_kind(StepMaskKind::Stars),
    );
    for channel in 0..3 {
        let centre = channel * plane + 30 * WIDTH + 30;
        let away = channel * plane + 60 * WIDTH + 10;
        assert_eq!(
            result.pixels()[centre],
            image.pixels()[centre] * 0.5,
            "channel {channel} changes on the star"
        );
        assert_eq!(
            result.pixels()[away].to_bits(),
            image.pixels()[away].to_bits(),
            "channel {channel} stays away from it"
        );
    }
}

#[test]
fn a_tiny_image_has_no_stars_and_no_crash() {
    for (width, height) in [(1_usize, 1_usize), (7, 5)] {
        let image = ImageBuffer::filled(width, height, 1, 0.1).unwrap();
        let count = width * height;
        let stars = StepMask::of_kind(StepMaskKind::Stars)
            .plane_for(&image)
            .unwrap();
        let outside = StepMask::of_kind(StepMaskKind::OutsideStars)
            .plane_for(&image)
            .unwrap();
        assert_eq!(stars, vec![0.0; count], "no star: the star mask is empty");
        assert_eq!(
            outside,
            vec![1.0; count],
            "no star: everything is outside the stars"
        );
        let through_stars = through(
            &ScaleModule::new(),
            &image,
            &StepMask::of_kind(StepMaskKind::Stars),
        );
        let through_outside = through(
            &ScaleModule::new(),
            &image,
            &StepMask::of_kind(StepMaskKind::OutsideStars),
        );
        assert_eq!(through_stars, image);
        assert_eq!(through_outside.pixels(), vec![0.05_f32; count]);
    }
}

#[test]
fn a_result_of_another_size_is_returned_as_it_is() {
    let image = scene(1);
    let masked = HalveModule
        .apply_reporting_mask(
            &image,
            &no_parameters(),
            &StepMask::of_kind(StepMaskKind::Stars),
            1.0,
        )
        .unwrap();
    assert_eq!(masked.image.width(), WIDTH / 2);
    assert_eq!(masked.applied_mask, StepMask::none());
}

#[test]
fn the_applied_mask_is_the_one_that_was_blended_in() {
    let image = scene(1);
    let mask = StepMask::new(StepMaskKind::Stars, 4.0, 0.2, None);
    let masked = ScaleModule::new()
        .apply_reporting_mask(&image, &no_parameters(), &mask, 1.0)
        .unwrap();
    assert_eq!(masked.applied_mask, mask);
}

#[test]
fn the_growth_follows_a_shrunk_copy_but_the_softness_stays() {
    let mask = StepMask::new(StepMaskKind::Stars, 8.0, 0.3, None).scaling_pixels(0.25);
    assert_eq!(mask.growth(), 2.0);
    assert_eq!(mask.softness(), 0.3);
    assert_eq!(mask.kind(), StepMaskKind::Stars);
}

#[test]
fn settings_outside_their_range_are_brought_back() {
    let mask = StepMask::new(StepMaskKind::Stars, 500.0, f64::NAN, None);
    assert_eq!(mask.growth(), StepMask::GROWTH_RANGE.1);
    assert_eq!(mask.softness(), StarMask::DEFAULT_SOFTNESS);
    assert_eq!(
        StepMask::new(StepMaskKind::Stars, -4.0, 0.5, None).growth(),
        0.0
    );
}

#[test]
fn a_mask_is_stored_the_way_the_swift_edit_project_stores_it() {
    let stars = StepMask::new(StepMaskKind::OutsideStars, 3.0, 0.25, None);
    assert_eq!(
        serde_json::to_value(&stars).unwrap(),
        serde_json::json!({"kind": "outsideStars", "growth": 3.0, "softness": 0.25})
    );
    let painted = StepMask::of_kind(StepMaskKind::Painted);
    assert_eq!(
        serde_json::to_value(&painted).unwrap(),
        serde_json::json!({"kind": "painted"})
    );
    // Growth and softness are optional on reading; an unknown kind is refused.
    let read: StepMask = serde_json::from_str(r#"{"kind": "stars"}"#).unwrap();
    assert_eq!(read, StepMask::of_kind(StepMaskKind::Stars));
    let round: StepMask = serde_json::from_value(serde_json::to_value(&stars).unwrap()).unwrap();
    assert_eq!(round, stars);
    assert!(serde_json::from_str::<StepMask>(r#"{"kind": "hyperspace"}"#).is_err());
}

// MARK: Painted kinds

fn painted_plane() -> PaintedMask {
    PaintedMask::from_values(4, 1, vec![0.0, 0.25, 0.75, 1.0]).unwrap()
}

#[test]
fn a_painted_kind_is_made_from_the_layer() {
    let mask = StepMask::new(StepMaskKind::Painted, 2.0, 0.5, Some(painted_plane()));
    assert_eq!(mask.plane(4, 1, &[]), Some(vec![0.0, 0.25, 0.75, 1.0]));
    assert!(mask.is_active() && mask.is_painted() && !mask.uses_star_settings());
}

#[test]
fn the_complement_is_one_minus_the_layer() {
    let mask = StepMask::new(
        StepMaskKind::OutsidePainted,
        2.0,
        0.5,
        Some(painted_plane()),
    );
    assert_eq!(mask.plane(4, 1, &[]), Some(vec![1.0, 0.75, 0.25, 0.0]));
}

#[test]
fn a_painted_kind_without_a_layer_is_empty_and_its_complement_full() {
    assert_eq!(
        StepMask::of_kind(StepMaskKind::Painted).plane(3, 2, &[]),
        Some(vec![0.0; 6])
    );
    assert_eq!(
        StepMask::of_kind(StepMaskKind::OutsidePainted).plane(3, 2, &[]),
        Some(vec![1.0; 6])
    );
}

#[test]
fn a_layer_of_another_size_is_resampled_to_the_image() {
    let mask = StepMask::new(
        StepMaskKind::Painted,
        2.0,
        0.5,
        Some(PaintedMask::new(4, 2, 1.0).unwrap()),
    );
    assert_eq!(mask.plane(2, 1, &[]), Some(vec![1.0, 1.0]));
}

#[test]
fn a_kind_that_is_not_painted_drops_an_attached_layer() {
    let layer = painted_plane();
    assert!(
        StepMask::new(StepMaskKind::Stars, 2.0, 0.5, Some(layer.clone()))
            .painted()
            .is_none()
    );
    assert!(
        StepMask::of_kind(StepMaskKind::Stars)
            .attaching(Some(layer.clone()))
            .painted()
            .is_none()
    );
    assert_eq!(
        StepMask::of_kind(StepMaskKind::Painted)
            .attaching(Some(layer.clone()))
            .painted(),
        Some(&layer)
    );
}

#[test]
fn the_layer_survives_the_setters_and_scaling() {
    let layer = painted_plane();
    let mask = StepMask::new(StepMaskKind::Painted, 2.0, 0.5, Some(layer.clone()));
    assert_eq!(mask.setting_growth(3.0).painted(), Some(&layer));
    assert_eq!(mask.scaling_pixels(0.5).painted(), Some(&layer));
}

#[test]
fn a_painted_step_changes_the_image_only_where_painted() {
    struct Brighten;
    impl ProcessingModule for Brighten {
        fn id(&self) -> &str {
            "test.brighten"
        }
        fn name(&self) -> &str {
            "Brighten"
        }
        fn category(&self) -> ModuleCategory {
            ModuleCategory::Intensity
        }
        fn icon(&self) -> &str {
            "sliders"
        }
        fn parameters(&self) -> &[ParameterDescriptor] {
            &[]
        }
        fn apply(
            &self,
            image: &ImageBuffer,
            _: &ParameterValues,
        ) -> Result<ImageBuffer, ModuleError> {
            let mut result = image.clone();
            for value in result.pixels_mut() {
                *value += 0.4;
            }
            Ok(result)
        }
    }
    let image = common::image(4, 1, 1, &[0.1, 0.1, 0.1, 0.1]);
    let mask = StepMask::new(StepMaskKind::Painted, 2.0, 0.5, Some(painted_plane()));
    let result = through(&Brighten, &image, &mask);
    assert_eq!(result.pixels()[0], 0.1);
    assert!((result.pixels()[1] - 0.2).abs() < 1e-6);
    assert!((result.pixels()[2] - 0.4).abs() < 1e-6);
    assert!((result.pixels()[3] - 0.5).abs() < 1e-6);
}
