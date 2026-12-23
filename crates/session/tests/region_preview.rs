//! Port of `PreviewRegionTests` and `RegionPreviewTests` (RegionPreviewTests.swift), without the step-mask test (masks have
//! their own ticket).

mod support;

use std::time::Duration;

use stack_core::{ImageBuffer, ParameterValues};
use stack_session::{PreviewRegion, PreviewRequest, PreviewStatus, Session};
use support::*;

#[test]
fn clips_a_visible_area_that_reaches_beyond_the_image() {
    let region = PreviewRegion::visible_area(-50.0, 90.0, 200.0, 100.0, 120, 150).unwrap();
    assert_eq!(
        (region.x(), region.y(), region.width(), region.height()),
        (0, 90, 120, 60)
    );
}

#[test]
fn cuts_a_large_area_down_around_its_center() {
    let region = PreviewRegion::visible_area(0.0, 0.0, 6000.0, 4000.0, 6000, 4000).unwrap();
    let pixels = region.width() * region.height();
    // Rounding the edges outwards may add a pixel or two on each side.
    assert!(pixels as f64 <= PreviewRegion::MAXIMUM_PIXELS as f64 * 1.003);
    assert!(pixels > PreviewRegion::MAXIMUM_PIXELS * 9 / 10);
    // Centered, and the aspect ratio of the view stays.
    assert!((region.x() as f64 + region.width() as f64 / 2.0 - 3000.0).abs() <= 1.0);
    assert!((region.y() as f64 + region.height() as f64 / 2.0 - 2000.0).abs() <= 1.0);
    assert!((region.width() as f64 / region.height() as f64 - 1.5).abs() < 0.01);
}

#[test]
fn nothing_visible_or_non_finite_gives_no_region() {
    assert_eq!(
        PreviewRegion::visible_area(500.0, 0.0, 100.0, 100.0, 400, 400),
        None
    );
    assert_eq!(
        PreviewRegion::visible_area(f64::NAN, 0.0, 100.0, 100.0, 400, 400),
        None
    );
    assert_eq!(
        PreviewRegion::visible_area(0.0, 0.0, f64::INFINITY, 100.0, 400, 400),
        None
    );
    assert_eq!(
        PreviewRegion::visible_area(0.0, 0.0, 0.0, 100.0, 400, 400),
        None
    );
}

#[test]
fn a_region_without_size_is_refused() {
    assert_eq!(PreviewRegion::new(0, 0, 0, 5), None);
    assert_eq!(PreviewRegion::new(0, 0, 5, 0), None);
    assert!(PreviewRegion::new(7, 3, 5, 5).is_some());
}

/// A 300 x 200 image whose pixel is `x + 1000 * y`, previewed by the probe module.
fn probe_session(wants_region: bool, fails_to_settle: bool) -> Session {
    let session = session_with(
        vec![Box::new(RegionProbeModule {
            wants_region,
            fails_to_settle,
        })],
        Duration::from_millis(10),
    );
    let mut pixels = vec![0.0; 300 * 200];
    for y in 0..200 {
        for x in 0..300 {
            pixels[y * 300 + x] = (x + 1000 * y) as f32;
        }
    }
    session.start(ImageBuffer::new(300, 200, 1, pixels).unwrap());
    session
}

fn run(session: &Session, region: Option<PreviewRegion>) {
    let mut request = PreviewRequest::new("test.region-probe", ParameterValues::new(), 64);
    request.region = region;
    session.start_live_preview(request).unwrap();
    wait_until(|| {
        snapshot(session).preview.revision > 0
            || snapshot(session).preview.status == PreviewStatus::Failed
    });
}

#[test]
fn runs_the_module_on_the_region_at_full_resolution() {
    let session = probe_session(true, false);
    let region = PreviewRegion::new(100, 50, 40, 30).unwrap();

    run(&session, Some(region));

    let (delivered, image) = session.preview_region_image().unwrap();
    assert_eq!(delivered, region);
    // Exactly the region's pixels, full resolution (not the 64-pixel shrunk copy), processed.
    assert_eq!((image.width(), image.height()), (40, 30));
    assert_eq!(image.pixels()[0], (100 + 1000 * 50) as f32 + 1.0);
    assert_eq!(image.pixels()[29 * 40 + 39], (139 + 1000 * 79) as f32 + 1.0);
    let preview = snapshot(&session).preview;
    assert_eq!(preview.region, Some(region));
    assert!(session.preview_after_image().is_none());
}

#[test]
fn a_region_at_the_border_is_processed_without_the_context_it_lacks() {
    let session = probe_session(true, false);
    let region = PreviewRegion::new(0, 0, 20, 20).unwrap();

    run(&session, Some(region));

    let (_, image) = session.preview_region_image().unwrap();
    assert_eq!(image.width(), 20);
    assert_eq!(image.pixels()[0], 1.0);
}

#[test]
fn a_module_that_does_not_ask_for_it_is_previewed_on_the_shrunk_copy() {
    let session = probe_session(false, false);

    run(&session, Some(PreviewRegion::new(100, 50, 40, 30).unwrap()));

    assert!(session.preview_region_image().is_none());
    assert_eq!(session.preview_after_image().unwrap().width(), 60);
}

#[test]
fn without_a_region_the_shrunk_copy_is_used() {
    let session = probe_session(true, false);

    run(&session, None);

    assert!(session.preview_region_image().is_none());
    assert_eq!(session.preview_after_image().unwrap().width(), 60);
    assert_eq!(snapshot(&session).preview.region, None);
}

#[test]
fn a_failure_of_the_module_comes_through_the_status() {
    let session = probe_session(true, true);

    run(&session, Some(PreviewRegion::new(100, 50, 40, 30).unwrap()));

    let preview = snapshot(&session).preview;
    assert_eq!(preview.status, PreviewStatus::Failed);
    assert_eq!(preview.error.as_deref(), Some("no stars"));
    assert!(session.preview_region_image().is_none());
}

#[test]
fn a_region_outside_the_image_is_a_failure_not_a_crash() {
    let session = probe_session(true, false);

    run(
        &session,
        Some(PreviewRegion::new(290, 190, 40, 30).unwrap()),
    );

    let preview = snapshot(&session).preview;
    assert_eq!(preview.status, PreviewStatus::Failed);
    assert!(preview.error.is_some());
}

#[test]
fn a_normal_picture_replaces_the_region_picture() {
    let session = probe_session(true, false);
    run(&session, Some(PreviewRegion::new(100, 50, 40, 30).unwrap()));
    assert!(session.preview_region_image().is_some());

    let revision = snapshot(&session).preview.revision;
    session
        .start_live_preview(PreviewRequest::new(
            "test.region-probe",
            ParameterValues::new(),
            64,
        ))
        .unwrap();
    wait_until(|| snapshot(&session).preview.revision > revision);

    assert!(session.preview_region_image().is_none());
    assert_eq!(snapshot(&session).preview.region, None);
}
