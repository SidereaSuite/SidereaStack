//! Port of `ProjectExportOverlayTests` (SIDEREA-175, SIDEREA-176, ported with SIDEREA-254): the Export step's overlay lives in the project
//! manifest and its placeholders are filled from the project.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde_json::Value;
use stack_core::ImageMetadata;
use stack_io::export::overlay::{
    Overlay, OverlayAnchor, OverlayBlock, OverlayBorder, OverlayColor, OverlayContent,
    OverlayContext, OverlayDay, OverlayLanguage, OverlayLogo, OverlayOutline, OverlayPlacement,
    OverlayPreset, OverlayPresets, OverlayReference, OverlayShadow, OverlayText,
    OverlayTextAlignment,
};
use stack_stacking::project_export_overlay::ProjectExportOverlay;
use stack_stacking::time::Zone;
use stack_stacking::{FrameGroup, FrameInfo, FrameProject, NoBookmarks, SessionFrame};

fn chosen() -> ProjectExportOverlay {
    let text = OverlayBlock::new(
        OverlayPlacement::new(
            OverlayAnchor::BottomTrailing,
            OverlayReference::Canvas,
            1.5,
            2.5,
            3.0,
        ),
        OverlayContent::Text(OverlayText {
            text: "{Objekt}\n{Zeitraum}".to_string(),
            font_family: "Avenir Next".to_string(),
            font_style: "Demi Bold".to_string(),
            alignment: OverlayTextAlignment::Trailing,
            shadow: Some(OverlayShadow::default()),
            outline: Some(OverlayOutline::default()),
            ..OverlayText::default()
        }),
    );
    let logo = OverlayBlock::new(
        OverlayPlacement::default(),
        OverlayContent::Logo(OverlayLogo::new(
            2.0,
            vec![1, 2, 3],
            0.5,
            Some(OverlayColor::WHITE),
        )),
    );
    ProjectExportOverlay {
        is_enabled: true,
        overlay: Overlay::new(
            Some(OverlayBorder::all(OverlayColor::BLACK, 2.0)),
            vec![text, logo],
        ),
        preset_id: None,
    }
}

fn reload(project: &FrameProject) -> FrameProject {
    let data = project.encoded(&NoBookmarks).expect("the manifest");
    FrameProject::decode(&data, &NoBookmarks, &Zone::utc()).expect("opens again")
}

fn manifest(project: &FrameProject) -> Value {
    serde_json::from_slice(&project.encoded(&NoBookmarks).expect("the manifest")).unwrap()
}

fn decode(text: &str) -> FrameProject {
    FrameProject::decode(text.as_bytes(), &NoBookmarks, &Zone::utc()).expect("opens")
}

#[test]
fn the_overlay_comes_back_when_the_project_opens_again() {
    let mut project = FrameProject::new("M31");
    let setting = chosen();
    project.set_export_overlay_setting(&setting);
    assert_eq!(reload(&project).export_overlay_setting(), setting);
}

#[test]
fn a_switched_off_overlay_keeps_its_blocks() {
    let mut project = FrameProject::new("M31");
    let mut off = chosen();
    off.is_enabled = false;
    project.set_export_overlay_setting(&off);
    let loaded = reload(&project).export_overlay_setting();
    assert!(!loaded.is_enabled);
    assert_eq!(loaded.overlay.blocks.len(), 2);
}

#[test]
fn a_manifest_from_before_the_overlay_loads_with_the_default() {
    let loaded = decode(r#"{"version":1,"name":"Old","frames":[]}"#).export_overlay_setting();
    assert_eq!(loaded, ProjectExportOverlay::default());
    assert!(!loaded.is_enabled);
    assert!(loaded.overlay.blocks.is_empty());
}

#[test]
fn the_default_is_not_written_so_older_versions_still_read_the_file() {
    assert!(
        manifest(&FrameProject::new("Plain"))
            .get("exportOverlay")
            .is_none()
    );
    // Also after the default was set explicitly (the Export step switching its overlay off and emptying it).
    let mut reset = FrameProject::new("Reset");
    reset.set_export_overlay_setting(&chosen());
    reset.set_export_overlay_setting(&ProjectExportOverlay::default());
    assert!(manifest(&reset).get("exportOverlay").is_none());

    let mut project = FrameProject::new("Used");
    project.set_export_overlay_setting(&chosen());
    assert!(manifest(&project).get("exportOverlay").is_some());
}

#[test]
fn the_preset_the_overlay_came_from_is_kept() {
    let mut project = FrameProject::new("M31");
    let without = chosen();
    let setting = ProjectExportOverlay {
        preset_id: Some(OverlayPresets::STARTER_ID),
        ..without.clone()
    };
    project.set_export_overlay_setting(&setting);

    let loaded = reload(&project).export_overlay_setting();

    assert_eq!(loaded.preset_id, Some(OverlayPresets::STARTER_ID));
    assert_eq!(loaded, setting);
    assert_ne!(loaded, without);
}

#[test]
fn a_project_with_only_a_preset_is_not_the_default_so_it_is_written() {
    let mut project = FrameProject::new("M31");
    project.set_export_overlay_setting(&ProjectExportOverlay {
        preset_id: Some(OverlayPresets::STARTER_ID),
        ..ProjectExportOverlay::default()
    });
    assert!(manifest(&project).get("exportOverlay").is_some());
}

#[test]
fn a_manifest_without_a_preset_loads_with_none() {
    let mut project = FrameProject::new("M31");
    project.set_export_overlay_setting(&chosen());
    let json = manifest(&project);
    assert!(json["exportOverlay"].get("preset").is_none());
    assert_eq!(reload(&project).export_overlay_setting().preset_id, None);
}

#[test]
fn the_preset_is_written_as_the_upper_case_uuid_swift_writes() {
    let mut project = FrameProject::new("M31");
    project.set_export_overlay_setting(&ProjectExportOverlay {
        preset_id: Some(OverlayPresets::STARTER_ID),
        ..chosen()
    });
    assert_eq!(
        manifest(&project)["exportOverlay"]["preset"],
        "5D3A8B1E-6C0F-4E27-9A41-7B2C9D4F1A60"
    );
}

#[test]
fn a_malformed_preset_id_loads_as_none() {
    let loaded = decode(
        r#"{"version":1,"name":"B","frames":[],"exportOverlay":{"enabled":true,"preset":"not-a-uuid","overlay":{"version":1,"blocks":[]}}}"#,
    )
    .export_overlay_setting();
    assert!(loaded.is_enabled);
    assert_eq!(loaded.preset_id, None);
}

#[test]
fn an_entry_that_cannot_be_read_loads_as_the_default_instead_of_failing_the_project() {
    let loaded = decode(
        r#"{"version":1,"name":"B","frames":[],"exportOverlay":{"enabled":true,"overlay":{"nonsense":1}}}"#,
    )
    .export_overlay_setting();
    assert_eq!(loaded, ProjectExportOverlay::default());
}

// MARK: Placeholder context

fn light(
    name: &str,
    night: Option<&str>,
    exposure: Option<f64>,
    filter: Option<&str>,
    cards: &[(&str, &str)],
) -> SessionFrame {
    SessionFrame::new(
        PathBuf::from(format!("/frames/{name}.fits")),
        FrameInfo {
            width: 100,
            height: 80,
            channel_count: 1,
            metadata: ImageMetadata {
                exposure_time: exposure,
                filter: filter.map(str::to_string),
                date_obs: night.map(str::to_string),
                object_name: Some("M 31".to_string()),
                focal_length: Some(530.0),
                header_cards: cards
                    .iter()
                    .map(|(key, value)| (key.to_string(), value.to_string()))
                    .collect::<BTreeMap<_, _>>(),
                ..ImageMetadata::default()
            },
        },
    )
}

fn simple(name: &str, night: Option<&str>) -> SessionFrame {
    light(name, night, Some(180.0), None, &[])
}

fn project_of(frames: Vec<SessionFrame>) -> FrameProject {
    let mut project = FrameProject::new("M31");
    project.time_zone = Zone::utc();
    for frame in frames {
        project.session.restore(frame, FrameGroup::Lights);
    }
    project
}

fn day(year: i32, month: u32, day: u32) -> Option<OverlayDay> {
    Some(OverlayDay::new(year, month, day))
}

#[test]
fn the_lights_say_the_span_the_total_time_and_the_equipment() {
    let context = project_of(vec![
        light(
            "a",
            Some("2026-03-30T22:10:00"),
            Some(180.0),
            Some("Ha"),
            &[
                ("INSTRUME", "'ASI2600MC Pro'"),
                ("TELESCOP", "'RedCat 51 '"),
            ],
        ),
        light(
            "b",
            Some("2026-04-02T01:00:00"),
            Some(120.0),
            Some("OIII"),
            &[("INSTRUME", "'Other'")],
        ),
        light(
            "c",
            Some("2026-03-31T23:00:00"),
            Some(60.0),
            Some("Ha"),
            &[],
        ),
    ])
    .overlay_context(Some(&ImageMetadata {
        object_name: Some("Andromeda".to_string()),
        focal_length: Some(250.0),
        ..ImageMetadata::default()
    }));

    assert_eq!(context.object_name.as_deref(), Some("Andromeda"));
    assert_eq!(context.first_day, day(2026, 3, 30));
    assert_eq!(context.last_day, day(2026, 4, 2));
    assert_eq!(context.total_exposure, Some(360.0));
    assert_eq!(context.camera.as_deref(), Some("ASI2600MC Pro"));
    assert_eq!(context.telescope.as_deref(), Some("RedCat 51"));
    assert_eq!(context.filter.as_deref(), Some("Ha, OIII"));
    assert_eq!(context.focal_length, Some(250.0));
}

#[test]
fn the_object_falls_back_to_the_first_light_and_the_focal_length_too() {
    let context = project_of(vec![simple("a", Some("2026-03-30T22:10:00"))])
        .overlay_context(Some(&ImageMetadata::default()));
    assert_eq!(context.object_name.as_deref(), Some("M 31"));
    assert_eq!(context.focal_length, Some(530.0));
}

#[test]
fn excluded_lights_are_not_counted() {
    let mut project = project_of(vec![
        light("a", Some("2026-03-30T22:10:00"), Some(100.0), None, &[]),
        light("b", Some("2026-05-01T22:10:00"), Some(100.0), None, &[]),
    ]);
    project.set_excluded(&BTreeSet::from([PathBuf::from("/frames/b.fits")]), true);

    let context = project.overlay_context(None);

    assert_eq!(context.total_exposure, Some(100.0));
    assert_eq!(context.last_day, day(2026, 3, 30));
}

#[test]
fn an_image_without_lights_is_filled_from_its_own_header() {
    let metadata = ImageMetadata {
        exposure_time: Some(30.0),
        filter: Some("L".to_string()),
        date_obs: Some("2026-01-05T20:00:00".to_string()),
        object_name: Some("M 42".to_string()),
        focal_length: Some(400.0),
        header_cards: BTreeMap::from([
            ("INSTRUME".to_string(), "'Cam'".to_string()),
            ("TELESCOP".to_string(), "'Scope'".to_string()),
        ]),
        ..ImageMetadata::default()
    };

    let context = FrameProject::new("Empty").overlay_context(Some(&metadata));

    assert_eq!(context, OverlayContext::from_metadata(&metadata));
    assert_eq!(context.camera.as_deref(), Some("Cam"));
}

#[test]
fn a_filter_written_in_another_case_is_named_once() {
    let context = project_of(vec![
        light(
            "a",
            Some("2026-03-30T22:10:00"),
            Some(180.0),
            Some("Ha"),
            &[],
        ),
        light(
            "b",
            Some("2026-03-30T23:10:00"),
            Some(180.0),
            Some("ha"),
            &[],
        ),
        light(
            "c",
            Some("2026-03-31T22:10:00"),
            Some(180.0),
            Some("OIII"),
            &[],
        ),
    ])
    .overlay_context(None);
    assert_eq!(context.filter.as_deref(), Some("Ha, OIII"));
}

#[test]
fn lights_without_a_filter_take_the_images_own() {
    let context = project_of(vec![simple("a", Some("2026-03-30T22:10:00"))]).overlay_context(Some(
        &ImageMetadata {
            filter: Some("L".to_string()),
            ..ImageMetadata::default()
        },
    ));
    assert_eq!(context.filter.as_deref(), Some("L"));
}

#[test]
fn a_first_light_without_camera_or_telescope_takes_them_from_the_images_header() {
    let context = project_of(vec![simple("a", Some("2026-03-30T22:10:00"))]).overlay_context(Some(
        &ImageMetadata {
            header_cards: BTreeMap::from([
                ("INSTRUME".to_string(), "'Cam'".to_string()),
                ("TELESCOP".to_string(), "'Scope'".to_string()),
            ]),
            ..ImageMetadata::default()
        },
    ));
    assert_eq!(context.camera.as_deref(), Some("Cam"));
    assert_eq!(context.telescope.as_deref(), Some("Scope"));
}

#[test]
fn lights_without_a_date_leave_the_span_open_and_undated_ones_do_not_widen_it() {
    let undated = project_of(vec![simple("a", None), simple("b", None)]).overlay_context(None);
    assert!(undated.first_day.is_none() && undated.last_day.is_none());
    // The later night first, an undated light between: the span is 30 March to 2 April all the same.
    let mixed = project_of(vec![
        simple("a", Some("2026-04-02T01:00:00")),
        simple("b", None),
        simple("c", Some("2026-03-30T22:10:00")),
    ])
    .overlay_context(None);
    assert_eq!(mixed.first_day, day(2026, 3, 30));
    assert_eq!(mixed.last_day, day(2026, 4, 2));
}

#[test]
fn lights_without_an_exposure_time_leave_the_total_open() {
    let context = project_of(vec![light(
        "a",
        Some("2026-03-30T22:10:00"),
        None,
        None,
        &[],
    )])
    .overlay_context(None);
    assert_eq!(context.total_exposure, None);
}

// MARK: Presets of a project (SIDEREA-176)

fn preset(name: &str, text: &str) -> OverlayPreset {
    let block = OverlayBlock::new(
        OverlayPlacement::default(),
        OverlayContent::Text(OverlayText::with_text(text)),
    );
    OverlayPreset::new(
        name,
        Overlay::new(
            Some(OverlayBorder::all(OverlayColor::BLACK, 2.0)),
            vec![block],
        ),
    )
}

fn project_from(preset: Option<&OverlayPreset>) -> ProjectExportOverlay {
    ProjectExportOverlay {
        is_enabled: true,
        overlay: preset.map_or_else(Overlay::default, |preset| preset.overlay.clone()),
        preset_id: preset.map(|preset| preset.id),
    }
}

#[test]
fn the_chosen_preset_is_found_by_its_id() {
    let (a, b) = (preset("A", "© me"), preset("B", "© me"));
    let setting = project_from(Some(&b));
    let presets = [a.clone(), b.clone()];
    assert_eq!(
        setting.selected_preset(&presets).map(|found| found.id),
        Some(b.id)
    );
    let with_starter = [a, b, OverlayPresets::starter(OverlayLanguage::English)];
    assert_eq!(
        setting
            .selected_preset(&with_starter)
            .map(|found| found.name.as_str()),
        Some("B")
    );
}

#[test]
fn a_bundled_preset_is_found_too() {
    let setting = project_from(Some(&OverlayPresets::starter(OverlayLanguage::English)));
    let mut presets = OverlayPresets::bundled(OverlayLanguage::English);
    presets.push(preset("A", "© me"));
    assert_eq!(
        setting.selected_preset(&presets).map(|found| found.id),
        Some(OverlayPresets::STARTER_ID)
    );
}

#[test]
fn no_choice_and_a_deleted_preset_both_count_as_none() {
    let (gone, other) = (preset("Gone", "© me"), preset("Other", "© me"));
    assert!(
        project_from(None)
            .selected_preset(std::slice::from_ref(&other))
            .is_none()
    );
    assert!(
        project_from(Some(&gone))
            .selected_preset(&[other])
            .is_none()
    );
    assert!(project_from(Some(&gone)).selected_preset(&[]).is_none());
}

#[test]
fn an_unchanged_overlay_is_not_modified() {
    let a = preset("A", "© me");
    assert!(!project_from(Some(&a)).is_modified(Some(&a)));
}

#[test]
fn a_block_moved_or_a_text_edited_is_modified() {
    let a = preset("A", "© me");
    let mut moved = project_from(Some(&a));
    moved.overlay.blocks[0].placement.margin_x += 0.5;
    assert!(moved.is_modified(Some(&a)));

    let mut edited = project_from(Some(&a));
    let OverlayContent::Text(text) = &mut edited.overlay.blocks[0].content else {
        panic!("not text");
    };
    text.text = "© you".to_string();
    assert!(edited.is_modified(Some(&a)));

    let mut border = project_from(Some(&a));
    border.overlay.border = None;
    assert!(border.is_modified(Some(&a)));
}

#[test]
fn without_a_preset_nothing_is_modified() {
    let mut setting = project_from(None);
    setting.overlay.blocks = vec![OverlayBlock::new(
        OverlayPlacement::default(),
        OverlayContent::Text(OverlayText::with_text("x")),
    )];
    assert!(!setting.is_modified(None));
    // Looking the preset up first: a deleted preset gives none, so a project of a deleted preset is not modified either.
    let gone = preset("Gone", "© me");
    let mut orphan = project_from(Some(&gone));
    orphan.overlay.blocks = Vec::new();
    assert!(!orphan.is_modified(orphan.selected_preset(&[])));
}

#[test]
fn the_starter_set_up_in_another_language_is_not_modified() {
    let german = OverlayPresets::starter(OverlayLanguage::German);
    let english = OverlayPresets::starter(OverlayLanguage::English);
    let setting = project_from(Some(&german));
    assert!(!setting.is_modified(Some(&english)));
    let mut edited = setting;
    edited.overlay.border.as_mut().expect("a border").bottom += 1.0;
    assert!(edited.is_modified(Some(&english)));
}
