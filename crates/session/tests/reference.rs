//! Cross-check with the Swift code (SIDEREA-248): the window layout, the desktops, the restore order and the session file give the same
//! views as the reference cases `session.canvas.*` (`CanvasSessionCases.swift`, where the views are documented). The steps of the scenarios
//! are written down twice, here and in Swift, and must stay in step.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use stack_core::ImageReference;
use stack_reference::{Case, Preset, ReferenceSet, ToleranceClass, compare_values};
use stack_session::{
    CanvasDesktops, CanvasLayout, CanvasRect, CanvasSessionContents, CanvasSessionFile,
    CanvasSessionFileError, CanvasSessionWindow, CanvasWindow, SessionRestoreNode, ViewState,
    WindowDisposal, WindowState, restore_order,
};
use uuid::Uuid;

const CANVAS: CanvasRect = CanvasRect {
    x: 0.0,
    y: 0.0,
    width: 1000.0,
    height: 700.0,
};

fn id(number: u128) -> Uuid {
    Uuid::from_u128(number)
}

fn case(name: &str) -> Case {
    ReferenceSet::small()
        .expect("the committed reference set opens")
        .case(name)
        .unwrap_or_else(|error| panic!("{error}"))
}

fn rect_view(rect: CanvasRect) -> Value {
    json!({"x": rect.x, "y": rect.y, "width": rect.width, "height": rect.height})
}

fn window_view(window: &CanvasWindow) -> Value {
    json!({
        "id": window.id.as_u128() as u64,
        "frame": rect_view(window.frame),
        "state": serde_json::to_value(window.state).unwrap(),
        "isMinimized": window.is_minimized,
    })
}

fn layout_view(layout: &CanvasLayout) -> Value {
    json!({
        "windows": layout.windows().iter().map(window_view).collect::<Vec<_>>(),
        "activeID": layout.active_id().map(|id| id.as_u128() as u64),
    })
}

fn view_state_view(view: &ViewState) -> Value {
    json!({
        "magnification": view.magnification,
        "isFit": view.is_fit,
        "centerX": view.center_x,
        "centerY": view.center_y,
    })
}

fn scenario_layout(count: u128) -> CanvasLayout {
    let mut layout = CanvasLayout::new();
    for index in 1..=count {
        let offset = 10.0 * index as f64;
        layout.add(CanvasWindow::new(
            id(index),
            CanvasRect::new(offset, offset, 300.0, 200.0),
        ));
    }
    if count >= 3 {
        layout.minimize(id(3));
    }
    layout
}

fn keep_inside_scenario() -> Value {
    let frames = [
        (-300.0, -50.0, 400.0, 300.0),
        (900.0, 650.0, 300.0, 200.0),
        (50.0, 60.0, 2000.0, 1500.0),
        (0.0, 0.0, 100.0, 50.0),
        (480.0, 380.0, 220.0, 130.0),
    ];
    let canvases = [
        CanvasRect::new(0.0, 0.0, 500.0, 400.0),
        CanvasRect::new(100.0, 50.0, 500.0, 400.0),
        CanvasRect::new(0.0, 0.0, 150.0, 100.0),
        CANVAS,
    ];
    Value::Array(
        canvases
            .iter()
            .map(|target| {
                let mut layout = CanvasLayout::new();
                for (index, frame) in frames.iter().enumerate() {
                    let mut window = CanvasWindow::new(
                        id(index as u128 + 1),
                        CanvasRect::new(frame.0, frame.1, frame.2, frame.3),
                    );
                    if index == 1 {
                        window.is_minimized = true;
                    }
                    if index == 2 {
                        window.state = WindowState::Maximized;
                    }
                    if index == 3 {
                        window.state = WindowState::RolledUp;
                    }
                    layout.add(window);
                }
                layout.keep_inside(*target);
                json!({"canvas": rect_view(*target), "layout": layout_view(&layout)})
            })
            .collect(),
    )
}

fn placement_scenario() -> Value {
    let canvases = [
        CANVAS,
        CanvasRect::new(0.0, 0.0, 300.0, 200.0),
        CanvasRect::new(40.0, 30.0, 1600.0, 900.0),
    ];
    let images = [
        (4000, 3000),
        (6000, 4000),
        (100, 100),
        (24000, 100),
        (1920, 1080),
        (1, 1),
        (0, 500),
    ];
    let existing = [0, 1, 2, 3, 8, 9, 20];
    let mut result = Vec::new();
    for target in canvases {
        for (index, image) in images.iter().enumerate() {
            let frame = CanvasLayout::placement(image.0, image.1, existing[index], target);
            result.push(json!({
                "image": [image.0, image.1],
                "existing": existing[index],
                "canvas": rect_view(target),
                "frame": rect_view(frame),
            }));
        }
    }
    Value::Array(result)
}

fn operations_scenario() -> Value {
    let mut layout = CanvasLayout::new();
    let mut steps = Vec::new();
    fn record(
        steps: &mut Vec<Value>,
        layout: &CanvasLayout,
        text: &str,
        display: Option<CanvasRect>,
    ) {
        steps.push(json!({
            "step": text,
            "layout": layout_view(layout),
            "display": display.map(rect_view),
        }));
    }
    fn display_of(layout: &CanvasLayout, number: u128) -> Option<CanvasRect> {
        layout
            .window(id(number))
            .map(|window| CanvasLayout::display_frame(window, CANVAS))
    }
    for index in 1..=4u128 {
        let offset = 10.0 * index as f64;
        layout.add(CanvasWindow::new(
            id(index),
            CanvasRect::new(offset, offset, 300.0, 200.0),
        ));
    }
    record(&mut steps, &layout, "add 4", None);
    layout.activate(id(2));
    record(&mut steps, &layout, "activate 2", None);
    layout.minimize(id(4));
    record(&mut steps, &layout, "minimize 4", None);
    layout.restore(id(4));
    record(&mut steps, &layout, "restore 4", None);
    layout.move_to(id(1), 5000.0, -400.0, CANVAS);
    record(&mut steps, &layout, "move 1 to 5000,-400", None);
    layout.nudge(id(2), -90.0, 30.0, CANVAS);
    record(&mut steps, &layout, "nudge 2 by -90,30", None);
    layout.resize_by(id(2), 5000.0, -5000.0, CANVAS);
    record(&mut steps, &layout, "resize 2 by 5000,-5000", None);
    layout.resize_to(id(3), 640.5, 33.0);
    record(&mut steps, &layout, "resize 3 to 640.5,33", None);
    layout.toggle_maximize(id(3));
    let display = display_of(&layout, 3);
    record(&mut steps, &layout, "maximize 3", display);
    layout.toggle_roll_up(id(1));
    let display = display_of(&layout, 1);
    record(&mut steps, &layout, "roll up 1", display);
    layout.toggle_roll_up(id(3));
    let display = display_of(&layout, 3);
    record(&mut steps, &layout, "roll up 3", display);
    layout.activate_next();
    record(&mut steps, &layout, "activate next", None);
    layout.activate_previous();
    layout.activate_previous();
    record(&mut steps, &layout, "activate previous twice", None);
    layout.reorder(&[id(4), id(9), id(1)]);
    record(&mut steps, &layout, "reorder 4, 9, 1", None);
    let taken = layout.take(id(2));
    record(
        &mut steps,
        &layout,
        &format!(
            "take 2 ({})",
            if taken.is_none() { "none" } else { "found" }
        ),
        None,
    );
    layout.place(taken.expect("window 2 is there"), CANVAS);
    record(&mut steps, &layout, "place 2", None);
    layout.close(id(2));
    record(&mut steps, &layout, "close 2", None);
    Value::Array(steps)
}

fn ids_view(ids: &[Uuid]) -> Value {
    json!(ids.iter().map(|id| id.as_u128() as u64).collect::<Vec<_>>())
}

fn desktops_scenario() -> Value {
    let mut desktops = CanvasDesktops::new();
    let mut steps = Vec::new();
    fn record(steps: &mut Vec<Value>, desktops: &CanvasDesktops, text: &str, result: Value) {
        let count = desktops.desktops().len();
        steps.push(json!({
            "step": text,
            "state": {
                "activeIndex": desktops.active_index(),
                "names": desktops.names(),
                "titles": (0..count).map(|index| desktops.title(index)).collect::<Vec<_>>(),
                "labels": (0..count).map(|index| desktops.label(index)).collect::<Vec<_>>(),
                "desktops": desktops.desktops().iter().map(layout_view).collect::<Vec<_>>(),
            },
            "result": result,
        }));
    }
    desktops.update_active(|layout| {
        for index in 1..=3u128 {
            let offset = 10.0 * index as f64;
            layout.add(CanvasWindow::new(
                id(index),
                CanvasRect::new(offset, offset, 300.0, 200.0),
            ));
        }
    });
    record(&mut steps, &desktops, "add 3 windows", Value::Null);
    let added = desktops.add(true);
    record(&mut steps, &desktops, "add desktop", json!(added));
    desktops.move_window(id(1), 1, CANVAS);
    record(&mut steps, &desktops, "move 1 to desktop 1", Value::Null);
    desktops.update_active(|layout| {
        let mut window = CanvasWindow::new(id(4), CanvasRect::new(0.0, 0.0, 500.0, 400.0));
        window.state = WindowState::Maximized;
        layout.add(window);
    });
    record(
        &mut steps,
        &desktops,
        "add 4 to the shown desktop",
        Value::Null,
    );
    let created = desktops.move_window_to_new_desktop(id(2), CANVAS);
    record(
        &mut steps,
        &desktops,
        "move 2 to a new desktop",
        json!(created),
    );
    desktops.rename(0, "  Lights\nand\tdarks ");
    desktops.rename(1, &"é".repeat(50));
    desktops.rename(2, "Finish");
    record(&mut steps, &desktops, "rename", Value::Null);
    desktops.select(2);
    record(&mut steps, &desktops, "select 2", Value::Null);
    desktops.select(7);
    record(
        &mut steps,
        &desktops,
        "select 7 (does not exist)",
        Value::Null,
    );
    let target = desktops.default_removal_target(0);
    record(
        &mut steps,
        &desktops,
        "default removal target of 0",
        json!(target),
    );
    let none = desktops.remove(9, WindowDisposal::Discard, CANVAS);
    record(
        &mut steps,
        &desktops,
        "remove 9 (does not exist)",
        ids_view(&none),
    );
    let refused = desktops.remove(0, WindowDisposal::Move(0), CANVAS);
    record(
        &mut steps,
        &desktops,
        "remove 0 onto itself",
        ids_view(&refused),
    );
    let moved = desktops.remove(0, WindowDisposal::Move(2), CANVAS);
    record(
        &mut steps,
        &desktops,
        "remove 0, windows to 2",
        ids_view(&moved),
    );
    let discarded = desktops.remove(0, WindowDisposal::Discard, CANVAS);
    record(
        &mut steps,
        &desktops,
        "remove 0, discard",
        ids_view(&discarded),
    );
    for _ in 0..10 {
        desktops.add(false);
    }
    record(
        &mut steps,
        &desktops,
        "add desktops up to the limit",
        Value::Null,
    );
    Value::Array(steps)
}

/// The view of a session folder as `sessionView(of:)` in `CanvasSessionCases.swift` writes it.
fn session_view(contents: &CanvasSessionContents) -> Value {
    let placements: Vec<Value> = contents
        .placements
        .iter()
        .map(|placement| {
            let components: Vec<_> = placement.edit_project_path.components().collect();
            let name = components[components.len() - 1]
                .as_os_str()
                .to_string_lossy();
            let parent = components[components.len() - 2]
                .as_os_str()
                .to_string_lossy();
            let generation = name.rfind('-').map_or(&*name, |position| &name[position..]);
            json!({
                "id": placement.window.id.as_u128() as u64,
                "frame": rect_view(placement.window.frame),
                "state": serde_json::to_value(placement.window.state).unwrap(),
                "isMinimized": placement.window.is_minimized,
                "view": view_state_view(&placement.view),
                "title": placement.title,
                "folder": format!("{parent}/G{generation}"),
                "desktop": placement.desktop,
            })
        })
        .collect();
    json!({
        "placements": placements,
        "activeID": contents.active_id.map(|id| id.as_u128() as u64),
        "desktopCount": contents.desktop_count,
        "activeDesktop": contents.active_desktop,
        "desktopNames": contents.desktop_names,
        "activeStep": contents.active_step,
    })
}

fn assert_same(case: &Case, actual: &Value) {
    case.assert_values(actual);
}

fn small_root() -> PathBuf {
    Preset::Small.dir()
}

// MARK: Layout

#[test]
fn layout_matches_swift() {
    let case = case("session.canvas.layout");
    let canvas = &case.parameters["canvas"];
    assert!(
        compare_values(
            "canvas",
            &rect_view(CANVAS),
            canvas,
            ToleranceClass::Exact.tolerance()
        )
        .is_ok(),
        "the canvas of the case"
    );
    let mut values = serde_json::Map::new();
    for count in [1, 2, 3, 5, 7, 9] {
        let mut layout = scenario_layout(count);
        layout.tile(CANVAS);
        values.insert(format!("tile.{count}"), layout_view(&layout));
    }
    for count in [1, 3, 8, 9, 12] {
        let mut layout = scenario_layout(count);
        layout.cascade(CANVAS);
        values.insert(format!("cascade.{count}"), layout_view(&layout));
    }
    values.insert("keepInside".to_owned(), keep_inside_scenario());
    values.insert("placement".to_owned(), placement_scenario());
    values.insert("operations".to_owned(), operations_scenario());
    assert_same(&case, &Value::Object(values));
}

#[test]
fn desktops_match_swift() {
    let case = case("session.canvas.desktops");
    assert_same(&case, &json!({"steps": desktops_scenario()}));
}

#[test]
fn restore_order_matches_swift() {
    let case = case("session.canvas.restore-order");
    let orders: Vec<Value> = case.parameters["scenarios"]
        .as_array()
        .expect("scenarios")
        .iter()
        .map(|scenario| {
            let nodes: Vec<SessionRestoreNode> = scenario
                .as_array()
                .expect("nodes")
                .iter()
                .map(|node| SessionRestoreNode {
                    title: node["title"].as_str().map(str::to_owned),
                    path: node["path"].as_str().map(str::to_owned),
                    references: node["references"]
                        .as_array()
                        .expect("references")
                        .iter()
                        .map(|reference| ImageReference {
                            title: reference["title"].as_str().expect("title").to_owned(),
                            path: reference["path"].as_str().map(str::to_owned),
                        })
                        .collect(),
                })
                .collect();
            json!(restore_order(&nodes))
        })
        .collect();
    assert_same(&case, &json!({"orders": orders}));
}

// MARK: Session file

#[test]
fn a_session_written_by_swift_reads_the_same() {
    let case = case("session.canvas.session-file");
    let folder = small_root().join(case.parameters["folder"].as_str().expect("folder"));
    let contents = CanvasSessionFile::read(&folder).expect("the session reads");
    assert_same(&case, &json!({"session": session_view(&contents)}));
}

#[test]
fn hand_written_sessions_read_the_same_and_damaged_ones_fail_the_same() {
    let case = case("session.canvas.session-file-edge");
    let base = small_root().join(case.parameters["folder"].as_str().expect("folder"));
    let read = |name: &str| CanvasSessionFile::read(&base.join(format!("{name}.sidereasession")));
    let mut errors = serde_json::Map::new();
    for name in ["newer", "broken"] {
        errors.insert(name.to_owned(), json!(error_text(read(name))));
    }
    let empty = std::env::temp_dir().join(format!(
        "CanvasSessionEmpty-{}.sidereasession",
        Uuid::new_v4()
    ));
    fs::create_dir_all(&empty).unwrap();
    errors.insert(
        "empty".to_owned(),
        json!(error_text(CanvasSessionFile::read(&empty))),
    );
    let _ = fs::remove_dir_all(&empty);
    let actual = json!({
        "legacy": session_view(&read("legacy").expect("legacy reads")),
        "hostile": session_view(&read("hostile").expect("hostile reads")),
        "errors": errors,
    });
    assert_same(&case, &actual);
}

fn error_text(result: Result<CanvasSessionContents, CanvasSessionFileError>) -> String {
    match result {
        Ok(_) => "read".to_owned(),
        Err(CanvasSessionFileError::NotASession) => "notASession".to_owned(),
        Err(CanvasSessionFileError::UnsupportedVersion(version)) => {
            format!("unsupportedVersion {version}")
        }
        Err(CanvasSessionFileError::Io(error)) => format!("io {error}"),
    }
}

// MARK: The other direction

fn export_windows() -> Vec<CanvasSessionWindow> {
    let entry = |number: u128,
                 frame: CanvasRect,
                 state: WindowState,
                 minimized: bool,
                 title: Option<&str>,
                 desktop: i64| {
        let mut window = CanvasWindow::new(id(number), frame);
        window.state = state;
        window.is_minimized = minimized;
        CanvasSessionWindow {
            window,
            view: ViewState {
                magnification: 0.25 * number as f64,
                is_fit: number == 1,
                center_x: 0.25,
                center_y: 0.75,
            },
            title: title.map(str::to_owned),
            desktop,
        }
    };
    vec![
        entry(
            1,
            CanvasRect::new(0.0, 0.0, 320.0, 240.0),
            WindowState::Normal,
            false,
            None,
            0,
        ),
        entry(
            2,
            CanvasRect::new(10.5, 11.25, 640.0, 480.0),
            WindowState::RolledUp,
            true,
            None,
            0,
        ),
        entry(
            3,
            CanvasRect::new(20.0, 21.0, 800.0, 600.0),
            WindowState::Maximized,
            false,
            Some("Stack 1"),
            1,
        ),
        entry(
            4,
            CanvasRect::new(30.0, 31.0, 400.0, 300.0),
            WindowState::Normal,
            false,
            None,
            3,
        ),
    ]
}

fn write_export(folder: &Path) -> io::Result<()> {
    let names: Vec<String> = ["Lights", "", "Spare", "Ünïcode", ""]
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    CanvasSessionFile::write(
        &export_windows(),
        Some(id(3)),
        5,
        1,
        &names,
        Some("stack"),
        folder,
        |index, _window, window_folder| {
            // The edit project is not part of this crate yet.
            fs::create_dir_all(window_folder)?;
            fs::write(
                window_folder.join("project.json"),
                format!("{{\"index\": {index}}}"),
            )
        },
    )
    .map_err(|error| io::Error::other(format!("{error:?}")))
}

/// What the session written by `write_export` must read as.
fn expected_export_view() -> Value {
    let windows = export_windows();
    let placements: Vec<Value> = windows
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            json!({
                "id": entry.window.id.as_u128() as u64,
                "frame": rect_view(entry.window.frame),
                "state": serde_json::to_value(entry.window.state).unwrap(),
                "isMinimized": entry.window.is_minimized,
                "view": view_state_view(&entry.view),
                "title": entry.title,
                "folder": format!("windows/G-{index}.sidereaedit"),
                "desktop": entry.desktop,
            })
        })
        .collect();
    json!({
        "placements": placements,
        "activeID": 3,
        "desktopCount": 5,
        "activeDesktop": 1,
        "desktopNames": ["Lights", "", "Spare", "Ünïcode", ""],
        "activeStep": "stack",
    })
}

#[test]
fn a_session_written_by_rust_reads_as_written() {
    let folder = std::env::temp_dir().join(format!(
        "CanvasSessionExport-{}.sidereasession",
        Uuid::new_v4()
    ));
    write_export(&folder).expect("the session is written");
    let contents = CanvasSessionFile::read(&folder).expect("the session reads");
    let _ = fs::remove_dir_all(&folder);
    let result = compare_values(
        "session.canvas.session-file",
        &session_view(&contents),
        &expected_export_view(),
        ToleranceClass::Exact.tolerance(),
    );
    if let Err(error) = result {
        panic!("{error}");
    }
}
