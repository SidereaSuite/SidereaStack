//! The bundle configuration against what it has to match (SIDEREA-251): the file types of the Swift app and the size of the window.

use serde_json::Value;
use stack_app_lib::window_fit::{BASE_MINIMUM, DEFAULT_SIZE};

fn config() -> Value {
    serde_json::from_str(include_str!("../tauri.conf.json")).unwrap()
}

#[test]
fn the_edit_project_and_the_session_keep_their_type_identifiers_and_extensions() {
    let config = config();
    let associations = config["bundle"]["fileAssociations"].as_array().unwrap();
    // The identifiers and extensions of the Swift app (tag v0.9.1, project.yml): documents saved by it keep opening.
    let exported: Vec<(&str, &str)> = associations
        .iter()
        .filter_map(|association| {
            let identifier = association["exportedType"]["identifier"].as_str()?;
            let extensions = association["ext"].as_array().unwrap();
            assert_eq!(extensions.len(), 1, "{identifier}");
            Some((identifier, extensions[0].as_str().unwrap()))
        })
        .collect();
    assert_eq!(
        exported,
        [
            ("de.kuhlmay.siderea.edit-project", "sidereaedit"),
            ("de.kuhlmay.siderea.session", "sidereasession")
        ]
    );
}

#[test]
fn both_types_are_packages() {
    let config = config();
    for association in config["bundle"]["fileAssociations"].as_array().unwrap() {
        if association["exportedType"].is_null() {
            continue;
        }
        assert_eq!(
            association["exportedType"]["conformsTo"],
            serde_json::json!(["com.apple.package"])
        );
    }
}

#[test]
fn images_are_offered_but_never_claimed_as_the_default_app() {
    let config = config();
    let images: Vec<&Value> = config["bundle"]["fileAssociations"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|association| association["exportedType"].is_null())
        .collect();
    let extensions: Vec<&str> = images
        .iter()
        .flat_map(|association| association["ext"].as_array().unwrap())
        .map(|extension| extension.as_str().unwrap())
        .collect();
    // What the app opens today (the portable readers: FITS and XISF).
    assert_eq!(extensions, ["fits", "fit", "fts", "xisf"]);
    for association in images {
        assert_eq!(association["rank"], "Alternate");
        assert_eq!(association["role"], "Viewer");
    }
}

#[test]
fn the_window_of_the_config_is_the_size_the_code_assumes() {
    let config = config();
    let window = &config["app"]["windows"][0];
    assert_eq!(window["width"].as_f64().unwrap(), DEFAULT_SIZE.0);
    assert_eq!(window["height"].as_f64().unwrap(), DEFAULT_SIZE.1);
    assert_eq!(window["minWidth"].as_f64().unwrap(), BASE_MINIMUM.0);
    assert_eq!(window["minHeight"].as_f64().unwrap(), BASE_MINIMUM.1);
}

#[test]
fn the_app_has_the_name_and_the_identifier_of_the_swift_app_it_replaced() {
    let config = config();
    assert_eq!(config["productName"], "Siderea Stack");
    assert_eq!(config["identifier"], "de.kuhlmay.siderea.stack");
    assert_eq!(config["app"]["windows"][0]["title"], "Siderea Stack");
}

#[test]
fn the_release_build_is_signed_with_the_icloud_entitlements_of_the_viewer_mirror() {
    let config = config();
    assert_eq!(
        config["bundle"]["macOS"]["entitlements"],
        "Entitlements.plist"
    );
    let entitlements = include_str!("../Entitlements.plist");
    for key in [
        "com.apple.developer.icloud-container-identifiers",
        "com.apple.developer.icloud-services",
        "com.apple.developer.ubiquity-container-identifiers",
        "<string>iCloud.de.kuhlmay.siderea</string>",
        "<string>75QWYYP7DB.de.kuhlmay.siderea.stack</string>",
    ] {
        assert!(entitlements.contains(key), "Entitlements.plist lacks {key}");
    }
}
