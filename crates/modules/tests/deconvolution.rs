//! Port of `DeconvolutionModuleTests` (DeconvolutionModuleTests.swift).
//! `theStepMaskDecidesWhereItActs` runs through `ProcessingModule::apply_with_mask` (SIDEREA-244).
// Indexed pixel loops read like the Swift tests they are ported from.
#![allow(clippy::needless_range_loop)]

mod support;

use stack_core::{
    BayerPattern, ChannelStatistics, Deconvolution, GaussianPsf, ImageBuffer, ImageMetadata,
    ModuleCategory, ModuleError, ParameterKind, ParameterScale, ParameterUnit, ParameterValue,
    ParameterValues, ProcessingModule, PsfEstimator, StarDetector, StepMask, StepMaskKind,
};
use stack_modules::{DeconvolutionModule, builtin_modules};
use support::{invalid_parameter_id, invalid_parameter_reason};

fn module() -> DeconvolutionModule {
    DeconvolutionModule::new()
}

fn defaults() -> ParameterValues {
    ParameterValues::from_defaults(module().parameters())
}

fn apply(image: &ImageBuffer, parameters: &ParameterValues) -> Result<ImageBuffer, ModuleError> {
    module().apply(image, parameters)
}

/// SplitMix64 with Box-Muller on top, the generator of the Swift tests.
struct Generator(u64);

impl Generator {
    fn uniform(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (((z ^ (z >> 31)) >> 11) as f64 + 0.5) / (1_u64 << 53) as f64
    }

    fn gaussian(&mut self) -> f32 {
        let radius = (-2.0 * self.uniform().ln()).sqrt();
        (radius * (2.0 * std::f64::consts::PI * self.uniform()).cos()) as f32
    }
}

/// Gaussian stars of sigma 1.97 (the true star, sigma 1.0, blurred by a PSF of sigma 1.7) on a 0.05 sky with noise; 16 stars on
/// a grid.
fn star_field_sized(channels: usize, size: usize) -> ImageBuffer {
    let mut generator = Generator(11);
    let sigma = 1.97_f64;
    let mut plane = vec![0.05_f32; size * size];
    let mut index = 0_usize;
    for gy in (40..size - 20).step_by(40) {
        for gx in (40..size - 20).step_by(40) {
            let cx = gx as f64 + ((index * 7) % 5) as f64 - 2.3;
            let cy = gy as f64 + ((index * 11) % 5) as f64 - 2.1;
            let peak = 0.15 + 0.4 * ((index * 13) % 10) as f32 / 9.0;
            for y in (cy as i64 - 10)..=(cy as i64 + 10) {
                for x in (cx as i64 - 10)..=(cx as i64 + 10) {
                    let (dx, dy) = (x as f64 - cx, y as f64 - cy);
                    plane[y as usize * size + x as usize] +=
                        peak * ((-(dx * dx + dy * dy) / (2.0 * sigma * sigma)).exp() as f32);
                }
            }
            index += 1;
        }
    }
    let mut pixels = Vec::with_capacity(size * size * channels);
    for channel in 0..channels {
        for &value in &plane {
            let noise = generator.gaussian();
            pixels.push(value * (1.0 - 0.15 * channel as f32) + 0.002 * noise);
        }
    }
    ImageBuffer::new(size, size, channels, pixels).unwrap()
}

fn star_field() -> ImageBuffer {
    star_field_sized(1, 200)
}

fn median_fwhm(image: &ImageBuffer) -> f64 {
    let mut widths: Vec<f64> = StarDetector {
        max_stars: 200,
        ..StarDetector::default()
    }
    .detect(image)
    .iter()
    .map(|star| f64::from(star.fwhm))
    .collect();
    widths.sort_by(f64::total_cmp);
    if widths.is_empty() {
        f64::NAN
    } else {
        widths[widths.len() / 2]
    }
}

/// Stars trailed along 30 degrees (sigma 2.4 along, 1.8 across), 25 on a grid, on a 0.05 sky with noise.
fn trailed_field() -> ImageBuffer {
    let size = 240_usize;
    let mut generator = Generator(5);
    let mut plane = vec![0.05_f32; size * size];
    let angle = 30.0 * std::f64::consts::PI / 180.0;
    let mut index = 0_usize;
    for gy in (40..size - 20).step_by(40) {
        for gx in (40..size - 20).step_by(40) {
            let peak = 0.15 + 0.4 * ((index * 13) % 10) as f32 / 9.0;
            for y in (gy - 14)..=(gy + 14) {
                for x in (gx - 14)..=(gx + 14) {
                    let (dx, dy) = (x as f64 - gx as f64, y as f64 - gy as f64);
                    let along = dx * angle.cos() + dy * angle.sin();
                    let across = -dx * angle.sin() + dy * angle.cos();
                    plane[y * size + x] += peak
                        * ((-along * along / (2.0 * 2.4 * 2.4)
                            - across * across / (2.0 * 1.8 * 1.8))
                            .exp() as f32);
                }
            }
            index += 1;
        }
    }
    let pixels: Vec<f32> = plane
        .iter()
        .map(|&value| value + 0.002 * generator.gaussian())
        .collect();
    ImageBuffer::new(size, size, 1, pixels).unwrap()
}

fn flat_image() -> ImageBuffer {
    ImageBuffer::filled(64, 64, 1, 0.05).unwrap()
}

#[test]
fn declares_the_swift_parameters() {
    let module = module();
    assert_eq!(module.id(), "builtin.deconvolution");
    assert_eq!(module.name(), "Deconvolution");
    assert_eq!(module.icon(), "fit");
    assert_eq!(module.category(), ModuleCategory::Detail);
    let ids: Vec<&str> = module.parameters().iter().map(|p| p.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "strength",
            "noiseDamping",
            "starProtection",
            "manualPSF",
            "fwhm",
            "ellipticity",
            "angle",
            "effect"
        ]
    );
    let labels: Vec<&str> = module
        .parameters()
        .iter()
        .map(|p| p.label.as_str())
        .collect();
    assert_eq!(
        labels,
        [
            "Strength",
            "Noise damping",
            "Star protection",
            "Manual PSF",
            "FWHM (Manual PSF only)",
            "Ellipticity (Manual PSF only)",
            "Angle in degrees (Manual PSF only)",
            "Effect"
        ]
    );
    let defaults: Vec<&ParameterValue> = module
        .parameters()
        .iter()
        .map(|p| &p.default_value)
        .collect();
    assert_eq!(
        defaults,
        [
            &ParameterValue::Number(0.5),
            &ParameterValue::Number(0.5),
            &ParameterValue::Number(0.85),
            &ParameterValue::Toggle(false),
            &ParameterValue::Number(3.0),
            &ParameterValue::Number(1.0),
            &ParameterValue::Number(0.0),
            &ParameterValue::Choice("brightness".into())
        ]
    );
    let linear = |index: usize, expected_min: f64, expected_max: f64| {
        assert!(
            matches!(
                &module.parameters()[index].kind,
                ParameterKind::Number { min, max, step: None, scale: ParameterScale::Linear }
                    if *min == expected_min && *max == expected_max
            ),
            "parameter {index}"
        );
        assert_eq!(module.parameters()[index].unit, None, "parameter {index}");
    };
    linear(0, 0.0, 1.0);
    linear(1, 0.0, 1.0);
    linear(2, 0.0, 1.0);
    assert!(matches!(
        &module.parameters()[3].kind,
        ParameterKind::Toggle
    ));
    assert!(matches!(
        &module.parameters()[4].kind,
        ParameterKind::Number { min, max, step: None, scale: ParameterScale::Logarithmic }
            if *min == 1.0 && *max == 20.0
    ));
    assert_eq!(module.parameters()[4].unit, Some(ParameterUnit::Pixels));
    linear(5, 1.0, 2.0);
    assert_eq!(Deconvolution::MAXIMUM_ELLIPTICITY, 2.0);
    linear(6, 0.0, 180.0);
    let ParameterKind::Choice { options } = &module.parameters()[7].kind else {
        panic!("effect is not a choice");
    };
    let options: Vec<(&str, &str)> = options
        .iter()
        .map(|option| (option.id.as_str(), option.label.as_str()))
        .collect();
    assert_eq!(options, [("brightness", "Brightness"), ("rgb", "RGB")]);
    // Every parameter is shown all the time, none depends on a choice.
    assert!(module.parameters().iter().all(|p| p.shown_when.is_none()));
}

#[test]
fn is_registered_in_linear_after_color_calibration() {
    let modules = builtin_modules();
    let registered = modules
        .iter()
        .find(|candidate| candidate.id() == "builtin.deconvolution")
        .expect("deconvolution is registered");
    assert_eq!(registered.category(), ModuleCategory::Detail);
    let module = module();
    assert!(module.previews_full_resolution_region());
    assert!(module.supports_mask());
}

#[test]
fn sharpens_the_stars_with_the_defaults() {
    let image = star_field();
    let result = apply(&image, &defaults()).unwrap();
    assert!(median_fwhm(&result) < median_fwhm(&image) * 0.8);
}

#[test]
fn strength_zero_leaves_the_image_bit_for_bit() {
    let mut image = star_field();
    image.pixels_mut()[5] = f32::NAN;
    let mut values = defaults();
    values.set("strength", ParameterValue::Number(0.0));
    let result = apply(&image, &values).unwrap();
    let bits = |image: &ImageBuffer| -> Vec<u32> {
        image.pixels().iter().map(|value| value.to_bits()).collect()
    };
    assert_eq!(bits(&result), bits(&image));
}

#[test]
fn keeps_the_metadata_and_the_shape() {
    let mut image = star_field();
    image.metadata.exposure_time = Some(180.0);
    image.metadata.filter = Some("Ha".to_string());
    let result = apply(&image, &defaults()).unwrap();
    assert_eq!(result.metadata, image.metadata);
    assert!(
        result.width() == image.width()
            && result.height() == image.height()
            && result.channel_count() == 1
    );
}

#[test]
fn works_on_color_images_in_both_modes() {
    let image = star_field_sized(3, 200);
    for effect in ["brightness", "rgb"] {
        let mut values = defaults();
        values.set("effect", ParameterValue::Choice(effect.to_string()));
        let result = apply(&image, &values).unwrap();
        assert!(result.channel_count() == 3 && result.pixels().len() == image.pixels().len());
        assert!(result.pixels().iter().all(|value| value.is_finite()));
        assert!(
            median_fwhm(&result) < median_fwhm(&image) * 0.85,
            "effect {effect}"
        );
    }
}

#[test]
fn the_effect_choice_selects_luminance_or_channel_restoration() {
    // The channels of the star field differ in level, so restoring the luminance and restoring each channel give other pixels.
    let image = star_field_sized(3, 200);
    let mut brightness = defaults();
    brightness.set("effect", ParameterValue::Choice("brightness".to_string()));
    let mut channels = defaults();
    channels.set("effect", ParameterValue::Choice("rgb".to_string()));
    assert_ne!(
        apply(&image, &brightness).unwrap().pixels(),
        apply(&image, &channels).unwrap().pixels()
    );
}

#[test]
fn a_manual_fwhm_needs_no_stars() {
    let flat = flat_image();
    assert_eq!(invalid_parameter_id(apply(&flat, &defaults())), "manualPSF");
    let mut values = defaults();
    values.set("manualPSF", ParameterValue::Toggle(true));
    values.set("fwhm", ParameterValue::Number(3.0));
    let result = apply(&flat, &values).unwrap();
    assert!(
        result
            .pixels()
            .iter()
            .all(|value| (value - 0.05).abs() < 1e-3)
    );
}

#[test]
fn tells_why_the_blur_cannot_be_measured() {
    let flat = flat_image();
    let result = apply(&flat, &defaults());
    // `invalid_parameter_reason` panics when the error is not an InvalidParameter, and the id is checked first.
    assert!(matches!(
        &result,
        Err(ModuleError::InvalidParameter { id, .. }) if id == "manualPSF"
    ));
    assert!(invalid_parameter_reason(result).contains("Manual PSF"));
}

#[test]
fn refuses_an_undebayered_mosaic() {
    let mut image = star_field();
    image.metadata = ImageMetadata {
        bayer_pattern: Some(BayerPattern::Rggb),
        ..ImageMetadata::default()
    };
    assert_eq!(invalid_parameter_id(apply(&image, &defaults())), "strength");
}

#[test]
fn hints_at_a_stretched_image_only() {
    let module = module();
    assert_eq!(
        module.hint(&[ChannelStatistics {
            median: 0.02,
            mad: 0.002
        }]),
        None
    );
    let hint = module.hint(&[ChannelStatistics {
        median: 0.25,
        mad: 0.03,
    }]);
    assert!(hint.is_some_and(|text| text.contains("stretched")));
}

#[test]
fn a_region_preview_takes_the_whole_images_psf() {
    let module = module();
    let image = star_field();
    let measured = module
        .parameters_for_region_preview(&image, &defaults())
        .unwrap();
    assert!(measured.bool("manualPSF").unwrap());
    assert!((measured.number("fwhm").unwrap() - 1.97 * PsfEstimator::FWHM_PER_SIGMA).abs() < 0.3);
    // Already manual: untouched.
    let mut manual = defaults();
    manual.set("manualPSF", ParameterValue::Toggle(true));
    manual.set("fwhm", ParameterValue::Number(7.0));
    assert_eq!(
        module
            .parameters_for_region_preview(&image, &manual)
            .unwrap(),
        manual
    );
}

#[test]
fn a_region_preview_takes_the_whole_images_psf_shape() {
    let module = module();
    let image = trailed_field();
    let defaults = defaults();
    let settled = module
        .parameters_for_region_preview(&image, &defaults)
        .unwrap();
    // The elongation 2.4 / 1.8 = 1.33 and the 30 degrees of the field, not the round default.
    let measured_ellipticity = settled.number("ellipticity").unwrap();
    let measured_angle = settled.number("angle").unwrap();
    assert!(
        (measured_ellipticity - 2.4 / 1.8).abs() < 0.08,
        "ellipticity {measured_ellipticity}"
    );
    assert!(
        (measured_angle - 30.0).abs() < 3.0,
        "angle {measured_angle} degrees"
    );
    // A crop and the whole image use one kernel: the settled parameters give the pixels of the unsettled run (the angle goes
    // through degrees: float rounding only).
    let whole = apply(&image, &defaults).unwrap();
    let via_preview = apply(&image, &settled).unwrap();
    let largest = whole
        .pixels()
        .iter()
        .zip(via_preview.pixels())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    assert!(largest < 1e-4, "largest difference {largest}");
}

#[test]
fn a_round_field_keeps_a_round_psf_in_the_region_preview() {
    let settled = module()
        .parameters_for_region_preview(&star_field(), &defaults())
        .unwrap();
    let ellipticity = settled.number("ellipticity").unwrap();
    assert!(
        ellipticity < GaussianPsf::ROUND_ELLIPTICITY,
        "ellipticity {ellipticity}"
    );
}

#[test]
fn the_step_mask_decides_where_it_acts() {
    // "Stars only": the sky far from every star is exactly as it was, the stars are sharpened.
    let image = star_field();
    let width = image.width();
    let result = module()
        .apply_with_mask(
            &image,
            &defaults(),
            &StepMask::of_kind(StepMaskKind::Stars),
            1.0,
        )
        .unwrap();
    assert_eq!(
        result.pixels()[2 * width + 2],
        image.pixels()[2 * width + 2]
    );
    assert!(median_fwhm(&result) < median_fwhm(&image) * 0.9);
    // "All but stars": the star centers keep their pixels.
    let outside = module()
        .apply_with_mask(
            &image,
            &defaults(),
            &StepMask::of_kind(StepMaskKind::OutsideStars),
            1.0,
        )
        .unwrap();
    let stars = StepMask::detect_stars(&image);
    let center = stars.first().expect("a star");
    let index = center.y.round() as usize * width + center.x.round() as usize;
    assert_eq!(outside.pixels()[index], image.pixels()[index]);
    assert_ne!(
        outside.pixels()[2 * width + 2],
        image.pixels()[2 * width + 2]
    );
}
