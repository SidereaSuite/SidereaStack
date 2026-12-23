//! Port of `SpectralCurveLibraryTests`. The localized `SpectralCurveImportError` of Swift belongs to the front end (its
//! messages are the `Display` of `SpectralCurveError`, tested in stack-core).

use std::collections::BTreeSet;

use stack_modules::SpectralCurveLibrary;

#[test]
fn the_bundled_list_holds_the_nominal_camera_and_the_three_filters() {
    let cameras: Vec<&str> = SpectralCurveLibrary::cameras()
        .map(|e| e.id.as_str())
        .collect();
    let filters: Vec<&str> = SpectralCurveLibrary::filters()
        .map(|e| e.id.as_str())
        .collect();
    assert_eq!(cameras, ["osc-nominal"]);
    assert_eq!(
        filters,
        [
            "uv-ir-cut-nominal",
            "dual-ha-oiii-3nm-nominal",
            "tri-ha-oiii-sii-3nm-nominal"
        ]
    );
}

#[test]
fn every_entry_names_its_source_and_licence_and_is_labelled_nominal() {
    assert!(!SpectralCurveLibrary::entries().is_empty());
    for entry in SpectralCurveLibrary::entries() {
        assert!(
            !entry.source.is_empty() && !entry.licence.is_empty(),
            "{}",
            entry.id
        );
        // Every shipped curve is constructed, never measured: the file says so in its source and its name.
        assert!(
            entry
                .source
                .starts_with("Nominal shape, not a measured curve."),
            "{}",
            entry.id
        );
        assert!(
            entry.name.ends_with("nominal"),
            "{}: {}",
            entry.id,
            entry.name
        );
        assert!(!entry.licence.contains("manufacturer"), "{}", entry.id);
    }
    let ids: BTreeSet<&str> = SpectralCurveLibrary::entries()
        .iter()
        .map(|e| e.id.as_str())
        .collect();
    assert_eq!(ids.len(), SpectralCurveLibrary::entries().len());
}

#[test]
fn a_camera_entry_has_three_channels_over_the_whole_sensor_range_and_no_filter_curve() {
    let entry = SpectralCurveLibrary::cameras().next().unwrap();
    let response = entry.camera.as_ref().unwrap();
    assert!(entry.filter.is_none());
    for curve in [&response.red, &response.green, &response.blue] {
        assert_eq!(curve.samples().first().unwrap().0, 300.0);
        assert_eq!(curve.samples().last().unwrap().0, 1100.0);
    }
    assert!(response.blue.value_at_nm(450.0) > response.green.value_at_nm(450.0));
    assert!(response.green.value_at_nm(530.0) > response.red.value_at_nm(530.0));
    assert!(response.red.value_at_nm(650.0) > response.blue.value_at_nm(650.0));
    // At 800 nm the quantum efficiency is 0.40; the red dye band is 0.9 there, blue and green have the infrared step at
    // 760 nm, width 15 nm: 0.9 / (1 + e^(-40/15)) = 0.84150.
    assert!((response.red.value_at_nm(800.0) - 0.36).abs() < 0.001);
    assert!((response.green.value_at_nm(800.0) - 0.33660).abs() < 0.001);
    assert!((response.blue.value_at_nm(800.0) - 0.33660).abs() < 0.001);
    assert_eq!(SpectralCurveLibrary::camera("osc-nominal"), Some(response));
    assert!(SpectralCurveLibrary::camera("no-such-camera").is_none());
}

#[test]
fn the_narrow_band_filters_pass_exactly_their_lines() {
    let dual = SpectralCurveLibrary::filter("dual-ha-oiii-3nm-nominal").unwrap();
    assert!(dual.value_at_nm(656.3) == 1.0 && dual.value_at_nm(500.7) == 1.0);
    // The flat top is 3 nm wide: 654.8...657.8 and 499.2...502.2.
    assert!(dual.value_at_nm(654.8) == 1.0 && dual.value_at_nm(657.8) == 1.0);
    assert!(dual.value_at_nm(499.2) == 1.0 && dual.value_at_nm(502.2) == 1.0);
    assert!(dual.value_at_nm(654.6) == 0.0 && dual.value_at_nm(658.0) == 0.0);
    assert!(
        dual.value_at_nm(600.0) == 0.0
            && dual.value_at_nm(672.4) == 0.0
            && dual.value_at_nm(450.0) == 0.0
    );

    let triple = SpectralCurveLibrary::filter("tri-ha-oiii-sii-3nm-nominal").unwrap();
    assert!(
        triple.value_at_nm(656.3) == 1.0
            && triple.value_at_nm(500.7) == 1.0
            && triple.value_at_nm(672.4) == 1.0
    );
    assert_eq!(triple.value_at_nm(665.0), 0.0);

    let cut = SpectralCurveLibrary::filter("uv-ir-cut-nominal").unwrap();
    assert!(
        cut.value_at_nm(550.0) == 0.95
            && cut.value_at_nm(400.0) == 0.95
            && cut.value_at_nm(700.0) == 0.95
    );
    assert!(cut.value_at_nm(380.0) == 0.0 && cut.value_at_nm(720.0) == 0.0);
    assert!(SpectralCurveLibrary::filter("osc-nominal").is_none());
}
