//! Ported from `CanvasLayoutTests`, `CanvasLayoutArrangementTests` and `CanvasLayoutKeyboardTests` (SwiftPM, SidereaSessionTests).

use stack_session::{CanvasLayout, CanvasRect, CanvasWindow, WindowState};
use uuid::Uuid;

const CANVAS: CanvasRect = CanvasRect {
    x: 0.0,
    y: 0.0,
    width: 1000.0,
    height: 700.0,
};
/// A canvas that does not start at the origin, as when a sidebar or toolbar sits left of / above it.
const SHIFTED: CanvasRect = CanvasRect {
    x: 50.0,
    y: 30.0,
    width: 1000.0,
    height: 700.0,
};

fn window_at(x: f64, y: f64) -> CanvasWindow {
    CanvasWindow::new(Uuid::new_v4(), CanvasRect::new(x, y, 300.0, 200.0))
}

fn window() -> CanvasWindow {
    window_at(0.0, 0.0)
}

fn keyboard_window() -> CanvasWindow {
    window_at(100.0, 100.0)
}

fn layout_of(windows: &[CanvasWindow]) -> CanvasLayout {
    let mut layout = CanvasLayout::new();
    for window in windows {
        layout.add(*window);
    }
    layout
}

fn ids(windows: &[CanvasWindow]) -> Vec<Uuid> {
    windows.iter().map(|window| window.id).collect()
}

fn is_inside(frame: CanvasRect, canvas: CanvasRect) -> bool {
    frame.x >= canvas.x
        && frame.y >= canvas.y
        && frame.x + frame.width <= canvas.x + canvas.width
        && frame.y + frame.height <= canvas.y + canvas.height
}

fn frames(layout: &CanvasLayout) -> Vec<CanvasRect> {
    layout.windows().iter().map(|window| window.frame).collect()
}

fn close_to(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() < tolerance
}

// MARK: CanvasLayoutTests

#[test]
fn add_makes_the_new_window_active_and_frontmost() {
    let (a, b) = (window(), window());
    let layout = layout_of(&[a, b]);
    assert_eq!(layout.active_id(), Some(b.id));
    assert_eq!(layout.windows().last().map(|w| w.id), Some(b.id));
}

#[test]
fn adding_a_minimized_window_does_not_make_it_active() {
    let mut layout = CanvasLayout::new();
    let mut hidden = window();
    hidden.is_minimized = true;
    layout.add(hidden);
    assert_eq!(layout.active_id(), None);
    let a = window();
    layout.add(a);
    let mut hidden_again = CanvasWindow::new(Uuid::new_v4(), a.frame);
    hidden_again.is_minimized = true;
    layout.add(hidden_again);
    assert_eq!(layout.active_id(), Some(a.id));
}

#[test]
fn activate_brings_a_window_to_the_front() {
    let (a, b) = (window(), window());
    let mut layout = layout_of(&[a, b]);
    layout.activate(a.id);
    assert_eq!(layout.windows().last().map(|w| w.id), Some(a.id));
    assert_eq!(layout.active_id(), Some(a.id));
}

#[test]
fn closing_the_active_window_activates_the_topmost_visible_one() {
    let (a, b, c) = (window(), window(), window());
    let mut layout = layout_of(&[a, b, c]);
    layout.minimize(b.id);
    layout.close(c.id);
    assert_eq!(layout.active_id(), Some(a.id));
    assert_eq!(ids(layout.windows()), vec![a.id, b.id]);
}

#[test]
fn closing_the_last_window_leaves_nothing_active() {
    let a = window();
    let mut layout = layout_of(&[a]);
    layout.close(a.id);
    assert_eq!(layout.active_id(), None);
    assert!(layout.windows().is_empty());
}

#[test]
fn minimizing_the_active_window_activates_the_next_visible_one() {
    let (a, b) = (window(), window());
    let mut layout = layout_of(&[a, b]);
    layout.minimize(b.id);
    assert_eq!(layout.active_id(), Some(a.id));
    assert_eq!(ids(&layout.minimized_windows()), vec![b.id]);
    assert_eq!(ids(&layout.visible_windows()), vec![a.id]);
    layout.restore(b.id);
    assert!(layout.minimized_windows().is_empty());
    assert_eq!(layout.active_id(), Some(b.id));
}

#[test]
fn minimizing_the_only_window_leaves_nothing_active() {
    let a = window();
    let mut layout = layout_of(&[a]);
    layout.minimize(a.id);
    assert_eq!(layout.active_id(), None);
}

#[test]
fn activating_a_minimized_window_restores_it() {
    let (a, b) = (window(), window());
    let mut layout = layout_of(&[a, b]);
    layout.minimize(a.id);
    layout.activate(a.id);
    assert!(layout.minimized_windows().is_empty());
    assert_eq!(layout.active_id(), Some(a.id));
    assert_eq!(layout.windows().last().map(|w| w.id), Some(a.id));
}

#[test]
fn resize_keeps_the_minimum_size() {
    let a = window();
    let mut layout = layout_of(&[a]);
    layout.resize_to(a.id, 10.0, 10.0);
    assert_eq!(layout.windows()[0].frame.width, CanvasLayout::MINIMUM_WIDTH);
    assert_eq!(
        layout.windows()[0].frame.height,
        CanvasLayout::MINIMUM_HEIGHT
    );
}

#[test]
fn closing_the_active_of_three_windows_activates_the_one_right_behind_it() {
    let (a, b, c) = (window(), window(), window());
    let mut layout = layout_of(&[a, b, c]);
    layout.close(c.id);
    assert_eq!(layout.active_id(), Some(b.id));
}

#[test]
fn minimizing_the_active_window_skips_minimized_ones_behind_it() {
    let (a, b, c, d) = (window(), window(), window(), window());
    let mut layout = layout_of(&[a, b, c, d]);
    // c sits right behind d but is minimized itself, so b is the topmost visible one.
    layout.minimize(c.id);
    layout.minimize(d.id);
    assert_eq!(layout.active_id(), Some(b.id));
}

#[test]
fn closing_a_window_brought_to_the_front_activates_the_topmost_of_the_rest() {
    let (a, b, c) = (window(), window(), window());
    let mut layout = layout_of(&[a, b, c]);
    layout.activate(a.id); // order b, c, a
    layout.close(a.id);
    assert_eq!(layout.active_id(), Some(c.id));
}

#[test]
fn resize_takes_an_allowed_size_exactly_and_clamps_each_side_on_its_own() {
    let a = window_at(40.0, 50.0);
    let mut layout = layout_of(&[a]);
    layout.resize_to(a.id, 400.0, 300.0);
    assert_eq!(
        layout.windows()[0].frame,
        CanvasRect::new(40.0, 50.0, 400.0, 300.0)
    );
    layout.resize_to(a.id, 10.0, 300.0);
    assert_eq!(
        layout.windows()[0].frame,
        CanvasRect::new(40.0, 50.0, CanvasLayout::MINIMUM_WIDTH, 300.0)
    );
    layout.resize_to(a.id, 400.0, 10.0);
    assert_eq!(
        layout.windows()[0].frame,
        CanvasRect::new(40.0, 50.0, 400.0, CanvasLayout::MINIMUM_HEIGHT)
    );
}

#[test]
fn roll_up_and_maximize_switch_between_each_other_and_a_second_click_goes_back_to_normal() {
    let a = window();
    let mut layout = layout_of(&[a]);
    layout.toggle_roll_up(a.id);
    layout.toggle_maximize(a.id);
    assert_eq!(layout.windows()[0].state, WindowState::Maximized);
    layout.toggle_roll_up(a.id);
    assert_eq!(layout.windows()[0].state, WindowState::RolledUp);
    layout.toggle_roll_up(a.id);
    assert_eq!(layout.windows()[0].state, WindowState::Normal);
    layout.toggle_maximize(a.id);
    layout.toggle_maximize(a.id);
    assert_eq!(layout.windows()[0].state, WindowState::Normal);
    // The frame is the normal one throughout; only the drawn frame follows the state.
    assert_eq!(layout.windows()[0].frame, a.frame);
}

#[test]
fn with_only_minimized_windows_left_none_is_active() {
    for minimizes_the_last in [false, true] {
        let (a, b) = (window(), window());
        let mut layout = layout_of(&[a, b]);
        layout.minimize(a.id);
        if minimizes_the_last {
            layout.minimize(b.id);
        } else {
            layout.close(b.id);
        }
        assert_eq!(layout.active_id(), None);
        let expected = if minimizes_the_last {
            vec![a.id, b.id]
        } else {
            vec![a.id]
        };
        assert_eq!(ids(&layout.minimized_windows()), expected);
    }
}

#[test]
fn move_keeps_part_of_the_title_bar_visible() {
    let a = window();
    let mut layout = layout_of(&[a]);
    layout.move_to(a.id, -5000.0, 5000.0, CANVAS);
    let frame = layout.windows()[0].frame;
    assert!(frame.x + frame.width >= 40.0);
    assert!(frame.y <= CANVAS.height - CanvasLayout::TITLE_BAR_HEIGHT);
    assert!(frame.y >= 0.0);
    layout.move_to(a.id, 5000.0, -5000.0, CANVAS);
    assert!(layout.windows()[0].frame.x <= CANVAS.width - 40.0);
    assert!(layout.windows()[0].frame.y >= 0.0);
}

#[test]
fn roll_up_and_maximize_toggle_and_show_in_the_display_frame() {
    let a = window_at(50.0, 60.0);
    let mut layout = layout_of(&[a]);
    layout.toggle_roll_up(a.id);
    assert_eq!(layout.windows()[0].state, WindowState::RolledUp);
    let rolled = CanvasLayout::display_frame(&layout.windows()[0], CANVAS);
    assert_eq!(rolled.height, CanvasLayout::TITLE_BAR_HEIGHT);
    assert_eq!(rolled.width, 300.0);
    assert_eq!(layout.windows()[0].frame, a.frame);
    layout.toggle_roll_up(a.id);
    assert_eq!(layout.windows()[0].state, WindowState::Normal);

    layout.toggle_maximize(a.id);
    assert_eq!(layout.windows()[0].state, WindowState::Maximized);
    assert_eq!(
        CanvasLayout::display_frame(&layout.windows()[0], CANVAS),
        CANVAS
    );
    layout.toggle_maximize(a.id);
    assert_eq!(layout.windows()[0].state, WindowState::Normal);
    assert_eq!(
        CanvasLayout::display_frame(&layout.windows()[0], CANVAS),
        a.frame
    );
}

#[test]
fn minimize_keeps_the_rolled_up_state() {
    let a = window();
    let mut layout = layout_of(&[a]);
    layout.toggle_roll_up(a.id);
    layout.minimize(a.id);
    layout.restore(a.id);
    assert_eq!(layout.windows()[0].state, WindowState::RolledUp);
}

#[test]
fn closing_an_inactive_window_keeps_the_active_one() {
    let (a, b, c) = (window(), window(), window());
    let mut layout = layout_of(&[a, b, c]);
    layout.close(a.id);
    assert_eq!(layout.active_id(), Some(c.id));
    assert_eq!(ids(layout.windows()), vec![b.id, c.id]);
}

#[test]
fn minimizing_an_inactive_window_keeps_the_active_one() {
    let (a, b, c) = (window(), window(), window());
    let mut layout = layout_of(&[a, b, c]);
    layout.minimize(a.id);
    assert_eq!(layout.active_id(), Some(c.id));
    assert_eq!(ids(&layout.minimized_windows()), vec![a.id]);
}

#[test]
fn operations_on_an_unknown_window_change_nothing() {
    let (a, b) = (window_at(10.0, 20.0), window_at(30.0, 40.0));
    let mut layout = layout_of(&[a, b]);
    layout.minimize(a.id);
    let before = layout.clone();
    let unknown = Uuid::new_v4();
    layout.activate(unknown);
    assert_eq!(layout, before);
    layout.restore(unknown);
    assert_eq!(layout, before);
    layout.close(unknown);
    assert_eq!(layout, before);
    layout.minimize(unknown);
    assert_eq!(layout, before);
    layout.move_to(unknown, 500.0, 400.0, CANVAS);
    assert_eq!(layout, before);
    layout.resize_to(unknown, 900.0, 600.0);
    assert_eq!(layout, before);
    layout.toggle_roll_up(unknown);
    assert_eq!(layout, before);
    layout.toggle_maximize(unknown);
    assert_eq!(layout, before);
}

#[test]
fn move_to_a_position_inside_the_canvas_is_taken_exactly() {
    let a = window();
    let mut layout = layout_of(&[a]);
    layout.move_to(a.id, 123.5, 87.25, CANVAS);
    assert_eq!(
        layout.windows()[0].frame,
        CanvasRect::new(123.5, 87.25, 300.0, 200.0)
    );
}

#[test]
fn move_clamps_against_a_shifted_canvas() {
    let a = window();
    let mut layout = layout_of(&[a]);
    layout.move_to(a.id, -5000.0, -5000.0, SHIFTED);
    assert_eq!(layout.windows()[0].frame.x, 50.0 + 40.0 - 300.0);
    assert_eq!(layout.windows()[0].frame.y, 30.0);
    layout.move_to(a.id, 5000.0, 5000.0, SHIFTED);
    assert_eq!(layout.windows()[0].frame.x, 50.0 + 1000.0 - 40.0);
    assert_eq!(
        layout.windows()[0].frame.y,
        30.0 + 700.0 - CanvasLayout::TITLE_BAR_HEIGHT
    );
    layout.move_to(a.id, 200.0, 150.0, SHIFTED);
    assert!(layout.windows()[0].frame.x == 200.0 && layout.windows()[0].frame.y == 150.0);
}

#[test]
fn moving_a_rolled_up_window_keeps_its_state_and_size() {
    let a = window();
    let mut layout = layout_of(&[a]);
    layout.toggle_roll_up(a.id);
    layout.move_to(a.id, 200.0, 100.0, CANVAS);
    assert_eq!(
        layout.windows()[0].frame,
        CanvasRect::new(200.0, 100.0, 300.0, 200.0)
    );
    assert_eq!(layout.windows()[0].state, WindowState::RolledUp);
    layout.move_to(a.id, 200.0, 5000.0, CANVAS);
    assert_eq!(
        layout.windows()[0].frame.y,
        CANVAS.height - CanvasLayout::TITLE_BAR_HEIGHT
    );
    let drawn = CanvasLayout::display_frame(&layout.windows()[0], CANVAS);
    assert_eq!(drawn.y, CANVAS.height - CanvasLayout::TITLE_BAR_HEIGHT);
}

// MARK: CanvasLayoutArrangementTests

#[test]
fn placement_fits_the_image_and_stays_within_two_thirds_of_the_canvas() {
    let area = CanvasRect::new(0.0, 0.0, 1200.0, 900.0);
    let big = CanvasLayout::placement(6000, 4000, 0, area);
    assert!(big.width <= 800.0001);
    assert!(big.height <= 600.0001);
    let content_height = big.height - CanvasLayout::TITLE_BAR_HEIGHT;
    assert!((content_height / big.width - 4000.0 / 6000.0).abs() < 0.01);

    let small = CanvasLayout::placement(300, 200, 0, area);
    assert_eq!(small.width, 300.0);
    assert_eq!(small.height, 200.0 + CanvasLayout::TITLE_BAR_HEIGHT);
}

#[test]
fn each_new_window_is_offset_from_the_previous_one() {
    let first = CanvasLayout::placement(300, 200, 0, CANVAS);
    let second = CanvasLayout::placement(300, 200, 1, CANVAS);
    assert!(first.x == 24.0 && first.y == 24.0);
    assert!(second.x == 52.0 && second.y == 52.0);
}

#[test]
fn placement_wraps_and_stays_inside_a_small_canvas() {
    let small = CanvasRect::new(0.0, 0.0, 500.0, 400.0);
    for count in 0..40 {
        let frame = CanvasLayout::placement(1000, 1000, count, small);
        assert!(
            is_inside(frame, small),
            "window {count} left the canvas: {frame:?}"
        );
    }
}

#[test]
fn tile_gives_every_visible_window_an_equal_cell_without_overlap() {
    let (a, b, hidden) = (
        window_at(10.0, 10.0),
        window_at(20.0, 20.0),
        window_at(77.0, 88.0),
    );
    let mut layout = layout_of(&[a, hidden, b]);
    layout.minimize(hidden.id);
    layout.toggle_maximize(a.id);
    layout.tile(CANVAS);
    let tiled = layout.visible_windows();
    assert_eq!(tiled.len(), 2);
    assert!(tiled.iter().all(|w| w.state == WindowState::Normal));
    assert_eq!(tiled[0].frame, CanvasRect::new(0.0, 0.0, 500.0, 700.0));
    assert_eq!(tiled[1].frame, CanvasRect::new(500.0, 0.0, 500.0, 700.0));
    let untouched = layout.minimized_windows()[0];
    assert_eq!(untouched.frame, hidden.frame);
    assert!(untouched.is_minimized);
}

#[test]
fn tile_uses_a_grid_for_many_windows() {
    let mut layout = CanvasLayout::new();
    for _ in 0..5 {
        layout.add(window());
    }
    layout.tile(CANVAS);
    let frames: Vec<CanvasRect> = layout.visible_windows().iter().map(|w| w.frame).collect();
    // 5 windows -> 3 columns, 2 rows.
    let mut columns: Vec<u64> = frames.iter().map(|f| f.x.to_bits()).collect();
    columns.sort_unstable();
    columns.dedup();
    let mut rows: Vec<u64> = frames.iter().map(|f| f.y.to_bits()).collect();
    rows.sort_unstable();
    rows.dedup();
    assert_eq!(columns.len(), 3);
    assert_eq!(rows.len(), 2);
    for (i, first) in frames.iter().enumerate() {
        assert!(is_inside(*first, CANVAS));
        for second in &frames[i + 1..] {
            let overlaps = first.x < second.x + second.width
                && second.x < first.x + first.width
                && first.y < second.y + second.height
                && second.y < first.y + first.height;
            assert!(!overlaps);
        }
    }
}

#[test]
fn cascade_keeps_the_stacking_order_and_offsets_each_window() {
    let windows = [
        window_at(300.0, 300.0),
        window_at(5.0, 5.0),
        window_at(99.0, 1.0),
    ];
    let mut layout = layout_of(&windows);
    layout.cascade(CANVAS);
    assert_eq!(ids(layout.windows()), ids(&windows));
    let f = frames(&layout);
    assert!(f[1].x - f[0].x == 28.0 && f[1].y - f[0].y == 28.0);
    assert!(f[2].x - f[1].x == 28.0 && f[2].y - f[1].y == 28.0);
    assert!(close_to(f[0].width, 1000.0 * 2.0 / 3.0, 0.001));
    assert!(close_to(f[0].height, 700.0 * 2.0 / 3.0, 0.001));
}

#[test]
fn keep_inside_moves_windows_that_left_the_canvas() {
    let mut layout = layout_of(&[window_at(900.0, 500.0)]);
    let shrunk = CanvasRect::new(0.0, 0.0, 600.0, 400.0);
    layout.keep_inside(shrunk);
    assert!(is_inside(layout.windows()[0].frame, shrunk));
    assert_eq!(layout.windows()[0].frame.width, 300.0);
}

#[test]
fn keep_inside_shrinks_windows_larger_than_the_canvas_down_to_the_minimum() {
    let mut layout = layout_of(&[CanvasWindow::new(
        Uuid::new_v4(),
        CanvasRect::new(0.0, 0.0, 900.0, 600.0),
    )]);
    layout.keep_inside(CanvasRect::new(0.0, 0.0, 500.0, 300.0));
    assert_eq!(layout.windows()[0].frame.width, 500.0);
    assert_eq!(layout.windows()[0].frame.height, 300.0);

    layout.keep_inside(CanvasRect::new(0.0, 0.0, 150.0, 100.0));
    assert_eq!(layout.windows()[0].frame.width, CanvasLayout::MINIMUM_WIDTH);
    assert_eq!(
        layout.windows()[0].frame.height,
        CanvasLayout::MINIMUM_HEIGHT
    );
    assert!(layout.windows()[0].frame.x == 0.0 && layout.windows()[0].frame.y == 0.0);
}

#[test]
fn keep_inside_pulls_minimized_and_rolled_up_windows_in_and_keeps_their_state() {
    let (hidden, rolled) = (window_at(900.0, 500.0), window_at(800.0, 600.0));
    let mut layout = layout_of(&[hidden, rolled]);
    layout.minimize(hidden.id);
    layout.toggle_roll_up(rolled.id);
    layout.keep_inside(CanvasRect::new(0.0, 0.0, 600.0, 400.0));
    let hidden_after = layout.minimized_windows()[0];
    let rolled_after = layout.visible_windows()[0];
    assert!(hidden_after.is_minimized);
    assert_eq!(hidden_after.state, WindowState::Normal);
    assert_eq!(
        hidden_after.frame,
        CanvasRect::new(300.0, 200.0, 300.0, 200.0)
    );
    assert!(!rolled_after.is_minimized);
    assert_eq!(rolled_after.state, WindowState::RolledUp);
    assert_eq!(
        rolled_after.frame,
        CanvasRect::new(300.0, 200.0, 300.0, 200.0)
    );
}

#[test]
fn placement_offsets_from_a_shifted_canvas_origin() {
    let first = CanvasLayout::placement(300, 200, 0, SHIFTED);
    let second = CanvasLayout::placement(300, 200, 1, SHIFTED);
    assert!(first.x == 74.0 && first.y == 54.0);
    assert!(second.x == 102.0 && second.y == 82.0);
    let huge = CanvasLayout::placement(6000, 4000, 7, SHIFTED);
    assert!(is_inside(huge, SHIFTED));
}

#[test]
fn tile_uses_the_shifted_canvas_origin() {
    let mut layout = layout_of(&[window(), window()]);
    layout.tile(SHIFTED);
    let f: Vec<CanvasRect> = layout.visible_windows().iter().map(|w| w.frame).collect();
    assert_eq!(f[0], CanvasRect::new(50.0, 30.0, 500.0, 700.0));
    assert_eq!(f[1], CanvasRect::new(550.0, 30.0, 500.0, 700.0));
}

#[test]
fn cascade_starts_from_the_shifted_canvas_origin() {
    let mut layout = layout_of(&[window(), window(), window()]);
    layout.cascade(SHIFTED);
    let f = frames(&layout);
    assert!(f[0].x == 74.0 && f[0].y == 54.0);
    assert!(f[1].x == 102.0 && f[1].y == 82.0);
    assert!(f.iter().all(|frame| is_inside(*frame, SHIFTED)));
}

#[test]
fn keep_inside_pulls_windows_onto_a_shifted_canvas() {
    // Left of / above the shifted canvas, and past its right / bottom edge.
    let mut layout = layout_of(&[window_at(0.0, 0.0), window_at(1000.0, 700.0)]);
    layout.keep_inside(SHIFTED);
    let f = frames(&layout);
    assert!(f[0].x == 50.0 && f[0].y == 30.0);
    assert!(f[1].x == 50.0 + 1000.0 - 300.0 && f[1].y == 30.0 + 700.0 - 200.0);
    assert!(f.iter().all(|frame| is_inside(*frame, SHIFTED)));
}

#[test]
fn cascade_wraps_to_the_start_offset_after_eight_windows() {
    let mut layout = CanvasLayout::new();
    for _ in 0..9 {
        layout.add(window());
    }
    layout.cascade(CANVAS);
    let f = frames(&layout);
    assert!(f[7].x - f[0].x == 7.0 * 28.0 && f[7].y - f[0].y == 7.0 * 28.0);
    assert!(f[8].x == f[0].x && f[8].y == f[0].y);
}

#[test]
fn cascade_skips_minimized_windows_and_resets_the_state() {
    let (a, hidden, b) = (
        window_at(300.0, 300.0),
        window_at(77.0, 88.0),
        window_at(5.0, 5.0),
    );
    let mut layout = layout_of(&[a, hidden, b]);
    layout.minimize(hidden.id);
    layout.toggle_maximize(a.id);
    layout.toggle_roll_up(b.id);
    layout.cascade(CANVAS);
    let visible = layout.visible_windows();
    assert_eq!(ids(&visible), vec![a.id, b.id]);
    assert!(visible.iter().all(|w| w.state == WindowState::Normal));
    // The minimized window takes no step: b sits one step behind a, not two.
    assert!(visible[0].frame.x == 24.0 && visible[1].frame.x == 52.0);
    let untouched = layout.minimized_windows()[0];
    assert_eq!(untouched.frame, hidden.frame);
    assert!(untouched.is_minimized);
}

#[test]
fn cascade_keeps_every_frame_inside_a_small_canvas() {
    let small = CanvasRect::new(20.0, 10.0, 300.0, 200.0);
    let mut layout = CanvasLayout::new();
    for _ in 0..12 {
        layout.add(window());
    }
    layout.cascade(small);
    for w in layout.windows() {
        assert!(is_inside(w.frame, small), "left the canvas: {:?}", w.frame);
    }
}

#[test]
fn placement_limits_a_portrait_image_to_two_thirds_of_the_canvas_height() {
    let area = CanvasRect::new(0.0, 0.0, 1200.0, 900.0);
    let frame = CanvasLayout::placement(3000, 4000, 0, area);
    assert!(close_to(frame.height, 600.0, 0.0001));
    assert!(close_to(
        frame.width,
        3000.0 * (600.0 - CanvasLayout::TITLE_BAR_HEIGHT) / 4000.0,
        0.0001
    ));
    assert!(is_inside(frame, area));
}

#[test]
fn placement_offset_wraps_after_eight_windows() {
    let first = CanvasLayout::placement(300, 200, 0, CANVAS);
    let wrapped = CanvasLayout::placement(300, 200, 8, CANVAS);
    let seventh = CanvasLayout::placement(300, 200, 7, CANVAS);
    assert_eq!(wrapped, first);
    assert_eq!(seventh.x, 24.0 + 7.0 * 28.0);
}

#[test]
fn placement_without_a_usable_image_size_gives_a_valid_frame() {
    for (width, height) in [(0, 0), (0, 1), (-10, -10)] {
        let frame = CanvasLayout::placement(width, height, 0, CANVAS);
        assert_eq!(frame.width, CanvasLayout::MINIMUM_WIDTH, "{width}x{height}");
        assert_eq!(
            frame.height,
            CanvasLayout::MINIMUM_HEIGHT,
            "{width}x{height}"
        );
        assert!(is_inside(frame, CANVAS));
    }
}

#[test]
fn tile_without_visible_windows_changes_nothing() {
    let mut layout = CanvasLayout::new();
    layout.tile(CANVAS);
    assert!(layout.windows().is_empty());

    let hidden = window_at(77.0, 88.0);
    layout.add(hidden);
    layout.minimize(hidden.id);
    let before = layout.clone();
    layout.tile(CANVAS);
    assert_eq!(layout, before);
}

#[test]
fn tile_gives_a_single_window_the_whole_canvas() {
    let mut layout = layout_of(&[window_at(10.0, 10.0)]);
    layout.tile(CANVAS);
    assert_eq!(layout.windows()[0].frame, CANVAS);
}

#[test]
fn tile_lays_four_windows_out_as_two_by_two() {
    let mut layout = CanvasLayout::new();
    for _ in 0..4 {
        layout.add(window());
    }
    layout.tile(CANVAS);
    let f = frames(&layout);
    assert_eq!(f[0], CanvasRect::new(0.0, 0.0, 500.0, 350.0));
    assert_eq!(f[1], CanvasRect::new(500.0, 0.0, 500.0, 350.0));
    assert_eq!(f[2], CanvasRect::new(0.0, 350.0, 500.0, 350.0));
    assert_eq!(f[3], CanvasRect::new(500.0, 350.0, 500.0, 350.0));
}

#[test]
fn tile_never_makes_a_window_smaller_than_the_minimum_size() {
    let mut layout = CanvasLayout::new();
    for _ in 0..40 {
        layout.add(window());
    }
    layout.tile(CANVAS);
    for w in layout.windows() {
        assert!(
            w.frame.width >= CanvasLayout::MINIMUM_WIDTH,
            "too narrow: {:?}",
            w.frame
        );
        assert!(
            w.frame.height >= CanvasLayout::MINIMUM_HEIGHT,
            "too short: {:?}",
            w.frame
        );
        assert!(is_inside(w.frame, CANVAS), "left the canvas: {:?}", w.frame);
    }
}

#[test]
fn on_a_canvas_smaller_than_the_minimum_windows_get_the_minimum_size_at_the_canvas_origin() {
    let tiny = CanvasRect::new(10.0, 20.0, 100.0, 80.0);
    let minimum = CanvasRect::new(
        10.0,
        20.0,
        CanvasLayout::MINIMUM_WIDTH,
        CanvasLayout::MINIMUM_HEIGHT,
    );

    assert_eq!(CanvasLayout::placement(4000, 3000, 3, tiny), minimum);
    let mut layout = layout_of(&[window(), window(), window()]);
    layout.cascade(tiny);
    assert!(layout.windows().iter().all(|w| w.frame == minimum));
    layout.tile(tiny);
    assert!(layout.windows().iter().all(|w| w.frame == minimum));
}

#[test]
fn tile_gives_equal_cells_also_when_the_last_row_is_not_full() {
    for (count, columns, rows) in [(3_usize, 2_usize, 2_usize), (5, 3, 2)] {
        let mut layout = CanvasLayout::new();
        for _ in 0..count {
            layout.add(window());
        }
        layout.tile(CANVAS);
        let width = CANVAS.width / columns as f64;
        let height = CANVAS.height / rows as f64;
        let expected: Vec<CanvasRect> = (0..count)
            .map(|position| {
                CanvasRect::new(
                    (position % columns) as f64 * width,
                    (position / columns) as f64 * height,
                    width,
                    height,
                )
            })
            .collect();
        assert_eq!(frames(&layout), expected, "{count} windows");
    }
}

// MARK: CanvasLayoutKeyboardTests

#[test]
fn nudge_moves_by_the_offset() {
    let a = keyboard_window();
    let mut layout = layout_of(&[a]);
    layout.nudge(a.id, 20.0, -10.0, CANVAS);
    assert_eq!(layout.windows()[0].frame.x, 120.0);
    assert_eq!(layout.windows()[0].frame.y, 90.0);
}

#[test]
fn nudge_keeps_a_grabbable_edge_on_the_canvas() {
    let a = window_at(10.0, 5.0);
    let mut layout = layout_of(&[a]);
    layout.nudge(a.id, -5000.0, -5000.0, CANVAS);
    assert_eq!(layout.windows()[0].frame.x, 40.0 - 300.0);
    assert_eq!(layout.windows()[0].frame.y, 0.0);
    layout.nudge(a.id, 5000.0, 5000.0, CANVAS);
    assert_eq!(layout.windows()[0].frame.x, 960.0);
    assert_eq!(
        layout.windows()[0].frame.y,
        700.0 - CanvasLayout::TITLE_BAR_HEIGHT
    );
}

#[test]
fn resize_by_changes_width_and_height() {
    let a = keyboard_window();
    let mut layout = layout_of(&[a]);
    layout.resize_by(a.id, 40.0, -30.0, CANVAS);
    assert_eq!(
        layout.windows()[0].frame,
        CanvasRect::new(100.0, 100.0, 340.0, 170.0)
    );
}

#[test]
fn resize_by_stops_at_the_minimum_size() {
    let a = keyboard_window();
    let mut layout = layout_of(&[a]);
    layout.resize_by(a.id, -1000.0, -1000.0, CANVAS);
    assert_eq!(layout.windows()[0].frame.width, CanvasLayout::MINIMUM_WIDTH);
    assert_eq!(
        layout.windows()[0].frame.height,
        CanvasLayout::MINIMUM_HEIGHT
    );
}

#[test]
fn resize_by_stays_on_the_canvas() {
    let a = window_at(800.0, 600.0);
    let mut layout = layout_of(&[a]);
    layout.resize_by(a.id, 5000.0, 5000.0, CANVAS);
    assert_eq!(layout.windows()[0].frame, CANVAS);
}

#[test]
fn next_window_visits_every_visible_window_and_skips_minimized_ones() {
    let (a, b, c, hidden) = (
        keyboard_window(),
        keyboard_window(),
        keyboard_window(),
        keyboard_window(),
    );
    let mut layout = layout_of(&[a, b, hidden, c]);
    layout.minimize(hidden.id);
    layout.activate(c.id);
    layout.activate_next();
    assert_eq!(layout.active_id(), Some(a.id));
    layout.activate_next();
    assert_eq!(layout.active_id(), Some(b.id));
    layout.activate_next();
    assert_eq!(layout.active_id(), Some(c.id));
    assert_eq!(ids(&layout.minimized_windows()), vec![hidden.id]);
}

#[test]
fn previous_window_undoes_next_window() {
    let (a, b, c) = (keyboard_window(), keyboard_window(), keyboard_window());
    let mut layout = layout_of(&[a, b, c]);
    layout.activate_next();
    assert_eq!(layout.active_id(), Some(a.id));
    layout.activate_previous();
    assert_eq!(layout.active_id(), Some(c.id));
    assert_eq!(ids(layout.windows()), vec![a.id, b.id, c.id]);
    layout.activate_previous();
    assert_eq!(layout.active_id(), Some(b.id));
}

#[test]
fn previous_window_skips_a_minimized_window_between_visible_ones() {
    let (a, hidden, b, c) = (
        keyboard_window(),
        keyboard_window(),
        keyboard_window(),
        keyboard_window(),
    );
    let mut layout = layout_of(&[a, hidden, b, c]);
    layout.minimize(hidden.id);
    layout.activate_previous();
    // The front window c goes behind a; the minimized one keeps its place between a and b.
    assert_eq!(ids(layout.windows()), vec![c.id, a.id, hidden.id, b.id]);
    assert_eq!(layout.active_id(), Some(b.id));
    assert_eq!(ids(&layout.minimized_windows()), vec![hidden.id]);
}

#[test]
fn nudge_and_resize_of_an_unknown_window_change_nothing() {
    let mut layout = layout_of(&[keyboard_window()]);
    let before = layout.clone();
    layout.nudge(Uuid::new_v4(), 50.0, 50.0, CANVAS);
    layout.resize_by(Uuid::new_v4(), 50.0, 50.0, CANVAS);
    assert_eq!(layout, before);
}

#[test]
fn cycling_with_one_window_changes_nothing() {
    let a = keyboard_window();
    let mut layout = layout_of(&[a]);
    layout.activate_next();
    layout.activate_previous();
    assert_eq!(layout.active_id(), Some(a.id));
    assert_eq!(layout.windows().len(), 1);
}

// The reorder rule of the session restore (Swift: `CanvasLayout.reorder`, tested next to the session file there).
#[test]
fn reorder_puts_the_listed_windows_into_the_given_order_inside_their_slots() {
    let (a, b, c, d) = (window(), window(), window(), window());
    let mut layout = layout_of(&[a, b, c, d]);
    layout.reorder(&[c.id, a.id]);
    // The slots of a and c are 0 and 2: c takes slot 0, a takes slot 2; b and d stay.
    assert_eq!(ids(layout.windows()), vec![c.id, b.id, a.id, d.id]);
    assert_eq!(layout.active_id(), Some(d.id));
    // An unknown id and a repeated id are skipped.
    layout.reorder(&[Uuid::new_v4(), c.id, c.id]);
    assert_eq!(ids(layout.windows()), vec![c.id, b.id, a.id, d.id]);
}
