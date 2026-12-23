//! Comparison with the Swift mosaic (SIDEREA-232, SIDEREA-255): the cases `stacking.mosaic.grid` (`MosaicGrid.make`),
//! `stacking.mosaic.blend` (`MosaicBlend`) and `stacking.mosaic.compose` (`MosaicComposer.compose` over three turned tiles of a
//! synthetic sky: placement, leveling, blending and the mosaic itself) of the committed small set (`MosaicCases.swift`).

mod common;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use common::TempDir;
use serde_json::{Value, json};
use stack_core::wcs::{Matrix, PixelPoint, Polynomial, Sip, Term, Wcs};
use stack_core::{ImageBuffer, SkyCoordinate};
use stack_io::{FitsWriter, ImageFormatRegistry, ImageWriter};
use stack_reference::{Array, Case, ReferenceSet};
use stack_stacking::mosaic::background::{BackgroundModel, Plane};
use stack_stacking::mosaic::blend::MosaicBlend;
use stack_stacking::mosaic::composer::{ComposedMosaic, MosaicComposer, MosaicTileInput};
use stack_stacking::mosaic::grid::{MosaicError, MosaicGrid, PixelRect, TileFootprint};
use stack_stacking::mosaic::reference_world::{ReferenceWorld, TilePlate};
use stack_stacking::step::{StackingContext, StackingEvent};

fn case(id: &str) -> Case {
    ReferenceSet::small()
        .expect("small reference set")
        .case(id)
        .unwrap_or_else(|error| panic!("{error}"))
}

fn number(value: &Value, key: &str) -> f64 {
    value[key]
        .as_f64()
        .unwrap_or_else(|| panic!("a number at {key} of {value}"))
}

fn whole(value: &Value, key: &str) -> i64 {
    value[key]
        .as_i64()
        .unwrap_or_else(|| panic!("a whole number at {key} of {value}"))
}

fn wcs_of(value: &Value) -> Wcs {
    let cd = &value["cd"];
    let at = |index: usize| cd[index].as_f64().expect("a cd entry");
    Wcs {
        crval: SkyCoordinate::new(
            number(&value["crval"], "ra"),
            number(&value["crval"], "dec"),
        ),
        crpix: PixelPoint {
            x: number(&value["crpix"], "x"),
            y: number(&value["crpix"], "y"),
        },
        cd: Matrix {
            m11: at(0),
            m12: at(1),
            m21: at(2),
            m22: at(3),
        },
        sip: value.get("sip").map(|sip| {
            let polynomial = |terms: &Value| {
                Polynomial::new(
                    2,
                    terms
                        .as_array()
                        .expect("terms")
                        .iter()
                        .map(|term| Term {
                            p: whole(term, "p") as u32,
                            q: whole(term, "q") as u32,
                            coefficient: number(term, "c"),
                        })
                        .collect(),
                )
            };
            Sip {
                a: polynomial(&sip["a"]),
                b: polynomial(&sip["b"]),
                inverse: None,
            }
        }),
    }
}

fn wcs_json(wcs: &Wcs) -> Value {
    json!({
        "crval": {"ra": wcs.crval.ra, "dec": wcs.crval.dec},
        "crpix": {"x": wcs.crpix.x, "y": wcs.crpix.y},
        "cd": [wcs.cd.m11, wcs.cd.m12, wcs.cd.m21, wcs.cd.m22],
    })
}

fn rect_of(value: &Value) -> PixelRect {
    PixelRect {
        x: whole(value, "x"),
        y: whole(value, "y"),
        width: whole(value, "width"),
        height: whole(value, "height"),
    }
}

fn rect_json(rect: PixelRect) -> Value {
    json!({"x": rect.x, "y": rect.y, "width": rect.width, "height": rect.height})
}

fn image_of(input: &Array) -> ImageBuffer {
    let mut image = ImageBuffer::new(
        input.width,
        input.height,
        input.channels,
        input.data.clone(),
    )
    .expect("a reference input is a valid image");
    if let Some(cards) = input
        .metadata
        .get("header_cards")
        .and_then(Value::as_object)
    {
        for (key, value) in cards {
            image
                .metadata
                .header_cards
                .insert(key.clone(), value.as_str().expect("a card").to_string());
        }
    }
    image
}

#[test]
fn the_grid_is_the_one_swift_lays_out() {
    let case = case("stacking.mosaic.grid");
    let mut scenarios = Vec::new();
    for scenario in case.parameters["scenarios"].as_array().expect("scenarios") {
        let footprints: Vec<TileFootprint> = scenario["tiles"]
            .as_array()
            .expect("tiles")
            .iter()
            .map(|tile| TileFootprint {
                tile: tile["id"].as_str().expect("an id").to_string(),
                width: whole(tile, "width") as usize,
                height: whole(tile, "height") as usize,
                wcs: wcs_of(tile),
            })
            .collect();
        let reference = scenario["reference"].as_str().expect("a reference");
        let mut entry = json!({"name": scenario["name"], "error": null});
        match MosaicGrid::make(&footprints, reference) {
            Ok(grid) => {
                entry["width"] = json!(grid.width);
                entry["height"] = json!(grid.height);
                entry["origin"] =
                    json!({"x": grid.reference_origin.x, "y": grid.reference_origin.y});
                entry["wcs"] = wcs_json(&grid.wcs);
                entry["boxes"] = Value::Array(
                    grid.boxes
                        .iter()
                        .map(|(tile, rect)| {
                            let mut json = rect_json(*rect);
                            json["tile"] = json!(tile);
                            json
                        })
                        .collect(),
                );
            }
            Err(MosaicError::UnknownReference(_)) => entry["error"] = json!("unknownReference"),
            Err(MosaicError::TooFarApart(_)) => entry["error"] = json!("tooFarApart"),
        }
        scenarios.push(entry);
    }
    case.assert_values(&json!({"scenarios": scenarios}));
}

#[test]
fn the_blend_is_the_one_swift_makes() {
    let case = case("stacking.mosaic.blend");
    let canvas = &case.parameters["canvas"];
    let (width, height) = (
        whole(canvas, "width") as usize,
        whole(canvas, "height") as usize,
    );
    let mut sum = ImageBuffer::filled(width, height, 1, 0.0).expect("a canvas");
    let mut weight_sum = vec![0.0f32; width * height];
    for (index, tile) in case.parameters["tiles"]
        .as_array()
        .expect("tiles")
        .iter()
        .enumerate()
    {
        let box_ = rect_of(&tile["box"]);
        let image = image_of(case.input(&format!("mosaic-blend-image-{index}")));
        let coverage = case.input(&format!("mosaic-blend-coverage-{index}"));
        let weights = MosaicBlend::weights(
            &coverage.data,
            box_.width as usize,
            box_.height as usize,
            number(tile, "feather") as f32,
            number(tile, "noise"),
        )
        .expect("weights");
        case.assert_output(
            &format!("weights-{index}"),
            &Array::planar(
                box_.width as usize,
                box_.height as usize,
                1,
                weights.clone(),
            ),
        );
        let plane = &tile["plane"];
        let model = BackgroundModel::new(
            number(tile, "scale"),
            vec![Plane {
                offset: number(plane, "offset"),
                slope_u: number(plane, "slopeU"),
                slope_v: number(plane, "slopeV"),
            }],
            number(tile, "noise"),
            width,
            height,
        );
        MosaicBlend::accumulate(
            &image,
            &weights,
            &model,
            box_,
            0..height,
            &mut sum,
            &mut weight_sum,
        );
    }
    case.assert_output(
        "blended",
        &Array::planar(width, height, 1, sum.pixels().to_vec()),
    );
    case.assert_values(&json!({
        "weightSum": weight_sum.iter().map(|&value| value as f64).collect::<Vec<_>>(),
    }));
}

#[test]
fn the_composed_mosaic_is_the_one_swift_makes() {
    let case = case("stacking.mosaic.compose");
    let folder = TempDir::new();
    let rim = whole(&case.parameters, "rim") as usize;
    let set = case.parameters["set"].as_str().expect("a set").to_string();
    let reference = case.parameters["reference"].as_str().expect("a reference");
    let mut inputs = Vec::new();
    let mut footprints = Vec::new();
    for tile in case.parameters["tiles"].as_array().expect("tiles") {
        let id = tile["id"].as_str().expect("an id");
        let stack = image_of(case.input(&format!("mosaic-compose-{id}")));
        let (width, height) = (stack.width(), stack.height());
        let mut coverage = ImageBuffer::filled(width, height, 1, 0.0).expect("a coverage");
        for y in rim..height - rim {
            for x in rim..width - rim {
                coverage.pixels_mut()[y * width + x] = 1.0;
            }
        }
        let stack_file = folder.join(&format!("{id}-stack.fits"));
        let coverage_file = folder.join(&format!("{id}-coverage.fits"));
        FitsWriter.write(&stack, &stack_file).expect("a stack");
        FitsWriter
            .write(&coverage, &coverage_file)
            .expect("a coverage");
        let wcs = wcs_of(tile);
        inputs.push(MosaicTileInput {
            tile: id.to_string(),
            title: tile["title"].as_str().expect("a title").to_string(),
            stack: stack_file,
            coverage: coverage_file,
            world: ReferenceWorld::new(
                PathBuf::from(format!("/lights/{id}.fits")),
                TilePlate {
                    wcs: wcs.clone(),
                    rms_arcsec: number(tile, "rms"),
                },
            ),
            frames: whole(tile, "frames") as usize,
            seconds: number(tile, "seconds"),
        });
        footprints.push(TileFootprint {
            tile: id.to_string(),
            width,
            height,
            wcs,
        });
    }
    let grid = MosaicGrid::make(&footprints, reference).expect("a grid");
    let messages: Arc<Mutex<Vec<String>>> = Arc::default();
    let sink = Arc::clone(&messages);
    let context = StackingContext::new(folder.path(), Arc::new(ImageFormatRegistry::portable()))
        .with_sink(Arc::new(move |event| {
            if let StackingEvent::Message(text) = event {
                sink.lock()
                    .expect("messages")
                    .push(text.english().to_string());
            }
        }));
    let ComposedMosaic { image, placements } = MosaicComposer::default()
        .compose(&inputs, &grid, Some(&set), &context)
        .expect("a mosaic");

    case.assert_output(
        "mosaic",
        &Array::planar(
            image.width(),
            image.height(),
            image.channel_count(),
            image.pixels().to_vec(),
        ),
    );
    let tiles: Vec<Value> = placements
        .iter()
        .map(|placement| {
            json!({
                "tile": placement.tile,
                "box": rect_json(placement.box_),
                "correction": {
                    "dx": placement.correction.dx,
                    "dy": placement.correction.dy,
                    "rotation": placement.correction.rotation,
                    "scale": placement.correction.scale,
                },
                "scale": placement.background.scale,
                "planes": placement.background.planes.iter().map(|plane| json!({
                    "offset": plane.offset,
                    "slopeU": plane.slope_u,
                    "slopeV": plane.slope_v,
                })).collect::<Vec<_>>(),
                "noise": placement.background.noise,
                "frames": placement.frames,
                "seconds": placement.seconds,
                "reference": placement.reference.to_string_lossy(),
            })
        })
        .collect();
    let card = |name: &str| {
        image
            .metadata
            .header_cards
            .get(name)
            .cloned()
            .unwrap_or_default()
    };
    case.assert_values(&json!({
        "width": grid.width,
        "height": grid.height,
        "origin": {"x": grid.reference_origin.x, "y": grid.reference_origin.y},
        "wcs": wcs_json(image.metadata.wcs.as_ref().unwrap_or(&grid.wcs)),
        "ncombine": card("NCOMBINE"),
        "mostiles": card("MOSTILES"),
        "tiles": tiles,
        "messages": messages.lock().expect("messages").clone(),
    }));
}
