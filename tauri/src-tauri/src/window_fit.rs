//! The size of the window on the screen it opens on (SIDEREA-251).
//!
//! The default size is made for a 13-inch MacBook with the menu bar and the Dock showing (1280 x 800 points); a smaller screen cuts it. The
//! least size scales with the Text Size setting like the Swift app's `UIScale.minimumWindowSize`, but never beyond the usable area, so a large
//! text size does not push the window off a small display.

/// A size in logical points.
pub type Size = (f64, f64);

/// The window's size when it opens, before the screen cuts it. Also in `tauri.conf.json`.
pub const DEFAULT_SIZE: Size = (1200.0, 700.0);

/// The least size at the 100 % text size. Also in `tauri.conf.json`.
pub const BASE_MINIMUM: Size = (900.0, 560.0);

/// The least window size for a text size (`1.0` is 100 %), at most the usable area of the screen.
pub fn minimum_size(scale: f64, work_area: Size) -> Size {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    (
        (BASE_MINIMUM.0 * scale).min(work_area.0),
        (BASE_MINIMUM.1 * scale).min(work_area.1),
    )
}

/// The size the window opens with: the default, cut to the usable area, and never below the least size.
pub fn initial_size(work_area: Size, scale: f64) -> Size {
    let minimum = minimum_size(scale, work_area);
    (
        DEFAULT_SIZE.0.min(work_area.0).max(minimum.0),
        DEFAULT_SIZE.1.min(work_area.1).max(minimum.1),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The usable area of a 13-inch MacBook at 1280 x 800 points: the menu bar (24 pt) and the Dock (about 70 pt) are gone.
    const MACBOOK_13: Size = (1280.0, 706.0);

    #[test]
    fn the_default_size_fits_a_13_inch_macbook() {
        let (width, height) = initial_size(MACBOOK_13, 1.0);
        assert!(width <= MACBOOK_13.0 && height <= MACBOOK_13.1);
        assert_eq!((width, height), DEFAULT_SIZE);
    }

    #[test]
    fn a_smaller_screen_cuts_the_default() {
        assert_eq!(initial_size((1024.0, 640.0), 1.0), (1024.0, 640.0));
    }

    #[test]
    fn a_large_screen_keeps_the_default() {
        assert_eq!(initial_size((2560.0, 1400.0), 1.0), DEFAULT_SIZE);
    }

    #[test]
    fn the_least_size_grows_with_the_text_size() {
        assert_eq!(minimum_size(1.0, (2560.0, 1400.0)), BASE_MINIMUM);
        assert_eq!(minimum_size(1.5, (2560.0, 1400.0)), (1350.0, 840.0));
    }

    #[test]
    fn the_least_size_never_passes_the_usable_area() {
        assert_eq!(minimum_size(1.5, MACBOOK_13), (1280.0, 706.0));
        // The window then opens at the least size, which is the whole area.
        assert_eq!(initial_size(MACBOOK_13, 1.5), (1280.0, 706.0));
    }

    #[test]
    fn a_nonsense_scale_counts_as_100_percent() {
        assert_eq!(minimum_size(0.0, (2560.0, 1400.0)), BASE_MINIMUM);
        assert_eq!(minimum_size(f64::NAN, (2560.0, 1400.0)), BASE_MINIMUM);
    }

    #[test]
    fn the_least_size_of_the_100_percent_window_fits_the_13_inch_macbook() {
        assert!(BASE_MINIMUM.0 <= MACBOOK_13.0 && BASE_MINIMUM.1 <= MACBOOK_13.1);
    }
}
