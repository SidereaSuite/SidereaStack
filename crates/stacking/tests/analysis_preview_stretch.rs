//! Swift: `PreviewStretchGroupsTests` (SIDEREA-254, SIDEREA-156): which lights of the Analyze step share one preview stretch (filter,
//! exposure time, gain); the first light of each group in the given (project) order is the reference whose stretch the others take.
//! The expected indices are written out by hand.

use stack_stacking::{PreviewStretchGroups, PreviewStretchLight};

fn light(filter: Option<&str>, exposure: Option<f64>, gain: Option<f64>) -> PreviewStretchLight {
    PreviewStretchLight::new(filter, exposure, gain)
}

#[test]
fn no_lights_have_no_references() {
    assert_eq!(
        PreviewStretchGroups::reference_indices(&[]),
        Vec::<usize>::new()
    );
}

#[test]
fn filters_that_differ_only_in_case_or_surrounding_spaces_share_one_stretch() {
    let lights = [
        light(Some("L"), Some(60.0), Some(100.0)),
        light(Some(" l "), Some(60.0), Some(100.0)),
        light(Some("Ha"), Some(60.0), Some(100.0)),
        light(Some("\tha"), Some(60.0), Some(100.0)),
        light(Some("L"), Some(60.0), Some(100.0)),
    ];
    assert_eq!(
        PreviewStretchGroups::reference_indices(&lights),
        [0, 0, 2, 2, 0]
    );
}

#[test]
fn a_different_exposure_time_or_gain_splits_the_group() {
    let lights = [
        light(Some("L"), Some(60.0), Some(100.0)),
        light(Some("L"), Some(120.0), Some(100.0)),
        light(Some("L"), Some(60.0), Some(200.0)),
        light(Some("L"), Some(120.0), Some(100.0)),
        light(Some("L"), Some(60.0), Some(100.0)),
    ];
    assert_eq!(
        PreviewStretchGroups::reference_indices(&lights),
        [0, 1, 2, 1, 0]
    );
}

#[test]
fn a_missing_filter_is_one_kind_whether_none_empty_or_blank() {
    let lights = [
        light(None, Some(60.0), Some(100.0)),
        light(Some(""), Some(60.0), Some(100.0)),
        light(Some("   "), Some(60.0), Some(100.0)),
        light(Some("L"), Some(60.0), Some(100.0)),
    ];
    assert_eq!(
        PreviewStretchGroups::reference_indices(&lights),
        [0, 0, 0, 3]
    );
}

#[test]
fn a_missing_exposure_time_or_gain_is_its_own_kind_not_zero() {
    let lights = [
        light(Some("L"), None, None),
        light(Some("L"), Some(0.0), None),
        light(Some("L"), None, Some(0.0)),
        light(Some("L"), None, None),
        light(Some("L"), Some(0.0), None),
    ];
    assert_eq!(
        PreviewStretchGroups::reference_indices(&lights),
        [0, 1, 2, 0, 1]
    );
}

#[test]
fn the_first_light_in_the_given_order_is_the_reference_of_its_kind() {
    let lights = [
        light(Some("Ha"), Some(60.0), None),
        light(Some("L"), Some(60.0), None),
        light(Some("L"), Some(60.0), None),
        light(Some("Ha"), Some(60.0), None),
        light(Some("L"), Some(60.0), None),
    ];
    assert_eq!(
        PreviewStretchGroups::reference_indices(&lights),
        [0, 1, 1, 0, 1]
    );
    // The order decides, not the position in the alphabet: the same lights with L first.
    let reordered = [
        lights[1].clone(),
        lights[0].clone(),
        lights[3].clone(),
        lights[2].clone(),
    ];
    assert_eq!(
        PreviewStretchGroups::reference_indices(&reordered),
        [0, 1, 1, 0]
    );
}
