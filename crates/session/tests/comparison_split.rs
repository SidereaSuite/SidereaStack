//! Ported from `ComparisonSplitTests` (SwiftPM, SidereaSessionTests, SIDEREA-113 and 212): the divider of a before/after comparison and
//! the geometry it is drawn by.

use stack_session::{ComparisonLayout, ComparisonSplit, PreviewRegion, ZoomComparisonLayout};

const NAN: f64 = f64::NAN;
const INF: f64 = f64::INFINITY;

fn split(fraction: f64) -> ComparisonSplit {
    ComparisonSplit::new(fraction)
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-12
}

#[test]
fn starts_in_the_middle() {
    assert_eq!(ComparisonSplit::default().fraction(), 0.5);
    assert_eq!(ComparisonSplit::default().percent(), 50);
}

#[test]
fn stays_within_ten_and_ninety_percent_of_the_image() {
    assert_eq!(ComparisonSplit::MINIMUM_FRACTION, 0.1);
    assert_eq!(ComparisonSplit::MAXIMUM_FRACTION, 0.9);
    assert_eq!(split(-0.3).fraction(), 0.1);
    assert_eq!(split(0.0).fraction(), 0.1);
    assert_eq!(split(1.0).fraction(), 0.9);
    assert_eq!(split(1.7).fraction(), 0.9);
    assert_eq!(ComparisonSplit::default().moved(2.0).fraction(), 0.9);
    assert_eq!(ComparisonSplit::default().moved(-2.0).fraction(), 0.1);
    assert_eq!(ComparisonSplit::default().moved(-1.0).fraction(), 0.1);
    // Anything between the limits is free, the limits themselves included.
    assert_eq!(split(0.1).fraction(), 0.1);
    assert_eq!(split(0.9).fraction(), 0.9);
    assert_eq!(split(0.25).fraction(), 0.25);
}

#[test]
fn non_finite_falls_back_to_the_middle() {
    assert_eq!(split(NAN).fraction(), 0.5);
    assert_eq!(split(INF).fraction(), 0.5);
}

#[test]
fn drag_converts_screen_points_to_image_fraction() {
    // A 1000 pt wide image on screen: 100 pt to the right is a tenth of the width.
    let moved = split(0.5).dragged(100.0, 1000.0);
    assert!(near(moved.fraction(), 0.6));
    assert_eq!(split(0.5).dragged(100.0, 0.0).fraction(), 0.5);
}

#[test]
fn percent_rounds() {
    assert_eq!(split(0.126).percent(), 13);
    assert_eq!(split(0.0).percent(), 10);
    assert_eq!(split(1.0).percent(), 90);
}

#[test]
fn a_non_finite_move_leaves_the_divider_or_stops_it_at_a_limit() {
    let s = split(0.3);
    assert_eq!(s.moved(NAN), s);
    assert_eq!(s.moved(INF).fraction(), 0.9);
    assert_eq!(s.moved(-INF).fraction(), 0.1);
    assert_eq!(s.dragged(NAN, 1000.0), s);
    assert_eq!(s.dragged(INF, 1000.0).fraction(), 0.9);
    assert_eq!(s.dragged(-INF, 1000.0).fraction(), 0.1);
}

#[test]
fn a_drag_to_the_left_or_past_a_limit_stops_at_the_limit_and_an_unusable_width_moves_nothing() {
    let s = split(0.5);
    assert!(near(s.dragged(-300.0, 1000.0).fraction(), 0.2));
    assert_eq!(s.dragged(900.0, 1000.0).fraction(), 0.9);
    assert_eq!(s.dragged(-900.0, 1000.0).fraction(), 0.1);
    assert_eq!(s.dragged(100.0, -1000.0), s);
    assert_eq!(s.dragged(100.0, INF), s);
    assert_eq!(s.dragged(100.0, NAN), s);
}

#[test]
fn a_key_press_and_a_screen_reader_step_move_by_their_share() {
    assert!(near(
        split(0.5).moved(ComparisonSplit::KEY_STEP).fraction(),
        0.51
    ));
    assert!(near(
        split(0.5).moved(-ComparisonSplit::ADJUST_STEP).fraction(),
        0.45
    ));
}

// MARK: ComparisonLayoutTests

/// A 400 × 200 px image at 100 % in the middle of a 1000 × 800 pt viewport spans 300...700 across and 300...500 down.
fn small(fraction: f64) -> ComparisonLayout {
    ComparisonLayout::new(1000.0, 800.0, 400.0, 200.0, 1.0, 0.5, 0.5, split(fraction))
}

#[test]
fn an_image_narrower_than_the_viewport_is_split_at_the_divider() {
    let layout = small(0.5);
    assert_eq!(layout.scaled_image_width, 400.0);
    assert_eq!(layout.line_x, 500.0);
    assert!(layout.is_line_visible);
    assert_eq!(layout.current_left, 300.0);
    assert_eq!(layout.current_width, 200.0);
    assert_eq!(layout.preview_left, 500.0);
    assert_eq!(layout.preview_width, 200.0);
    // The image is lower than the viewport: line and badges stay on it, not on the empty canvas above and below.
    assert_eq!(layout.visible_top, 300.0);
    assert_eq!(layout.visible_height, 200.0);
}

#[test]
fn at_the_tightest_splits_a_tenth_of_the_image_is_on_one_side_and_nine_tenths_on_the_other() {
    let left = small(0.0);
    assert_eq!(left.line_x, 340.0);
    assert_eq!(left.current_width, 40.0);
    assert_eq!(left.preview_left, 340.0);
    assert_eq!(left.preview_width, 360.0);
    let right = small(1.0);
    assert_eq!(right.line_x, 660.0);
    assert_eq!(right.current_left, 300.0);
    assert_eq!(right.current_width, 360.0);
    assert_eq!(right.preview_width, 40.0);
}

fn zoomed(fraction: f64) -> ComparisonLayout {
    ComparisonLayout::new(
        800.0,
        600.0,
        1000.0,
        1000.0,
        2.0,
        0.25,
        0.25,
        split(fraction),
    )
}

#[test]
fn a_zoomed_and_scrolled_image_is_split_within_the_viewport() {
    // 1000 px at 200 % is 2000 pt wide; with a quarter of it in the middle of an 800 pt viewport it starts at -100.
    let near_edge = zoomed(0.1);
    assert_eq!(near_edge.scaled_image_width, 2000.0);
    assert_eq!(near_edge.line_x, 100.0);
    assert!(near_edge.is_line_visible);
    assert_eq!(near_edge.current_left, 0.0);
    assert_eq!(near_edge.current_width, 100.0);
    assert_eq!(near_edge.preview_left, 100.0);
    assert_eq!(near_edge.preview_width, 700.0);
    // 2000 pt high with a quarter of it in the middle of 600 pt: it starts at -200 and fills the viewport.
    assert_eq!(near_edge.visible_top, 0.0);
    assert_eq!(near_edge.visible_height, 600.0);
    // The middle of the image is scrolled out on the right: the divider is not drawn, the whole viewport is the current state.
    let far = zoomed(0.5);
    assert_eq!(far.line_x, 900.0);
    assert!(!far.is_line_visible);
    assert_eq!(far.current_width, 800.0);
    assert_eq!(far.preview_width, 0.0);
}

#[test]
fn a_divider_scrolled_out_on_the_left_leaves_the_visible_image_to_the_preview() {
    // 2000 pt wide, scrolled to 90 %: the image spans -1400...600 in the 800 pt viewport.
    let layout = ComparisonLayout::new(800.0, 600.0, 1000.0, 1000.0, 2.0, 0.9, 0.5, split(0.5));
    assert_eq!(layout.line_x, -400.0);
    assert!(!layout.is_line_visible);
    assert_eq!(layout.current_width, 0.0);
    assert_eq!(layout.preview_left, 0.0);
    assert_eq!(layout.preview_width, 600.0);
}

#[test]
fn an_image_scrolled_up_shows_only_its_lower_part_at_the_top_of_the_viewport() {
    // 1000 px high at 200 % is 2000 pt; with 90 % of it in the middle of 600 pt it spans -1500...500.
    let layout = ComparisonLayout::new(800.0, 600.0, 1000.0, 1000.0, 2.0, 0.5, 0.9, split(0.5));
    assert_eq!(layout.visible_top, 0.0);
    assert_eq!(layout.visible_height, 500.0);
}

#[test]
fn a_very_narrow_image_is_split_still_and_the_badges_get_what_is_left() {
    let layout = ComparisonLayout::new(1000.0, 800.0, 10.0, 10.0, 1.0, 0.5, 0.5, split(0.5));
    assert_eq!(layout.line_x, 500.0);
    assert_eq!(layout.current_width, 5.0);
    assert_eq!(layout.preview_width, 5.0);
}

#[test]
fn sizes_that_are_not_usable_show_no_divider_and_no_badges() {
    let layout = |viewport: f64, image: f64, magnification: f64, center: f64| {
        ComparisonLayout::new(
            viewport,
            viewport,
            image,
            image,
            magnification,
            center,
            center,
            split(0.5),
        )
    };
    let broken = [
        layout(1000.0, 400.0, NAN, 0.5),
        layout(1000.0, 400.0, INF, 0.5),
        layout(1000.0, 400.0, 0.0, 0.5),
        layout(1000.0, 400.0, -1.0, 0.5),
        layout(1000.0, NAN, 1.0, 0.5),
        layout(1000.0, 0.0, 1.0, 0.5),
        layout(1000.0, -400.0, 1.0, 0.5),
        layout(0.0, 400.0, 1.0, 0.5),
        layout(INF, 400.0, 1.0, 0.5),
        layout(1000.0, 400.0, 1.0, NAN),
        layout(1000.0, 400.0, 1.0, -INF),
    ];
    for layout in broken {
        assert!(!layout.is_line_visible);
        assert_eq!(layout.current_width, 0.0);
        assert_eq!(layout.preview_width, 0.0);
        assert_eq!(layout.visible_height, 0.0);
        for value in [
            layout.line_x,
            layout.current_left,
            layout.preview_left,
            layout.visible_top,
            layout.scaled_image_width,
        ] {
            assert!(value.is_finite());
        }
    }
}

// MARK: ComparisonSplitVisibilityTests

/// A 1000 px wide image at 4× in a 800 pt wide window, centered on x = 0.5: it spans −1600 … 2400 on screen.
fn kept(fraction: f64, center_x: f64, inset: f64) -> ComparisonSplit {
    split(fraction).keeping_visible(800.0, 1000.0, 4.0, center_x, inset)
}

#[test]
fn a_divider_in_view_stays_where_it_is() {
    // 0.5 of 4000 pt, from −1600: x = 400, the middle of the window.
    assert_eq!(kept(0.5, 0.5, 14.0), split(0.5));
}

#[test]
fn a_divider_that_left_the_window_follows_its_edge() {
    // Centered on 0.5 the window shows 0.4 … 0.6 of the image. The divider at 0.25 lies left of it: it sits `inset` inside the edge.
    assert!((kept(0.25, 0.5, 14.0).fraction() - (0.4 + 14.0 / 4000.0)).abs() < 1e-12);
    assert!((kept(0.8, 0.5, 14.0).fraction() - (0.6 - 14.0 / 4000.0)).abs() < 1e-12);
}

#[test]
fn zoomed_into_an_edge_the_divider_may_lie_beyond_the_limits() {
    // At 40× centered on 2 % the window shows 1 … 3 % of the image: a divider at 90 % comes to the right edge of the window, at 2.9 %.
    let corner = split(0.9).keeping_visible(800.0, 1000.0, 40.0, 0.02, 14.0);
    assert!((corner.fraction() - (0.03 - 14.0 / 40000.0)).abs() < 1e-12);
    assert!(corner.fraction() < ComparisonSplit::MINIMUM_FRACTION);
    // A drag from there is not pulled back to the 10 % limit; it moves on inwards, and no further out than where it stands.
    assert!(corner.moved(0.001).fraction() > corner.fraction());
    assert_eq!(corner.moved(-1.0), corner);
}

#[test]
fn a_nonsense_view_leaves_it_alone() {
    let s = split(0.3);
    assert_eq!(s.keeping_visible(0.0, 1000.0, 4.0, 0.5, 14.0), s);
    assert_eq!(s.keeping_visible(800.0, 1000.0, NAN, 0.5, 14.0), s);
    // Less than 2 × inset of the picture in view: nothing to keep the line inside.
    assert_eq!(s.keeping_visible(800.0, 10.0, 1.0, 0.5, 14.0), s);
}

// MARK: ZoomComparisonLayoutTests

/// A 1000 × 800 image at 4× in an 800 × 600 window, centered on its middle: the window shows image x 400…600, y 325…475.
fn zoom_layout(
    region: PreviewRegion,
    fraction: f64,
    magnification: f64,
    viewport: f64,
    center_x: f64,
    center_y: f64,
) -> ZoomComparisonLayout {
    ZoomComparisonLayout::new(
        viewport,
        600.0,
        1000.0,
        800.0,
        magnification,
        center_x,
        center_y,
        region,
        split(fraction),
    )
}

fn region(x: usize, y: usize, width: usize, height: usize) -> PreviewRegion {
    PreviewRegion::new(x, y, width, height).unwrap()
}

#[test]
fn a_region_that_fills_the_window_sits_at_its_corner() {
    let placed = zoom_layout(region(400, 325, 200, 150), 0.5, 4.0, 800.0, 0.5, 0.5);
    // originX = (400 − 0.5·1000)·4 + 800/2 = −400 + 400 = 0, originY = (325 − 0.5·800)·4 + 600/2 = −300 + 300 = 0; 200·4 × 150·4.
    assert!(placed.origin_x == 0.0 && placed.origin_y == 0.0);
    assert!(placed.width == 800.0 && placed.height == 600.0);
    // The divider at 0.5 stands at (0.5 − 0.5)·1000·4 + 400 = 400: half of the window on each side; 0.5·1000 − 400 = 100 image px in.
    assert!(placed.left_width == 400.0 && placed.right_width == 400.0);
    assert_eq!(placed.split_in_region, 100.0);
}

#[test]
fn a_smaller_region_is_placed_inside_the_window() {
    let placed = zoom_layout(region(450, 350, 100, 75), 0.5, 4.0, 800.0, 0.5, 0.5);
    // originX = (450 − 500)·4 + 400 = 200, originY = (350 − 400)·4 + 300 = 100; 100·4 × 75·4.
    assert!(placed.origin_x == 200.0 && placed.origin_y == 100.0);
    assert!(placed.width == 400.0 && placed.height == 300.0);
    // The divider is still at 400 in the window; in the region it lies 500 − 450 = 50 image px in (= 400 − 200 = 200 pt).
    assert!(placed.left_width == 400.0 && placed.right_width == 400.0);
    assert_eq!(placed.split_in_region, 50.0);
}

#[test]
fn a_divider_outside_the_window_gives_one_side_all_of_it() {
    let r = region(400, 325, 200, 150);
    // 0.25: x = (0.25 − 0.5)·4000 + 400 = −600, left of the window; in the region 250 − 400 = −150 → 0.
    let left = zoom_layout(r, 0.25, 4.0, 800.0, 0.5, 0.5);
    assert!(left.left_width == 0.0 && left.right_width == 800.0 && left.split_in_region == 0.0);
    // 0.9: x = 0.4·4000 + 400 = 2000, right of the window; in the region 900 − 400 = 500 → the region's width 200.
    let right = zoom_layout(r, 0.9, 4.0, 800.0, 0.5, 0.5);
    assert!(
        right.left_width == 800.0 && right.right_width == 0.0 && right.split_in_region == 200.0
    );
}

#[test]
fn a_view_centered_off_the_middle_shifts_the_region_and_the_divider() {
    // Centered on (0.25, 0.75), the window shows image x 150…350, y 525…675; the region lies left of and above the middle of the image.
    let placed = zoom_layout(region(100, 500, 200, 150), 0.28125, 4.0, 800.0, 0.25, 0.75);
    assert!(placed.origin_x == -200.0 && placed.origin_y == -100.0);
    assert!(placed.width == 800.0 && placed.height == 600.0);
    // The divider at 0.28125 (= 9/32, exact in binary) stands at (0.28125 − 0.25)·1000·4 + 400 = 525; in the region it lies 181.25 px in.
    assert!(placed.left_width == 525.0 && placed.right_width == 275.0);
    assert_eq!(placed.split_in_region, 181.25);
}

#[test]
fn a_center_that_is_not_finite_shows_nothing() {
    let r = region(400, 325, 200, 150);
    for (center_x, center_y) in [(NAN, 0.5), (INF, 0.5), (0.5, NAN), (0.5, -INF), (NAN, INF)] {
        let broken = zoom_layout(r, 0.5, 4.0, 800.0, center_x, center_y);
        assert!(
            broken.origin_x == 0.0
                && broken.origin_y == 0.0
                && broken.width == 0.0
                && broken.height == 0.0
        );
        assert!(
            broken.left_width == 0.0 && broken.right_width == 0.0 && broken.split_in_region == 0.0
        );
    }
}

#[test]
fn a_view_that_is_not_there_shows_nothing() {
    let r = region(400, 325, 200, 150);
    for broken in [
        zoom_layout(r, 0.5, NAN, 800.0, 0.5, 0.5),
        zoom_layout(r, 0.5, 0.0, 800.0, 0.5, 0.5),
        zoom_layout(r, 0.5, 4.0, 0.0, 0.5, 0.5),
    ] {
        assert!(
            broken.width == 0.0
                && broken.height == 0.0
                && broken.left_width == 0.0
                && broken.right_width == 0.0
        );
        assert!(broken.origin_x == 0.0 && broken.origin_y == 0.0 && broken.split_in_region == 0.0);
    }
}

// MARK: ComparisonSplitVisibilityEdgeTests

/// The divider of a view zoomed 40× into the left corner (centerX 0.02): the window shows 1 … 3 % of the image, and a divider at 0.9 comes to
/// its right edge: 0.03 − 14 / 40 000 = 0.02965, left of the 10 % limit.
fn before_the_lower_limit() -> ComparisonSplit {
    split(0.9).keeping_visible(800.0, 1000.0, 40.0, 0.02, 14.0)
}

/// The same 40× zoom at the right edge (centerX 0.98): the window shows 97 … 99 %, and a divider at 0.5 comes to its left edge:
/// imageLeft = 400 − 0.98 · 40 000 = −38 800, so (14 + 38 800) / 40 000 = 0.97035, right of the 90 % limit.
fn beyond_the_upper_limit() -> ComparisonSplit {
    split(0.5).keeping_visible(800.0, 1000.0, 40.0, 0.98, 14.0)
}

#[test]
fn a_picture_entirely_outside_the_window_leaves_the_divider_alone() {
    let s = split(0.25);
    assert_eq!(kept(0.25, 5.0, 14.0), s);
    assert_eq!(kept(0.25, -5.0, 14.0), s);
}

#[test]
fn a_negative_inset_is_not_an_inset() {
    // At 0.25 the divider is out of view (x = −600), so a valid inset moves it; a negative one leaves it.
    let s = split(0.25);
    assert_eq!(kept(0.25, 0.5, -14.0), s);
    assert_ne!(kept(0.25, 0.5, 14.0), s);
}

#[test]
fn without_an_inset_the_divider_stops_at_the_window_edge() {
    // The window's left edge is image x = 1600 of 4000 pt = 0.4.
    assert!((kept(0.25, 0.5, 0.0).fraction() - 0.4).abs() < 1e-12);
    // The right edge is x = 800 → (800 + 1600) / 4000 = 0.6.
    assert!((kept(0.8, 0.5, 0.0).fraction() - 0.6).abs() < 1e-12);
}

#[test]
fn a_divider_at_the_far_limits_is_kept_like_any_other() {
    // A fraction of 0 or 1 is held at 0.1 / 0.9 when the split is made. 0.1: x = −1600 + 400 = −1200, left of the window.
    assert!((kept(0.0, 0.5, 14.0).fraction() - 1614.0 / 4000.0).abs() < 1e-12);
    // 0.9: x = −1600 + 3600 = 2000, right of the window → (800 − 14 + 1600) / 4000.
    assert!((kept(1.0, 0.5, 14.0).fraction() - 2386.0 / 4000.0).abs() < 1e-12);
}

#[test]
fn keeping_it_in_view_twice_changes_nothing() {
    let corner = before_the_lower_limit();
    assert!((corner.fraction() - (0.03 - 14.0 / 40000.0)).abs() < 1e-12);
    let again = corner.keeping_visible(800.0, 1000.0, 40.0, 0.02, 14.0);
    assert_eq!(again, corner);
}

#[test]
fn an_infinite_move_from_before_the_lower_limit_goes_to_the_upper_limit_or_stays() {
    let corner = before_the_lower_limit();
    // Right: to the 90 % limit; left: it is already further out than the 10 % limit, so it stays where it is.
    assert_eq!(corner.moved(INF).fraction(), 0.9);
    assert_eq!(corner.moved(-INF), corner);
    assert_eq!(corner.moved(NAN), corner);
}

#[test]
fn an_infinite_move_from_beyond_the_upper_limit_goes_to_the_lower_limit_or_stays() {
    let far = beyond_the_upper_limit();
    assert!((far.fraction() - 38814.0 / 40000.0).abs() < 1e-12);
    assert_eq!(far.moved(-INF).fraction(), 0.1);
    assert_eq!(far.moved(INF), far);
}

#[test]
fn dragging_from_beyond_the_limits_starts_from_where_the_divider_stands() {
    // The pointer moves 40 pt on a picture that is 40 000 pt wide: 0.001 of it.
    let far = beyond_the_upper_limit();
    assert!((far.dragged(-40.0, 40000.0).fraction() - (far.fraction() - 0.001)).abs() < 1e-12);
    // Further out than where it stands it does not go; a huge drag inwards ends at the 10 % limit.
    assert_eq!(far.dragged(100.0, 40000.0), far);
    assert_eq!(far.dragged(-1e9, 40000.0).fraction(), 0.1);
    assert_eq!(far.dragged(INF, 40000.0), far);
    assert_eq!(far.dragged(NAN, 40000.0), far);
    let corner = before_the_lower_limit();
    assert!((corner.dragged(40.0, 40000.0).fraction() - (corner.fraction() + 0.001)).abs() < 1e-12);
    assert_eq!(corner.dragged(-40.0, 40000.0), corner);
    assert_eq!(corner.dragged(-INF, 40000.0), corner);
    assert_eq!(corner.dragged(40.0, 0.0), corner);
    assert_eq!(corner.dragged(40.0, NAN), corner);
}

#[test]
fn kept_fraction_keeps_a_divider_beyond_the_limits() {
    assert_eq!(ComparisonSplit::kept(0.95).fraction(), 0.95);
    assert_eq!(ComparisonSplit::kept(0.02).fraction(), 0.02);
    assert_eq!(ComparisonSplit::kept(7.0).fraction(), 1.0);
    assert_eq!(ComparisonSplit::kept(-1.0).fraction(), 0.0);
    assert_eq!(ComparisonSplit::kept(NAN).fraction(), 0.5);
    assert_eq!(ComparisonSplit::kept(INF).fraction(), 0.5);
    // A divider `keeping_visible` carried out there comes back unchanged.
    let carried = ComparisonSplit::default().keeping_visible(1000.0, 1000.0, 4.0, 0.95, 14.0);
    assert_eq!(ComparisonSplit::kept(carried.fraction()), carried);
}
