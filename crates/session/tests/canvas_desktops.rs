//! Ported from `CanvasDesktopsTests` (SwiftPM, SidereaSessionTests): desktops, moving windows between them, the transfer of a
//! window (`take`, `place`) and the desktop names. Negative indices of the Swift tests have no counterpart: `usize` cannot hold them.

use stack_session::{
    CanvasDesktops, CanvasLayout, CanvasRect, CanvasWindow, WindowDisposal, WindowState,
};
use uuid::Uuid;

const CANVAS: CanvasRect = CanvasRect {
    x: 0.0,
    y: 0.0,
    width: 1000.0,
    height: 700.0,
};

fn make_window() -> CanvasWindow {
    CanvasWindow::new(Uuid::new_v4(), CanvasRect::new(400.0, 300.0, 300.0, 200.0))
}

/// Desktops with `counts[i]` windows on desktop i, the first desktop active; returns the window ids per desktop.
fn make_desktops(counts: &[usize]) -> (CanvasDesktops, Vec<Vec<Uuid>>) {
    let mut desktops = CanvasDesktops::new();
    let mut ids = Vec::new();
    for (position, count) in counts.iter().enumerate() {
        if position > 0 {
            desktops.add(true);
        }
        let mut row = Vec::new();
        for _ in 0..*count {
            let window = make_window();
            row.push(window.id);
            desktops.update_active(|layout| layout.add(window));
        }
        ids.push(row);
    }
    desktops.select(0);
    (desktops, ids)
}

fn window_ids(layout: &CanvasLayout) -> Vec<Uuid> {
    layout.windows().iter().map(|window| window.id).collect()
}

fn concat(a: &[Uuid], b: &[Uuid]) -> Vec<Uuid> {
    a.iter().chain(b).copied().collect()
}

#[test]
fn starts_with_one_empty_active_desktop() {
    let desktops = CanvasDesktops::new();
    assert_eq!(desktops.desktops().len(), 1);
    assert_eq!(desktops.active_index(), 0);
    assert!(desktops.active().windows().is_empty());
    assert!(!desktops.can_remove());
}

#[test]
fn add_appends_an_empty_desktop_and_activates_it() {
    let mut desktops = CanvasDesktops::new();
    desktops.add(true);
    assert_eq!(desktops.desktops().len(), 2);
    assert_eq!(desktops.active_index(), 1);
    assert!(desktops.can_remove());
}

#[test]
fn add_without_activating_keeps_the_current_desktop() {
    let mut desktops = CanvasDesktops::new();
    let index = desktops.add(false);
    assert_eq!(index, Some(1));
    assert_eq!(desktops.desktops().len(), 2);
    assert_eq!(desktops.active_index(), 0);
}

#[test]
fn add_stops_at_nine_desktops() {
    let mut desktops = CanvasDesktops::new();
    for _ in 0..20 {
        desktops.add(true);
    }
    assert_eq!(desktops.desktops().len(), CanvasDesktops::MAXIMUM_COUNT);
    assert_eq!(CanvasDesktops::MAXIMUM_COUNT, 9);
    assert!(!desktops.can_add());
    assert_eq!(desktops.add(true), None);
    assert_eq!(desktops.active_index(), 8);
}

#[test]
fn select_switches_and_ignores_out_of_range() {
    let mut desktops = CanvasDesktops::new();
    desktops.add(true);
    desktops.add(true);
    desktops.select(1);
    assert_eq!(desktops.active_index(), 1);
    desktops.select(3);
    assert_eq!(desktops.active_index(), 1);
}

#[test]
fn update_active_changes_only_the_active_layout() {
    let (mut desktops, ids) = make_desktops(&[1, 1]);
    desktops.select(1);
    desktops.update_active(|layout| layout.close(ids[1][0]));
    assert!(desktops.desktops()[1].windows().is_empty());
    assert_eq!(window_ids(&desktops.desktops()[0]), ids[0]);
}

#[test]
fn desktop_index_finds_the_desktop_holding_a_window() {
    let (desktops, ids) = make_desktops(&[1, 2]);
    assert_eq!(desktops.desktop_index(ids[0][0]), Some(0));
    assert_eq!(desktops.desktop_index(ids[1][1]), Some(1));
    assert_eq!(desktops.desktop_index(Uuid::new_v4()), None);
}

#[test]
fn removing_an_empty_desktop_ignores_the_disposal() {
    let (mut desktops, ids) = make_desktops(&[1, 0, 1]);
    let closed = desktops.remove(1, WindowDisposal::Move(7), CANVAS);
    assert!(closed.is_empty());
    assert_eq!(desktops.desktops().len(), 2);
    assert_eq!(window_ids(&desktops.desktops()[0]), ids[0]);
    assert_eq!(window_ids(&desktops.desktops()[1]), ids[2]);
}

#[test]
fn removing_the_last_desktop_does_nothing() {
    let (mut desktops, _) = make_desktops(&[2]);
    let closed = desktops.remove(0, WindowDisposal::Discard, CANVAS);
    assert!(closed.is_empty());
    assert_eq!(desktops.desktops().len(), 1);
    assert_eq!(desktops.active().windows().len(), 2);
}

#[test]
fn removing_with_an_out_of_range_index_does_nothing() {
    let (mut desktops, _) = make_desktops(&[1, 1]);
    let before = desktops.clone();
    let closed = desktops.remove(5, WindowDisposal::Discard, CANVAS);
    assert!(closed.is_empty());
    assert_eq!(desktops, before);
}

#[test]
fn discard_returns_the_ids_of_the_windows_to_close() {
    let (mut desktops, ids) = make_desktops(&[1, 2, 1]);
    let closed = desktops.remove(1, WindowDisposal::Discard, CANVAS);
    assert_eq!(closed, ids[1]);
    assert_eq!(desktops.desktops().len(), 2);
    assert_eq!(desktops.desktop_index(ids[1][0]), None);
    assert_eq!(window_ids(&desktops.desktops()[1]), ids[2]);
}

#[test]
fn moving_windows_on_removal_keeps_size_state_and_minimized_flag() {
    let (mut desktops, mut ids) = make_desktops(&[1, 0]);
    let first = ids[0][0];
    let hidden = CanvasWindow {
        id: Uuid::new_v4(),
        frame: CanvasRect::new(5.0, 5.0, 250.0, 150.0),
        state: WindowState::Maximized,
        is_minimized: true,
    };
    desktops.update_active(|layout| {
        layout.resize_to(first, 640.0, 480.0);
        layout.toggle_roll_up(first);
        layout.add(hidden);
    });
    ids[0].push(hidden.id);
    let closed = desktops.remove(0, WindowDisposal::Move(1), CANVAS);
    assert!(closed.is_empty());
    assert_eq!(desktops.desktops().len(), 1);
    let target = &desktops.desktops()[0];
    assert_eq!(window_ids(target), ids[0]);
    let (first, second) = (target.windows()[0], target.windows()[1]);
    assert!(first.frame.width == 640.0 && first.frame.height == 480.0);
    assert_eq!(first.state, WindowState::RolledUp);
    assert!(!first.is_minimized);
    assert!(second.frame.width == 250.0 && second.frame.height == 150.0);
    assert_eq!(second.state, WindowState::Maximized);
    assert!(second.is_minimized);
}

#[test]
fn moved_windows_land_on_cascade_steps_after_the_existing_ones() {
    let (mut desktops, ids) = make_desktops(&[2, 1]);
    desktops.remove(0, WindowDisposal::Move(1), CANVAS);
    let windows = desktops.desktops()[0].windows();
    assert_eq!(
        window_ids(&desktops.desktops()[0]),
        concat(&ids[1], &ids[0])
    );
    // The existing window was not touched; the moved ones continue the cascade from one window on.
    assert_eq!(windows[0].frame.x, 400.0);
    assert_eq!(windows[1].frame.x, 24.0 + 28.0);
    assert_eq!(windows[2].frame.x, 24.0 + 28.0 * 2.0);
    assert_eq!(windows[2].frame.y, 24.0 + 28.0 * 2.0);
}

#[test]
fn the_last_moved_visible_window_becomes_active_on_the_target() {
    let (mut desktops, ids) = make_desktops(&[2, 1]);
    desktops.update_active(|layout| layout.minimize(ids[0][1]));
    desktops.remove(0, WindowDisposal::Move(1), CANVAS);
    assert_eq!(desktops.desktops()[0].active_id(), Some(ids[0][0]));
}

#[test]
fn moved_windows_stay_inside_a_small_canvas() {
    let (mut desktops, _) = make_desktops(&[1, 6]);
    let small = CanvasRect::new(0.0, 0.0, 400.0, 300.0);
    desktops.remove(0, WindowDisposal::Move(1), small);
    let moved = *desktops.desktops()[0].windows().last().unwrap();
    // Six windows are already there, so the cascade step (24 + 28 * 6 = 192) would push the 300 x 200 window over the edge; it is
    // pulled back to the bottom-right corner of the canvas.
    assert_eq!(moved.frame, CanvasRect::new(100.0, 100.0, 300.0, 200.0));
}

#[test]
fn a_moved_window_larger_than_the_canvas_shrinks_to_it() {
    let (mut desktops, ids) = make_desktops(&[1, 1]);
    desktops.update_active(|layout| layout.resize_to(ids[0][0], 900.0, 600.0));
    let small = CanvasRect::new(10.0, 20.0, 400.0, 300.0);
    desktops.move_window(ids[0][0], 1, small);
    let moved = *desktops.desktops()[1].windows().last().unwrap();
    assert_eq!(moved.frame, CanvasRect::new(10.0, 20.0, 400.0, 300.0));
}

#[test]
fn a_moved_window_never_shrinks_below_the_minimum_size() {
    let (mut desktops, ids) = make_desktops(&[1, 0]);
    let tiny = CanvasRect::new(0.0, 0.0, 150.0, 100.0);
    desktops.move_window(ids[0][0], 1, tiny);
    let moved = *desktops.desktops()[1].windows().last().unwrap();
    assert_eq!(moved.frame.width, CanvasLayout::MINIMUM_WIDTH);
    assert_eq!(moved.frame.height, CanvasLayout::MINIMUM_HEIGHT);
    assert!(moved.frame.x == 0.0 && moved.frame.y == 0.0);
}

#[test]
fn moving_to_itself_or_to_an_invalid_target_does_nothing() {
    let (mut desktops, _) = make_desktops(&[1, 1]);
    let before = desktops.clone();
    let to_itself = desktops.remove(0, WindowDisposal::Move(0), CANVAS);
    let beyond = desktops.remove(0, WindowDisposal::Move(4), CANVAS);
    assert!(to_itself.is_empty() && beyond.is_empty());
    assert_eq!(desktops, before);
}

#[test]
fn removing_the_active_desktop_with_move_activates_the_target() {
    let (mut desktops, ids) = make_desktops(&[1, 1, 1, 1]);
    desktops.select(2);
    // Target 3 shifts down to 2 once desktop 2 is gone.
    desktops.remove(2, WindowDisposal::Move(3), CANVAS);
    assert_eq!(desktops.active_index(), 2);
    assert_eq!(window_ids(desktops.active()), concat(&ids[3], &ids[2]));
}

#[test]
fn removing_the_active_desktop_with_move_to_the_left_keeps_the_target_index() {
    let (mut desktops, ids) = make_desktops(&[1, 1, 1]);
    desktops.select(2);
    desktops.remove(2, WindowDisposal::Move(0), CANVAS);
    assert_eq!(desktops.active_index(), 0);
    assert_eq!(window_ids(desktops.active()), concat(&ids[0], &ids[2]));
}

#[test]
fn removing_the_active_desktop_with_discard_activates_the_left_neighbour() {
    let (mut desktops, _) = make_desktops(&[1, 1, 1]);
    desktops.select(2);
    desktops.remove(2, WindowDisposal::Discard, CANVAS);
    assert_eq!(desktops.active_index(), 1);
}

#[test]
fn removing_the_active_first_desktop_activates_the_new_first_one() {
    let (mut desktops, ids) = make_desktops(&[0, 1, 1]);
    desktops.remove(0, WindowDisposal::Discard, CANVAS);
    assert_eq!(desktops.active_index(), 0);
    assert_eq!(window_ids(desktops.active()), ids[1]);
}

#[test]
fn removing_a_desktop_left_of_the_active_one_shifts_the_active_index() {
    let (mut desktops, ids) = make_desktops(&[1, 1, 1]);
    desktops.select(2);
    desktops.remove(0, WindowDisposal::Discard, CANVAS);
    assert_eq!(desktops.active_index(), 1);
    assert_eq!(window_ids(desktops.active()), ids[2]);
}

#[test]
fn removing_a_desktop_right_of_the_active_one_keeps_the_active_index() {
    let (mut desktops, ids) = make_desktops(&[1, 1, 1]);
    desktops.select(1);
    desktops.remove(2, WindowDisposal::Move(0), CANVAS);
    assert_eq!(desktops.active_index(), 1);
    assert_eq!(window_ids(desktops.active()), ids[1]);
}

#[test]
fn default_removal_target_is_the_left_neighbour() {
    let (desktops, _) = make_desktops(&[1, 1, 1]);
    assert_eq!(desktops.default_removal_target(2), Some(1));
    assert_eq!(desktops.default_removal_target(1), Some(0));
}

#[test]
fn default_removal_target_of_the_first_desktop_is_the_second() {
    let (desktops, _) = make_desktops(&[1, 1, 1]);
    assert_eq!(desktops.default_removal_target(0), Some(1));
}

#[test]
fn default_removal_target_is_none_without_another_desktop_or_for_an_unknown_index() {
    let (single, _) = make_desktops(&[1]);
    assert_eq!(single.default_removal_target(0), None);
    let (three, _) = make_desktops(&[1, 1, 1]);
    assert_eq!(three.default_removal_target(3), None);
}

#[test]
fn move_window_keeps_the_active_desktop_and_activates_the_window_there() {
    let (mut desktops, ids) = make_desktops(&[2, 2]);
    desktops.update_active(|layout| layout.resize_to(ids[0][1], 520.0, 330.0));
    desktops.move_window(ids[0][1], 1, CANVAS);
    assert_eq!(desktops.active_index(), 0);
    assert_eq!(desktops.desktop_index(ids[0][1]), Some(1));
    assert_eq!(window_ids(&desktops.desktops()[0]), vec![ids[0][0]]);
    assert_eq!(desktops.desktops()[0].active_id(), Some(ids[0][0]));
    assert_eq!(desktops.desktops()[1].active_id(), Some(ids[0][1]));
    let moved = *desktops.desktops()[1].windows().last().unwrap();
    assert!(moved.frame.width == 520.0 && moved.frame.height == 330.0);
    assert_eq!(moved.frame.x, 24.0 + 28.0 * 2.0);
}

#[test]
fn move_window_to_the_same_or_an_invalid_desktop_does_nothing() {
    let (mut desktops, ids) = make_desktops(&[1, 1]);
    let before = desktops.clone();
    desktops.move_window(ids[0][0], 0, CANVAS);
    desktops.move_window(ids[0][0], 5, CANVAS);
    desktops.move_window(Uuid::new_v4(), 1, CANVAS);
    assert_eq!(desktops, before);
}

#[test]
fn move_window_to_new_desktop_appends_without_switching() {
    let (mut desktops, ids) = make_desktops(&[2]);
    let moved = desktops.move_window_to_new_desktop(ids[0][1], CANVAS);
    assert!(moved);
    assert_eq!(desktops.desktops().len(), 2);
    assert_eq!(desktops.active_index(), 0);
    assert_eq!(window_ids(&desktops.desktops()[1]), vec![ids[0][1]]);
    assert_eq!(window_ids(&desktops.desktops()[0]), vec![ids[0][0]]);
}

#[test]
fn move_window_to_new_desktop_does_nothing_at_the_limit() {
    let (mut desktops, ids) = make_desktops(&[1]);
    for _ in 0..8 {
        desktops.add(false);
    }
    assert!(!desktops.can_add());
    let moved = desktops.move_window_to_new_desktop(ids[0][0], CANVAS);
    assert!(!moved);
    assert_eq!(desktops.desktops().len(), 9);
    assert_eq!(window_ids(&desktops.desktops()[0]), ids[0]);
}

#[test]
fn move_window_to_new_desktop_ignores_an_unknown_window() {
    let (mut desktops, _) = make_desktops(&[1]);
    let before = desktops.clone();
    let moved = desktops.move_window_to_new_desktop(Uuid::new_v4(), CANVAS);
    assert!(!moved);
    assert_eq!(desktops.desktops().len(), 1);
    assert_eq!(desktops, before);
}

// MARK: CanvasLayoutTransferTests

#[test]
fn take_removes_the_window_and_fixes_the_active_one() {
    let (a, b) = (make_window(), make_window());
    let mut layout = CanvasLayout::new();
    layout.add(a);
    layout.add(b);
    assert_eq!(layout.take(b.id), Some(b));
    assert_eq!(layout.active_id(), Some(a.id));
    assert_eq!(window_ids(&layout), vec![a.id]);
    assert_eq!(layout.take(Uuid::new_v4()), None);
}

#[test]
fn place_continues_the_cascade_and_keeps_size_and_state() {
    let mut layout = CanvasLayout::new();
    layout.add(make_window());
    let mut incoming =
        CanvasWindow::new(Uuid::new_v4(), CanvasRect::new(900.0, 600.0, 321.0, 222.0));
    incoming.state = WindowState::RolledUp;
    layout.place(incoming, CANVAS);
    let placed = layout.windows()[1];
    assert_eq!(placed.frame, CanvasRect::new(52.0, 52.0, 321.0, 222.0));
    assert_eq!(placed.state, WindowState::RolledUp);
    assert_eq!(layout.active_id(), Some(incoming.id));
}

#[test]
fn place_wraps_the_cascade_after_eight_windows() {
    let mut layout = CanvasLayout::new();
    for _ in 0..8 {
        layout.add(make_window());
    }
    layout.place(make_window(), CANVAS);
    assert!(layout.windows()[8].frame.x == 24.0 && layout.windows()[8].frame.y == 24.0);
    layout.place(make_window(), CANVAS);
    assert!(
        layout.windows()[9].frame.x == 24.0 + 28.0 && layout.windows()[9].frame.y == 24.0 + 28.0
    );
}

// MARK: CanvasDesktopNamesTests

#[test]
fn desktops_start_without_names_and_title_by_number() {
    let mut desktops = CanvasDesktops::new();
    desktops.add(true);
    assert_eq!(desktops.names(), ["", ""]);
    assert_eq!(desktops.title(1), "Desktop 2");
}

#[test]
fn rename_sets_the_name_and_the_title() {
    let mut desktops = CanvasDesktops::new();
    desktops.add(true);
    desktops.rename(1, "Stacking");
    assert_eq!(desktops.names(), ["", "Stacking"]);
    assert_eq!(desktops.title(1), "Stacking");
    assert_eq!(desktops.title(0), "Desktop 1");
}

#[test]
fn rename_trims_joins_lines_and_caps_the_length() {
    let mut desktops = CanvasDesktops::new();
    desktops.rename(0, "  Farbe\nund\r\nStretch \t");
    assert_eq!(desktops.names()[0], "Farbe und Stretch");
    desktops.rename(0, &"x".repeat(60));
    assert_eq!(
        desktops.names()[0].chars().count(),
        CanvasDesktops::MAXIMUM_NAME_LENGTH
    );
    assert_eq!(CanvasDesktops::MAXIMUM_NAME_LENGTH, 40);
}

#[test]
fn rename_keeps_a_name_of_exactly_the_maximum_length_and_cuts_one_character_more() {
    let mut desktops = CanvasDesktops::new();
    desktops.rename(0, &"x".repeat(40));
    assert_eq!(desktops.names()[0], "x".repeat(40));
    desktops.rename(0, &"x".repeat(41));
    assert_eq!(desktops.names()[0], "x".repeat(40));
}

#[test]
fn rename_counts_user_perceived_characters_like_swift() {
    let mut desktops = CanvasDesktops::new();
    // "e" plus a combining acute accent is one character in Swift (and for the user), two scalars.
    desktops.rename(0, &"e\u{301}".repeat(41));
    assert_eq!(desktops.names()[0], "e\u{301}".repeat(40));
}

#[test]
fn rename_drops_the_space_that_the_cut_leaves_at_the_end() {
    let mut desktops = CanvasDesktops::new();
    desktops.rename(0, &format!("{} y", "x".repeat(39)));
    assert_eq!(desktops.names()[0], "x".repeat(39));
}

#[test]
fn rename_ignores_an_index_out_of_range() {
    let mut desktops = CanvasDesktops::new();
    desktops.rename(0, "A");
    desktops.rename(5, "B");
    assert_eq!(desktops.names(), ["A"]);
}

#[test]
fn title_of_an_index_out_of_range_is_the_numbered_fallback() {
    let desktops = CanvasDesktops::new();
    assert_eq!(desktops.title(7), "Desktop 8");
    assert_eq!(desktops.label(7), "Desktop 8");
}

#[test]
fn rename_to_blank_removes_the_name() {
    let mut desktops = CanvasDesktops::new();
    desktops.rename(0, "Stacking");
    desktops.rename(0, "   ");
    assert_eq!(desktops.names(), [""]);
    assert_eq!(desktops.title(0), "Desktop 1");
}

#[test]
fn names_stay_with_their_desktop_when_one_is_removed() {
    let (mut desktops, _) = make_desktops(&[0, 0, 0]);
    desktops.rename(0, "A");
    desktops.rename(1, "B");
    desktops.rename(2, "C");
    desktops.remove(1, WindowDisposal::Discard, CANVAS);
    assert_eq!(desktops.names(), ["A", "C"]);
    assert_eq!(desktops.title(1), "C");
}

#[test]
fn names_stay_with_their_desktop_when_one_is_removed_with_its_windows_moved() {
    let (mut desktops, ids) = make_desktops(&[1, 0, 0]);
    desktops.rename(0, "A");
    desktops.rename(1, "B");
    desktops.rename(2, "C");
    desktops.remove(0, WindowDisposal::Move(2), CANVAS);
    assert_eq!(desktops.names(), ["B", "C"]);
    assert_eq!(window_ids(&desktops.desktops()[1]), ids[0]);
    assert_eq!(desktops.title(1), "C");
}

#[test]
fn moving_a_window_to_a_new_desktop_adds_an_unnamed_desktop() {
    let (mut desktops, ids) = make_desktops(&[1]);
    desktops.rename(0, "A");
    desktops.move_window_to_new_desktop(ids[0][0], CANVAS);
    assert_eq!(desktops.names(), ["A", ""]);
}

#[test]
fn label_puts_the_number_before_a_name_and_keeps_the_title_otherwise() {
    let mut desktops = CanvasDesktops::new();
    desktops.add(true);
    desktops.rename(1, "Stacking");
    assert_eq!(desktops.label(1), "2 · Stacking");
    assert_eq!(desktops.label(0), "Desktop 1");
}

#[test]
fn label_of_a_number_beyond_the_ninth_desktop_is_the_numbered_fallback() {
    let mut desktops = CanvasDesktops::new();
    for _ in 0..8 {
        desktops.add(true);
    }
    assert_eq!(desktops.desktops().len(), 9);
    assert_eq!(desktops.label(8), "Desktop 9");
    assert_eq!(desktops.label(9), "Desktop 10");
}

#[test]
fn label_falls_back_to_the_title_when_the_name_is_removed() {
    let mut desktops = CanvasDesktops::new();
    desktops.add(true);
    desktops.rename(1, "Stacking");
    desktops.rename(1, "   ");
    assert_eq!(desktops.label(1), "Desktop 2");
}

#[test]
fn label_numbers_follow_the_position_after_a_removal() {
    let (mut desktops, _) = make_desktops(&[0, 0, 0]);
    desktops.rename(0, "A");
    desktops.rename(1, "B");
    desktops.rename(2, "C");
    desktops.remove(0, WindowDisposal::Discard, CANVAS);
    assert_eq!(desktops.label(0), "1 · B");
    assert_eq!(desktops.label(1), "2 · C");
}

#[test]
fn name_width_is_the_maximum_for_one_name_or_none() {
    let mut desktops = CanvasDesktops::new();
    desktops.add(true);
    assert_eq!(desktops.name_width(300.0, 180.0), 180.0);
    desktops.rename(1, "Stacking");
    assert_eq!(desktops.name_width(300.0, 180.0), 180.0);
}

#[test]
fn name_width_shares_the_budget_between_the_named_desktops() {
    let mut desktops = CanvasDesktops::new();
    for _ in 0..8 {
        desktops.add(true);
    }
    desktops.rename(0, "A");
    desktops.rename(4, "B");
    assert_eq!(desktops.name_width(300.0, 180.0), 150.0);
    for index in 0..9 {
        desktops.rename(index, &format!("n{index}"));
    }
    assert_eq!(desktops.name_width(270.0, 180.0), 30.0);
    // A blank name does not count as named.
    desktops.rename(8, " ");
    assert_eq!(desktops.name_width(240.0, 180.0), 30.0);
}
