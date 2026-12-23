//! The image windows of SIDEREA-248 without a window: several images open at once, the arrangement on the surface, desktops, the
//! session file and the compare groups. The rules of the arrangement are tested in `stack-session`; these tests check that the app
//! joins them to the right workspaces.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use stack_app_lib::documents::{Documents, LinkedViewDto, SavedViewDto, WindowViewDto, id_text};
use stack_app_lib::workspace::RenderRequestDto;
use stack_core::{ImageBuffer, ParameterValue, ParameterValues, StepMask};
use stack_io::{FitsWriter, ImageWriter};
use stack_session::WindowDisposal;
use uuid::Uuid;

fn temporary(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("siderea-docs-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder.join(name)
}

/// A small mono FITS file of a given size and brightness.
fn fits_file(name: &str, width: usize, height: usize, level: f32) -> PathBuf {
    let pixels: Vec<f32> = (0..width * height)
        .map(|index| level + 0.2 * (index % width) as f32 / width as f32)
        .collect();
    let image = ImageBuffer::new(width, height, 1, pixels).unwrap();
    let path = temporary(name);
    FitsWriter.write(&image, &path).unwrap();
    path
}

fn windows(canvas: &Value, desktop: usize) -> Vec<Value> {
    canvas["desktops"][desktop]["windows"]
        .as_array()
        .unwrap()
        .clone()
}

fn active_id(canvas: &Value) -> Option<String> {
    let index = canvas["activeIndex"].as_u64().unwrap() as usize;
    canvas["desktops"][index]["activeId"]
        .as_str()
        .map(str::to_owned)
}

fn wait_for(what: &str, condition: impl Fn() -> bool) {
    let until = Instant::now() + Duration::from_secs(10);
    while !condition() {
        assert!(Instant::now() < until, "timeout waiting for {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn view(magnification: f64) -> LinkedViewDto {
    LinkedViewDto {
        view: WindowViewDto {
            magnification,
            is_fit: false,
            center_x: 0.3,
            center_y: 0.6,
        },
    }
}

#[test]
fn every_image_opens_in_a_window_of_its_own_and_the_newest_is_active() {
    let documents = Documents::new().unwrap();
    let first = documents.open(&fits_file("a.fits", 64, 48, 0.1)).unwrap();
    let second = documents.open(&fits_file("b.fits", 32, 32, 0.4)).unwrap();

    assert_ne!(first.id, second.id);
    assert_eq!(documents.len(), 2);
    let canvas = documents.canvas();
    let ids: Vec<String> = windows(&canvas, 0)
        .iter()
        .map(|window| window["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        ids,
        vec![first.id.clone(), second.id.clone()],
        "back to front"
    );
    assert_eq!(active_id(&canvas), Some(second.id.clone()));
    // The image of each window keeps its own size and readout.
    let readout_of = |id: &str| {
        let workspace = documents.workspace(Uuid::parse_str(id).unwrap()).unwrap();
        workspace
            .pixel_at(0.0, 0.0)
            .map(|readout| readout.channels[0].value.clone())
    };
    assert_ne!(readout_of(&first.id), readout_of(&second.id));
    assert_eq!(first.document.width, 64);
    assert_eq!(second.document.width, 32);
    // A window renders its own picture while another one is active.
    let workspace = documents
        .workspace(Uuid::parse_str(&first.id).unwrap())
        .unwrap();
    let rgba = workspace
        .render(&RenderRequestDto {
            generation: first.document.generation,
            x0: 0.0,
            y0: 0.0,
            scale: 1.0,
            out_w: 8,
            out_h: 8,
            overlay: None,
        })
        .unwrap();
    assert_eq!(rgba.len(), 8 * 8 * 4);
}

#[test]
fn the_tools_work_on_the_active_window_and_the_preview_of_the_one_left_stops() {
    let documents = Documents::new().unwrap();
    let first = documents.open(&fits_file("c.fits", 64, 48, 0.1)).unwrap();
    let second = documents.open(&fits_file("d.fits", 64, 48, 0.2)).unwrap();
    let first_workspace = documents
        .workspace(Uuid::parse_str(&first.id).unwrap())
        .unwrap();
    let second_id = Uuid::parse_str(&second.id).unwrap();

    // Second is active: a preview started there is the one the tools see.
    assert_eq!(
        documents.active_id(),
        Some(second_id),
        "the newest window is active"
    );
    documents
        .active()
        .unwrap()
        .start_preview("builtin.invert", ParameterValues::new(), StepMask::none())
        .unwrap();
    let second_workspace = documents.workspace(second_id).unwrap();
    wait_for("the preview picture", || {
        second_workspace.snapshot().preview.has_picture
    });
    assert!(!first_workspace.snapshot().preview.has_picture);

    // Bringing the first window forward cancels the preview of the second.
    documents.edit(|desktops, _| {
        desktops.update_active(|layout| layout.activate(Uuid::parse_str(&first.id).unwrap()));
    });
    assert_eq!(
        documents.active_id(),
        Some(Uuid::parse_str(&first.id).unwrap())
    );
    wait_for("the preview to stop", || {
        !second_workspace.snapshot().preview.has_picture
    });

    // Applying runs on the first window only.
    documents
        .active()
        .unwrap()
        .apply("builtin.invert", ParameterValues::new(), StepMask::none())
        .unwrap();
    assert_eq!(first_workspace.snapshot().history.len(), 1);
    assert_eq!(second_workspace.snapshot().history.len(), 0);
}

#[test]
fn closing_the_active_window_hands_over_to_the_next_and_the_last_leaves_nothing() {
    let documents = Documents::new().unwrap();
    let first = documents.open(&fits_file("e.fits", 40, 30, 0.1)).unwrap();
    let second = documents.open(&fits_file("f.fits", 40, 30, 0.2)).unwrap();
    let canvas = documents.close(Uuid::parse_str(&second.id).unwrap());
    assert_eq!(active_id(&canvas), Some(first.id.clone()));
    assert_eq!(documents.len(), 1);
    assert!(
        documents
            .workspace(Uuid::parse_str(&second.id).unwrap())
            .is_err()
    );
    let canvas = documents.close(Uuid::parse_str(&first.id).unwrap());
    assert_eq!(active_id(&canvas), None);
    assert!(documents.active().is_err(), "no image is open");
    assert!(documents.is_empty());
}

#[test]
fn tile_and_cascade_arrange_the_windows_of_the_shown_desktop() {
    let documents = Documents::new().unwrap();
    documents.set_canvas_size(1000.0, 700.0);
    for name in ["g.fits", "h.fits", "i.fits", "j.fits"] {
        documents.open(&fits_file(name, 40, 30, 0.1)).unwrap();
    }
    let tiled =
        documents.edit(|desktops, canvas| desktops.update_active(|layout| layout.tile(canvas)));
    // Four windows make two columns and two rows of 500 x 350.
    let frames: Vec<(f64, f64, f64, f64)> = windows(&tiled, 0)
        .iter()
        .map(|window| {
            let frame = &window["frame"];
            (
                frame["x"].as_f64().unwrap(),
                frame["y"].as_f64().unwrap(),
                frame["width"].as_f64().unwrap(),
                frame["height"].as_f64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        frames,
        vec![
            (0.0, 0.0, 500.0, 350.0),
            (500.0, 0.0, 500.0, 350.0),
            (0.0, 350.0, 500.0, 350.0),
            (500.0, 350.0, 500.0, 350.0)
        ]
    );
    let cascaded =
        documents.edit(|desktops, canvas| desktops.update_active(|layout| layout.cascade(canvas)));
    let x: Vec<f64> = windows(&cascaded, 0)
        .iter()
        .map(|window| window["frame"]["x"].as_f64().unwrap())
        .collect();
    assert_eq!(x, vec![24.0, 52.0, 80.0, 108.0]);
}

#[test]
fn a_smaller_surface_pulls_every_window_of_every_desktop_back_onto_it() {
    let documents = Documents::new().unwrap();
    documents.set_canvas_size(2000.0, 1200.0);
    let first = documents
        .open(&fits_file("k.fits", 4000, 3000, 0.1))
        .unwrap();
    documents.edit(|desktops, _| {
        desktops.add(true);
    });
    let second = documents
        .open(&fits_file("l.fits", 4000, 3000, 0.1))
        .unwrap();
    let canvas = documents.set_canvas_size(500.0, 400.0);
    for (desktop, id) in [(0, &first.id), (1, &second.id)] {
        let window = windows(&canvas, desktop)
            .into_iter()
            .find(|window| window["id"] == *id)
            .unwrap();
        let frame = &window["frame"];
        assert!(frame["x"].as_f64().unwrap() <= 500.0 - 40.0, "{frame}");
        assert!(frame["width"].as_f64().unwrap() <= 500.0, "{frame}");
    }
}

#[test]
fn windows_move_between_desktops_and_a_removed_desktop_hands_or_drops_its_windows() {
    let documents = Documents::new().unwrap();
    let first = documents.open(&fits_file("m.fits", 40, 30, 0.1)).unwrap();
    let second = documents.open(&fits_file("n.fits", 40, 30, 0.2)).unwrap();
    let first_id = Uuid::parse_str(&first.id).unwrap();
    let canvas = documents.edit(|desktops, canvas| {
        desktops.add(false);
        desktops.move_window(first_id, 1, canvas);
    });
    assert_eq!(windows(&canvas, 0).len(), 1);
    assert_eq!(windows(&canvas, 1).len(), 1);
    // The window of another desktop is still open; only the shown desktop's active window is the one the tools work on.
    assert_eq!(documents.len(), 2);
    assert_eq!(active_id(&canvas), Some(second.id.clone()));

    // Removing the second desktop with its window hands the window to the first.
    let canvas = documents.remove_desktop(1, WindowDisposal::Move(0));
    assert_eq!(windows(&canvas, 0).len(), 2);
    assert_eq!(documents.len(), 2);
    // Discarding closes the images.
    documents.edit(|desktops, _| {
        desktops.add(true);
    });
    documents.open(&fits_file("o.fits", 40, 30, 0.3)).unwrap();
    assert_eq!(documents.len(), 3);
    let canvas = documents.remove_desktop(1, WindowDisposal::Discard);
    assert_eq!(documents.len(), 2);
    assert_eq!(canvas["desktops"].as_array().unwrap().len(), 1);
}

#[test]
fn the_clipboard_is_shared_by_every_window() {
    let documents = Documents::new().unwrap();
    let first = documents.open(&fits_file("p.fits", 40, 30, 0.1)).unwrap();
    documents.open(&fits_file("q.fits", 40, 30, 0.2)).unwrap();
    let first_workspace = documents
        .workspace(Uuid::parse_str(&first.id).unwrap())
        .unwrap();
    let mut values = ParameterValues::new();
    values.set("amount", ParameterValue::Number(1.0));
    first_workspace
        .apply("builtin.invert", values, StepMask::none())
        .unwrap();
    assert_eq!(first_workspace.copy_steps(&[1]), 1);

    // The second window (active) pastes what the first one copied.
    let second_workspace = documents.active().unwrap();
    assert_eq!(second_workspace.clipboard_len(), 1);
    assert_eq!(second_workspace.paste_steps().unwrap().0, 1);
    assert_eq!(second_workspace.snapshot().history.len(), 1);
}

#[test]
fn the_sink_hears_of_every_window_with_its_id() {
    let documents = Documents::new().unwrap();
    let heard: Arc<Mutex<Vec<Uuid>>> = Arc::new(Mutex::new(Vec::new()));
    {
        let heard = Arc::clone(&heard);
        documents.set_sink(move |id, _snapshot| heard.lock().unwrap().push(id));
    }
    let first = documents.open(&fits_file("r.fits", 40, 30, 0.1)).unwrap();
    let second = documents.open(&fits_file("s.fits", 40, 30, 0.2)).unwrap();
    let heard = heard.lock().unwrap();
    assert!(heard.contains(&Uuid::parse_str(&first.id).unwrap()));
    assert!(heard.contains(&Uuid::parse_str(&second.id).unwrap()));
}

fn saved(id: &str, magnification: f64) -> SavedViewDto {
    SavedViewDto {
        id: id.to_owned(),
        view: WindowViewDto {
            magnification,
            is_fit: false,
            center_x: 0.25,
            center_y: 0.75,
        },
    }
}

#[test]
fn a_saved_session_opens_again_with_frames_desktops_names_active_window_and_views() {
    let documents = Documents::new().unwrap();
    documents.set_canvas_size(1000.0, 700.0);
    let first = documents.open(&fits_file("t.fits", 60, 40, 0.1)).unwrap();
    let second = documents.open(&fits_file("u.fits", 60, 40, 0.2)).unwrap();
    let third = documents.open(&fits_file("v.fits", 60, 40, 0.3)).unwrap();
    let (first_id, third_id) = (
        Uuid::parse_str(&first.id).unwrap(),
        Uuid::parse_str(&third.id).unwrap(),
    );
    documents.edit(|desktops, canvas| {
        desktops.add(false);
        desktops.rename(1, "Lights");
        desktops.move_window(third_id, 1, canvas);
        desktops.update_active(|layout| {
            layout.minimize(first_id);
            layout.move_to(Uuid::parse_str(&second.id).unwrap(), 123.0, 45.0, canvas);
        });
    });
    let before = documents.canvas();
    let folder = temporary("saved.sidereasession");
    let _ = std::fs::remove_dir_all(&folder);
    documents
        .save_session(
            &folder,
            &[saved(&first.id, 2.0), saved(&third.id, 0.5)],
            None,
            None,
        )
        .unwrap();

    // A fresh app state reads it.
    let other = Documents::new().unwrap();
    let restored = other.restore_session(&folder, None).unwrap();
    assert!(restored.failures.is_empty(), "{:?}", restored.failures);
    assert_eq!(restored.windows.len(), 3);
    for key in ["desktops", "activeIndex", "names"] {
        assert_eq!(
            restored.canvas[key], before[key],
            "the arrangement is the same: {key}"
        );
    }
    let view_of = |id: &str| {
        restored
            .windows
            .iter()
            .find(|window| window.id == id)
            .unwrap()
            .view
    };
    assert_eq!(view_of(&first.id).magnification, 2.0);
    assert!(!view_of(&first.id).is_fit);
    assert_eq!(view_of(&third.id).magnification, 0.5);
    assert!(
        view_of(&second.id).is_fit,
        "a window without a reported view is saved as fitted"
    );
    assert_eq!(other.len(), 3);
    assert_eq!(other.active_id(), documents.active_id());
    assert_eq!(restored.canvas["names"], json!(["", "Lights"]));
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_session_with_a_missing_image_opens_the_others_and_names_the_failure() {
    let documents = Documents::new().unwrap();
    let first = documents.open(&fits_file("w.fits", 60, 40, 0.1)).unwrap();
    let second_path = fits_file("x.fits", 60, 40, 0.2);
    documents.open(&second_path).unwrap();
    let folder = temporary("missing.sidereasession");
    let _ = std::fs::remove_dir_all(&folder);
    documents.save_session(&folder, &[], None, None).unwrap();
    std::fs::remove_file(&second_path).unwrap();

    let other = Documents::new().unwrap();
    let restored = other.restore_session(&folder, None).unwrap();
    assert_eq!(restored.windows.len(), 1);
    assert_eq!(restored.windows[0].id, first.id);
    assert_eq!(restored.failures.len(), 1);
    assert!(
        restored.failures[0].contains("x.fits"),
        "{:?}",
        restored.failures
    );
    assert_eq!(windows(&restored.canvas, 0).len(), 1);
    assert!(
        other
            .restore_session(&temporary("nothing.sidereasession"), None)
            .is_err()
    );
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_session_package_written_by_swift_gives_the_image_of_its_window() {
    // The committed reference session (`session.canvas.session-file`) names /sky/frame-N.fits, which do not exist here: every window
    // fails with its path, and the order of the failures follows the restore order (the saved order).
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/reference/small/data/session.canvas/written.sidereasession");
    let documents = Documents::new().unwrap();
    let restored = documents.restore_session(&folder, None).unwrap();
    assert!(restored.windows.is_empty());
    let failures = restored.failures.join("\n");
    for number in 1..=4 {
        assert!(
            failures.contains(&format!("/sky/frame-{number}.fits")),
            "{failures}"
        );
    }
    assert_eq!(restored.canvas["desktops"].as_array().unwrap().len(), 5);
    assert_eq!(restored.canvas["names"][3], "Ünïcode");
}

#[test]
fn dropped_paths_are_sorted_into_images_packages_and_nothing() {
    let documents = Documents::new().unwrap();
    let image = fits_file("y.fits", 8, 8, 0.1);
    let package = temporary("z.sidereasession");
    std::fs::create_dir_all(&package).unwrap();
    let kinds: Vec<(&str, String)> = documents
        .classify_drop(&[
            image.to_string_lossy().into_owned(),
            package.to_string_lossy().into_owned(),
            "/tmp/readme.txt".to_owned(),
            "https://example.com/a.fits".to_owned(),
        ])
        .into_iter()
        .map(|item| (item.kind, item.path))
        .collect();
    let names: Vec<&str> = kinds.iter().map(|(kind, _)| *kind).collect();
    assert_eq!(names, vec!["image", "session"]);
    std::fs::remove_dir_all(&package).unwrap();
}

#[test]
fn linked_windows_follow_the_view_of_the_one_the_user_works_in_until_unlinked() {
    let documents = Documents::new().unwrap();
    let ids: Vec<String> = ["aa.fits", "ab.fits", "ac.fits"]
        .iter()
        .map(|name| documents.open(&fits_file(name, 20, 20, 0.1)).unwrap().id)
        .collect();
    let follows = documents.compare_form(&ids[0..2], view(1.0)).unwrap();
    assert_eq!(follows.len(), 1);
    assert_eq!(follows[0].id, ids[1]);
    assert_eq!(documents.compare_groups().len(), 1);

    let moved = documents.compare_set(&ids[0], view(3.0), &[]).unwrap();
    assert_eq!(moved.len(), 1);
    assert_eq!(moved[0].id, ids[1]);
    assert_eq!(moved[0].view.view.magnification, 3.0);
    // A window in no group moves nobody.
    assert!(
        documents
            .compare_set(&ids[2], view(4.0), &[])
            .unwrap()
            .is_empty()
    );

    documents.compare_unlink(&ids[0]).unwrap();
    assert!(
        documents
            .compare_set(&ids[0], view(5.0), &[])
            .unwrap()
            .is_empty()
    );
    let relinked = documents.compare_link(&ids[1], view(2.0), &[]).unwrap();
    assert_eq!(relinked[0].id, ids[0]);

    // Closing a window of a group of two ends the group.
    documents.close(Uuid::parse_str(&ids[1]).unwrap());
    assert!(documents.compare_groups().is_empty());
}

#[test]
fn the_blink_goes_round_the_group_and_stops_on_the_image_shown() {
    let documents = Documents::new().unwrap();
    let ids: Vec<String> = ["ba.fits", "bb.fits", "bc.fits"]
        .iter()
        .map(|name| documents.open(&fits_file(name, 20, 20, 0.1)).unwrap().id)
        .collect();
    assert!(
        documents.blink_start(&ids[0], 1.0).unwrap().is_none(),
        "no group, no blink"
    );
    documents.compare_form(&ids, view(1.0)).unwrap();
    let blink = documents.blink_start(&ids[1], 9.0).unwrap().unwrap();
    assert_eq!(blink.order, ids);
    assert_eq!(blink.current, ids[1]);
    assert_eq!(blink.interval, 2.0, "the interval stays within its limits");
    assert_eq!(documents.blink_tick().unwrap().current, ids[2]);
    assert_eq!(documents.blink_tick().unwrap().current, ids[0]);
    let stopped = documents.blink_toggle().unwrap();
    assert!(!stopped.is_running);
    assert_eq!(
        documents.blink_tick().unwrap().current,
        ids[0],
        "stopped on the image shown"
    );
    assert_eq!(documents.blink_step(true).unwrap().current, ids[1]);
    // An image that closes leaves the blink; the last two end it.
    documents.close(Uuid::parse_str(&ids[2]).unwrap());
    assert_eq!(documents.blink().unwrap().order.len(), 2);
    documents.close(Uuid::parse_str(&ids[0]).unwrap());
    assert!(documents.blink().is_none());
}

#[test]
fn window_ids_are_written_in_upper_case_like_the_session_file() {
    let id = Uuid::parse_str("0a1b2c3d-4e5f-6071-8293-a4b5c6d7e8f9").unwrap();
    assert_eq!(id_text(id), "0A1B2C3D-4E5F-6071-8293-A4B5C6D7E8F9");
}
