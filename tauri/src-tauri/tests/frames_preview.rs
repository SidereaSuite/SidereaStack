//! The preview and the loupe of the Frames step without a window (SIDEREA-257): the size a picture comes in, the region a loupe cuts and how
//! far the cache goes. Tiny synthetic frames in temp folders.

mod frames_support;

use frames_support::{Spec, TempDir, write_frame};
use stack_app_lib::frames::preview::{CACHE_LIMIT, LoupeRequest, Previews};

fn request(
    url: &std::path::Path,
    x: f64,
    y: f64,
    zoom: usize,
    panel: usize,
    mode: &str,
) -> LoupeRequest {
    LoupeRequest {
        url: url.to_string_lossy().into_owned(),
        x,
        y,
        zoom,
        panel,
        mode: mode.into(),
        auto_stretch: true,
    }
}

#[test]
fn a_preview_says_its_own_size_and_the_size_of_the_frame() {
    let root = TempDir::new();
    let frame = write_frame(&root.join("f"), "a.fits", &Spec::light().size(64, 48));
    let picture = Previews::default().preview(&frame, true).unwrap();
    assert_eq!(
        picture.header,
        [64, 48, 64, 48],
        "a small frame is not enlarged"
    );
    assert_eq!(picture.rgba.len(), 64 * 48 * 4);
    let bytes = picture.into_bytes();
    assert_eq!(
        bytes.len(),
        16 + 64 * 48 * 4,
        "four 32-bit numbers, then the pixels"
    );
    assert_eq!(u32::from_le_bytes(bytes[0..4].try_into().unwrap()), 64);
    assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()), 48);
}

#[test]
fn a_frame_that_is_not_there_is_an_error_not_a_panic() {
    let root = TempDir::new();
    assert!(
        Previews::default()
            .preview(&root.join("gone.fits"), true)
            .is_err()
    );
}

#[test]
fn the_loupe_cuts_a_region_of_panel_over_zoom_pixels_and_stays_inside_the_frame() {
    let root = TempDir::new();
    let frame = write_frame(&root.join("f"), "a.fits", &Spec::light().size(64, 48));
    let previews = Previews::default();
    for mode in ["stars", "preview"] {
        let middle = previews
            .loupe(&request(&frame, 0.5, 0.5, 4, 64, mode))
            .unwrap();
        let [_, _, x, y, width, height, frame_width, frame_height] = middle.header[..] else {
            panic!("eight numbers: {:?}", middle.header)
        };
        assert_eq!(
            (width, height),
            (16, 16),
            "a 64 point panel at 4× shows 16 pixels"
        );
        assert_eq!((frame_width, frame_height), (64, 48));
        assert!(x + width <= 64 && y + height <= 48);
        assert_eq!(
            middle.rgba.len(),
            (middle.header[0] * middle.header[1] * 4) as usize
        );

        let corner = previews
            .loupe(&request(&frame, 0.0, 0.0, 4, 64, mode))
            .unwrap();
        assert_eq!(
            (corner.header[2], corner.header[3]),
            (0, 0),
            "against the top left edge"
        );
        let far = previews
            .loupe(&request(&frame, 1.0, 1.0, 4, 64, mode))
            .unwrap();
        assert_eq!(
            (far.header[2] + far.header[4], far.header[3] + far.header[5]),
            (64, 48),
            "against the bottom right edge"
        );
    }
    previews.close_loupe();
}

#[test]
fn the_cache_keeps_the_last_frames_and_notices_a_changed_file() {
    let root = TempDir::new();
    let folder = root.join("f");
    let previews = Previews::default();
    let paths: Vec<_> = (0..CACHE_LIMIT + 2)
        .map(|index| {
            write_frame(
                &folder,
                &format!("f{index}.fits"),
                &Spec::light().size(16, 16),
            )
        })
        .collect();
    previews.prefetch(&paths);
    for path in &paths {
        assert!(previews.preview(path, false).is_ok());
    }
    // The same name with another size is another frame.
    write_frame(&folder, "f0.fits", &Spec::light().size(32, 24));
    assert_eq!(
        previews.preview(&paths[0], false).unwrap().header,
        [32, 24, 32, 24]
    );
}
