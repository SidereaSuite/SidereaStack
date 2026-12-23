//! Ported from `CanvasSessionFileTests` and `SessionRestoreOrderTests` (SwiftPM, SidereaSessionTests). The edit projects of the windows
//! are not part of this crate yet: the tests write a small marker file in their place, which stands for the package. The Swift tests
//! of `SessionRestoreOrder.nodes(of:)` (it reads edit projects) are left to SIDEREA-250.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use stack_core::ImageReference;
use stack_session::{
    CanvasDesktops, CanvasLayout, CanvasRect, CanvasSessionFile, CanvasSessionFileError,
    CanvasSessionWindow, CanvasWindow, SessionRestoreNode, ViewState, WindowState, restore_order,
};
use uuid::Uuid;

struct TempFolder(PathBuf);

impl TempFolder {
    /// A session folder that does not exist yet.
    fn new() -> TempFolder {
        TempFolder(std::env::temp_dir().join(format!(
            "CanvasSessionFileTests-{}.sidereasession",
            Uuid::new_v4()
        )))
    }

    fn create(&self) {
        fs::create_dir_all(&self.0).unwrap();
    }

    fn write_manifest(&self, json: &str) {
        self.create();
        fs::write(self.0.join("session.json"), json).unwrap();
    }

    fn manifest(&self) -> serde_json::Value {
        serde_json::from_slice(&fs::read(self.0.join("session.json")).unwrap()).unwrap()
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn entry(
    x: f64,
    state: WindowState,
    minimized: bool,
    title: Option<&str>,
    desktop: i64,
) -> CanvasSessionWindow {
    CanvasSessionWindow {
        window: CanvasWindow {
            id: Uuid::new_v4(),
            frame: CanvasRect::new(x, x + 1.0, 320.0, 240.0),
            state,
            is_minimized: minimized,
        },
        view: ViewState {
            magnification: 0.5 + x,
            is_fit: x == 0.0,
            center_x: 0.25,
            center_y: 0.75,
        },
        title: title.map(str::to_owned),
        desktop,
    }
}

fn plain(x: f64) -> CanvasSessionWindow {
    entry(x, WindowState::Normal, false, None, 0)
}

fn on_desktop(x: f64, desktop: i64) -> CanvasSessionWindow {
    entry(x, WindowState::Normal, false, None, desktop)
}

/// Writes a marker file for the window: index and title, standing for its edit project package.
fn write_marker(index: usize, window: &CanvasSessionWindow, folder: &Path) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    fs::write(
        folder.join("marker.txt"),
        format!("{index}:{}", window.title.clone().unwrap_or_default()),
    )
}

fn save(
    windows: &[CanvasSessionWindow],
    active_id: Option<Uuid>,
    desktop_count: i64,
    active_desktop: i64,
    names: &[&str],
    to: &Path,
) -> Result<(), CanvasSessionFileError> {
    let names: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
    CanvasSessionFile::write(
        windows,
        active_id,
        desktop_count,
        active_desktop,
        &names,
        None,
        to,
        write_marker,
    )
}

fn save_simple(windows: &[CanvasSessionWindow], active_id: Option<Uuid>, to: &Path) {
    save(windows, active_id, 1, 0, &[], to).unwrap();
}

fn not_a_session(result: Result<impl std::fmt::Debug, CanvasSessionFileError>) -> bool {
    matches!(result, Err(CanvasSessionFileError::NotASession))
}

#[test]
fn write_then_read_keeps_frames_states_views_titles_and_order() {
    let folder = TempFolder::new();
    let windows = [
        plain(0.0),
        entry(10.0, WindowState::RolledUp, true, None, 0),
        entry(20.0, WindowState::Maximized, false, Some("Stack 1"), 0),
    ];
    save_simple(&windows, Some(windows[2].window.id), &folder.0);

    let read = CanvasSessionFile::read(&folder.0).unwrap();
    assert_eq!(read.active_id, Some(windows[2].window.id));
    let read_windows: Vec<CanvasWindow> = read.placements.iter().map(|p| p.window).collect();
    let written_windows: Vec<CanvasWindow> = windows.iter().map(|w| w.window).collect();
    assert_eq!(read_windows, written_windows);
    let read_views: Vec<ViewState> = read.placements.iter().map(|p| p.view).collect();
    let written_views: Vec<ViewState> = windows.iter().map(|w| w.view).collect();
    assert_eq!(read_views, written_views);
    let titles: Vec<Option<String>> = read.placements.iter().map(|p| p.title.clone()).collect();
    assert_eq!(titles, vec![None, None, Some("Stack 1".to_owned())]);
    for (index, placement) in read.placements.iter().enumerate() {
        let marker = fs::read_to_string(placement.edit_project_path.join("marker.txt")).unwrap();
        assert_eq!(
            marker,
            format!(
                "{index}:{}",
                windows[index].title.clone().unwrap_or_default()
            )
        );
    }
}

#[test]
fn read_does_not_open_the_edit_projects() {
    let folder = TempFolder::new();
    save_simple(&[plain(0.0), plain(10.0)], None, &folder.0);
    let first = CanvasSessionFile::read(&folder.0).unwrap().placements[0]
        .edit_project_path
        .clone();
    fs::remove_dir_all(first).unwrap();

    let read = CanvasSessionFile::read(&folder.0).unwrap();
    assert_eq!(read.placements.len(), 2);
    assert!(!read.placements[0].edit_project_path.exists());
    assert!(read.placements[1].edit_project_path.exists());
    assert_eq!(read.active_id, None);
}

#[test]
fn frames_and_views_from_the_file_are_brought_into_a_usable_range() {
    let broken = CanvasWindow::new(
        Uuid::new_v4(),
        CanvasRect::new(f64::NAN, 1e300, f64::INFINITY, -5.0),
    );
    let window = CanvasSessionFile::sane_window(broken).frame;
    assert_eq!(
        window,
        CanvasRect::new(
            0.0,
            CanvasSessionFile::LARGEST_FRAME_VALUE,
            CanvasLayout::MINIMUM_WIDTH,
            CanvasLayout::MINIMUM_HEIGHT
        )
    );

    let fine = CanvasWindow::new(Uuid::new_v4(), CanvasRect::new(-20.0, 30.0, 640.0, 480.0));
    assert_eq!(CanvasSessionFile::sane_window(fine), fine);

    let view = CanvasSessionFile::sane_view(ViewState {
        magnification: -2.0,
        is_fit: false,
        center_x: f64::NAN,
        center_y: 7.0,
    });
    assert_eq!(
        view,
        ViewState {
            magnification: 1.0,
            is_fit: true,
            center_x: 0.5,
            center_y: 1.0
        }
    );
    let good = ViewState {
        magnification: 3.0,
        is_fit: false,
        center_x: 0.2,
        center_y: 0.9,
    };
    assert_eq!(CanvasSessionFile::sane_view(good), good);
}

#[test]
fn read_refuses_a_folder_without_a_manifest() {
    let folder = TempFolder::new();
    folder.create();
    assert!(not_a_session(CanvasSessionFile::read(&folder.0)));
}

#[test]
fn read_refuses_a_newer_version() {
    let folder = TempFolder::new();
    folder.write_manifest(r#"{"version": 2, "windows": []}"#);
    assert!(matches!(
        CanvasSessionFile::read(&folder.0),
        Err(CanvasSessionFileError::UnsupportedVersion(2))
    ));
}

#[test]
fn write_replaces_an_existing_session() {
    let folder = TempFolder::new();
    save_simple(&[plain(0.0), plain(1.0)], None, &folder.0);
    save_simple(&[plain(2.0)], None, &folder.0);

    assert_eq!(
        CanvasSessionFile::read(&folder.0).unwrap().placements.len(),
        1
    );
    let leftovers = fs::read_dir(folder.0.join("windows")).unwrap().count();
    assert_eq!(leftovers, 1);
}

#[test]
fn read_refuses_a_newer_version_with_another_shape() {
    let folder = TempFolder::new();
    folder.write_manifest(r#"{"version": 2, "windows": [{"x": 1}]}"#);
    assert!(matches!(
        CanvasSessionFile::read(&folder.0),
        Err(CanvasSessionFileError::UnsupportedVersion(2))
    ));
}

#[test]
fn read_refuses_broken_json() {
    let folder = TempFolder::new();
    folder.write_manifest("{ not json");
    assert!(not_a_session(CanvasSessionFile::read(&folder.0)));
}

#[test]
fn read_refuses_a_current_version_with_an_undecodable_body() {
    let folder = TempFolder::new();
    folder.write_manifest(r#"{"version": 1, "windows": [{"x": 1}]}"#);
    assert!(not_a_session(CanvasSessionFile::read(&folder.0)));
}

#[test]
fn read_refuses_a_manifest_without_a_version() {
    let folder = TempFolder::new();
    folder.write_manifest(r#"{"windows": []}"#);
    assert!(not_a_session(CanvasSessionFile::read(&folder.0)));
}

/// Fails for the window with this index, like an embedded window without its original in Swift.
fn failing_at(bad: usize) -> impl FnMut(usize, &CanvasSessionWindow, &Path) -> io::Result<()> {
    move |index, window, folder| {
        if index == bad {
            return Err(io::Error::other("no original"));
        }
        write_marker(index, window, folder)
    }
}

#[test]
fn failing_write_into_a_new_folder_removes_it() {
    let folder = TempFolder::new();
    let result = CanvasSessionFile::write(
        &[plain(0.0), plain(1.0)],
        None,
        1,
        0,
        &[],
        None,
        &folder.0,
        failing_at(1),
    );
    assert!(matches!(result, Err(CanvasSessionFileError::Io(_))));
    assert!(!folder.0.exists());
}

#[test]
fn failing_write_keeps_the_existing_session_readable() {
    let folder = TempFolder::new();
    let old = [plain(0.0), plain(1.0)];
    save_simple(&old, Some(old[1].window.id), &folder.0);

    let result = CanvasSessionFile::write(
        &[plain(2.0), plain(3.0)],
        None,
        1,
        0,
        &[],
        None,
        &folder.0,
        failing_at(1),
    );
    assert!(result.is_err());

    let read = CanvasSessionFile::read(&folder.0).unwrap();
    assert_eq!(read.active_id, Some(old[1].window.id));
    let read_windows: Vec<CanvasWindow> = read.placements.iter().map(|p| p.window).collect();
    assert_eq!(
        read_windows,
        old.iter().map(|w| w.window).collect::<Vec<_>>()
    );
    for placement in &read.placements {
        assert!(placement.edit_project_path.join("marker.txt").exists());
    }
    // The half-written new windows are gone again.
    assert_eq!(fs::read_dir(folder.0.join("windows")).unwrap().count(), 2);
}

#[test]
fn write_then_read_keeps_desktops_empty_ones_and_the_shown_one() {
    let folder = TempFolder::new();
    let windows = [on_desktop(0.0, 0), on_desktop(10.0, 2), on_desktop(20.0, 2)];
    // Desktop 1 and desktop 3 are empty; desktop 2 is shown.
    save(&windows, Some(windows[2].window.id), 4, 2, &[], &folder.0).unwrap();

    let read = CanvasSessionFile::read(&folder.0).unwrap();
    assert_eq!(read.desktop_count, 4);
    assert_eq!(read.active_desktop, 2);
    assert_eq!(read.active_id, Some(windows[2].window.id));
    assert_eq!(
        read.placements
            .iter()
            .map(|p| p.desktop)
            .collect::<Vec<_>>(),
        vec![0, 2, 2]
    );
    assert_eq!(
        read.placements.iter().map(|p| p.window).collect::<Vec<_>>(),
        windows.iter().map(|w| w.window).collect::<Vec<_>>()
    );
}

#[test]
fn read_takes_a_session_without_desktops_as_one_desktop() {
    let folder = TempFolder::new();
    let id = Uuid::new_v4().to_string().to_uppercase();
    folder.write_manifest(&format!(
        r#"{{"version": 1, "activeID": "{id}", "windows": [
          {{"window": {{"id": "{id}", "frame": {{"x": 1, "y": 2, "width": 300, "height": 200}}, "state": "normal", "isMinimized": false}},
           "view": {{"magnification": 1, "isFit": true, "centerX": 0.5, "centerY": 0.5}}, "folder": "windows/a.sidereaedit"}}
        ]}}"#
    ));

    let read = CanvasSessionFile::read(&folder.0).unwrap();
    assert_eq!(read.desktop_count, 1);
    assert_eq!(read.active_desktop, 0);
    assert_eq!(
        read.placements
            .iter()
            .map(|p| p.desktop)
            .collect::<Vec<_>>(),
        vec![0]
    );
    assert_eq!(read.desktop_names, vec![String::new()]);
}

#[test]
fn read_takes_desktop_names_from_a_hand_written_manifest() {
    let folder = TempFolder::new();
    let id = Uuid::new_v4().to_string().to_uppercase();
    folder.write_manifest(&format!(
        r#"{{"version": 1, "activeID": "{id}", "desktopCount": 3, "activeDesktop": 1, "desktopNames": ["Stacking", "", "Farbe"], "windows": [
          {{"window": {{"id": "{id}", "frame": {{"x": 1, "y": 2, "width": 300, "height": 200}}, "state": "normal", "isMinimized": false}},
           "view": {{"magnification": 1, "isFit": true, "centerX": 0.5, "centerY": 0.5}}, "folder": "windows/a.sidereaedit", "desktop": 1}}
        ]}}"#
    ));

    let read = CanvasSessionFile::read(&folder.0).unwrap();
    assert_eq!(read.desktop_count, 3);
    assert_eq!(read.desktop_names, vec!["Stacking", "", "Farbe"]);
}

#[test]
fn write_leaves_out_the_desktop_names_key_when_no_desktop_has_a_name() {
    let folder = TempFolder::new();
    let windows = [on_desktop(0.0, 1)];

    save(&windows, None, 2, 0, &["", ""], &folder.0).unwrap();
    let unnamed = folder.manifest();
    assert_eq!(unnamed["version"], 1);
    assert!(unnamed.get("desktopNames").is_none());

    save(&windows, None, 2, 0, &["Stacking", ""], &folder.0).unwrap();
    let named = folder.manifest();
    assert_eq!(named["version"], 1);
    assert_eq!(named["desktopNames"], serde_json::json!(["Stacking", ""]));
}

#[test]
fn read_clamps_bad_desktop_numbers() {
    let folder = TempFolder::new();
    let windows = [
        on_desktop(0.0, 1),
        on_desktop(10.0, 50),
        on_desktop(20.0, -3),
    ];
    // The count is too small for desktop 1 and the shown desktop is out of range.
    save(&windows, None, 0, 99, &[], &folder.0).unwrap();
    let read = CanvasSessionFile::read(&folder.0).unwrap();
    assert_eq!(
        read.placements
            .iter()
            .map(|p| p.desktop)
            .collect::<Vec<_>>(),
        vec![1, CanvasDesktops::MAXIMUM_COUNT - 1, 0]
    );
    assert_eq!(read.desktop_count, CanvasDesktops::MAXIMUM_COUNT);
    assert_eq!(read.active_desktop, CanvasDesktops::MAXIMUM_COUNT - 1);
}

#[test]
fn read_caps_an_oversized_desktop_count_and_raises_a_negative_shown_desktop() {
    let folder = TempFolder::new();
    let windows = [on_desktop(0.0, 0), on_desktop(10.0, 1)];
    // The windows need two desktops, so only the cap on the count and the floor on the shown desktop can act here.
    save(&windows, None, 20, -5, &[], &folder.0).unwrap();
    let read = CanvasSessionFile::read(&folder.0).unwrap();
    assert_eq!(read.desktop_count, CanvasDesktops::MAXIMUM_COUNT);
    assert_eq!(read.active_desktop, 0);
    assert_eq!(
        read.placements
            .iter()
            .map(|p| p.desktop)
            .collect::<Vec<_>>(),
        vec![0, 1]
    );
}

#[test]
fn read_gives_a_session_without_windows_at_least_one_desktop() {
    let folder = TempFolder::new();
    for count in [0, -2] {
        save(&[], None, count, 0, &[], &folder.0).unwrap();
        let read = CanvasSessionFile::read(&folder.0).unwrap();
        assert_eq!(read.desktop_count, 1);
        assert_eq!(read.active_desktop, 0);
        assert_eq!(read.desktop_names, vec![String::new()]);
    }
}

#[test]
fn read_raises_the_desktop_count_to_what_the_windows_need() {
    let folder = TempFolder::new();
    save(&[on_desktop(0.0, 2)], None, 1, 0, &[], &folder.0).unwrap();
    let read = CanvasSessionFile::read(&folder.0).unwrap();
    assert_eq!(read.desktop_count, 3);
    assert_eq!(
        read.placements
            .iter()
            .map(|p| p.desktop)
            .collect::<Vec<_>>(),
        vec![2]
    );
    assert_eq!(read.active_desktop, 0);
}

#[test]
fn write_then_read_keeps_desktop_names() {
    let folder = TempFolder::new();
    save(
        &[on_desktop(0.0, 1)],
        None,
        3,
        1,
        &["Stacking", "", "Farbe & Stretch"],
        &folder.0,
    )
    .unwrap();
    let read = CanvasSessionFile::read(&folder.0).unwrap();
    assert_eq!(read.desktop_names, vec!["Stacking", "", "Farbe & Stretch"]);
}

#[test]
fn read_fits_the_names_to_the_desktop_count() {
    let folder = TempFolder::new();
    // Too few names for three desktops.
    save(&[on_desktop(0.0, 2)], None, 3, 0, &["A"], &folder.0).unwrap();
    assert_eq!(
        CanvasSessionFile::read(&folder.0).unwrap().desktop_names,
        vec!["A", "", ""]
    );
    // More names than desktops.
    save(&[on_desktop(0.0, 0)], None, 1, 0, &["A", "B"], &folder.0).unwrap();
    assert_eq!(
        CanvasSessionFile::read(&folder.0).unwrap().desktop_names,
        vec!["A"]
    );
}

#[test]
fn read_gives_a_session_without_names_unnamed_desktops() {
    let folder = TempFolder::new();
    save(&[on_desktop(0.0, 1)], None, 2, 0, &[], &folder.0).unwrap();
    assert_eq!(
        CanvasSessionFile::read(&folder.0).unwrap().desktop_names,
        vec!["", ""]
    );
}

#[test]
fn read_skips_windows_whose_folder_would_leave_the_session() {
    let folder = TempFolder::new();
    let id = Uuid::new_v4().to_string().to_uppercase();
    let window = |name: &str| {
        format!(
            r#"{{"window": {{"id": "{id}", "frame": {{"x": 1, "y": 2, "width": 300, "height": 200}}, "state": "normal", "isMinimized": false}},
             "view": {{"magnification": 1, "isFit": true, "centerX": 0.5, "centerY": 0.5}}, "folder": "{name}"}}"#
        )
    };
    let names = [
        "../outside.sidereaedit",
        "/etc/passwd",
        "windows//a",
        "windows/./a",
        "windows\\\\a",
        "C:/x",
        "windows/ok.sidereaedit",
    ];
    let windows: Vec<String> = names.iter().map(|name| window(name)).collect();
    folder.write_manifest(&format!(
        r#"{{"version": 1, "windows": [{}]}}"#,
        windows.join(",")
    ));

    let read = CanvasSessionFile::read(&folder.0).unwrap();
    assert_eq!(read.placements.len(), 1);
    assert_eq!(
        read.placements[0].edit_project_path,
        folder.0.join("windows/ok.sidereaedit")
    );
}

#[test]
fn the_workflow_step_of_a_workspace_is_kept_as_text() {
    let folder = TempFolder::new();
    let names: Vec<String> = Vec::new();
    CanvasSessionFile::write(
        &[plain(0.0)],
        None,
        1,
        0,
        &names,
        Some("stretch"),
        &folder.0,
        write_marker,
    )
    .unwrap();
    assert_eq!(
        CanvasSessionFile::read(&folder.0)
            .unwrap()
            .active_step
            .as_deref(),
        Some("stretch")
    );
    save_simple(&[plain(0.0)], None, &folder.0);
    assert_eq!(
        CanvasSessionFile::read(&folder.0).unwrap().active_step,
        None
    );
}

#[test]
fn view_state_of_the_visible_part_is_relative_to_the_image_size() {
    let view = ViewState::of_visible_part(500.0, 250.0, 1000.0, 1000.0, 2.0, false);
    assert_eq!(
        view,
        ViewState {
            magnification: 2.0,
            is_fit: false,
            center_x: 0.5,
            center_y: 0.25
        }
    );
    assert_eq!(view.center_point(2000.0, 400.0), (1000.0, 100.0));
    // Outside the image and without a size.
    let clamped = ViewState::of_visible_part(-5.0, 5000.0, 1000.0, 1000.0, 1.0, true);
    assert_eq!((clamped.center_x, clamped.center_y), (0.0, 1.0));
    let empty = ViewState::of_visible_part(5.0, 5.0, 0.0, 0.0, 1.0, true);
    assert_eq!((empty.center_x, empty.center_y), (0.5, 0.5));
}

// MARK: SessionRestoreOrderTests

fn node(title: &str, path: Option<&str>, uses: &[ImageReference]) -> SessionRestoreNode {
    SessionRestoreNode {
        title: Some(title.to_owned()),
        path: path.map(str::to_owned),
        references: uses.to_vec(),
    }
}

fn reference(title: &str, path: Option<&str>) -> ImageReference {
    ImageReference {
        title: title.to_owned(),
        path: path.map(str::to_owned),
    }
}

#[test]
fn independent_windows_keep_their_saved_order() {
    let nodes = [
        node("A", None, &[]),
        node("B", None, &[]),
        node("C", None, &[]),
    ];
    assert_eq!(restore_order(&nodes), vec![0, 1, 2]);
}

#[test]
fn a_window_comes_after_the_window_its_edit_project_points_at() {
    // The combined image was saved first (further back), the image it combines with later.
    let nodes = [
        node(
            "Combined",
            None,
            &[reference("Stack CL", Some("/results/cl.fits"))],
        ),
        node("Other", None, &[]),
        node("Stack CL", Some("/results/cl.fits"), &[]),
    ];
    assert_eq!(restore_order(&nodes), vec![1, 2, 0]);
}

#[test]
fn a_chain_is_ordered_by_dependency_and_otherwise_by_saved_order() {
    let nodes = [
        node("C", None, &[reference("B", None)]),
        node("B", None, &[reference("A", None)]),
        node("A", None, &[]),
        node("Free", None, &[]),
    ];
    assert_eq!(restore_order(&nodes), vec![2, 1, 0, 3]);
}

#[test]
fn cycles_and_self_references_fall_back_to_the_saved_order() {
    let cycle = [
        node("A", None, &[reference("B", None)]),
        node("B", None, &[reference("A", None)]),
    ];
    let self_reference = [
        node("A", None, &[reference("A", None)]),
        node("B", None, &[]),
    ];
    assert_eq!(restore_order(&cycle), vec![0, 1]);
    assert_eq!(restore_order(&self_reference), vec![0, 1]);
}

#[test]
fn unresolvable_and_ambiguous_references_do_not_move_anything() {
    let nodes = [
        node(
            "Combined",
            None,
            &[reference("Gone", None), reference("Twin", None)],
        ),
        node("Twin", None, &[]),
        node("Twin", None, &[]),
    ];
    assert_eq!(restore_order(&nodes), vec![0, 1, 2]);
}

#[test]
fn the_path_decides_before_the_title() {
    // Two images called alike, told apart by their files: the reference names the second one.
    let nodes = [
        node("Combined", None, &[reference("Twin", Some("/b.fits"))]),
        node("Twin", Some("/a.fits"), &[]),
        node("Twin", Some("/b.fits"), &[]),
    ];
    assert_eq!(restore_order(&nodes), vec![1, 2, 0]);
}
