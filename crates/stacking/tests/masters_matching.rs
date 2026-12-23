//! Swift: `MasterMatchingTests` and `MasterReferenceTests` (SIDEREA-246). The old-index test runs through `MasterEntry::from_json` and
//! `to_json` instead of Swift's `JSONDecoder`/`JSONEncoder` (the Rust entry is a plain struct with its own Codable-compatible JSON).

mod common;
mod masters_support;

use std::path::{Path, PathBuf};

use common::{TempDir, add_frames};
use serde_json::json;
use stack_core::{BayerPattern, FrameType, ImageBuffer, ImageMetadata};
use stack_io::{FitsWriter, ImageWriter};
use stack_stacking::{
    FrameProject, MasterChoice, MasterEntry, MasterKind, MasterMatch, MasterMatchReference,
    MasterMatcher, MasterSlot, MasterSuggestion, MatchCriterion, MatchOutcome, StackingSession,
};

/// A library entry with the header fields matching looks at; every default fits `lights()`: gain 100, -10 °C, 120 s, 4 x 4, mono.
fn entry(kind: MasterKind, change: impl FnOnce(&mut MasterEntry)) -> MasterEntry {
    let mut master = MasterEntry::new("master", kind);
    master.gain = Some(100.0);
    master.temperature = Some(-10.0);
    master.exposure_time = Some(120.0);
    master.width = 4;
    master.height = 4;
    master.created_at = 1_000_000;
    change(&mut master);
    master
}

fn plain(kind: MasterKind) -> MasterEntry {
    entry(kind, |_| {})
}

fn named(kind: MasterKind, id: &str, change: impl FnOnce(&mut MasterEntry)) -> MasterEntry {
    entry(kind, |master| {
        master.id = id.to_string();
        master.name = id.to_string();
        change(master);
    })
}

/// Lights at gain 100, 120 s, -10 °C, 4 x 4 mono, filter L.
fn lights() -> MasterMatchReference {
    let mut reference = MasterMatchReference::new(4, 4, 1);
    reference.gain = Some(100.0);
    reference.exposure_time = Some(120.0);
    reference.temperature = Some(-10.0);
    reference.filter = Some("L".to_string());
    reference
}

fn matched(master: &MasterEntry) -> MasterMatch {
    MasterMatcher::match_entry(master, &lights(), false)
}

fn matched_with(
    master: &MasterEntry,
    has_bias: bool,
    reference: &MasterMatchReference,
) -> MasterMatch {
    MasterMatcher::match_entry(master, reference, has_bias)
}

fn outcome(found: &MasterMatch, criterion: MatchCriterion) -> Option<MatchOutcome> {
    found
        .reasons
        .iter()
        .find(|reason| reason.criterion == criterion)
        .map(|reason| reason.outcome)
}

fn failed(found: &MasterMatch) -> Vec<MatchCriterion> {
    found
        .failures()
        .iter()
        .map(|reason| reason.criterion)
        .collect()
}

fn ids(matches: &[MasterMatch]) -> Vec<&str> {
    matches
        .iter()
        .map(|found| found.entry.id.as_str())
        .collect()
}

fn dark_slot() -> MasterSlot {
    MasterSlot::new(MasterKind::Dark, None, None)
}

fn suggestion(
    masters: &[MasterEntry],
    has_bias: bool,
    choice: Option<&MasterChoice>,
) -> MasterSuggestion {
    MasterMatcher::suggestion(&dark_slot(), masters, &lights(), has_bias, choice)
}

// MARK: Darks

#[test]
fn a_dark_fits_on_gain_temperature_and_exposure_and_says_so() {
    let result = matched(&plain(MasterKind::Dark));
    assert!(result.fits());
    assert_eq!(result.distance, 0.0);
    assert_eq!(
        outcome(&result, MatchCriterion::Gain),
        Some(MatchOutcome::Fits)
    );
    assert_eq!(
        outcome(&result, MatchCriterion::Temperature),
        Some(MatchOutcome::Fits)
    );
    assert_eq!(
        outcome(&result, MatchCriterion::ExposureTime),
        Some(MatchOutcome::Fits)
    );
    assert_eq!(
        outcome(&result, MatchCriterion::Size),
        Some(MatchOutcome::Fits)
    );
    // A dark does not care about the filter.
    assert_eq!(outcome(&result, MatchCriterion::Filter), None);
    assert!(
        result
            .reasons
            .iter()
            .all(|reason| !reason.message.is_empty())
    );
}

#[test]
fn a_dark_at_another_gain_is_ruled_out_and_the_reason_names_both_gains() {
    let result = matched(&entry(MasterKind::Dark, |master| master.gain = Some(200.0)));
    assert!(!result.fits());
    assert_eq!(failed(&result), vec![MatchCriterion::Gain]);
    let message = &result.failures()[0].message;
    assert!(
        message.contains("200") && message.contains("100"),
        "{message}"
    );
}

#[test]
fn the_temperature_tolerance_holds_at_the_limit_and_breaks_just_beyond() {
    // The limit is 2 °C, as for the fit warnings.
    let at = |celsius: f64| {
        entry(MasterKind::Dark, |master| {
            master.temperature = Some(celsius)
        })
    };
    assert!(matched(&at(-8.0)).fits());
    assert!(matched(&at(-12.0)).fits());
    let too_warm = matched(&at(-7.9));
    assert!(!too_warm.fits());
    assert_eq!(
        outcome(&too_warm, MatchCriterion::Temperature),
        Some(MatchOutcome::Differs)
    );
    assert!(!matched(&at(-12.1)).fits());
}

#[test]
fn the_exposure_tolerance_is_one_percent_of_the_lights() {
    // 1 % of 120 s is 1.2 s.
    let at = |seconds: f64| {
        entry(MasterKind::Dark, |master| {
            master.exposure_time = Some(seconds)
        })
    };
    assert!(matched(&at(119.0)).fits());
    assert!(matched(&at(121.0)).fits());
    let off = matched(&at(118.7));
    assert!(!off.fits());
    assert_eq!(
        outcome(&off, MatchCriterion::ExposureTime),
        Some(MatchOutcome::Differs)
    );
    assert!(!matched(&at(121.3)).fits());
}

#[test]
fn the_limits_hold_for_values_that_round_in_floating_point() {
    // 121.2 - 120 and -15.6 - (-17.6) are a hair above 1.2 and 2 in floating point, yet exactly on the limits.
    let mut reference = lights();
    reference.temperature = Some(-17.6);
    let dark = |temperature: f64, exposure: f64| {
        entry(MasterKind::Dark, |master| {
            master.temperature = Some(temperature);
            master.exposure_time = Some(exposure);
        })
    };
    assert!(matched_with(&dark(-15.6, 121.2), false, &reference).fits());
    assert!(!matched_with(&dark(-15.5, 120.0), false, &reference).fits());
    assert!(!matched_with(&dark(-17.6, 121.3), false, &reference).fits());
}

#[test]
fn a_dark_with_the_bias_removed_may_differ_in_exposure_when_a_bias_is_available() {
    let dark = entry(MasterKind::Dark, |master| {
        master.exposure_time = Some(60.0);
        master.is_bias_subtracted = true;
    });
    let scaled = matched_with(&dark, true, &lights());
    assert!(scaled.fits());
    assert_eq!(
        outcome(&scaled, MatchCriterion::ExposureTime),
        Some(MatchOutcome::Scaled)
    );
    assert_eq!(
        outcome(&scaled, MatchCriterion::Bias),
        Some(MatchOutcome::Fits)
    );

    let without_bias = matched_with(&dark, false, &lights());
    assert!(!without_bias.fits());
    assert_eq!(failed(&without_bias), vec![MatchCriterion::Bias]);
}

#[test]
fn a_dark_with_the_bias_removed_always_needs_a_bias_because_the_calibration_subtracts_it_separately()
 {
    let dark = entry(MasterKind::Dark, |master| master.is_bias_subtracted = true);
    assert!(matched_with(&dark, true, &lights()).fits());
    assert_eq!(
        outcome(
            &matched_with(&dark, true, &lights()),
            MatchCriterion::ExposureTime
        ),
        Some(MatchOutcome::Fits)
    );
    assert_eq!(
        failed(&matched_with(&dark, false, &lights())),
        vec![MatchCriterion::Bias]
    );
}

#[test]
fn a_dark_without_the_bias_removed_is_never_scaled() {
    // The pipeline subtracts such a master as it is, so another exposure cannot be corrected even with bias frames.
    let dark = entry(MasterKind::Dark, |master| master.exposure_time = Some(60.0));
    let result = matched_with(&dark, true, &lights());
    assert!(!result.fits());
    assert_eq!(failed(&result), vec![MatchCriterion::ExposureTime]);
    assert_eq!(outcome(&result, MatchCriterion::Bias), None);
}

#[test]
fn a_dark_without_an_exposure_time_is_not_compared_instead_of_ruled_out() {
    let result = matched(&entry(MasterKind::Dark, |master| {
        master.exposure_time = None
    }));
    assert!(result.fits());
    assert_eq!(
        outcome(&result, MatchCriterion::ExposureTime),
        Some(MatchOutcome::NotCompared)
    );
    // An unknown value counts as the edge of the tolerance, so the dark ranks behind one with a known exposure.
    assert_eq!(result.distance, 1.0);
}

#[test]
fn lights_with_a_zero_exposure_judge_the_exposure_of_a_dark_by_the_absolute_difference() {
    // 1 % of 0 s is nothing, so only an identical exposure time is within the tolerance.
    let mut zero = MasterMatchReference::new(4, 4, 1);
    zero.gain = Some(100.0);
    zero.exposure_time = Some(0.0);
    zero.temperature = Some(-10.0);
    let dark = |seconds: f64, bias_subtracted: bool| {
        entry(MasterKind::Dark, |master| {
            master.exposure_time = Some(seconds);
            master.is_bias_subtracted = bias_subtracted;
        })
    };

    let same = matched_with(&dark(0.0, false), false, &zero);
    assert!(same.fits());
    assert_eq!(
        outcome(&same, MatchCriterion::ExposureTime),
        Some(MatchOutcome::Fits)
    );
    assert_eq!(same.distance, 0.0);

    let other = matched_with(&dark(0.5, false), false, &zero);
    assert!(!other.fits());
    assert_eq!(
        outcome(&other, MatchCriterion::ExposureTime),
        Some(MatchOutcome::Differs)
    );
    assert!(other.distance.is_finite());
    // 1 (edge of the tolerance) plus the absolute difference of 0.5 s.
    assert_eq!(other.distance, 1.5);

    let scaled = matched_with(&dark(0.5, true), true, &zero);
    assert!(scaled.fits());
    assert_eq!(
        outcome(&scaled, MatchCriterion::ExposureTime),
        Some(MatchOutcome::Scaled)
    );
    assert!(scaled.distance.is_finite());
}

// MARK: Flats and bias

fn flat(change: impl FnOnce(&mut MasterEntry)) -> MasterEntry {
    entry(MasterKind::Flat, change)
}

#[test]
fn a_flat_fits_on_filter_gain_and_size_and_ignores_temperature_and_exposure() {
    let result = matched(&flat(|master| {
        master.temperature = Some(-30.0);
        master.exposure_time = Some(2.0);
        master.filter = Some("l".to_string());
    }));
    assert!(result.fits());
    assert_eq!(
        outcome(&result, MatchCriterion::Filter),
        Some(MatchOutcome::Fits)
    );
    assert_eq!(
        outcome(&result, MatchCriterion::Gain),
        Some(MatchOutcome::Fits)
    );
    assert_eq!(
        outcome(&result, MatchCriterion::Size),
        Some(MatchOutcome::Fits)
    );
    assert_eq!(outcome(&result, MatchCriterion::Temperature), None);
    assert_eq!(outcome(&result, MatchCriterion::ExposureTime), None);
}

#[test]
fn a_flat_through_another_filter_gain_or_size_is_ruled_out() {
    let with = |filter: &str, change: &dyn Fn(&mut MasterEntry)| {
        let mut master = flat(|master| master.filter = Some(filter.to_string()));
        change(&mut master);
        failed(&matched(&master))
    };
    assert_eq!(with("Ha", &|_| {}), vec![MatchCriterion::Filter]);
    assert_eq!(
        with("L", &|master| master.gain = Some(120.0)),
        vec![MatchCriterion::Gain]
    );
    assert_eq!(
        with("L", &|master| master.width = 8),
        vec![MatchCriterion::Size]
    );
    // Same pixel count is not the same size when the channels differ.
    assert_eq!(
        with("L", &|master| master.channel_count = 3),
        vec![MatchCriterion::Size]
    );
}

#[test]
fn the_filter_comparison_ignores_surrounding_spaces() {
    let with_filter = |filter: &str| flat(|master| master.filter = Some(filter.to_string()));
    assert_eq!(
        outcome(&matched(&with_filter(" L ")), MatchCriterion::Filter),
        Some(MatchOutcome::Fits)
    );
    let mut padded = MasterMatchReference::new(4, 4, 1);
    padded.gain = Some(100.0);
    padded.filter = Some("  l".to_string());
    assert_eq!(
        outcome(
            &matched_with(&with_filter("L "), false, &padded),
            MatchCriterion::Filter
        ),
        Some(MatchOutcome::Fits)
    );
    // Spaces inside the name still count.
    assert_eq!(
        failed(&matched(&with_filter("L Pro"))),
        vec![MatchCriterion::Filter]
    );
}

#[test]
fn a_missing_filter_or_gain_is_not_compared_instead_of_ruled_out() {
    let no_filter = matched(&flat(|_| {}));
    assert!(no_filter.fits());
    assert_eq!(
        outcome(&no_filter, MatchCriterion::Filter),
        Some(MatchOutcome::NotCompared)
    );

    let mut any_flat_reference = MasterMatchReference::new(4, 4, 1);
    any_flat_reference.gain = Some(100.0);
    let any_flat = matched_with(
        &flat(|master| master.filter = Some("Ha".to_string())),
        false,
        &any_flat_reference,
    );
    assert!(any_flat.fits());
    assert_eq!(
        outcome(&any_flat, MatchCriterion::Filter),
        Some(MatchOutcome::NotCompared)
    );

    assert_eq!(
        outcome(
            &matched(&entry(MasterKind::Dark, |master| master.gain = None)),
            MatchCriterion::Gain
        ),
        Some(MatchOutcome::NotCompared)
    );
    assert_eq!(
        outcome(
            &matched(&entry(MasterKind::Dark, |master| master.temperature = None)),
            MatchCriterion::Temperature
        ),
        Some(MatchOutcome::NotCompared)
    );
}

// MARK: ISO

fn iso_lights() -> MasterMatchReference {
    let mut reference = MasterMatchReference::new(4, 4, 1);
    reference.iso = Some(1600.0);
    reference
}

#[test]
fn a_dslr_master_is_compared_on_iso_where_neither_side_names_a_gain() {
    let bias = |iso: f64| {
        entry(MasterKind::Bias, |master| {
            master.gain = None;
            master.iso = Some(iso);
        })
    };
    let same = matched_with(&bias(1600.0), false, &iso_lights());
    assert!(same.fits());
    assert_eq!(
        outcome(&same, MatchCriterion::Iso),
        Some(MatchOutcome::Fits)
    );
    assert!(
        same.reasons
            .iter()
            .find(|reason| reason.criterion == MatchCriterion::Iso)
            .is_some_and(|reason| reason.message.contains("ISO 1600"))
    );
    assert_eq!(outcome(&same, MatchCriterion::Gain), None);

    let other = matched_with(&bias(800.0), false, &iso_lights());
    assert_eq!(failed(&other), vec![MatchCriterion::Iso]);
    let message = &other
        .reasons
        .iter()
        .find(|reason| reason.criterion == MatchCriterion::Iso)
        .unwrap()
        .message;
    assert!(message.contains("ISO 800") && message.contains("ISO 1600"));
}

#[test]
fn a_gain_is_never_compared_with_an_iso() {
    // The lights name an ISO, the master a gain, and the other way round: nothing to compare, so the master still fits.
    let gain_master = matched_with(&plain(MasterKind::Bias), false, &iso_lights());
    assert!(gain_master.fits());
    assert_eq!(
        outcome(&gain_master, MatchCriterion::Gain),
        Some(MatchOutcome::NotCompared)
    );

    let iso_master = matched(&entry(MasterKind::Bias, |master| {
        master.gain = None;
        master.iso = Some(1600.0);
    }));
    assert!(iso_master.fits());
    assert_eq!(
        outcome(&iso_master, MatchCriterion::Gain),
        Some(MatchOutcome::NotCompared)
    );
}

#[test]
fn a_master_without_a_gain_or_iso_fits_lights_with_a_gain() {
    // An XISF master names only e-/ADU, which is no gain setting: it carries neither.
    let result = matched(&entry(MasterKind::Dark, |master| master.gain = None));
    assert!(result.fits());
    assert_eq!(
        outcome(&result, MatchCriterion::Gain),
        Some(MatchOutcome::NotCompared)
    );
}

#[test]
fn an_old_index_entry_without_iso_still_decodes() {
    let json = json!({
        "id": "m", "name": "m", "kind": "bias", "gain": 100, "temperature": -10, "width": 4, "height": 4, "channelCount": 1,
        "isBiasSubtracted": false, "createdAt": "2026-01-01T00:00:00Z"
    });

    let decoded = MasterEntry::from_json(&json).expect("an old entry decodes");

    assert!(decoded.gain == Some(100.0) && decoded.iso.is_none());
    let encoded = entry(MasterKind::Bias, |master| {
        master.gain = None;
        master.iso = Some(800.0);
    })
    .to_json();
    assert_eq!(MasterEntry::from_json(&encoded).unwrap().iso, Some(800.0));
}

#[test]
fn a_bias_fits_on_gain_and_size_only() {
    let result = matched(&entry(MasterKind::Bias, |master| {
        master.temperature = Some(15.0);
        master.exposure_time = Some(0.001);
    }));
    assert!(result.fits());
    let criteria: std::collections::BTreeSet<&str> = result
        .reasons
        .iter()
        .map(|reason| reason.criterion.raw_name())
        .collect();
    assert_eq!(criteria, ["gain", "size"].into_iter().collect());
    assert_eq!(
        failed(&matched(
            &entry(MasterKind::Bias, |master| master.gain = Some(90.0))
        )),
        vec![MatchCriterion::Gain]
    );
    assert_eq!(
        failed(&matched(
            &entry(MasterKind::Bias, |master| master.height = 3)
        )),
        vec![MatchCriterion::Size]
    );
}

#[test]
fn the_camera_is_compared_only_when_both_sides_name_it() {
    let mut reference = MasterMatchReference::new(4, 4, 1);
    reference.camera = Some("ZWO ASI294MC".to_string());
    reference.gain = Some(100.0);
    let bias = |camera: Option<&str>| {
        entry(MasterKind::Bias, |master| {
            master.camera = camera.map(str::to_string)
        })
    };
    assert_eq!(
        outcome(
            &matched_with(&bias(Some("zwo asi294mc")), false, &reference),
            MatchCriterion::Camera
        ),
        Some(MatchOutcome::Fits)
    );
    assert_eq!(
        failed(&matched_with(&bias(Some("QHY268M")), false, &reference)),
        vec![MatchCriterion::Camera]
    );
    assert_eq!(
        outcome(
            &matched_with(&bias(None), false, &reference),
            MatchCriterion::Camera
        ),
        Some(MatchOutcome::NotCompared)
    );
    // Lights that name no camera do not judge it at all.
    assert_eq!(
        outcome(&matched(&bias(Some("QHY268M"))), MatchCriterion::Camera),
        None
    );
}

// MARK: Suggestions

#[test]
fn masters_are_sorted_into_their_kind_and_fitting_ones_come_first_with_the_nearest_on_top() {
    let masters = [
        named(MasterKind::Dark, "far", |master| {
            master.temperature = Some(-8.5)
        }),
        named(MasterKind::Dark, "near", |master| {
            master.temperature = Some(-10.0)
        }),
        named(MasterKind::Dark, "wrong-gain", |master| {
            master.gain = Some(300.0)
        }),
        named(MasterKind::Flat, "flat", |master| {
            master.filter = Some("L".to_string())
        }),
        named(MasterKind::Bias, "bias", |_| {}),
    ];

    let darks = suggestion(&masters, false, None);

    assert_eq!(darks.kind(), MasterKind::Dark);
    assert_eq!(ids(&darks.matches), vec!["near", "far"]);
    assert_eq!(ids(&darks.rejected), vec!["wrong-gain"]);
    assert_eq!(
        darks.proposal().map(|found| found.entry.id.as_str()),
        Some("near")
    );
}

#[test]
fn equally_near_masters_are_ranked_newest_first_and_known_values_beat_missing_ones() {
    let masters = [
        named(MasterKind::Dark, "old", |master| master.created_at = 1_000),
        named(MasterKind::Dark, "new", |master| master.created_at = 2_000),
        named(MasterKind::Dark, "unknown-temperature", |master| {
            master.temperature = None;
            master.created_at = 2_000;
        }),
    ];

    let result = suggestion(&masters, false, None);

    assert_eq!(
        ids(&result.matches),
        vec!["new", "old", "unknown-temperature"]
    );
}

#[test]
fn a_scaled_dark_ranks_behind_one_that_needs_no_scaling() {
    let masters = [
        named(MasterKind::Dark, "scaled", |master| {
            master.exposure_time = Some(60.0);
            master.is_bias_subtracted = true;
        }),
        named(MasterKind::Dark, "exact", |master| {
            master.temperature = Some(-9.0);
            master.exposure_time = Some(120.0);
        }),
    ];

    let result = suggestion(&masters, true, None);

    assert_eq!(ids(&result.matches), vec!["exact", "scaled"]);
}

#[test]
fn no_fitting_master_leaves_no_proposal_but_explains_every_candidate() {
    let masters = [
        named(MasterKind::Dark, "one-failure", |master| {
            master.temperature = Some(5.0)
        }),
        named(MasterKind::Dark, "two-failures", |master| {
            master.gain = Some(400.0);
            master.temperature = Some(5.0);
        }),
    ];

    let result = suggestion(&masters, false, None);

    assert!(result.matches.is_empty());
    assert!(result.proposal().is_none());
    assert_eq!(ids(&result.rejected), vec!["one-failure", "two-failures"]);
    assert_eq!(
        failed(&result.rejected[0]),
        vec![MatchCriterion::Temperature]
    );
    assert_eq!(
        failed(&result.rejected[1])
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>(),
        failed_set(&[MatchCriterion::Gain, MatchCriterion::Temperature])
    );
    assert!(result.rejected[0].failures()[0].message.contains("°C"));
}

fn failed_set(criteria: &[MatchCriterion]) -> std::collections::BTreeSet<MatchCriterion> {
    criteria.iter().copied().collect()
}

#[test]
fn without_any_master_there_is_neither_a_match_nor_a_rejection_nor_a_proposal() {
    let result = suggestion(&[], false, None);
    assert_eq!(result.kind(), MasterKind::Dark);
    assert!(result.matches.is_empty());
    assert!(result.rejected.is_empty());
    assert!(result.proposal().is_none());
    assert!(result.choice.is_none() && result.assigned.is_none());

    // Masters of other kinds do not count either.
    let others = suggestion(
        &[
            flat(|master| master.filter = Some("L".to_string())),
            plain(MasterKind::Bias),
        ],
        false,
        None,
    );
    assert!(others.matches.is_empty() && others.rejected.is_empty() && others.proposal().is_none());
}

#[test]
fn a_decision_of_the_project_silences_the_proposal_and_keeps_the_assigned_master_judged() {
    let good = named(MasterKind::Dark, "good", |_| {});
    let drifted = named(MasterKind::Dark, "drifted", |master| {
        master.gain = Some(300.0)
    });
    let masters = [good, drifted];
    let with = |choice: Option<MasterChoice>| suggestion(&masters, false, choice.as_ref());

    assert_eq!(
        with(None)
            .proposal()
            .map(|found| found.entry.id.clone())
            .as_deref(),
        Some("good")
    );
    assert!(with(Some(MasterChoice::Declined)).proposal().is_none());
    assert_eq!(
        ids(&with(Some(MasterChoice::Declined)).matches),
        vec!["good"]
    );
    assert!(
        with(Some(MasterChoice::Accepted("good".into())))
            .proposal()
            .is_none()
    );
    assert_eq!(
        with(Some(MasterChoice::Accepted("good".into())))
            .assigned
            .map(|found| found.fits()),
        Some(true)
    );
    // The project's lights changed since: the assigned master is still assigned, but now it is known not to fit.
    assert_eq!(
        with(Some(MasterChoice::Accepted("drifted".into())))
            .assigned
            .map(|found| found.fits()),
        Some(false)
    );
    // An accepted master that left the library counts as undecided.
    let gone = with(Some(MasterChoice::Accepted("deleted".into())));
    assert!(gone.choice.is_none() && gone.assigned.is_none());
    assert_eq!(
        gone.proposal().map(|found| found.entry.id.as_str()),
        Some("good")
    );
}

// MARK: - Reference from a project (MasterReferenceTests)

struct LightFile<'a> {
    name: &'a str,
    frame_type: FrameType,
    exposure: Option<f64>,
    gain: Option<f64>,
    iso: Option<f64>,
    temperature: Option<f64>,
    filter: Option<&'a str>,
    size: (usize, usize),
    cards: Vec<(&'a str, &'a str)>,
}

impl<'a> LightFile<'a> {
    fn new(name: &'a str, frame_type: FrameType) -> LightFile<'a> {
        LightFile {
            name,
            frame_type,
            exposure: Some(120.0),
            gain: None,
            iso: None,
            temperature: None,
            filter: None,
            size: (4, 4),
            cards: Vec::new(),
        }
    }

    fn write(&self, directory: &Path) -> PathBuf {
        let metadata = ImageMetadata {
            bayer_pattern: Some(BayerPattern::Rggb),
            exposure_time: self.exposure,
            frame_type: Some(self.frame_type),
            gain: self.gain,
            iso: self.iso,
            sensor_temperature: self.temperature,
            filter: self.filter.map(str::to_string),
            header_cards: self
                .cards
                .iter()
                .map(|(key, value)| (key.to_string(), value.to_string()))
                .collect(),
            ..ImageMetadata::default()
        };
        let image = ImageBuffer::filled(self.size.0, self.size.1, 1, 0.1)
            .unwrap()
            .with_metadata(metadata);
        let path = directory.join(self.name);
        FitsWriter.write(&image, &path).unwrap();
        path
    }
}

fn session_of(files: &[PathBuf]) -> StackingSession {
    let mut session = StackingSession::default();
    add_frames(&mut session, files);
    session
}

#[test]
fn the_reference_takes_the_common_values_of_the_lights() {
    let root = TempDir::new();
    let write = |file: LightFile| file.write(root.path());
    let asi = vec![("INSTRUME", "'ZWO ASI294MC'")];
    let session = session_of(&[
        write(LightFile {
            exposure: Some(180.0),
            gain: Some(100.0),
            temperature: Some(-10.0),
            filter: Some("Ha"),
            size: (6, 5),
            cards: asi.clone(),
            ..LightFile::new("l0.fits", FrameType::Light)
        }),
        write(LightFile {
            exposure: Some(180.0),
            gain: Some(100.0),
            temperature: Some(-12.0),
            filter: Some("Ha"),
            cards: asi,
            ..LightFile::new("l1.fits", FrameType::Light)
        }),
        write(LightFile {
            exposure: Some(60.0),
            gain: Some(200.0),
            temperature: Some(-14.0),
            filter: Some("Ha"),
            ..LightFile::new("l2.fits", FrameType::Light)
        }),
        write(LightFile {
            exposure: Some(5.0),
            gain: Some(1.0),
            temperature: Some(20.0),
            ..LightFile::new("d.fits", FrameType::Dark)
        }),
    ]);

    let reference = session.master_reference().expect("a reference");

    assert_eq!(reference.gain, Some(100.0));
    assert_eq!(reference.exposure_time, Some(180.0));
    assert_eq!(reference.temperature, Some(-12.0));
    assert_eq!(reference.filter.as_deref(), Some("Ha"));
    assert_eq!(reference.camera.as_deref(), Some("ZWO ASI294MC"));
    // The size of the first light, which the pipeline measures every other frame against.
    assert!(reference.width == 6 && reference.height == 5 && reference.channel_count == 1);
}

#[test]
fn the_reference_takes_the_most_common_iso_of_the_lights() {
    let root = TempDir::new();
    let write = |name: &str, iso: f64| {
        LightFile {
            iso: Some(iso),
            exposure: None,
            ..LightFile::new(name, FrameType::Light)
        }
        .write(root.path())
    };
    let session = session_of(&[
        write("l0.fits", 800.0),
        write("l1.fits", 1600.0),
        write("l2.fits", 1600.0),
    ]);

    let reference = session.master_reference().expect("a reference");

    assert!(reference.iso == Some(1600.0) && reference.gain.is_none());
}

#[test]
fn the_filter_comes_from_the_flats_when_the_lights_name_none() {
    let root = TempDir::new();
    let flat = |name: &'static str, filter: &'static str| {
        LightFile {
            filter: Some(filter),
            ..LightFile::new(name, FrameType::Flat)
        }
        .write(root.path())
    };
    let session = session_of(&[
        LightFile::new("l.fits", FrameType::Light).write(root.path()),
        flat("f0.fits", "L"),
        flat("f1.fits", "L"),
        flat("f2.fits", "R"),
    ]);
    assert_eq!(
        session
            .master_reference()
            .and_then(|reference| reference.filter)
            .as_deref(),
        Some("L")
    );

    // A filter the lights name wins over what the flats say.
    let other = TempDir::new();
    let named = session_of(&[
        LightFile {
            filter: Some("Ha"),
            ..LightFile::new("l2.fits", FrameType::Light)
        }
        .write(other.path()),
        LightFile {
            filter: Some("L"),
            ..LightFile::new("f3.fits", FrameType::Flat)
        }
        .write(other.path()),
    ]);
    assert_eq!(
        named
            .master_reference()
            .and_then(|reference| reference.filter)
            .as_deref(),
        Some("Ha")
    );
}

#[test]
fn when_two_filters_or_cameras_are_equally_common_the_smallest_wins() {
    let root = TempDir::new();
    // Each appears once; the greater one comes first, so the result cannot be a matter of order.
    let session = session_of(&[
        LightFile {
            filter: Some("L"),
            cards: vec![("INSTRUME", "'ZWO ASI294MC'")],
            ..LightFile::new("l0.fits", FrameType::Light)
        }
        .write(root.path()),
        LightFile {
            filter: Some("Ha"),
            cards: vec![("INSTRUME", "'Atik 460EX'")],
            ..LightFile::new("l1.fits", FrameType::Light)
        }
        .write(root.path()),
    ]);

    let reference = session.master_reference().expect("a reference");

    assert_eq!(reference.filter.as_deref(), Some("Ha"));
    assert_eq!(reference.camera.as_deref(), Some("Atik 460EX"));
}

#[test]
fn without_lights_there_is_nothing_to_match() {
    let root = TempDir::new();
    let session = session_of(&[LightFile::new("d.fits", FrameType::Dark).write(root.path())]);
    assert!(session.master_reference().is_none());
    assert!(
        FrameProject::new("Empty")
            .master_suggestions(&[plain(MasterKind::Dark)])
            .is_empty()
    );
}
