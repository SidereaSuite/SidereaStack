//! Swift: `OverlayCodingTests`, `OverlayPresetFileTests`, `OverlayPresetLibraryTests`, `StarterPresetTests` (SIDEREA-254).

mod overlay_support;

use std::fs;
use std::path::PathBuf;

use overlay_support::{layout, monospaced};
use stack_io::export::overlay::{
    Overlay, OverlayAnchor, OverlayBlock, OverlayBorder, OverlayColor, OverlayContent,
    OverlayContext, OverlayDay, OverlayError, OverlayLanguage, OverlayLayout, OverlayLogo,
    OverlayLogoError, OverlayOutline, OverlayPlacement, OverlayPreset, OverlayPresetError,
    OverlayPresetFile, OverlayPresetLibrary, OverlayPresets, OverlayReference, OverlayShadow,
    OverlayText, OverlayTextAlignment,
};
use uuid::Uuid;

fn temporary_folder() -> PathBuf {
    std::env::temp_dir().join(format!("OverlayPresetTests-{}", Uuid::new_v4()))
}

fn text(lines: &str) -> OverlayBlock {
    OverlayBlock::new(
        OverlayPlacement::default(),
        OverlayContent::Text(OverlayText::with_text(lines)),
    )
}

fn preset(name: &str, blocks: Vec<OverlayBlock>) -> OverlayPreset {
    OverlayPreset::new(
        name,
        Overlay::new(Some(OverlayBorder::all(OverlayColor::BLACK, 3.0)), blocks),
    )
}

/// A hand-written preset file: `overlay` is the JSON of the overlay, `extra` more top-level keys.
fn file(version: u32, name: &str, overlay: &str, extra: &str) -> Vec<u8> {
    format!(r#"{{"format":"siderea-overlay-preset","version":{version},"name":"{name}","overlay":{overlay}{extra}}}"#)
        .into_bytes()
}

fn simple_file() -> Vec<u8> {
    file(1, "Hand made", r#"{"version":1,"blocks":[]}"#, "")
}

fn logo_block() -> OverlayBlock {
    OverlayBlock::new(
        OverlayPlacement::new(
            OverlayAnchor::TopTrailing,
            OverlayReference::Image,
            1.0,
            1.5,
            6.0,
        ),
        OverlayContent::Logo(OverlayLogo::new(
            2.5,
            vec![0x89, 0x50, 0x4E, 0x47, 0, 255],
            0.6,
            Some(OverlayColor::BLACK),
        )),
    )
}

// MARK: Coding

#[test]
fn overlay_round_trips_through_json() {
    let text = OverlayText {
        text: "{Objekt}".into(),
        font_family: "Avenir Next".into(),
        font_style: "Condensed Bold".into(),
        color: OverlayColor::new(1.0, 0.5, 0.25, 0.9),
        line_spacing: 1.4,
        alignment: OverlayTextAlignment::Trailing,
        shadow: Some(OverlayShadow::default()),
        outline: Some(OverlayOutline {
            width: 0.2,
            ..OverlayOutline::default()
        }),
    };
    let overlay = Overlay::new(
        Some(OverlayBorder::new(OverlayColor::BLACK, 1.0, 2.0, 8.0, 2.0)),
        vec![
            OverlayBlock::new(
                OverlayPlacement::new(OverlayAnchor::Top, OverlayReference::Image, -1.0, 3.0, 4.0),
                OverlayContent::Text(text),
            ),
            OverlayBlock::new(
                OverlayPlacement::default(),
                OverlayContent::Logo(OverlayLogo::new(2.5, Vec::new(), 1.0, None)),
            ),
        ],
    );
    let decoded = Overlay::decoded(&overlay.encoded().unwrap()).unwrap();
    assert_eq!(decoded, overlay);
    assert_eq!(decoded.version, Overlay::CURRENT_VERSION);
}

#[test]
fn an_overlay_from_a_newer_version_is_refused_with_a_message() {
    // A newer file may not even fit this version's model, so the version is read before anything else.
    let newer = format!(
        r#"{{"version":{},"layers":[]}}"#,
        Overlay::CURRENT_VERSION + 1
    );
    let error = Overlay::decoded(newer.as_bytes()).unwrap_err();
    assert_eq!(
        error,
        OverlayError::NewerVersion {
            found: Overlay::CURRENT_VERSION + 1,
            supported: Overlay::CURRENT_VERSION
        }
    );
    let message = OverlayError::NewerVersion {
        found: 2,
        supported: 1,
    }
    .to_string();
    assert!(
        message.contains('2') && message.contains("newer version"),
        "{message}"
    );
}

#[test]
fn a_stored_overlay_carries_its_version() {
    let json = String::from_utf8(Overlay::default().encoded().unwrap()).unwrap();
    assert!(
        json.contains(&format!("\"version\": {}", Overlay::CURRENT_VERSION)),
        "{json}"
    );
}

#[test]
fn the_embedded_file_survives_the_json_round_trip() {
    let data: Vec<u8> = (0..200).map(|n| n as u8).collect();
    let logo = OverlayLogo::new(
        2.5,
        data.clone(),
        0.6,
        Some(OverlayColor::rgb(0.1, 0.2, 0.3)),
    );
    let overlay = Overlay::new(
        None,
        vec![OverlayBlock::new(
            OverlayPlacement::default(),
            OverlayContent::Logo(logo),
        )],
    );
    let decoded = Overlay::decoded(&overlay.encoded().unwrap()).unwrap();
    assert_eq!(decoded, overlay);
    let OverlayContent::Logo(read) = &decoded.blocks[0].content else {
        panic!("not a logo")
    };
    assert_eq!(read.image_data, data);
}

#[test]
fn an_overlay_written_by_swift_is_read() {
    // The text of the Swift `Overlay.encoded()`: an enum with a payload is `{"text": {"_0": …}}`, a UUID upper case, Data base64,
    // an optional that is nil is left out.
    let json = r#"{
      "blocks" : [
        { "content" : { "text" : { "_0" : { "alignment" : "trailing", "color" : { "alpha" : 1, "blue" : 1, "green" : 1, "red" : 1 },
              "fontFamily" : "Helvetica Neue", "fontStyle" : "Bold", "lineSpacing" : 1.3, "text" : "© me\n{Objekt}",
              "shadow" : { "blur" : 0.2, "color" : { "alpha" : 0.8, "blue" : 0, "green" : 0, "red" : 0 }, "offsetX" : 0.1, "offsetY" : 0.1 } } } },
          "id" : "C4E1A7D2-3B58-4F90-8E6A-12D7B5C93F04",
          "placement" : { "anchor" : "bottomTrailing", "marginX" : 2, "marginY" : 0.9, "reference" : "canvas", "size" : 1.6 } },
        { "content" : { "logo" : { "_0" : { "aspectRatio" : 2, "imageData" : "AQID", "opacity" : 1 } } },
          "id" : "3E2D7C6A-1111-4222-8333-444455556666",
          "placement" : { "anchor" : "topLeading", "marginX" : 2, "marginY" : 2, "reference" : "image", "size" : 6 } }
      ],
      "border" : { "bottom" : 10, "color" : { "alpha" : 1, "blue" : 0, "green" : 0, "red" : 0 }, "leading" : 2, "top" : 2, "trailing" : 2 },
      "version" : 1
    }"#;
    let overlay = Overlay::decoded(json.as_bytes()).unwrap();
    assert_eq!(overlay.blocks.len(), 2);
    assert_eq!(overlay.border.unwrap().bottom, 10.0);
    let OverlayContent::Text(text) = &overlay.blocks[0].content else {
        panic!("not text")
    };
    assert_eq!(
        (text.font_style.as_str(), text.alignment),
        ("Bold", OverlayTextAlignment::Trailing)
    );
    assert_eq!(text.shadow.unwrap().blur, 0.2);
    assert!(text.outline.is_none());
    let OverlayContent::Logo(logo) = &overlay.blocks[1].content else {
        panic!("not a logo")
    };
    assert_eq!(logo.image_data, vec![1, 2, 3]);
    // Written back: the same shape, the UUID upper case.
    let value: serde_json::Value = serde_json::from_slice(&overlay.encoded().unwrap()).unwrap();
    assert_eq!(
        value["blocks"][0]["id"],
        "C4E1A7D2-3B58-4F90-8E6A-12D7B5C93F04"
    );
    assert_eq!(
        value["blocks"][1]["content"]["logo"]["_0"]["imageData"],
        "AQID"
    );
    assert!(
        value["blocks"][0]["content"]["text"]["_0"]
            .get("outline")
            .is_none()
    );
}

#[test]
fn logo_errors_have_the_swift_messages() {
    assert_eq!(
        OverlayLogoError::TooManyPixels {
            width: 16_000_001,
            height: 1,
            limit: 16_000_000
        }
        .to_string(),
        "The logo is 16000001 × 1 pixels; at most 16 megapixels are allowed. Save it smaller and pick it again."
    );
    assert!(
        OverlayLogoError::TooLarge {
            bytes: 3_000_000,
            limit: 2_000_000
        }
        .to_string()
        .contains("MB")
    );
    assert!(!OverlayLogoError::Unreadable.to_string().is_empty());
}

// MARK: Preset file

#[test]
fn a_preset_with_a_logo_survives_the_file() {
    let original = preset("Signature", vec![text("{Objekt}"), logo_block()]);
    let imported =
        OverlayPresetFile::decoded(&OverlayPresetFile::encoded(&original).unwrap()).unwrap();
    assert_eq!(imported.preset.name, "Signature");
    assert_eq!(imported.preset.overlay, original.overlay);
    assert!(imported.ignored_fields.is_empty());
    assert!(!imported.newer_version);
    // An import is a new preset, never the one it was exported from.
    assert_ne!(imported.preset.id, original.id);
    assert!(!imported.preset.is_bundled);
}

#[test]
fn the_file_names_its_format_and_version_and_embeds_the_logo_as_base64() {
    let logo = OverlayBlock::new(
        OverlayPlacement::default(),
        OverlayContent::Logo(OverlayLogo::new(1.0, vec![1, 2, 3], 1.0, None)),
    );
    let data = OverlayPresetFile::encoded(&preset("P", vec![logo])).unwrap();
    let json: serde_json::Value = serde_json::from_slice(&data).unwrap();
    assert_eq!(json["format"], "siderea-overlay-preset");
    assert_eq!(json["version"], 1);
    assert!(String::from_utf8(data).unwrap().contains("AQID"));
    assert!(json.get("id").is_none());
    assert!(json.get("isBundled").is_none());
}

#[test]
fn a_field_this_version_does_not_know_is_reported_by_its_path() {
    let overlay = serde_json::json!({
        "version": 1, "border": null,
        "blocks": [{
            "id": Uuid::new_v4().to_string(),
            "placement": {"anchor": "top", "reference": "image", "marginX": 1, "marginY": 1, "size": 2, "rotation": 15},
            "content": {"text": {"_0": {
                "text": "x", "fontFamily": "A", "fontStyle": "B", "color": {"red": 1, "green": 1, "blue": 1, "alpha": 1},
                "lineSpacing": 1.2, "alignment": "leading", "kerning": 2
            }}}
        }]
    })
    .to_string();
    let imported =
        OverlayPresetFile::decoded(&file(1, "Hand made", &overlay, r#","author":"me""#)).unwrap();
    assert!(imported.ignored_fields.contains(&"author".to_string()));
    assert!(
        imported
            .ignored_fields
            .contains(&"overlay.blocks[0].placement.rotation".to_string())
    );
    assert!(
        imported
            .ignored_fields
            .contains(&"overlay.blocks[0].content.text._0.kerning".to_string())
    );
    // A null is an unset optional, not a lost setting.
    assert!(
        !imported
            .ignored_fields
            .contains(&"overlay.border".to_string())
    );
    assert_eq!(imported.ignored_fields.len(), 3);
}

#[test]
fn a_newer_version_loads_and_says_so() {
    let imported = OverlayPresetFile::decoded(&file(
        7,
        "Hand made",
        r#"{"version":1,"blocks":[]}"#,
        r#","future":{"a":[1]}"#,
    ))
    .unwrap();
    assert!(imported.newer_version);
    assert_eq!(imported.preset.name, "Hand made");
    assert_eq!(imported.ignored_fields, ["future"]);
}

#[test]
fn a_newer_version_that_cannot_be_followed_is_unreadable() {
    let data =
        br#"{"format":"siderea-overlay-preset","version":9,"name":"N","overlay":{"layers":[]}}"#;
    assert_eq!(
        OverlayPresetFile::decoded(data).unwrap_err(),
        OverlayPresetError::Unreadable
    );
}

#[test]
fn an_older_file_with_fewer_fields_still_loads() {
    let imported =
        OverlayPresetFile::decoded(&file(0, "Old", r#"{"version":1,"blocks":[]}"#, "")).unwrap();
    assert_eq!(imported.preset.name, "Old");
    assert!(imported.preset.overlay.border.is_none());
    assert!(imported.preset.overlay.blocks.is_empty());
    assert!(!imported.newer_version);
    assert!(imported.ignored_fields.is_empty());
}

#[test]
fn an_older_file_with_blocks_that_lack_the_optional_fields_loads_with_their_defaults() {
    let (text_id, logo_id) = (Uuid::new_v4(), Uuid::new_v4());
    let overlay = format!(
        r#"{{"version":1,"blocks":[
        {{"id":"{text_id}","placement":{{"anchor":"bottomTrailing","reference":"image","marginX":1,"marginY":2,"size":3}},
         "content":{{"text":{{"_0":{{"text":"© me","fontFamily":"Avenir","fontStyle":"Book","color":{{"red":1,"green":1,"blue":1,"alpha":1}},
         "lineSpacing":1.2,"alignment":"trailing"}}}}}}}},
        {{"id":"{logo_id}","placement":{{"anchor":"topLeading","reference":"image","marginX":2,"marginY":2,"size":6}},
         "content":{{"logo":{{"_0":{{"imageData":"AQID","aspectRatio":2,"opacity":1}}}}}}}}
        ]}}"#
    );
    let imported = OverlayPresetFile::decoded(&file(0, "Hand made", &overlay, "")).unwrap();
    assert!(imported.ignored_fields.is_empty());
    let blocks = &imported.preset.overlay.blocks;
    assert_eq!(blocks.len(), 2);
    assert!(imported.preset.overlay.border.is_none());
    let OverlayContent::Text(text) = &blocks[0].content else {
        panic!("first block is not text")
    };
    assert_eq!(blocks[0].id, text_id);
    assert_eq!(text.text, "© me");
    assert!(text.shadow.is_none() && text.outline.is_none());
    assert_eq!(text.line_spacing, 1.2);
    assert_eq!(text.alignment, OverlayTextAlignment::Trailing);
    assert_eq!(
        blocks[0].placement,
        OverlayPlacement::new(
            OverlayAnchor::BottomTrailing,
            OverlayReference::Image,
            1.0,
            2.0,
            3.0
        )
    );
    let OverlayContent::Logo(logo) = &blocks[1].content else {
        panic!("second block is not a logo")
    };
    assert_eq!(blocks[1].id, logo_id);
    assert!(logo.tint.is_none());
    assert_eq!((logo.opacity, logo.aspect_ratio), (1.0, 2.0));
    assert_eq!(logo.image_data, vec![1, 2, 3]);
}

#[test]
fn something_that_is_not_a_preset_is_refused() {
    for data in [
        &b"not json at all"[..],
        b"[1,2]",
        br#"{"format":"other","version":1}"#,
    ] {
        assert_eq!(
            OverlayPresetFile::decoded(data).unwrap_err(),
            OverlayPresetError::NotAPreset
        );
    }
    // A bare overlay has no envelope.
    assert_eq!(
        OverlayPresetFile::decoded(&Overlay::default().encoded().unwrap()).unwrap_err(),
        OverlayPresetError::NotAPreset
    );
}

#[test]
fn a_preset_file_without_content_or_name_is_unreadable() {
    assert_eq!(
        OverlayPresetFile::decoded(
            br#"{"format":"siderea-overlay-preset","version":1,"name":"N"}"#
        )
        .unwrap_err(),
        OverlayPresetError::Unreadable
    );
    assert_eq!(
        OverlayPresetFile::decoded(&file(1, "  ", r#"{"version":1,"blocks":[]}"#, "")).unwrap_err(),
        OverlayPresetError::Unreadable
    );
}

#[test]
fn every_error_has_a_description() {
    for error in [
        OverlayPresetError::NotAPreset,
        OverlayPresetError::Unreadable,
        OverlayPresetError::NameTaken,
        OverlayPresetError::EmptyName,
        OverlayPresetError::BundledReadOnly,
        OverlayPresetError::NotFound,
    ] {
        assert!(!error.to_string().is_empty());
    }
    assert!(!simple_file().is_empty());
}

// MARK: Library

fn library() -> OverlayPresetLibrary {
    OverlayPresetLibrary::new(temporary_folder())
}

#[test]
fn a_missing_folder_is_an_empty_library() {
    let listing = library().listing().unwrap();
    assert!(listing.presets.is_empty() && listing.skipped.is_empty());
}

#[test]
fn a_saved_preset_comes_back_with_its_id_and_logo() {
    let library = library();
    let logo = OverlayBlock::new(
        OverlayPlacement::default(),
        OverlayContent::Logo(OverlayLogo::new(
            3.0,
            vec![9, 8, 7],
            0.4,
            Some(OverlayColor::WHITE),
        )),
    );
    let saved = preset("Mine", vec![text("© me"), logo]);
    library.save(&saved).unwrap();
    assert_eq!(library.listing().unwrap().presets, vec![saved.clone()]);
    assert!(
        library
            .folder
            .join(format!(
                "{}.json",
                saved.id.hyphenated().to_string().to_uppercase()
            ))
            .exists()
    );
}

#[test]
fn saving_again_replaces_the_preset_of_the_same_id() {
    let library = library();
    let mut saved = preset("Mine", vec![]);
    library.save(&saved).unwrap();
    saved.overlay.blocks = vec![text("changed")];
    library.save(&saved).unwrap();
    let listed = library.listing().unwrap().presets;
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].overlay.blocks.len(), 1);
}

#[test]
fn the_listing_is_sorted_by_name_and_names_a_corrupt_file_instead_of_failing() {
    let library = library();
    for name in ["b", "A", "c 10", "c 2"] {
        library.save(&preset(name, vec![])).unwrap();
    }
    fs::write(
        library.folder.join(format!("{}.json", Uuid::new_v4())),
        "garbage",
    )
    .unwrap();
    fs::write(library.folder.join("stray.json"), "{}").unwrap();
    fs::write(library.folder.join("notes.txt"), "ignored").unwrap();
    let listing = library.listing().unwrap();
    let names: Vec<&str> = listing.presets.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["A", "b", "c 2", "c 10"]);
    assert_eq!(listing.skipped.len(), 2);
    assert!(listing.skipped.contains(&"stray.json".to_string()));
}

#[test]
fn deleting_removes_the_preset_and_a_gone_one_is_no_error() {
    let library = library();
    let (keep, drop) = (preset("Keep", vec![]), preset("Drop", vec![]));
    library.save(&keep).unwrap();
    library.save(&drop).unwrap();
    library.delete(drop.id).unwrap();
    assert_eq!(library.listing().unwrap().presets, vec![keep]);
    library.delete(drop.id).unwrap();
    library.delete(OverlayPresets::STARTER_ID).unwrap();
}

#[test]
fn renaming_changes_the_name_and_keeps_the_content() {
    let library = library();
    let saved = preset("Old", vec![text("x")]);
    library.save(&saved).unwrap();
    library.rename(saved.id, "New").unwrap();
    let listed = library.listing().unwrap().presets.remove(0);
    assert_eq!(listed.name, "New");
    assert_eq!(listed.id, saved.id);
    assert_eq!(listed.overlay, saved.overlay);
}

#[test]
fn a_taken_name_is_refused_without_regard_to_case() {
    let library = library();
    library.save(&preset("Wide field", vec![])).unwrap();
    let other = preset("Other", vec![]);
    library.save(&other).unwrap();
    assert_eq!(
        library.save(&preset("wide FIELD", vec![])),
        Err(OverlayPresetError::NameTaken)
    );
    assert_eq!(
        library.rename(other.id, "WIDE field"),
        Err(OverlayPresetError::NameTaken)
    );
    assert_eq!(library.listing().unwrap().presets.len(), 2);
}

#[test]
fn a_bundled_preset_name_is_taken_too() {
    let library = library();
    let other = preset("Other", vec![]);
    library.save(&other).unwrap();
    for name in ["Starter", "starter", " STARTER "] {
        assert_eq!(
            library.save(&preset(name, vec![])),
            Err(OverlayPresetError::NameTaken),
            "{name}"
        );
        assert_eq!(
            library.rename(other.id, name),
            Err(OverlayPresetError::NameTaken),
            "{name}"
        );
    }
    // The name the starter has in the other language counts as well.
    for language in [OverlayLanguage::English, OverlayLanguage::German] {
        let name = OverlayPresets::starter(language).name;
        assert_eq!(
            library.save(&preset(&name, vec![])),
            Err(OverlayPresetError::NameTaken)
        );
    }
    assert_eq!(library.listing().unwrap().presets, vec![other]);
}

#[test]
fn the_default_folder_is_siderea_overlay_presets_in_the_app_data_folder() {
    let folder = OverlayPresetLibrary::default_folder(std::path::Path::new(
        "/Users/x/Library/Application Support",
    ));
    assert_eq!(
        folder,
        PathBuf::from("/Users/x/Library/Application Support/Siderea/OverlayPresets")
    );
}

#[test]
fn a_preset_may_keep_its_own_name_when_saved_or_renamed_by_case() {
    let library = library();
    let saved = preset("Wide field", vec![]);
    library.save(&saved).unwrap();
    library.save(&saved).unwrap();
    library.rename(saved.id, "WIDE FIELD").unwrap();
    let names: Vec<String> = library
        .listing()
        .unwrap()
        .presets
        .into_iter()
        .map(|p| p.name)
        .collect();
    assert_eq!(names, ["WIDE FIELD"]);
}

#[test]
fn an_empty_name_a_bundled_preset_and_a_missing_one_are_refused() {
    let library = library();
    assert_eq!(
        library.save(&preset("   ", vec![])),
        Err(OverlayPresetError::EmptyName)
    );
    assert_eq!(
        library.save(&OverlayPresets::starter(OverlayLanguage::English)),
        Err(OverlayPresetError::BundledReadOnly)
    );
    assert_eq!(
        library.rename(Uuid::new_v4(), "X"),
        Err(OverlayPresetError::NotFound)
    );
    assert_eq!(
        library
            .duplicate(Uuid::new_v4(), OverlayLanguage::English)
            .unwrap_err(),
        OverlayPresetError::NotFound
    );
    assert!(!library.folder.exists());
}

#[test]
fn the_bundled_starter_can_be_duplicated_into_a_user_preset() {
    let library = library();
    let starter = OverlayPresets::starter(OverlayLanguage::English);
    let first = library
        .duplicate(OverlayPresets::STARTER_ID, OverlayLanguage::English)
        .unwrap();
    let second = library
        .duplicate(OverlayPresets::STARTER_ID, OverlayLanguage::English)
        .unwrap();
    assert!(!first.is_bundled);
    assert_ne!(first.id, OverlayPresets::STARTER_ID);
    assert_eq!(first.overlay, starter.overlay);
    assert!(first.name.starts_with(&starter.name));
    assert_ne!(first.name, starter.name);
    assert_eq!(second.name, format!("{} 2", first.name));
    assert_eq!(library.listing().unwrap().presets.len(), 2);
}

#[test]
fn a_user_preset_can_be_duplicated() {
    let library = library();
    let saved = preset("Mine", vec![text("x")]);
    library.save(&saved).unwrap();
    let copy = library
        .duplicate(saved.id, OverlayLanguage::English)
        .unwrap();
    assert_ne!(copy.id, saved.id);
    assert_eq!(copy.overlay, saved.overlay);
    assert!(copy.name.starts_with("Mine"));
    assert_eq!(library.listing().unwrap().presets.len(), 2);
}

#[test]
fn unique_names_count_up_without_regard_to_case() {
    let names = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(OverlayPresetLibrary::unique_name("X", &names(&[])), "X");
    assert_eq!(OverlayPresetLibrary::unique_name("X", &names(&["Y"])), "X");
    assert_eq!(
        OverlayPresetLibrary::unique_name("X", &names(&["x"])),
        "X 2"
    );
    assert_eq!(
        OverlayPresetLibrary::unique_name("X", &names(&["X", "x 2"])),
        "X 3"
    );
    assert_eq!(
        OverlayPresetLibrary::unique_name("X", &names(&["X", "X 3"])),
        "X 2"
    );
}

// MARK: Starter

#[test]
fn the_starter_is_bundled_stable_and_places_text_in_the_border() {
    let starter = OverlayPresets::starter(OverlayLanguage::English);
    assert!(starter.is_bundled);
    assert_eq!(starter.id, OverlayPresets::STARTER_ID);
    assert_eq!(
        OverlayPresets::bundled(OverlayLanguage::English),
        vec![starter.clone()]
    );
    // Equal on every call, so the app can tell whether a project's overlay still equals it.
    assert_eq!(starter, OverlayPresets::starter(OverlayLanguage::English));
    let border = starter.overlay.border.unwrap();
    assert_eq!(border.color, OverlayColor::BLACK);
    assert!(border.bottom > border.top);
}

#[test]
fn a_project_set_up_from_the_starter_in_one_language_is_not_changed_in_the_other() {
    let german = OverlayPresets::starter(OverlayLanguage::German);
    let english = OverlayPresets::starter(OverlayLanguage::English);
    assert_ne!(german.overlay, english.overlay);
    assert!(OverlayPresets::is_unchanged(&german.overlay, &english));
    assert!(OverlayPresets::is_unchanged(&english.overlay, &german));
    assert!(OverlayPresets::is_unchanged(&english.overlay, &english));
}

#[test]
fn an_edited_starter_is_changed_in_every_language() {
    for language in [OverlayLanguage::English, OverlayLanguage::German] {
        let mut edited = OverlayPresets::starter(language).overlay;
        let OverlayContent::Text(text) = &mut edited.blocks[0].content else {
            panic!("starter has no text")
        };
        text.text = format!("© Philipp\n{}", text.text);
        for other in [OverlayLanguage::English, OverlayLanguage::German] {
            assert!(!OverlayPresets::is_unchanged(
                &edited,
                &OverlayPresets::starter(other)
            ));
        }
        let mut moved = OverlayPresets::starter(language).overlay;
        moved.blocks[0].placement.margin_x += 1.0;
        assert!(!OverlayPresets::is_unchanged(
            &moved,
            &OverlayPresets::starter(OverlayLanguage::English)
        ));
    }
}

#[test]
fn the_language_tolerance_is_for_bundled_presets_only() {
    // A user preset made from the German starter is a different overlay than the English one: it is not bundled.
    let german = OverlayPresets::starter(OverlayLanguage::German);
    let english = OverlayPresets::starter(OverlayLanguage::English);
    let mine = OverlayPreset::new("Mine", german.overlay.clone());
    assert!(OverlayPresets::is_unchanged(&german.overlay, &mine));
    assert!(!OverlayPresets::is_unchanged(&english.overlay, &mine));
}

#[test]
fn the_four_lines_fit_inside_the_bottom_border() {
    let context = OverlayContext {
        object_name: Some("NGC 7000".into()),
        first_day: Some(OverlayDay::new(2026, 8, 1)),
        last_day: Some(OverlayDay::new(2026, 9, 12)),
        total_exposure: Some(40_000.0),
        camera: Some("ASI2600MC Pro".into()),
        telescope: Some("RedCat 51".into()),
        filter: Some("Ha, OIII".into()),
        focal_length: Some(250.0),
    };
    for (width, height) in [(4000, 3000), (1500, 1000), (2048, 2048)] {
        let overlay = OverlayPresets::starter(OverlayLanguage::English).overlay;
        let layout = OverlayLayout::new(
            &overlay,
            width,
            height,
            &context,
            OverlayLanguage::English,
            &monospaced,
        );
        let frame = &layout.frames[0];
        assert_eq!(frame.lines.len(), 4);
        let picture_bottom = layout.image_rect.y + layout.image_rect.height;
        assert!(frame.rect.y > picture_bottom);
        assert!(frame.rect.y + frame.rect.height < layout.canvas_height as f64);
        // Starts at the picture's left edge and stays on the canvas.
        assert!((frame.rect.x - layout.image_rect.x).abs() < 1.0);
        assert!(frame.rect.x + frame.rect.width < layout.canvas_width as f64);
    }
    let _ = layout;
}
