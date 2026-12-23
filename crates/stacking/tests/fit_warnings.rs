//! The fit checks (Swift: `FitWarningTests`, `WarningMessagesByFrameTests`; SIDEREA-246). The frames are tiny FITS files with exactly
//! the header fields a check looks at.

mod common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use stack_core::{BayerPattern, FrameType, ImageBuffer, ImageMetadata};
use stack_io::{FitsWriter, ImageFormatRegistry, ImageWriter};
use stack_stacking::{FrameGroup, FrameProject, StackingSession, StackingWarning, WarningSeverity};

use common::TempDir;

/// What `writeFrame` of the Swift tests takes.
#[derive(Clone)]
struct Spec {
    frame_type: FrameType,
    exposure: Option<f64>,
    gain: Option<f64>,
    electron_gain: Option<f64>,
    iso: Option<f64>,
    temperature: Option<f64>,
    filter: Option<&'static str>,
    pattern: Option<BayerPattern>,
    width: usize,
    height: usize,
    channels: usize,
    bias_subtracted: bool,
}

impl Spec {
    fn new(frame_type: FrameType) -> Spec {
        Spec {
            frame_type,
            exposure: Some(120.0),
            gain: None,
            electron_gain: None,
            iso: None,
            temperature: None,
            filter: None,
            pattern: Some(BayerPattern::Rggb),
            width: 4,
            height: 4,
            channels: 1,
            bias_subtracted: false,
        }
    }
    fn exposure(mut self, value: Option<f64>) -> Spec {
        self.exposure = value;
        self
    }
    fn gain(mut self, value: f64) -> Spec {
        self.gain = Some(value);
        self
    }
    fn electron_gain(mut self, value: f64) -> Spec {
        self.electron_gain = Some(value);
        self
    }
    fn iso(mut self, value: f64) -> Spec {
        self.iso = Some(value);
        self
    }
    fn temperature(mut self, value: f64) -> Spec {
        self.temperature = Some(value);
        self
    }
    fn filter(mut self, value: &'static str) -> Spec {
        self.filter = Some(value);
        self
    }
    fn pattern(mut self, value: Option<BayerPattern>) -> Spec {
        self.pattern = value;
        self
    }
    fn size(mut self, width: usize, height: usize) -> Spec {
        self.width = width;
        self.height = height;
        self
    }
    fn channels(mut self, value: usize) -> Spec {
        self.channels = value;
        self
    }
    fn bias_subtracted(mut self) -> Spec {
        self.bias_subtracted = true;
        self
    }
}

fn light() -> Spec {
    Spec::new(FrameType::Light)
}
fn dark() -> Spec {
    Spec::new(FrameType::Dark)
}
fn flat() -> Spec {
    Spec::new(FrameType::Flat)
}
fn bias() -> Spec {
    Spec::new(FrameType::Bias)
}

fn frame(root: &Path, name: &str, spec: Spec) -> PathBuf {
    let mut header_cards = std::collections::BTreeMap::new();
    if spec.bias_subtracted {
        header_cards.insert("BIASSUB".to_string(), "T".to_string());
    }
    let metadata = ImageMetadata {
        bayer_pattern: spec.pattern,
        exposure_time: spec.exposure,
        frame_type: Some(spec.frame_type),
        gain: spec.gain,
        electron_gain: spec.electron_gain,
        iso: spec.iso,
        sensor_temperature: spec.temperature,
        filter: spec.filter.map(str::to_string),
        header_cards,
        ..ImageMetadata::default()
    };
    let path = root.join(name);
    let image = ImageBuffer::filled(spec.width, spec.height, spec.channels, 0.1)
        .expect("a valid test image")
        .with_metadata(metadata);
    FitsWriter.write(&image, &path).expect("a FITS frame");
    path
}

fn project(urls: &[&PathBuf]) -> FrameProject {
    let mut project = FrameProject::new("Fit");
    let paths: Vec<PathBuf> = urls.iter().map(|url| (*url).clone()).collect();
    project
        .session
        .add(&paths, &ImageFormatRegistry::portable());
    project
}

fn set(urls: &[&PathBuf]) -> BTreeSet<PathBuf> {
    urls.iter().map(|url| (*url).clone()).collect()
}

fn frames_of(warning: &StackingWarning) -> BTreeSet<PathBuf> {
    warning.frames.iter().cloned().collect()
}

fn severities(warnings: &[StackingWarning]) -> Vec<WarningSeverity> {
    warnings.iter().map(|warning| warning.severity).collect()
}

fn frame_lists(warnings: &[StackingWarning]) -> Vec<Vec<PathBuf>> {
    warnings
        .iter()
        .map(|warning| warning.frames.clone())
        .collect()
}

// MARK: Dark exposure

#[test]
fn darks_of_an_exposure_no_light_has_are_not_used_and_only_get_a_note() {
    let root = TempDir::new();
    let light = frame(root.path(), "l.fits", light());
    let fit = frame(root.path(), "d_fit.fits", dark());
    let off1 = frame(root.path(), "d_off1.fits", dark().exposure(Some(60.0)));
    let off2 = frame(root.path(), "d_off2.fits", dark().exposure(Some(60.0)));

    assert!(project(&[&light, &fit]).warnings().is_empty());

    // The 60 s darks become a master of their own that no light uses: a note for them, not for the fitting ones.
    let warnings = project(&[&light, &fit, &off1, &off2]).warnings();
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].severity, WarningSeverity::Info);
    assert!(
        warnings[0]
            .message
            .contains("no light frame has this exposure")
    );
    assert_eq!(frames_of(&warnings[0]), set(&[&off1, &off2]));
}

#[test]
fn a_dark_with_other_exposure_than_the_lights_is_warned_about_when_it_is_the_only_choice() {
    let root = TempDir::new();
    let light = frame(root.path(), "l.fits", light());
    let off1 = frame(root.path(), "d_off1.fits", dark().exposure(Some(60.0)));
    let off2 = frame(root.path(), "d_off2.fits", dark().exposure(Some(60.0)));

    // Without bias frames the dark cannot be scaled, so it is subtracted as it is.
    let warnings = project(&[&light, &off1, &off2]).warnings();
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].severity, WarningSeverity::Warning);
    assert!(warnings[0].message.contains("subtracted as it is"));
    assert_eq!(frames_of(&warnings[0]), set(&[&off1, &off2]));
}

#[test]
fn dark_exposure_warns_only_beyond_one_percent_of_the_lights() {
    let root = TempDir::new();
    let light = frame(root.path(), "l.fits", light().exposure(Some(120.0)));
    let inside = frame(root.path(), "d_inside.fits", dark().exposure(Some(121.1)));
    let below = frame(root.path(), "d_below.fits", dark().exposure(Some(119.9)));
    let beyond = frame(root.path(), "d_beyond.fits", dark().exposure(Some(121.3)));

    assert!(project(&[&light, &inside, &below]).warnings().is_empty());
    assert_eq!(
        frame_lists(&project(&[&light, &beyond]).warnings()),
        vec![vec![beyond.clone()]]
    );
}

#[test]
fn dark_exposure_exactly_one_percent_away_is_not_warned_about_despite_rounding() {
    let root = TempDir::new();
    let light = frame(root.path(), "l.fits", light().exposure(Some(120.0)));
    // |121.2 - 120| is 1.2000000000000028 in floating point, 1 % of 120 is 1.2: on the limit, so no warning.
    let at_limit = frame(root.path(), "d_limit.fits", dark().exposure(Some(121.2)));
    let beyond = frame(root.path(), "d_beyond.fits", dark().exposure(Some(121.3)));

    assert!(project(&[&light, &at_limit]).warnings().is_empty());
    assert_eq!(
        frame_lists(&project(&[&light, &beyond]).warnings()),
        vec![vec![beyond.clone()]]
    );
}

#[test]
fn lights_without_exposure_are_not_compared_with_the_darks() {
    let root = TempDir::new();
    let light = frame(root.path(), "l.fits", light().exposure(None));
    let dark = frame(root.path(), "d.fits", dark().exposure(Some(60.0)));

    assert!(project(&[&light, &dark]).warnings().is_empty());
}

#[test]
fn warns_about_a_raw_dark_with_other_exposure_even_with_bias_but_says_it_is_scaled() {
    let root = TempDir::new();
    let light = frame(root.path(), "l.fits", light());
    let dark = frame(root.path(), "d.fits", dark().exposure(Some(60.0)));
    let bias = frame(root.path(), "b.fits", bias().exposure(Some(0.0)));

    let warnings = project(&[&light, &dark, &bias]).warnings();
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].severity, WarningSeverity::Warning);
    assert!(warnings[0].message.contains("scaled to the light exposure"));
    assert_eq!(warnings[0].frames, vec![dark]);
}

#[test]
fn only_informs_about_a_bias_subtracted_dark_with_other_exposure() {
    let root = TempDir::new();
    let light = frame(root.path(), "l.fits", light());
    let scalable = frame(
        root.path(),
        "master_dark.fits",
        dark().exposure(Some(60.0)).bias_subtracted(),
    );
    let raw = frame(root.path(), "raw_dark.fits", dark().exposure(Some(30.0)));

    // A BIASSUB dark is scaled by the exposure ratio, so a different exposure is nothing to worry about.
    let info = project(&[&light, &scalable]).warnings();
    assert_eq!(severities(&info), vec![WarningSeverity::Info]);
    assert!(info[0].message.contains("scaled"));
    assert_eq!(info[0].frames, vec![scalable.clone()]);

    // The same exposure needs no note at all ...
    let matching = frame(
        root.path(),
        "master_dark_120.fits",
        dark().exposure(Some(120.0)).bias_subtracted(),
    );
    assert!(project(&[&light, &matching]).warnings().is_empty());

    // ... and a raw dark next to it is a set of its own: the nearest one, the scalable dark, is used, and the raw one that no light
    // needs only gets a note.
    let mixed = project(&[&light, &scalable, &raw]).warnings();
    assert_eq!(
        severities(&mixed),
        vec![WarningSeverity::Info, WarningSeverity::Info]
    );
    assert_eq!(mixed[0].frames, vec![scalable]);
    assert_eq!(mixed[1].frames, vec![raw]);
    assert!(mixed[1].message.contains("not used"));
}

// MARK: Temperature

#[test]
fn warns_about_dark_temperature_and_names_the_darks() {
    let root = TempDir::new();
    let light = frame(root.path(), "l.fits", light().temperature(-10.0));
    let warm = frame(root.path(), "d_warm.fits", dark().temperature(-4.0));
    let cold = frame(root.path(), "d_cold.fits", dark().temperature(-10.0));

    assert!(project(&[&light, &cold]).warnings().is_empty());

    let warnings = project(&[&light, &warm]).warnings();
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].severity, WarningSeverity::Warning);
    assert!(warnings[0].message.contains("°C"));
    assert_eq!(warnings[0].frames, vec![warm]);
}

#[test]
fn dark_temperature_warns_only_beyond_two_degrees() {
    let root = TempDir::new();
    let light = frame(root.path(), "l.fits", light().temperature(-10.0));
    let at_limit = frame(root.path(), "d_limit.fits", dark().temperature(-8.0));
    let beyond = frame(root.path(), "d_beyond.fits", dark().temperature(-7.9));

    assert!(project(&[&light, &at_limit]).warnings().is_empty());
    assert_eq!(
        frame_lists(&project(&[&light, &beyond]).warnings()),
        vec![vec![beyond.clone()]]
    );
}

#[test]
fn dark_temperature_exactly_two_degrees_away_is_not_warned_about_despite_rounding() {
    let root = TempDir::new();
    // -15.6 - (-17.6) is 2.0000000000000018 in floating point: on the limit, so no warning.
    let light = frame(root.path(), "l.fits", light().temperature(-17.6));
    let at_limit = frame(root.path(), "d_limit.fits", dark().temperature(-15.6));
    let beyond = frame(root.path(), "d_beyond.fits", dark().temperature(-15.5));

    assert!(project(&[&light, &at_limit]).warnings().is_empty());
    assert_eq!(
        frame_lists(&project(&[&light, &beyond]).warnings()),
        vec![vec![beyond.clone()]]
    );
}

#[test]
fn no_temperature_on_either_side_is_not_compared() {
    let root = TempDir::new();
    let light = frame(root.path(), "l.fits", light().temperature(-10.0));
    let unknown_light = frame(root.path(), "l_unknown.fits", self::light());
    let unknown_dark = frame(root.path(), "d_unknown.fits", dark());
    let warm_dark = frame(root.path(), "d_warm.fits", dark().temperature(5.0));

    assert!(project(&[&light, &unknown_dark]).warnings().is_empty());
    assert!(project(&[&unknown_light, &warm_dark]).warnings().is_empty());
}

#[test]
fn dark_temperature_is_judged_by_the_mean_of_all_darks_and_names_them_all() {
    let root = TempDir::new();
    let light = frame(root.path(), "l.fits", light().temperature(-10.0));
    let cold = frame(root.path(), "d_cold.fits", dark().temperature(-10.0));
    let warm = frame(root.path(), "d_warm.fits", dark().temperature(-4.0));

    // The mean of -10 and -4 is -7, 3 °C above the lights: both darks are named, also the one that fits on its own.
    let warnings = project(&[&light, &cold, &warm]).warnings();
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].severity, WarningSeverity::Warning);
    assert!(warnings[0].message.contains("−7 °C"));
    assert!(warnings[0].message.contains("−10 °C"));
    assert_eq!(frames_of(&warnings[0]), set(&[&cold, &warm]));
}

#[test]
fn dark_temperature_mean_within_two_degrees_is_not_warned_about_even_if_every_dark_is_far_off() {
    let root = TempDir::new();
    let light = frame(root.path(), "l.fits", light().temperature(-10.0));
    let light_warm = frame(root.path(), "l_warm.fits", self::light().temperature(-4.0));
    // Each dark is 3 °C from the lights' mean, but their own mean (-10) is on it: nothing to warn about.
    let dark_a = frame(root.path(), "d_a.fits", dark().temperature(-13.0));
    let dark_b = frame(root.path(), "d_b.fits", dark().temperature(-7.0));
    assert!(project(&[&light, &dark_a, &dark_b]).warnings().is_empty());

    // The lights count by their mean as well: -7 against a dark at -7, although each light is 3 °C away.
    let dark = frame(root.path(), "d.fits", dark().temperature(-7.0));
    assert!(project(&[&light, &light_warm, &dark]).warnings().is_empty());
}

// MARK: Sets per filter and exposure

#[test]
fn lights_of_a_filter_without_flats_are_warned_about_and_named_while_flats_of_another_filter_are_fine()
 {
    let root = TempDir::new();
    let clear = frame(root.path(), "l_cl.fits", light().filter("CL"));
    let blue1 = frame(root.path(), "l_db1.fits", light().filter("DB"));
    let blue2 = frame(root.path(), "l_db2.fits", light().filter("DB"));
    let flat = frame(root.path(), "f_cl.fits", flat().filter("CL"));

    let warnings = project(&[&clear, &blue1, &blue2, &flat]).warnings();

    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].severity, WarningSeverity::Warning);
    assert!(warnings[0].message.contains("DB") && warnings[0].message.contains("no flats"));
    assert_eq!(frames_of(&warnings[0]), set(&[&blue1, &blue2]));
}

#[test]
fn flats_of_a_filter_no_light_has_only_get_a_note() {
    let root = TempDir::new();
    let light = frame(root.path(), "l.fits", light().filter("CL"));
    let fit = frame(root.path(), "f_cl.fits", flat().filter("CL"));
    let spare = frame(root.path(), "f_ha.fits", flat().filter("Ha"));

    let warnings = project(&[&light, &fit, &spare]).warnings();

    assert_eq!(severities(&warnings), vec![WarningSeverity::Info]);
    assert_eq!(warnings[0].frames, vec![spare]);
    assert!(warnings[0].message.contains("Ha"));
}

#[test]
fn flats_of_different_filters_may_have_very_different_exposure_times() {
    let root = TempDir::new();
    let clear = frame(root.path(), "l_cl.fits", light().filter("CL"));
    let blue = frame(root.path(), "l_db.fits", light().filter("DB"));
    let flat_clear = frame(
        root.path(),
        "f_cl.fits",
        flat().exposure(Some(0.05)).filter("CL"),
    );
    let flat_blue1 = frame(
        root.path(),
        "f_db1.fits",
        flat().exposure(Some(1.5)).filter("DB"),
    );
    let flat_blue2 = frame(
        root.path(),
        "f_db2.fits",
        flat().exposure(Some(1.64)).filter("DB"),
    );

    assert!(
        project(&[&clear, &blue, &flat_clear, &flat_blue1, &flat_blue2])
            .warnings()
            .is_empty()
    );
}

#[test]
fn a_project_without_flats_or_with_flats_of_the_only_filter_is_not_warned_about() {
    let root = TempDir::new();
    let light = frame(root.path(), "l.fits", light().filter("L"));
    let unnamed_flat = frame(root.path(), "f.fits", flat());

    assert!(project(&[&light]).warnings().is_empty());
    // One light filter and one flat set pair up even if the flats name no filter.
    assert!(project(&[&light, &unnamed_flat]).warnings().is_empty());
}

#[test]
fn dark_temperature_is_judged_per_set_of_darks_against_the_lights_it_calibrates() {
    let root = TempDir::new();
    let short = frame(
        root.path(),
        "l_60.fits",
        light().exposure(Some(60.0)).temperature(-10.0),
    );
    let long = frame(
        root.path(),
        "l_180.fits",
        light().exposure(Some(180.0)).temperature(-20.0),
    );
    let dark_short = frame(
        root.path(),
        "d_60.fits",
        dark().exposure(Some(60.0)).temperature(-10.0),
    );
    let dark_long = frame(
        root.path(),
        "d_180.fits",
        dark().exposure(Some(180.0)).temperature(-10.0),
    );

    // The 180 s dark at -10 °C is far from the 180 s light at -20 °C, although it matches the 60 s light.
    let warnings = project(&[&short, &long, &dark_short, &dark_long]).warnings();
    assert_eq!(frame_lists(&warnings), vec![vec![dark_long]]);
    assert!(warnings[0].message.contains("−10 °C") && warnings[0].message.contains("−20 °C"));
}

// MARK: Gain

#[test]
fn warns_about_gain_that_differs_from_the_lights() {
    for (frame_type, group) in [
        (FrameType::Dark, FrameGroup::Darks),
        (FrameType::Flat, FrameGroup::Flats),
        (FrameType::Bias, FrameGroup::Bias),
    ] {
        let root = TempDir::new();
        let light1 = frame(root.path(), "l1.fits", light().gain(120.0));
        let light2 = frame(root.path(), "l2.fits", light().gain(120.0));
        let fit = frame(root.path(), "fit.fits", Spec::new(frame_type).gain(120.0));
        let off = frame(root.path(), "off.fits", Spec::new(frame_type).gain(100.0));

        assert!(project(&[&light1, &light2, &fit]).warnings().is_empty());

        let warnings = project(&[&light1, &light2, &fit, &off]).warnings();
        assert_eq!(warnings.len(), 1, "{frame_type:?}");
        assert_eq!(warnings[0].severity, WarningSeverity::Warning);
        assert!(warnings[0].message.contains(group.name()));
        assert!(warnings[0].message.contains("gain 100"));
        assert!(warnings[0].message.contains("gain 120"));
        assert_eq!(warnings[0].frames, vec![off]);
    }
}

#[test]
fn compares_gain_exactly_and_ignores_frames_that_name_none() {
    let root = TempDir::new();
    let light = frame(root.path(), "l.fits", light().gain(120.0));
    let unnamed = frame(root.path(), "d_unnamed.fits", dark());
    // No tolerance: 120.5 is not 120, even though both read "120" with the display rounding of other checks.
    let close = frame(root.path(), "d_close.fits", dark().gain(120.5));

    assert!(project(&[&light, &unnamed]).warnings().is_empty());
    assert_eq!(project(&[&light, &close]).warnings().len(), 1);
    // Lights without a gain give nothing to compare with.
    let blind_light = frame(root.path(), "l_blind.fits", self::light());
    assert!(project(&[&blind_light, &close]).warnings().is_empty());
}

#[test]
fn the_electron_gain_of_one_camera_is_never_compared_with_the_gain_setting_of_another() {
    let root = TempDir::new();
    // A FITS light at gain 120 and an XISF dark that only names 0.25 e-/ADU (the XISF property is no setting): nothing to compare.
    let light = frame(root.path(), "l.fits", light().gain(120.0));
    let dark = frame(root.path(), "d.fits", dark().electron_gain(0.25));
    assert!(project(&[&light, &dark]).warnings().is_empty());

    // And the other way round, also with the dark naming a setting.
    let xisf_light = frame(
        root.path(),
        "l_xisf.fits",
        self::light().electron_gain(0.25),
    );
    let fits_dark = frame(root.path(), "d_fits.fits", self::dark().gain(120.0));
    assert!(project(&[&xisf_light, &fits_dark]).warnings().is_empty());
}

// MARK: ISO

#[test]
fn warns_about_an_iso_that_differs_from_the_lights() {
    for frame_type in [FrameType::Dark, FrameType::Flat, FrameType::Bias] {
        let root = TempDir::new();
        let light1 = frame(root.path(), "l1.fits", light().iso(1600.0));
        let light2 = frame(root.path(), "l2.fits", light().iso(1600.0));
        let fit = frame(root.path(), "fit.fits", Spec::new(frame_type).iso(1600.0));
        let off = frame(root.path(), "off.fits", Spec::new(frame_type).iso(800.0));

        assert!(project(&[&light1, &light2, &fit]).warnings().is_empty());

        let warnings = project(&[&light1, &light2, &fit, &off]).warnings();
        assert_eq!(warnings.len(), 1, "{frame_type:?}");
        assert_eq!(warnings[0].severity, WarningSeverity::Warning);
        assert!(warnings[0].message.contains("ISO 800"));
        assert!(warnings[0].message.contains("ISO 1600"));
        assert_eq!(warnings[0].frames, vec![off]);
    }
}

#[test]
fn an_iso_is_only_compared_when_neither_side_names_a_gain() {
    let root = TempDir::new();
    let iso_light = frame(root.path(), "l_iso.fits", light().iso(1600.0));
    let gain_light = frame(root.path(), "l_gain.fits", light().gain(120.0));
    let iso_dark = frame(root.path(), "d_iso.fits", dark().iso(800.0));
    let gain_dark = frame(root.path(), "d_gain.fits", dark().gain(120.0));
    let bare_dark = frame(root.path(), "d_bare.fits", dark());

    // A gain against an ISO is no comparison, in either direction.
    assert!(project(&[&gain_light, &iso_dark]).warnings().is_empty());
    assert!(project(&[&iso_light, &gain_dark]).warnings().is_empty());
    // A frame that names neither is not judged.
    assert!(project(&[&iso_light, &bare_dark]).warnings().is_empty());
    // A frame with a gain is judged by it, not by the ISO it also carries.
    let both = frame(root.path(), "d_both.fits", dark().gain(120.0).iso(100.0));
    assert!(project(&[&gain_light, &both]).warnings().is_empty());
}

#[test]
fn an_iso_mismatch_is_also_found_without_lights() {
    let root = TempDir::new();
    let flat = frame(root.path(), "f.fits", flat().iso(800.0));
    let dark1 = frame(root.path(), "d1.fits", dark().iso(800.0));
    let dark2 = frame(root.path(), "d2.fits", dark().iso(1600.0));

    let warnings = project(&[&flat, &dark1, &dark2]).warnings();

    assert!(
        warnings
            .iter()
            .any(|w| w.message.contains("ISO 1600") && w.frames == vec![dark2.clone()])
    );
    assert!(
        !warnings
            .iter()
            .any(|w| w.frames.contains(&dark1) && w.message.contains("ISO"))
    );
}

// MARK: Reference of the lights (most common value)

#[test]
fn dark_exposure_is_compared_with_every_exposure_of_the_lights() {
    let root = TempDir::new();
    let odd = frame(root.path(), "l_odd.fits", light().exposure(Some(60.0)));
    let light1 = frame(root.path(), "l1.fits", light().exposure(Some(120.0)));
    let light2 = frame(root.path(), "l2.fits", light().exposure(Some(120.0)));
    let dark120 = frame(root.path(), "d_120.fits", dark().exposure(Some(120.0)));
    let dark60 = frame(root.path(), "d_60.fits", dark().exposure(Some(60.0)));

    // Each exposure of the lights has a dark of its own: nothing to say.
    assert!(
        project(&[&odd, &light1, &light2, &dark120, &dark60])
            .warnings()
            .is_empty()
    );

    // Without the 60 s dark, the 60 s light gets the 120 s one, which is not its exposure ...
    let only_long = project(&[&odd, &light1, &light2, &dark120]).warnings();
    assert_eq!(frame_lists(&only_long), vec![vec![dark120.clone()]]);
    assert!(
        only_long[0]
            .message
            .contains("exposed 120 s, the lights 60 s")
    );

    // ... and the other way round for the 120 s lights.
    let only_short = project(&[&odd, &light1, &light2, &dark60]).warnings();
    assert_eq!(frame_lists(&only_short), vec![vec![dark60.clone()]]);
    assert!(
        only_short[0]
            .message
            .contains("exposed 60 s, the lights 120 s")
    );
}

#[test]
fn gain_is_compared_with_the_most_common_light_gain() {
    let root = TempDir::new();
    // The first light has the smaller gain, but 200 is the most common one and so the reference.
    let odd = frame(root.path(), "l_odd.fits", light().gain(100.0));
    let light1 = frame(root.path(), "l1.fits", light().gain(200.0));
    let light2 = frame(root.path(), "l2.fits", light().gain(200.0));
    let fitting = frame(root.path(), "d_200.fits", dark().gain(200.0));
    let other = frame(root.path(), "d_100.fits", dark().gain(100.0));

    assert!(
        project(&[&odd, &light1, &light2, &fitting])
            .warnings()
            .is_empty()
    );
    let warnings = project(&[&odd, &light1, &light2, &other]).warnings();
    assert_eq!(frame_lists(&warnings), vec![vec![other.clone()]]);
    assert!(
        warnings[0]
            .message
            .contains("gain 100, the lights at gain 200")
    );
}

#[test]
fn gain_takes_the_smallest_light_gain_on_a_tie() {
    let root = TempDir::new();
    let high = frame(root.path(), "l_200.fits", light().gain(200.0));
    let low = frame(root.path(), "l_100.fits", light().gain(100.0));
    let dark100 = frame(root.path(), "d_100.fits", dark().gain(100.0));
    let dark200 = frame(root.path(), "d_200.fits", dark().gain(200.0));

    assert!(project(&[&high, &low, &dark100]).warnings().is_empty());
    let warnings = project(&[&high, &low, &dark200]).warnings();
    assert_eq!(frame_lists(&warnings), vec![vec![dark200.clone()]]);
    assert!(
        warnings[0]
            .message
            .contains("gain 200, the lights at gain 100")
    );
}

// MARK: Size and channels

#[test]
fn names_the_frames_of_other_size_or_channel_count() {
    let root = TempDir::new();
    let light = frame(root.path(), "l.fits", light());
    let fit = frame(root.path(), "b_fit.fits", bias());
    let small = frame(root.path(), "f_small.fits", flat().size(3, 3));
    let rgb = frame(root.path(), "f_rgb.fits", flat().pattern(None).channels(3));

    assert!(project(&[&light, &fit]).warnings().is_empty());

    let warnings = project(&[&light, &fit, &small, &rgb]).warnings();
    assert_eq!(warnings.len(), 2);
    assert!(
        warnings
            .iter()
            .all(|w| w.severity == WarningSeverity::Warning && w.message.contains("skipped"))
    );
    let named: BTreeSet<PathBuf> = warnings.iter().flat_map(|w| w.frames.clone()).collect();
    assert_eq!(named, set(&[&small, &rgb]));
    assert!(
        warnings
            .iter()
            .any(|w| w.frames == vec![small.clone()] && w.message.contains("3×3"))
    );
    assert!(
        warnings
            .iter()
            .any(|w| w.frames == vec![rgb.clone()] && w.message.contains("4×4, RGB"))
    );
    // The mono light is named capitalised, like the German catalog value "Mono".
    assert!(
        warnings
            .iter()
            .any(|w| w.frames == vec![rgb.clone()] && w.message.contains("4×4, Mono"))
    );
}

#[test]
fn checks_the_size_of_every_stackable_group_against_the_first_light() {
    let root = TempDir::new();
    let first = frame(root.path(), "l1.fits", light());
    let fitting = frame(root.path(), "l2.fits", light());
    // The reference is the first light, so a later light of another size is the one that is named.
    let small_light = frame(root.path(), "l3.fits", light().size(3, 3));
    let small_dark = frame(root.path(), "d_small.fits", dark().size(5, 5));

    assert!(project(&[&first, &fitting]).warnings().is_empty());

    let warnings = project(&[&first, &fitting, &small_light, &small_dark]).warnings();
    assert_eq!(
        warnings.len(),
        2,
        "warnings = {:?}",
        warnings.iter().map(|w| &w.message).collect::<Vec<_>>()
    );
    assert!(warnings.iter().any(|w| {
        w.frames == vec![small_light.clone()]
            && w.message.contains("Lights (1)")
            && w.message.contains("3×3")
            && w.message.contains("the first light is 4×4")
    }));
    assert!(warnings.iter().any(|w| {
        w.frames == vec![small_dark.clone()]
            && w.message.contains("Darks (1)")
            && w.message.contains("5×5")
    }));
}

#[test]
fn groups_frames_of_the_same_wrong_size_into_one_warning_with_their_count() {
    let root = TempDir::new();
    let light = frame(root.path(), "l.fits", light());
    let dark1 = frame(root.path(), "d1.fits", dark().size(5, 5));
    let dark2 = frame(root.path(), "d2.fits", dark().size(5, 5));

    let warnings = project(&[&light, &dark1, &dark2]).warnings();
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].message.contains("Darks (2)"));
    assert!(warnings[0].message.contains("5×5"));
    assert_eq!(frames_of(&warnings[0]), set(&[&dark1, &dark2]));
}

// MARK: Bayer pattern

#[test]
fn warns_about_a_bayer_pattern_that_differs_from_the_lights() {
    for frame_type in [FrameType::Flat, FrameType::Bias] {
        let root = TempDir::new();
        let light = frame(
            root.path(),
            "l.fits",
            light().pattern(Some(BayerPattern::Rggb)),
        );
        let fit = frame(
            root.path(),
            "fit.fits",
            Spec::new(frame_type).pattern(Some(BayerPattern::Rggb)),
        );
        let off = frame(
            root.path(),
            "off.fits",
            Spec::new(frame_type).pattern(Some(BayerPattern::Bggr)),
        );

        assert!(project(&[&light, &fit]).warnings().is_empty());

        let warnings = project(&[&light, &fit, &off]).warnings();
        assert_eq!(warnings.len(), 1, "{frame_type:?}");
        assert_eq!(warnings[0].severity, WarningSeverity::Warning);
        assert!(warnings[0].message.contains("BGGR"));
        assert!(warnings[0].message.contains("RGGB"));
        assert_eq!(warnings[0].frames, vec![off]);
    }
}

#[test]
fn does_not_compare_patterns_when_one_side_names_none() {
    let root = TempDir::new();
    let light = frame(
        root.path(),
        "l.fits",
        light().pattern(Some(BayerPattern::Rggb)),
    );
    let flat_without = frame(root.path(), "f.fits", flat().pattern(None));
    // A dark carries no colour information that could mismatch.
    let dark_other = frame(
        root.path(),
        "d.fits",
        dark().pattern(Some(BayerPattern::Bggr)),
    );

    assert!(
        project(&[&light, &flat_without, &dark_other])
            .warnings()
            .is_empty()
    );
    let blind_light = frame(root.path(), "l2.fits", self::light().pattern(None));
    let flat = frame(
        root.path(),
        "f2.fits",
        self::flat().pattern(Some(BayerPattern::Bggr)),
    );
    assert!(
        project(&[&blind_light, &flat])
            .warnings_with(Some(BayerPattern::Rggb), true)
            .is_empty()
    );
}

// MARK: Whole-project notes

#[test]
fn names_the_affected_frames_of_the_project_wide_notes() {
    let root = TempDir::new();
    let mono = frame(root.path(), "l.fits", light().pattern(None));

    let info = project(&[&mono]).warnings();
    assert_eq!(severities(&info), vec![WarningSeverity::Info]);
    assert_eq!(info[0].frames, vec![mono]);

    // No lights at all concerns the project, not a file.
    assert_eq!(
        frame_lists(&project(&[]).warnings()),
        vec![Vec::<PathBuf>::new()]
    );
}

// MARK: Without lights

#[test]
fn without_lights_says_that_only_masters_are_built_instead_of_missing_lights() {
    let root = TempDir::new();
    let bias = frame(root.path(), "b.fits", bias().exposure(Some(0.0)));
    let flat = frame(root.path(), "f.fits", flat().exposure(Some(1.0)));

    let warnings = project(&[&bias, &flat]).warnings();
    assert_eq!(severities(&warnings), vec![WarningSeverity::Info]);
    assert!(warnings[0].message.contains("only builds master frames"));
    assert!(
        !warnings
            .iter()
            .any(|w| w.message.contains("no light frames"))
    );
}

#[test]
fn without_lights_warns_when_the_run_keeps_nothing() {
    let root = TempDir::new();
    let flat = frame(root.path(), "f.fits", flat().exposure(Some(1.0)));

    let warnings = project(&[&flat]).warnings_with(None, false);
    assert_eq!(
        severities(&warnings),
        vec![WarningSeverity::Info, WarningSeverity::Warning]
    );
    assert!(warnings[1].message.contains("keeps nothing"));
    // With lights the stack is the result, so nothing to say.
    let light = frame(root.path(), "l.fits", light());
    assert!(project(&[&light]).warnings_with(None, false).is_empty());
}

#[test]
fn without_lights_compares_gain_size_and_pattern_of_flats_and_darks_with_the_bias() {
    let root = TempDir::new();
    let bias = frame(
        root.path(),
        "b.fits",
        bias()
            .exposure(Some(0.0))
            .gain(100.0)
            .pattern(Some(BayerPattern::Rggb)),
    );
    let fit = frame(
        root.path(),
        "f_fit.fits",
        flat()
            .exposure(Some(1.0))
            .gain(100.0)
            .pattern(Some(BayerPattern::Rggb)),
    );
    let gain = frame(
        root.path(),
        "f_gain.fits",
        flat()
            .exposure(Some(1.0))
            .gain(0.0)
            .pattern(Some(BayerPattern::Rggb)),
    );
    let pattern = frame(
        root.path(),
        "f_pattern.fits",
        flat()
            .exposure(Some(1.0))
            .gain(100.0)
            .pattern(Some(BayerPattern::Bggr)),
    );
    let small = frame(root.path(), "d_small.fits", dark().gain(100.0).size(3, 3));

    assert_eq!(
        severities(&project(&[&bias, &fit]).warnings()),
        vec![WarningSeverity::Info]
    );

    let warnings: Vec<StackingWarning> = project(&[&bias, &fit, &gain, &pattern, &small])
        .warnings()
        .into_iter()
        .filter(|w| w.severity == WarningSeverity::Warning)
        .collect();
    assert_eq!(
        warnings.len(),
        3,
        "warnings = {:?}",
        warnings.iter().map(|w| &w.message).collect::<Vec<_>>()
    );
    assert!(warnings.iter().any(|w| w.frames == vec![gain.clone()]
        && w.message.contains("gain 0")
        && w.message.contains("gain 100")));
    assert!(warnings.iter().any(|w| w.frames == vec![pattern.clone()]
        && w.message.contains("BGGR")
        && w.message.contains("RGGB")));
    assert!(warnings.iter().any(|w| w.frames == vec![small.clone()]
        && w.message.contains("3×3")
        && w.message.contains("skipped")));
}

#[test]
fn without_lights_an_rgb_flat_next_to_a_mono_bias_is_skipped_with_a_warning() {
    let root = TempDir::new();
    let bias = frame(root.path(), "b.fits", bias().exposure(Some(0.0)));
    let mono = frame(root.path(), "f_mono.fits", flat().exposure(Some(1.0)));
    let rgb = frame(
        root.path(),
        "f_rgb.fits",
        flat().exposure(Some(1.0)).pattern(None).channels(3),
    );

    let warnings: Vec<StackingWarning> = project(&[&bias, &mono, &rgb])
        .warnings()
        .into_iter()
        .filter(|w| w.severity == WarningSeverity::Warning)
        .collect();

    assert_eq!(frame_lists(&warnings), vec![vec![rgb]]);
    let message = &warnings[0].message;
    assert!(
        message.contains("4×4, RGB")
            && message.contains("4×4, Mono")
            && message.contains("skipped")
    );
}

#[test]
fn without_lights_the_bayer_pattern_of_darks_is_not_judged() {
    let root = TempDir::new();
    let bias = frame(
        root.path(),
        "b.fits",
        bias().exposure(Some(0.0)).pattern(Some(BayerPattern::Rggb)),
    );
    let flat = frame(
        root.path(),
        "f.fits",
        flat().exposure(Some(1.0)).pattern(Some(BayerPattern::Rggb)),
    );
    let turned = frame(
        root.path(),
        "d_turned.fits",
        dark().pattern(Some(BayerPattern::Bggr)),
    );
    let bare = frame(root.path(), "d_bare.fits", dark().pattern(None));

    // Darks carry no colour cells that have to line up, against the bias as against the flats.
    let only_warnings = |urls: &[&PathBuf]| -> Vec<StackingWarning> {
        project(urls)
            .warnings()
            .into_iter()
            .filter(|w| w.severity == WarningSeverity::Warning)
            .collect()
    };
    assert!(only_warnings(&[&bias, &flat, &turned, &bare]).is_empty());
    assert!(only_warnings(&[&flat, &turned, &bare]).is_empty());
}

#[test]
fn without_lights_and_bias_the_flats_are_the_reference() {
    let root = TempDir::new();
    let flat = frame(
        root.path(),
        "f.fits",
        flat().exposure(Some(1.0)).gain(100.0),
    );
    let dark = frame(root.path(), "d.fits", dark().gain(120.0));

    let warnings: Vec<StackingWarning> = project(&[&flat, &dark])
        .warnings()
        .into_iter()
        .filter(|w| w.severity == WarningSeverity::Warning)
        .collect();
    assert_eq!(frame_lists(&warnings), vec![vec![dark]]);
    assert!(warnings[0].message.contains("Flats"));
}

#[test]
fn without_lights_darks_of_different_exposure_are_no_problem_because_each_gets_its_own_master() {
    let root = TempDir::new();
    let long1 = frame(root.path(), "d1.fits", dark().exposure(Some(180.0)));
    let long2 = frame(root.path(), "d2.fits", dark().exposure(Some(180.0)));
    let short = frame(root.path(), "d3.fits", dark().exposure(Some(120.0)));

    assert_eq!(
        severities(&project(&[&long1, &long2]).warnings()),
        vec![WarningSeverity::Info]
    );
    assert_eq!(
        severities(&project(&[&long1, &long2, &short]).warnings()),
        vec![WarningSeverity::Info]
    );
}

// MARK: FrameProject

#[test]
fn the_project_answers_with_the_checks_of_its_session() {
    let root = TempDir::new();
    let light = frame(root.path(), "l.fits", light().gain(120.0).pattern(None));
    let dark = frame(root.path(), "d.fits", dark().gain(100.0).pattern(None));
    let fit_project = project(&[&light, &dark]);

    assert_eq!(fit_project.warnings(), fit_project.session.warnings());
    assert_eq!(
        fit_project.warnings_with(Some(BayerPattern::Rggb), true),
        fit_project
            .session
            .warnings_with(Some(BayerPattern::Rggb), true)
    );
    // Mono lights without a pattern add a note unless the settings choose one; the gain warning stays.
    assert_eq!(fit_project.warnings().len(), 2);
    assert_eq!(
        fit_project
            .warnings_with(Some(BayerPattern::Rggb), true)
            .len(),
        1
    );
}

// MARK: The masters-only check on finished masters

#[test]
fn only_finished_master_files_without_lights_leave_nothing_to_build() {
    // Swift: `StackingPipeline.builtMasterSlots(for:)` is empty (SIDEREA-247 owns the plan; the check reads the same rule).
    let root = TempDir::new();
    let master = {
        let metadata = ImageMetadata {
            exposure_time: Some(1.0),
            frame_type: Some(FrameType::Flat),
            header_cards: [("MASTER".to_string(), "T".to_string())].into(),
            ..ImageMetadata::default()
        };
        let path = root.join("master_flat.fits");
        let image = ImageBuffer::filled(4, 4, 1, 0.1)
            .expect("a valid test image")
            .with_metadata(metadata);
        FitsWriter.write(&image, &path).expect("a FITS frame");
        path
    };
    let warnings = project(&[&master]).warnings();
    assert_eq!(severities(&warnings), vec![WarningSeverity::Info]);
    assert!(
        warnings[0]
            .message
            .contains("only finished master files: there is nothing to build")
    );
}

// MARK: Unsorted frames

#[test]
fn unsorted_frames_are_named_and_not_stacked() {
    let root = TempDir::new();
    let light = frame(root.path(), "l.fits", light());
    let mut project = project(&[&light]);
    let unknown = root.join("unknown.fits");
    let image = ImageBuffer::filled(4, 4, 1, 0.1).expect("a valid test image");
    FitsWriter.write(&image, &unknown).expect("a FITS frame");
    let info = StackingSession::read_info(&unknown, &ImageFormatRegistry::portable())
        .expect("readable header");
    project.session.restore(
        stack_stacking::SessionFrame::new(unknown.clone(), info),
        FrameGroup::Unsorted,
    );

    let warnings = project.warnings();
    assert_eq!(severities(&warnings), vec![WarningSeverity::Info]);
    assert_eq!(
        warnings[0].message,
        "Unsorted (1) are not stacked. Move them to a group first."
    );
    assert_eq!(warnings[0].frames, vec![unknown]);
}

// MARK: WarningMessagesByFrameTests

fn path(name: &str) -> PathBuf {
    PathBuf::from(format!("/frames/{name}.fits"))
}

#[test]
fn two_warnings_on_one_frame_are_joined_by_a_line_break() {
    let (a, b) = (path("a"), path("b"));
    let result = StackingWarning::messages_by_frame(&[
        StackingWarning::new(WarningSeverity::Warning, "Gain differs")
            .with_frames(vec![a.clone(), b.clone()]),
        StackingWarning::new(WarningSeverity::Warning, "Temperature differs")
            .with_frames(vec![a.clone()]),
    ]);

    assert_eq!(
        result.get(&a).map(String::as_str),
        Some("Gain differs\nTemperature differs")
    );
    assert_eq!(result.get(&b).map(String::as_str), Some("Gain differs"));
}

#[test]
fn info_lines_and_frames_without_a_warning_are_left_out() {
    let (a, b, c) = (path("a"), path("b"), path("c"));
    let result = StackingWarning::messages_by_frame(&[
        StackingWarning::new(WarningSeverity::Info, "Unsorted frames").with_frames(vec![a, c]),
        StackingWarning::new(WarningSeverity::Warning, "Gain differs").with_frames(vec![b.clone()]),
        StackingWarning::new(WarningSeverity::Warning, "Project-wide"),
    ]);

    assert_eq!(result.len(), 1);
    assert_eq!(result.get(&b).map(String::as_str), Some("Gain differs"));
}

// MARK: Excluded frames (Swift: FrameExclusionTests.warningsLeaveExcludedFramesOut)

#[test]
fn warnings_leave_excluded_frames_out() {
    let root = TempDir::new();
    let first = frame(
        root.path(),
        "a.fits",
        light().exposure(Some(30.0)).size(4, 3),
    );
    let second = frame(
        root.path(),
        "b.fits",
        light().exposure(Some(30.0)).size(4, 3),
    );
    let odd = frame(
        root.path(),
        "odd.fits",
        light().exposure(Some(30.0)).size(8, 6),
    );
    let mut project = project(&[&first, &second, &odd]);
    assert!(project.warnings().iter().any(|w| w.frames.contains(&odd)));

    project.set_excluded(&set(&[&odd]), true);
    assert!(!project.warnings().iter().any(|w| w.frames.contains(&odd)));
}
