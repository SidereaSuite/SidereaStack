//! Swift: `OverlayPlaceholderTests` (SIDEREA-254). The text of a filled placeholder, in both app languages.

use stack_core::ImageMetadata;
use stack_io::export::overlay::{OverlayContext, OverlayDay, OverlayLanguage, OverlayPlaceholder};

fn full() -> OverlayContext {
    OverlayContext {
        object_name: Some("NGC 7000".into()),
        first_day: Some(OverlayDay::new(2025, 3, 14)),
        last_day: Some(OverlayDay::new(2025, 4, 2)),
        total_exposure: Some(13_200.0),
        camera: Some("ZWO ASI2600MC Pro".into()),
        telescope: Some("Esprit 100".into()),
        filter: Some("Duo-Band".into()),
        focal_length: Some(550.0),
    }
}

fn resolve(text: &str, context: &OverlayContext) -> Vec<String> {
    OverlayPlaceholder::resolve(text, context, OverlayLanguage::English)
}

#[test]
fn fills_every_placeholder() {
    let lines = resolve(
        "{Objekt}\n{Zeitraum}\n{Gesamtzeit}\n{Kamera} · {Teleskop}\n{Filter}, {Brennweite}\n{Datum}",
        &full(),
    );
    assert_eq!(
        lines,
        [
            "NGC 7000",
            "March and April 2025",
            "220 minutes",
            "ZWO ASI2600MC Pro · Esprit 100",
            "Duo-Band, 550 mm",
            "March 14, 2025"
        ]
    );
}

#[test]
fn names_are_not_case_sensitive_and_unknown_ones_stay_as_typed() {
    assert_eq!(
        resolve("{objekt} {Foo} {Objekt", &full()),
        ["NGC 7000 {Foo} {Objekt"]
    );
}

#[test]
fn a_line_without_placeholder_is_kept_even_when_blank() {
    assert_eq!(
        resolve("© Philipp\n\nend", &OverlayContext::default()),
        ["© Philipp", "", "end"]
    );
}

#[test]
fn a_missing_value_drops_a_line_that_is_nothing_but_separators() {
    let mut context = full();
    context.object_name = None;
    context.first_day = None;
    context.last_day = None;
    assert_eq!(
        resolve("© me\n{Objekt} · {Zeitraum}\n{Filter}", &context),
        ["© me", "Duo-Band"]
    );
}

#[test]
fn a_missing_value_takes_its_dangling_separators_with_it() {
    let mut context = full();
    context.filter = None;
    context.total_exposure = None;
    assert!(resolve("{Gesamtzeit} · {Filter}", &context).is_empty());
    assert_eq!(resolve("{Objekt} · {Filter}", &context), ["NGC 7000"]);
    assert_eq!(
        resolve("{Objekt} · {Filter} · {Kamera}", &context),
        ["NGC 7000 · ZWO ASI2600MC Pro"]
    );
    assert_eq!(resolve("{Filter}, {Objekt}", &context), ["NGC 7000"]);
}

#[test]
fn the_focal_length_is_rounded_to_whole_millimetres_and_left_out_without_a_positive_value() {
    let mut context = full();
    context.focal_length = Some(549.6);
    assert_eq!(resolve("{Brennweite}", &context), ["550 mm"]);
    context.focal_length = Some(549.4);
    assert_eq!(resolve("{Brennweite}", &context), ["549 mm"]);
    for missing in [Some(0.0), Some(-5.0), None] {
        context.focal_length = missing;
        assert!(
            resolve("{Brennweite}", &context).is_empty(),
            "focal length {missing:?}"
        );
    }
}

#[test]
fn a_huge_or_infinite_header_value_leaves_its_placeholder_empty() {
    for huge in [1e300, f64::INFINITY] {
        let mut context = full();
        context.focal_length = Some(huge);
        context.total_exposure = Some(huge);
        assert!(
            resolve("{Brennweite}", &context).is_empty(),
            "focal length {huge}"
        );
        assert!(
            resolve("{Gesamtzeit}", &context).is_empty(),
            "total exposure {huge}"
        );
    }
}

#[test]
fn a_missing_date_camera_or_telescope_drops_its_line() {
    let mut context = full();
    context.first_day = None;
    context.last_day = None;
    context.camera = None;
    context.telescope = None;
    assert_eq!(
        resolve("{Datum}\n{Kamera} · {Teleskop}\n{Objekt}", &context),
        ["NGC 7000"]
    );
    context.telescope = Some("Esprit 100".into());
    assert_eq!(resolve("{Kamera} · {Teleskop}", &context), ["Esprit 100"]);
}

#[test]
fn an_empty_text_is_one_blank_line() {
    assert_eq!(resolve("", &full()), [""]);
}

#[test]
fn period_names_the_months_of_the_observation() {
    let period = |from: (i32, u32), to: (i32, u32)| {
        OverlayPlaceholder::period(
            Some(OverlayDay::new(from.0, from.1, 5)),
            Some(OverlayDay::new(to.0, to.1, 20)),
            OverlayLanguage::English,
        )
    };
    assert_eq!(period((2025, 3), (2025, 3)), "March 2025");
    assert_eq!(period((2025, 3), (2025, 4)), "March and April 2025");
    assert_eq!(
        period((2024, 12), (2025, 1)),
        "December 2024 and January 2025"
    );
    // A swapped pair reads the same.
    assert_eq!(period((2025, 4), (2025, 3)), "March and April 2025");
    assert_eq!(
        OverlayPlaceholder::period(None, None, OverlayLanguage::English),
        ""
    );
}

#[test]
fn total_time_is_whole_minutes() {
    let minutes = |seconds| OverlayPlaceholder::total_time(seconds, OverlayLanguage::English);
    assert_eq!(minutes(Some(13_200.0)), "220 minutes");
    assert_eq!(minutes(Some(60.0)), "1 minute");
    assert_eq!(minutes(Some(10.0)), "1 minute");
    assert_eq!(minutes(Some(0.0)), "");
    assert_eq!(minutes(None), "");
}

#[test]
fn german_text_follows_the_language() {
    let german = |text: &str, context: &OverlayContext| {
        OverlayPlaceholder::resolve(text, context, OverlayLanguage::German)
    };
    assert_eq!(german("{Datum}", &full()), ["14. März 2025"]);
    assert_eq!(
        german("{Zeitraum}\n{Gesamtzeit}", &full()),
        ["März und April 2025", "220 Minuten"]
    );
    let one_minute = OverlayContext {
        total_exposure: Some(60.0),
        ..OverlayContext::default()
    };
    assert_eq!(german("{Gesamtzeit}", &one_minute), ["1 Minute"]);
    let winter = OverlayContext {
        first_day: Some(OverlayDay::new(2024, 12, 30)),
        last_day: Some(OverlayDay::new(2025, 1, 2)),
        ..OverlayContext::default()
    };
    assert_eq!(
        german("{Zeitraum}", &winter),
        ["Dezember 2024 und Januar 2025"]
    );
    // The English ask wins over the other language.
    assert_eq!(resolve("{Zeitraum}", &full()), ["March and April 2025"]);
}

#[test]
fn the_context_of_an_image_comes_from_its_header() {
    let mut metadata = ImageMetadata {
        object_name: Some("M 42".into()),
        filter: Some("L-eXtreme".into()),
        exposure_time: Some(300.0),
        date_obs: Some("2026-10-24T21:13:05.123".into()),
        focal_length: Some(530.0),
        ..ImageMetadata::default()
    };
    metadata
        .header_cards
        .insert("INSTRUME".into(), "'ZWO ASI2600MC Pro'".into());
    metadata
        .header_cards
        .insert("TELESCOP".into(), "'  '".into());
    let context = OverlayContext::from_metadata(&metadata);
    assert_eq!(context.object_name.as_deref(), Some("M 42"));
    assert_eq!(context.camera.as_deref(), Some("ZWO ASI2600MC Pro"));
    assert_eq!(context.telescope, None);
    assert_eq!(context.filter.as_deref(), Some("L-eXtreme"));
    assert_eq!(context.total_exposure, Some(300.0));
    assert_eq!(context.first_day, Some(OverlayDay::new(2026, 10, 24)));
    assert_eq!(context.last_day, context.first_day);
    assert_eq!(context.focal_length, Some(530.0));
}

#[test]
fn a_quote_in_a_header_string_comes_back_as_one() {
    let mut metadata = ImageMetadata::default();
    metadata
        .header_cards
        .insert("INSTRUME".into(), "'O''Brien 8\"'".into());
    metadata
        .header_cards
        .insert("TELESCOP".into(), "'Newton 10'' f/4'".into());
    let context = OverlayContext::from_metadata(&metadata);
    assert_eq!(context.camera.as_deref(), Some("O'Brien 8\""));
    assert_eq!(context.telescope.as_deref(), Some("Newton 10' f/4"));
    assert_eq!(resolve("{Kamera}", &context), ["O'Brien 8\""]);
}

#[test]
fn a_date_that_does_not_exist_gives_no_day() {
    for text in ["2025-02-31", "2025-04-31", "2025-02-29", "1900-02-29"] {
        assert_eq!(OverlayDay::from_iso(text), None, "{text}");
    }
    assert_eq!(
        OverlayDay::from_iso("2024-02-29"),
        Some(OverlayDay::new(2024, 2, 29))
    );
    assert_eq!(
        OverlayDay::from_iso("2000-02-29"),
        Some(OverlayDay::new(2000, 2, 29))
    );
    assert_eq!(
        OverlayDay::from_iso("2025-01-31T22:00:00"),
        Some(OverlayDay::new(2025, 1, 31))
    );
}

#[test]
fn a_date_that_is_not_iso_gives_no_day() {
    for text in ["24.10.2026", "2026-13-01", ""] {
        assert_eq!(OverlayDay::from_iso(text), None, "{text:?}");
    }
}
