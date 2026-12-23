//! The settings file, the take-over of the Swift app's preferences and the state of the open project (SIDEREA-250). Everything runs on
//! temp folders and fixture preference files: the real preferences of the Swift app, Application Support and iCloud Drive are never read
//! or written.

use std::fs;
use std::path::{Path, PathBuf};

use plist::{Dictionary, Value as Plist};
use serde_json::json;
use stack_app_lib::app_state::{AppState, SavedWorkspace};
use stack_app_lib::documents::Documents;
use stack_app_lib::settings::{Appearance, Language, Settings, SettingsStore};
use stack_app_lib::swift_import;
use stack_core::ImageBuffer;
use stack_io::{FitsWriter, ImageWriter};
use stack_stacking::time::Zone;
use stack_stacking::{RecentProject, RecentProjects};

fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir()
        .join(format!("siderea-settings-{}", std::process::id()))
        .join(name);
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

// MARK: Settings file

#[test]
fn a_missing_or_broken_file_gives_the_defaults() {
    let config = folder("defaults");
    let store = SettingsStore::new(&config);
    assert_eq!(store.load(), Settings::default());
    fs::write(config.join("settings.json"), b"{ not json").unwrap();
    assert_eq!(store.load(), Settings::default());
    fs::write(config.join("settings.json"), b"[1, 2]").unwrap();
    assert_eq!(store.load(), Settings::default());
}

#[test]
fn the_defaults_are_those_of_the_swift_app() {
    let defaults = Settings::default();
    assert_eq!(defaults.appearance, Appearance::System);
    assert_eq!(defaults.text_size_percent, 100);
    assert!(!defaults.auto_stretch_on_open);
    assert!(defaults.link_channels_on_open);
    assert!(defaults.live_preview);
    assert_eq!(defaults.live_preview_max_dimension, 2048);
    assert!(defaults.histogram_log_scale);
    assert!(defaults.show_resource_usage);
    assert!(defaults.mirror_results);
    assert_eq!(defaults.mosaic_memory_gb, 2.4);
    assert_eq!(defaults.graxpert_path, None);
    assert_eq!(defaults.compute_threads, None, "all cores");
}

#[test]
fn settings_round_trip_through_the_file() {
    let config = folder("round-trip");
    let store = SettingsStore::new(&config);
    let settings = Settings {
        appearance: Appearance::RedLight,
        text_size_percent: 130,
        language: Language::De,
        auto_stretch_on_open: true,
        link_channels_on_open: false,
        live_preview: false,
        live_preview_max_dimension: 4096,
        histogram_log_scale: false,
        show_resource_usage: false,
        mirror_results: false,
        mosaic_memory_gb: 12.0,
        graxpert_path: Some("/Applications/GraXpert.app".to_owned()),
        graxpert_exchange_folder: Some("/tmp/exchange".to_owned()),
        master_library_folder: Some("/data/masters".to_owned()),
        compute_threads: Some(4),
        export_settings: Some(serde_json::json!({"format": "tiff16", "jpegQuality": 90})),
    };
    store.save(&settings).unwrap();
    assert_eq!(store.load(), settings);
    let text = fs::read_to_string(config.join("settings.json")).unwrap();
    assert!(text.contains("\"mosaicMemoryGB\""), "{text}");
    assert!(text.contains("\"appearance\": \"redlight\""), "{text}");
}

#[test]
fn a_wrong_value_falls_back_on_its_own_default_and_leaves_the_others() {
    let settings = Settings::from_json(&json!({
        "appearance": "neon",
        "textSizePercent": 117,
        "livePreviewMaxDimension": "big",
        "mosaicMemoryGB": 5,
        "autoStretchOnOpen": true,
        "graxpertPath": "   ",
        "language": "fr",
        "histogramLogScale": 1,
    }));
    assert_eq!(settings.appearance, Appearance::System);
    assert_eq!(settings.text_size_percent, 100);
    assert_eq!(settings.live_preview_max_dimension, 2048);
    assert_eq!(settings.mosaic_memory_gb, 2.4);
    assert!(settings.auto_stretch_on_open, "the one valid value is kept");
    assert_eq!(settings.graxpert_path, None);
    assert_eq!(settings.language, Language::System);
    assert!(
        settings.histogram_log_scale,
        "a value of the wrong kind is the default"
    );
}

#[test]
fn a_change_of_one_setting_keeps_the_others() {
    let config = folder("patch");
    let state = AppState::new(&config, &[config.join("missing.plist")]);
    state
        .set_settings(&json!({"textSizePercent": 130}))
        .unwrap();
    // The window sends only the key that changed.
    state.set_settings(&json!({"appearance": "light"})).unwrap();
    assert_eq!(state.settings().text_size_percent, 130);
    assert_eq!(state.settings().appearance, Appearance::Light);
}

#[test]
fn compute_threads_round_trip_and_a_wrong_count_means_all_cores() {
    let kept = Settings::from_json(&json!({"computeThreads": 4}));
    assert_eq!(kept.compute_threads, Some(4));
    assert_eq!(kept.to_json()["computeThreads"], json!(4));
    for wrong in [json!(0), json!(-2), json!(2.5), json!("4"), json!(null)] {
        assert_eq!(
            Settings::from_json(&json!({"computeThreads": wrong})).compute_threads,
            None,
            "{wrong}"
        );
    }
    assert_eq!(Settings::default().to_json()["computeThreads"], json!(null));
}

// MARK: Swift preferences

fn swift_preferences(folder: &Path, with_recents: bool) -> PathBuf {
    let mut dictionary = Dictionary::new();
    dictionary.insert("appearance".into(), Plist::String("dark".into()));
    dictionary.insert("textSizePercent".into(), Plist::Integer(115.into()));
    dictionary.insert("autoStretchOnOpen".into(), Plist::Boolean(true));
    dictionary.insert(
        "livePreviewMaxDimension".into(),
        Plist::Integer(4096.into()),
    );
    dictionary.insert("mosaicMemoryGB".into(), Plist::Real(8.0));
    dictionary.insert(
        "graxpertPath".into(),
        Plist::String("/Applications/GraXpert.app".into()),
    );
    dictionary.insert(
        "AppleLanguages".into(),
        Plist::Array(vec![Plist::String("de-DE".into())]),
    );
    if with_recents {
        let mut entry = RecentProject::new("/astro/M31", "M31");
        entry.bookmark = Some(vec![1, 2, 3]);
        entry.last_opened = Some(1_700_000_000);
        let recents = RecentProjects::new(vec![entry, RecentProject::new("/astro/M42", "M42")]);
        dictionary.insert(
            "recentProjects".into(),
            Plist::Data(recents.encoded().unwrap()),
        );
    }
    let path = folder.join("de.kuhlmay.siderea.stack.plist");
    Plist::Dictionary(dictionary).to_file_binary(&path).unwrap();
    path
}

#[test]
fn the_swift_preferences_become_settings_and_recent_projects_without_bookmarks() {
    let prefs = swift_preferences(&folder("swift-fixture"), true);
    let imported = swift_import::read(&prefs).expect("the fixture reads");
    assert_eq!(imported.settings.appearance, Appearance::Dark);
    assert_eq!(imported.settings.text_size_percent, 115);
    assert!(imported.settings.auto_stretch_on_open);
    assert_eq!(imported.settings.live_preview_max_dimension, 4096);
    assert_eq!(imported.settings.mosaic_memory_gb, 8.0);
    assert_eq!(imported.settings.language, Language::De);
    assert_eq!(
        imported.settings.graxpert_path.as_deref(),
        Some("/Applications/GraXpert.app")
    );
    let entries = imported.recents.entries();
    assert_eq!(entries.len(), 2);
    assert_eq!(
        (entries[0].path.as_str(), entries[0].name.as_str()),
        ("/astro/M31", "M31")
    );
    assert_eq!(entries[0].last_opened, Some(1_700_000_000));
    assert_eq!(
        entries[0].bookmark, None,
        "a bookmark of the sandboxed app is no use here"
    );
}

#[test]
fn the_swift_preferences_are_looked_for_in_the_container_first() {
    let paths = swift_import::candidate_paths(Path::new("/Users/someone"));
    // Compared as paths: on Windows the folders are joined with `\`.
    assert!(
        paths[0].starts_with(
            Path::new("/Users/someone/Library/Containers/de.kuhlmay.siderea.stack")
                .join("Data/Library/Preferences")
        )
    );
    assert!(paths[1].ends_with("Library/Preferences/de.kuhlmay.siderea.stack.plist"));
    assert!(swift_import::read(Path::new("/nonexistent/prefs.plist")).is_none());
}

#[test]
fn the_first_start_takes_the_swift_preferences_over_once_and_never_changes_them() {
    let swift = folder("swift-first");
    let prefs = swift_preferences(&swift, true);
    let before = fs::read(&prefs).unwrap();
    let config = folder("first-config");
    let state = AppState::new(&config, std::slice::from_ref(&prefs));
    assert_eq!(state.settings().appearance, Appearance::Dark);
    assert_eq!(state.recent_projects().len(), 2);
    assert!(
        SettingsStore::new(&config).exists(),
        "the take-over is saved"
    );
    assert_eq!(
        fs::read(&prefs).unwrap(),
        before,
        "the Swift file is only read"
    );

    // The person changes the settings; the next start does not take the Swift ones over again.
    state.set_settings(&json!({"appearance": "light"})).unwrap();
    fs::remove_file(config.join("settings.json")).unwrap();
    let again = AppState::new(&config, &[prefs]);
    assert_eq!(
        again.settings().appearance,
        Appearance::System,
        "the marker keeps the import from running twice"
    );
}

#[test]
fn a_start_without_swift_preferences_uses_the_defaults() {
    let config = folder("no-swift");
    let state = AppState::new(&config, &[config.join("missing.plist")]);
    assert_eq!(state.settings(), Settings::default());
    assert!(state.recent_projects().is_empty());
}

// MARK: Projects

fn image(path: &Path) {
    let image = ImageBuffer::new(8, 6, 1, vec![0.25; 48]).unwrap();
    FitsWriter.write(&image, path).unwrap();
}

#[test]
fn a_new_project_is_listed_as_recent_and_opens_again() {
    let config = folder("projects-config");
    let state = AppState::new(&config, &[]);
    let root = folder("projects");
    let project_folder = root.join("M31");
    let info = state.new_project(&project_folder, "M31 Andromeda").unwrap();
    assert_eq!(info.name, "M31 Andromeda");
    assert!(project_folder.join("project.siderea").is_file());
    assert_eq!(state.project().unwrap(), info);
    assert!(
        state.new_project(&project_folder, "Again").is_err(),
        "a folder that is a project is not made one again"
    );
    assert!(state.new_project(&root.join("Empty"), "  ").is_err());

    let recents = state.recent_projects();
    assert_eq!(recents.len(), 1);
    assert!(recents[0].available);
    assert!(recents[0].last_opened.is_some());

    // The list survives a restart; a project whose folder is gone is listed as not available.
    let restarted = AppState::new(&config, &[]);
    assert_eq!(restarted.recent_projects().len(), 1);
    fs::remove_dir_all(&project_folder).unwrap();
    assert!(!restarted.recent_projects()[0].available);
    restarted.forget_recent(&info.path);
    assert!(restarted.recent_projects().is_empty());
    assert!(AppState::new(&config, &[]).recent_projects().is_empty());
    assert!(restarted.open_project(&project_folder).is_err());
}

#[test]
fn the_windows_of_a_project_are_saved_in_its_folder_and_come_back() {
    let config = folder("workspace-config");
    let state = AppState::new(&config, &[]);
    let project_folder = folder("workspace").join("NGC7000");
    state.new_project(&project_folder, "NGC 7000").unwrap();
    let documents = Documents::new().unwrap();
    let file = project_folder.join("results").join("stack.fits");
    image(&file);
    documents.open(&file).unwrap();

    // Saved by the person: written.
    assert_eq!(
        state
            .save_workspace(&documents, false, &[], "frames")
            .unwrap(),
        SavedWorkspace::Written
    );
    let workspace = project_folder.join("workspace.sidereasession");
    assert!(workspace.is_dir());

    // A fresh app opens the project and gets the window back; a file inside the folder is stored relative to it.
    let again = AppState::new(&config, &[]);
    again.open_project(&project_folder).unwrap();
    let fresh = Documents::new().unwrap();
    let restored = again
        .restore_workspace(&fresh)
        .unwrap()
        .expect("a workspace");
    assert_eq!(restored.windows.len(), 1);
    assert!(restored.failures.is_empty(), "{:?}", restored.failures);
    assert!(
        restored.windows[0]
            .document
            .path
            .ends_with("results/stack.fits"),
        "{}",
        restored.windows[0].document.path
    );
}

#[test]
fn an_automatic_save_waits_for_the_restore_and_a_save_without_windows_removes_the_file() {
    let config = folder("policy-config");
    let state = AppState::new(&config, &[]);
    let project_folder = folder("policy").join("P");
    state.new_project(&project_folder, "P").unwrap();
    let documents = Documents::new().unwrap();
    let file = project_folder.join("a.fits");
    image(&file);
    documents.open(&file).unwrap();
    state
        .save_workspace(&documents, false, &[], "frames")
        .unwrap();

    // Opened again: the workspace file exists, so automatic saves are held back until the windows are back.
    let reopened = AppState::new(&config, &[]);
    reopened.open_project(&project_folder).unwrap();
    let empty = Documents::new().unwrap();
    assert_eq!(
        reopened
            .save_workspace(&empty, true, &[], "frames")
            .unwrap(),
        SavedWorkspace::Skipped
    );
    assert!(project_folder.join("workspace.sidereasession").exists());
    reopened.restore_workspace(&empty).unwrap();
    assert_eq!(
        reopened
            .save_workspace(&empty, true, &[], "frames")
            .unwrap(),
        SavedWorkspace::Written,
        "the restored window is there, so it is saved"
    );
    let none = Documents::new().unwrap();
    assert_eq!(
        reopened.save_workspace(&none, true, &[], "frames").unwrap(),
        SavedWorkspace::Removed
    );
    assert!(!project_folder.join("workspace.sidereasession").exists());
    assert_eq!(
        reopened.save_workspace(&none, false, &[], "stack").unwrap(),
        SavedWorkspace::Written,
        "another workflow step than the first is worth keeping"
    );
}

#[test]
fn a_new_project_names_the_zone_of_the_computer_and_opens_in_it() {
    let tokyo = Zone::from_identifier("Asia/Tokyo").unwrap();
    let state = AppState::new(&folder("zone-config"), &[]).with_time_zone(tokyo);
    let project_folder = folder("zone-projects").join("M31");
    state.new_project(&project_folder, "M31").unwrap();
    let manifest = fs::read_to_string(project_folder.join("project.siderea")).unwrap();
    assert!(manifest.contains("Asia/Tokyo"), "{manifest}");
}

#[test]
fn the_export_options_of_the_swift_app_are_taken_over_and_survive_the_settings_window() {
    let folder = folder("export-settings");
    let stored = serde_json::json!({
        "format": "png16", "stretch": "asDisplayed", "size": {"longEdge": {"_0": 1024}}, "jpegQuality": 90
    });
    let mut dictionary = Dictionary::new();
    dictionary.insert(
        "exportSettings".into(),
        Plist::Data(serde_json::to_vec(&stored).unwrap()),
    );
    let path = folder.join("de.kuhlmay.siderea.stack.plist");
    Plist::Dictionary(dictionary).to_file_binary(&path).unwrap();
    let imported = swift_import::read(&path).expect("preferences").settings;
    assert_eq!(imported.export_settings.as_ref(), Some(&stored));

    // Unreadable bytes mean "nothing stored".
    let mut broken = Dictionary::new();
    broken.insert("exportSettings".into(), Plist::Data(b"not json".to_vec()));
    let broken_path = folder.join("broken.plist");
    Plist::Dictionary(broken)
        .to_file_binary(&broken_path)
        .unwrap();
    assert_eq!(
        swift_import::read(&broken_path)
            .unwrap()
            .settings
            .export_settings,
        None
    );

    // The window that saves the other settings does not send the export options, and they stay.
    let config = folder.join("config");
    let state = AppState::new(&config, &[path]);
    assert_eq!(state.export_settings().as_ref(), Some(&stored));
    state
        .set_settings(&serde_json::json!({"appearance": "light"}))
        .unwrap();
    assert_eq!(state.export_settings().as_ref(), Some(&stored));
    let reopened = AppState::new(&config, &[]);
    assert_eq!(
        reopened.export_settings().as_ref(),
        Some(&stored),
        "saved in the settings file"
    );
}
