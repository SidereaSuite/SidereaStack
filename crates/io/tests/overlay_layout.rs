//! Swift: `OverlayLayoutTests`, the layout cases of `OverlayBorderTests` and `OverlayPlacementMoveTests` (SIDEREA-254).

mod overlay_support;

use overlay_support::{layout, plain_block, text_block};
use stack_io::export::overlay::{
    Overlay, OverlayAnchor, OverlayBlock, OverlayBorder, OverlayColor, OverlayContent,
    OverlayContext, OverlayLogo, OverlayPlacement, OverlayRect, OverlayReference, OverlayText,
};

fn first_frame(
    overlay: &Overlay,
    width: usize,
    height: usize,
) -> stack_io::export::overlay::OverlayBlockFrame {
    layout(overlay, width, height, &OverlayContext::default())
        .frames
        .remove(0)
}

#[test]
fn bottom_leading_text_sits_above_the_bottom_edge_by_its_margin() {
    // 1000 px high: font 30 px, two lines of 36 px, margin 20 px.
    let overlay = Overlay::new(None, vec![plain_block("abcd\nab")]);
    let frame = first_frame(&overlay, 2000, 1000);
    assert_eq!(frame.lines, vec!["abcd", "ab"]);
    assert_eq!(frame.font_size, 30.0);
    assert_eq!(frame.line_height, 36.0);
    assert_eq!(
        frame.rect,
        OverlayRect::new(20.0, 1000.0 - 72.0 - 20.0, 60.0, 72.0)
    );
}

#[test]
fn an_empty_text_block_is_one_empty_line_of_zero_width() {
    let frame = first_frame(&Overlay::new(None, vec![plain_block("")]), 2000, 1000);
    assert_eq!(frame.lines, vec![""]);
    assert_eq!(
        frame.rect,
        OverlayRect::new(20.0, 1000.0 - 36.0 - 20.0, 0.0, 36.0)
    );
}

#[test]
fn the_same_overlay_has_the_same_relative_layout_at_any_size() {
    let overlay = Overlay::new(
        None,
        vec![
            plain_block("Hello world"),
            text_block("Right", OverlayAnchor::TopTrailing, 2.0, 2.0, 3.0),
        ],
    );
    let big = layout(&overlay, 6000, 4000, &OverlayContext::default());
    let small = layout(&overlay, 1500, 1000, &OverlayContext::default());
    assert_eq!(big.frames.len(), 2);
    for (large, little) in big.frames.iter().zip(&small.frames) {
        assert!((large.rect.x / 4000.0 - little.rect.x / 1000.0).abs() < 1e-9);
        assert!((large.rect.y / 4000.0 - little.rect.y / 1000.0).abs() < 1e-9);
        assert!((large.rect.width / 4000.0 - little.rect.width / 1000.0).abs() < 1e-9);
        assert!((large.rect.height / 4000.0 - little.rect.height / 1000.0).abs() < 1e-9);
    }
}

#[test]
fn every_anchor_meets_its_edge_or_the_center() {
    // Width 2000, height 1000; one line "abcd" at 30 px is 60 x 36; margin 20 px.
    let center_x = (2000.0 - 60.0) / 2.0 + 20.0;
    let center_y = (1000.0 - 36.0) / 2.0 + 20.0;
    let right = 2000.0 - 60.0 - 20.0;
    let bottom = 1000.0 - 36.0 - 20.0;
    let expected = |anchor: OverlayAnchor| match anchor {
        OverlayAnchor::TopLeading => (20.0, 20.0),
        OverlayAnchor::Top => (center_x, 20.0),
        OverlayAnchor::TopTrailing => (right, 20.0),
        OverlayAnchor::Leading => (20.0, center_y),
        OverlayAnchor::Center => (center_x, center_y),
        OverlayAnchor::Trailing => (right, center_y),
        OverlayAnchor::BottomLeading => (20.0, bottom),
        OverlayAnchor::Bottom => (center_x, bottom),
        OverlayAnchor::BottomTrailing => (right, bottom),
    };
    for anchor in OverlayAnchor::ALL {
        let overlay = Overlay::new(None, vec![text_block("abcd", anchor, 2.0, 2.0, 3.0)]);
        let frame = first_frame(&overlay, 2000, 1000);
        assert_eq!(frame.rect.x, expected(anchor).0, "x of {anchor:?}");
        assert_eq!(frame.rect.y, expected(anchor).1, "y of {anchor:?}");
    }
}

#[test]
fn a_border_grows_the_canvas_and_shifts_picture_and_blocks() {
    // 1000 px high: 5 % = 50 px left/right/top, 10 % = 100 px at the bottom.
    let border = OverlayBorder::new(OverlayColor::BLACK, 5.0, 5.0, 10.0, 5.0);
    let result = layout(
        &Overlay::new(Some(border), vec![plain_block("abcd")]),
        2000,
        1000,
        &OverlayContext::default(),
    );
    assert_eq!(result.canvas_width, 2100);
    assert_eq!(result.canvas_height, 1150);
    assert_eq!(
        result.image_rect,
        OverlayRect::new(50.0, 50.0, 2000.0, 1000.0)
    );
    // Anchored to the picture, then moved by the border.
    assert_eq!(result.frames[0].rect.x, 50.0 + 20.0);
    assert_eq!(result.frames[0].rect.y, 50.0 + 1000.0 - 36.0 - 20.0);
}

#[test]
fn a_logo_keeps_its_aspect_ratio() {
    let logo = OverlayBlock::new(
        OverlayPlacement::new(
            OverlayAnchor::BottomTrailing,
            OverlayReference::Image,
            1.0,
            1.0,
            10.0,
        ),
        OverlayContent::Logo(OverlayLogo::new(3.0, Vec::new(), 1.0, None)),
    );
    let frame = first_frame(&Overlay::new(None, vec![logo]), 2000, 1000);
    assert_eq!(
        frame.rect,
        OverlayRect::new(2000.0 - 300.0 - 10.0, 1000.0 - 100.0 - 10.0, 300.0, 100.0)
    );
    assert!(frame.lines.is_empty());
}

#[test]
fn a_text_block_with_no_line_left_is_not_laid_out() {
    let overlay = Overlay::new(None, vec![plain_block("{Objekt}"), plain_block("kept")]);
    let result = layout(&overlay, 100, 100, &OverlayContext::default());
    assert_eq!(result.frames.len(), 1);
    assert_eq!(result.frames[0].lines, vec!["kept"]);
}

fn border() -> OverlayBorder {
    OverlayBorder::new(OverlayColor::rgb(1.0, 0.5, 0.0), 5.0, 5.0, 10.0, 5.0)
}

fn framed(anchor: OverlayAnchor, reference: OverlayReference) -> OverlayRect {
    let block = OverlayBlock::new(
        OverlayPlacement::new(anchor, reference, 2.0, 2.0, 3.0),
        OverlayContent::Text(OverlayText::with_text("abcd")),
    );
    first_frame(&Overlay::new(Some(border()), vec![block]), 2000, 1000).rect
}

#[test]
fn an_anchor_on_the_canvas_reaches_into_the_border() {
    // Canvas 2100 x 1150; the block is 60 x 36 px, margin 20 px.
    assert_eq!(
        framed(OverlayAnchor::BottomLeading, OverlayReference::Canvas),
        OverlayRect::new(20.0, 1150.0 - 36.0 - 20.0, 60.0, 36.0)
    );
    assert_eq!(
        framed(OverlayAnchor::BottomLeading, OverlayReference::Image),
        OverlayRect::new(50.0 + 20.0, 50.0 + 1000.0 - 36.0 - 20.0, 60.0, 36.0)
    );
}

#[test]
fn center_and_trailing_top_anchors_measure_from_their_reference_under_an_asymmetric_border() {
    // Picture 2000 x 1000; the border is 50 px top, 50 leading, 100 bottom, 50 trailing, so the canvas is 2100 x 1150 and the
    // picture starts at (50, 50). The block is 60 x 36 px, margin 20 px.
    assert_eq!(
        framed(OverlayAnchor::Center, OverlayReference::Canvas),
        OverlayRect::new(1040.0, 577.0, 60.0, 36.0)
    );
    assert_eq!(
        framed(OverlayAnchor::Center, OverlayReference::Image),
        OverlayRect::new(1040.0, 552.0, 60.0, 36.0)
    );
    assert_eq!(
        framed(OverlayAnchor::TopTrailing, OverlayReference::Canvas),
        OverlayRect::new(2020.0, 20.0, 60.0, 36.0)
    );
    assert_eq!(
        framed(OverlayAnchor::TopTrailing, OverlayReference::Image),
        OverlayRect::new(1970.0, 70.0, 60.0, 36.0)
    );
}

#[test]
fn the_canvas_is_the_picture_plus_the_border() {
    assert_eq!(Overlay::default().canvas_size(2000, 1000), (2000, 1000));
    assert_eq!(
        Overlay::new(Some(border()), vec![]).canvas_size(2000, 1000),
        (2100, 1150)
    );
    // Widths are a share of the picture's height, rounded to whole pixels (0.5 px up, on each of the four sides).
    assert_eq!(
        Overlay::new(Some(OverlayBorder::all(OverlayColor::BLACK, 1.0)), vec![])
            .canvas_size(150, 50),
        (152, 52)
    );
}

#[test]
fn a_width_above_the_limit_is_capped_at_half_the_picture_height() {
    let size = Overlay::new(Some(OverlayBorder::all(OverlayColor::BLACK, 80.0)), vec![])
        .canvas_size(100, 100);
    assert_eq!(size, (200, 200));
}

#[test]
fn a_huge_or_missing_width_from_a_stored_overlay_neither_crashes_nor_grows_the_canvas() {
    let huge = Overlay::new(
        Some(OverlayBorder::new(
            OverlayColor::BLACK,
            1e300,
            f64::INFINITY,
            f64::NAN,
            0.0,
        )),
        vec![],
    );
    assert_eq!(huge.canvas_size(100, 100), (150, 150));
}

#[test]
fn a_negative_width_counts_as_zero() {
    let overlay = Overlay::new(
        Some(OverlayBorder::new(OverlayColor::BLACK, -5.0, 0.0, 0.0, 0.0)),
        vec![],
    );
    assert_eq!(overlay.canvas_size(100, 100), (100, 100));
}

#[test]
fn a_leading_top_anchor_grows_its_margins_in_the_direction_of_the_move() {
    let moved = OverlayPlacement::new(
        OverlayAnchor::TopLeading,
        OverlayReference::Image,
        2.0,
        3.0,
        2.0,
    )
    .moved(1.0, 0.5);
    assert_eq!((moved.margin_x, moved.margin_y), (3.0, 3.5));
    assert_eq!(moved.anchor, OverlayAnchor::TopLeading);
}

#[test]
fn a_trailing_bottom_anchor_measures_from_the_other_side() {
    let moved = OverlayPlacement::new(
        OverlayAnchor::BottomTrailing,
        OverlayReference::Image,
        2.0,
        3.0,
        2.0,
    )
    .moved(1.0, 0.5);
    assert_eq!((moved.margin_x, moved.margin_y), (1.0, 2.5));
}

#[test]
fn a_centered_axis_shifts_right_and_down() {
    let moved = OverlayPlacement::new(
        OverlayAnchor::Center,
        OverlayReference::Image,
        0.0,
        0.0,
        2.0,
    )
    .moved(-2.0, 1.0);
    assert_eq!((moved.margin_x, moved.margin_y), (-2.0, 1.0));
}

#[test]
fn the_screen_offset_is_what_moved_added() {
    for anchor in OverlayAnchor::ALL {
        let before = OverlayPlacement::new(anchor, OverlayReference::Image, 2.0, 3.0, 2.0);
        let after = before.moved(1.5, -0.5);
        assert_eq!(after.screen_offset(&before), (1.5, -0.5), "{anchor:?}");
    }
    // Another anchor cannot be compared margin by margin.
    let other = OverlayPlacement::new(OverlayAnchor::Top, OverlayReference::Image, 2.0, 3.0, 2.0)
        .screen_offset(&OverlayPlacement::new(
            OverlayAnchor::Bottom,
            OverlayReference::Image,
            0.0,
            0.0,
            2.0,
        ));
    assert_eq!(other, (0.0, 0.0));
    // Nor can the same anchor measured from another reference.
    let other_reference =
        OverlayPlacement::new(OverlayAnchor::Top, OverlayReference::Canvas, 2.0, 3.0, 2.0)
            .screen_offset(&OverlayPlacement::new(
                OverlayAnchor::Top,
                OverlayReference::Image,
                0.0,
                0.0,
                2.0,
            ));
    assert_eq!(other_reference, (0.0, 0.0));
}

#[test]
fn repeated_nudges_leave_no_float_noise_and_stay_in_range() {
    let mut placement = OverlayPlacement::new(
        OverlayAnchor::TopLeading,
        OverlayReference::Image,
        0.0,
        0.0,
        2.0,
    );
    for _ in 0..3 {
        placement = placement.moved(0.1, 0.0);
    }
    assert_eq!(placement.margin_x, 0.3);
    assert_eq!(placement.moved(500.0, -500.0).margin_x, 100.0);
    assert_eq!(placement.moved(500.0, -500.0).margin_y, -100.0);
}
