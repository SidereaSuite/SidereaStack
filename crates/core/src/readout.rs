//! Swift: `PixelReadout`.

use crate::image_buffer::ImageBuffer;

/// One channel of a [`PixelReadout`]: its letter and its value as text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadoutChannel {
    pub label: String,
    pub value: String,
}

/// What the pixel readout of an image shows for one pixel: its position and its value per channel. The image view
/// draws it and reads it to assistive technology from this one source, so the two cannot drift apart.
///
/// Nothing here is translated on purpose: the channel letters (R, G, B; K for a mono image) and the "x / y" layout are
/// notation, like the numbers; only the decimal separator follows the locale, which the caller names (Swift asked
/// `Locale`, the standard library knows none).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PixelReadout {
    pub x: usize,
    pub y: usize,
    pub channels: Vec<ReadoutChannel>,
}

impl PixelReadout {
    /// The readout of pixel (`x`, `y`) of `image` with a dot as decimal separator; values have four decimals. `None`
    /// if the pixel lies outside the image.
    pub fn of(image: &ImageBuffer, x: i64, y: i64) -> Option<PixelReadout> {
        PixelReadout::with_decimal_separator(image, x, y, '.')
    }

    /// [`PixelReadout::of`] with the decimal separator of the user's locale (`,` for German).
    pub fn with_decimal_separator(
        image: &ImageBuffer,
        x: i64,
        y: i64,
        separator: char,
    ) -> Option<PixelReadout> {
        let column = usize::try_from(x).ok().filter(|&x| x < image.width())?;
        let row = usize::try_from(y).ok().filter(|&y| y < image.height())?;
        let labels: &[&str] = if image.channel_count() == 3 {
            &["R", "G", "B"]
        } else {
            &["K"]
        };
        let channels = labels
            .iter()
            .enumerate()
            .map(|(channel, label)| {
                let value = image.pixels()
                    [image.channel_range(channel).start + row * image.width() + column];
                let mut text = format!("{value:.4}");
                if separator != '.' {
                    text = text.replace('.', &separator.to_string());
                }
                ReadoutChannel {
                    label: (*label).to_string(),
                    value: text,
                }
            })
            .collect();
        Some(PixelReadout {
            x: column,
            y: row,
            channels,
        })
    }

    /// The position as shown: "12 / 34".
    pub fn position_text(&self) -> String {
        format!("{} / {}", self.x, self.y)
    }

    /// The whole readout in one line, for a screen reader: "12 / 34, R 0.1000, G 0.2000, B 0.3000".
    pub fn spoken_text(&self) -> String {
        let mut parts = vec![self.position_text()];
        parts.extend(
            self.channels
                .iter()
                .map(|channel| format!("{} {}", channel.label, channel.value)),
        );
        parts.join(", ")
    }
}
