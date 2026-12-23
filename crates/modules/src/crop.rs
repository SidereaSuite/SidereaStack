//! Swift: `CropModule` and `CropAspect` (the rest of `CropRectangle`, the drag geometry of the crop rectangle, is front-end
//! work and not ported).

use crate::l10n::tr;
use stack_core::{
    ImageBuffer, ModuleCategory, ModuleError, ParameterDescriptor, ParameterOption, ParameterValue,
    ParameterValues, ProcessingModule,
};

const ASPECT: &str = "aspect";
const TOP: &str = "top";
const BOTTOM: &str = "bottom";
const LEFT: &str = "left";
const RIGHT: &str = "right";

const FREE: &str = "free";
const SQUARE: &str = "1:1";
const TWO_BY_THREE: &str = "2:3";
const THREE_BY_FOUR: &str = "3:4";

/// A fixed shape for the crop rectangle: `long` : `short`, such as 3 : 2. Whether the rectangle lies or stands is not part
/// of it: it keeps the orientation it has (or the drag gives it), see [`CropAspect::ratio`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CropAspect {
    pub long: u32,
    pub short: u32,
}

impl CropAspect {
    pub const SQUARE: CropAspect = CropAspect { long: 1, short: 1 };
    pub const TWO_BY_THREE: CropAspect = CropAspect { long: 3, short: 2 };
    pub const THREE_BY_FOUR: CropAspect = CropAspect { long: 4, short: 3 };

    /// `None` unless 0 < `short` <= `long`.
    pub fn new(long: u32, short: u32) -> Option<CropAspect> {
        (short > 0 && long >= short).then_some(CropAspect { long, short })
    }

    /// Width / height of a rectangle of this shape lying down (`portrait` false) or standing up.
    pub fn ratio(self, portrait: bool) -> f64 {
        let landscape = f64::from(self.long) / f64::from(self.short);
        if portrait { 1.0 / landscape } else { landscape }
    }
}

/// Cuts margins off the image: a number of pixels for each side, counted from the edges of the whole image.
///
/// (An automatic mode that cut the borders without data first was dropped: values saved with a `mode` entry are read
/// without it.)
pub struct CropModule {
    parameters: Vec<ParameterDescriptor>,
}

impl CropModule {
    pub const ID: &'static str = "builtin.crop";

    pub fn new() -> CropModule {
        let margin = |id: &str, label: &str| {
            ParameterDescriptor::number(id, label, 0.0, 10000.0, 0.0)
                .step(1.0)
                .pixels()
        };
        CropModule {
            parameters: vec![
                ParameterDescriptor::choice(
                    ASPECT,
                    "Format",
                    vec![
                        ParameterOption::new(FREE, "Free"),
                        ParameterOption::new(SQUARE, "1:1"),
                        ParameterOption::new(TWO_BY_THREE, "2:3"),
                        ParameterOption::new(THREE_BY_FOUR, "3:4"),
                    ],
                    FREE,
                ),
                margin(TOP, "Top"),
                margin(BOTTOM, "Bottom"),
                margin(LEFT, "Left"),
                margin(RIGHT, "Right"),
            ],
        }
    }

    /// The fixed shape a Format choice names, `None` for Free. It only steers the rectangle drawn on the image; `apply`
    /// cuts by the margins.
    pub fn aspect_of(parameters: &ParameterValues) -> Option<CropAspect> {
        // Read leniently: values saved before the Format existed have no entry, which means Free.
        let Some(ParameterValue::Choice(id)) = parameters.get(ASPECT) else {
            return None;
        };
        match id.as_str() {
            SQUARE => Some(CropAspect::SQUARE),
            TWO_BY_THREE => Some(CropAspect::TWO_BY_THREE),
            THREE_BY_FOUR => Some(CropAspect::THREE_BY_FOUR),
            _ => None,
        }
    }

    /// The rectangle `apply` keeps as (x, y, width, height): the margins counted from the whole image.
    fn region(
        image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<(usize, usize, usize, usize), ModuleError> {
        let margin = |id: &str| parameters.number(id).map(|value| value.round() as i64);
        let (top, bottom) = (margin(TOP)?, margin(BOTTOM)?);
        let (left, right) = (margin(LEFT)?, margin(RIGHT)?);
        for (id, value) in [(TOP, top), (BOTTOM, bottom), (LEFT, left), (RIGHT, right)] {
            if value < 0 {
                return Err(ModuleError::InvalidParameter {
                    id: id.to_string(),
                    reason: tr("A margin cannot be negative."),
                });
            }
        }
        // Saturating, so absurd margins read as "no room" instead of overflowing.
        let width = (image.width() as i64)
            .saturating_sub(left)
            .saturating_sub(right);
        let height = (image.height() as i64)
            .saturating_sub(top)
            .saturating_sub(bottom);
        if width <= 0 {
            return Err(ModuleError::InvalidParameter {
                id: LEFT.to_string(),
                reason: tr("The left and right margins leave no image width."),
            });
        }
        if height <= 0 {
            return Err(ModuleError::InvalidParameter {
                id: TOP.to_string(),
                reason: tr("The top and bottom margins leave no image height."),
            });
        }
        Ok((left as usize, top as usize, width as usize, height as usize))
    }
}

impl Default for CropModule {
    fn default() -> CropModule {
        CropModule::new()
    }
}

impl ProcessingModule for CropModule {
    fn id(&self) -> &str {
        Self::ID
    }

    fn name(&self) -> &str {
        "Crop"
    }

    fn category(&self) -> ModuleCategory {
        ModuleCategory::Geometry
    }

    fn icon(&self) -> &str {
        "crop"
    }

    fn parameters(&self) -> &[ParameterDescriptor] {
        &self.parameters
    }

    fn apply(
        &self,
        image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<ImageBuffer, ModuleError> {
        let (x, y, width, height) = Self::region(image, parameters)?;
        // The pattern of a Bayer mosaic is relative to the top-left pixel, which has moved; `cropped` re-expresses it, and it
        // keeps the world coordinates in step.
        Ok(image
            .cropped(x, y, width, height)
            .expect("the margins were checked against the image"))
    }
}
