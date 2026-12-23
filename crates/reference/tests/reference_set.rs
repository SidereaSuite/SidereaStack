//! The committed small set: it loads completely and every case equals itself (the green side of the red check in
//! `compare.rs`), the README table has the tolerances the code uses, and a missing large set is skipped with a hint.

use std::fs;
use std::path::Path;

use stack_reference::{Array, ReferenceSet, ToleranceClass};

#[test]
fn every_small_case_loads_and_equals_itself() {
    let set =
        ReferenceSet::small().expect("the small set is committed in testdata/reference/small");
    assert_eq!(set.preset(), "small");
    assert!(
        set.skipped().is_empty(),
        "the Swift tool skipped cases: {:?}",
        set.skipped()
    );
    assert!(
        set.case_ids().len() >= 90,
        "only {} cases",
        set.case_ids().len()
    );

    for id in set.case_ids() {
        let case = set.case(id).unwrap_or_else(|error| panic!("{id}: {error}"));
        let again = set.case(id).unwrap();
        // A case runs on input arrays, on stored values, or (like a brush stroke) on its parameters alone.
        let has_parameters = case
            .parameters
            .as_object()
            .is_some_and(|map| !map.is_empty());
        assert!(
            !case.inputs.is_empty() || case.values.is_some() || has_parameters,
            "{id} has nothing to run on"
        );
        for output in &case.outputs {
            case.check_output(&output.name, &again.output(&output.name).clone())
                .unwrap_or_else(|error| panic!("{error}"));
            // File-format cases (`io.*`) mirror real file layouts (a codec needs long runs to be tested), and
            // trail cases (`stacking.trail.*`) need streaks long enough for the detector; an upsampled result
            // may grow past its 64-pixel input. The composed mosaic is a canvas of three tiles, each big enough for the
            // seam stars and the 64-pixel level boxes.
            let limit = if id.starts_with("io.")
                || id.starts_with("stacking.trail.")
                || id == "stacking.mosaic.compose"
            {
                usize::MAX
            } else {
                128
            };
            assert!(
                output.width <= limit && output.height <= limit,
                "{id}: {} is bigger than a small case",
                output.name
            );
        }
        if let Some(values) = &again.values {
            case.assert_values(values);
        }
    }
}

#[test]
fn the_cases_cover_modules_core_operations_and_stacking() {
    let set = ReferenceSet::small().unwrap();
    for prefix in [
        "module.invert.",
        "module.deconvolution.",
        "core.debayer.",
        "core.star-detection.",
        "core.histogram.",
        "stacking.calibration.",
        "stacking.alignment.",
        "stacking.integration.",
        "stacking.sigma-clipping.",
    ] {
        assert!(
            set.case_ids().iter().any(|id| id.starts_with(prefix)),
            "no case with the prefix {prefix}"
        );
    }
}

#[test]
fn an_unknown_case_is_a_load_error_and_not_a_panic() {
    let set = ReferenceSet::small().unwrap();
    assert!(set.case("module.does-not-exist.default").is_err());
}

#[test]
fn a_missing_set_is_skipped_with_a_hint() {
    let missing = Path::new(env!("CARGO_MANIFEST_DIR")).join("no-such-reference-set");
    assert!(ReferenceSet::open_or_skip(&missing, "a_missing_set_is_skipped_with_a_hint").is_none());
}

/// The large set is not committed, it is only there on a machine that still has it; its cases equal themselves like the small ones.
#[test]
fn the_large_set_loads_when_it_has_been_generated() {
    let Some(set) = ReferenceSet::large_or_skip("the_large_set_loads_when_it_has_been_generated")
    else {
        return;
    };
    assert_eq!(set.preset(), "large");
    for id in set.case_ids() {
        let case = set.case(id).unwrap_or_else(|error| panic!("{id}: {error}"));
        for output in &case.outputs {
            let same: Array = output.clone();
            case.assert_output(&output.name, &same);
        }
    }
}

/// The README lists the tolerance of every class; the numbers must be the ones the code uses.
#[test]
fn the_readme_table_matches_the_tolerance_classes() {
    let readme = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/reference/README.md");
    let text =
        fs::read_to_string(&readme).unwrap_or_else(|error| panic!("{}: {error}", readme.display()));
    for class in ToleranceClass::ALL {
        let tolerance = class.tolerance();
        let row = text
            .lines()
            .find(|line| line.starts_with(&format!("| `{}` |", class.name())))
            .unwrap_or_else(|| panic!("the README table has no row for {}", class.name()));
        let cells: Vec<&str> = row.split('|').map(str::trim).collect();
        let abs: f64 = cells[2]
            .parse()
            .unwrap_or_else(|_| panic!("abs of {} in the README: {}", class.name(), cells[2]));
        let rel: f64 = cells[3]
            .parse()
            .unwrap_or_else(|_| panic!("rel of {} in the README: {}", class.name(), cells[3]));
        assert_eq!(
            (abs, rel),
            (tolerance.abs, tolerance.rel),
            "README and code differ for {}",
            class.name()
        );
    }
}
