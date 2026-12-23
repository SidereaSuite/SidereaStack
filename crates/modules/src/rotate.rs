//! Swift: `RotateModule`.

use stack_core::{
    ImageBuffer, ModuleCategory, ModuleError, ParameterDescriptor, ParameterOption,
    ParameterValues, ProcessingModule, RightAngleTransform,
};

const OPERATION: &str = "operation";

/// The option ids (the Swift raw values of `RightAngleTransform`, stored in histories and edit projects) with their
/// transform and label, in menu order.
const OPERATIONS: [(&str, RightAngleTransform, &str); 5] = [
    (
        "rotate-cw",
        RightAngleTransform::RotateClockwise,
        "90° clockwise",
    ),
    ("rotate-180", RightAngleTransform::Rotate180, "180°"),
    (
        "rotate-ccw",
        RightAngleTransform::RotateCounterclockwise,
        "90° counterclockwise",
    ),
    (
        "flip-horizontal",
        RightAngleTransform::FlipHorizontal,
        "Flip horizontally",
    ),
    (
        "flip-vertical",
        RightAngleTransform::FlipVertical,
        "Flip vertically",
    ),
];

/// Rotates the image by 90°, 180° or 270°, or mirrors it. Pixels are only reordered, never interpolated.
pub struct RotateModule {
    parameters: Vec<ParameterDescriptor>,
}

impl RotateModule {
    pub const ID: &'static str = "builtin.rotate";

    pub fn new() -> RotateModule {
        RotateModule {
            parameters: vec![ParameterDescriptor::choice(
                OPERATION,
                "Operation",
                OPERATIONS
                    .iter()
                    .map(|(id, _, label)| ParameterOption::new(*id, *label))
                    .collect(),
                OPERATIONS[0].0,
            )],
        }
    }
}

impl Default for RotateModule {
    fn default() -> RotateModule {
        RotateModule::new()
    }
}

impl ProcessingModule for RotateModule {
    fn id(&self) -> &str {
        Self::ID
    }

    fn name(&self) -> &str {
        "Rotate and Flip"
    }

    fn category(&self) -> ModuleCategory {
        ModuleCategory::Geometry
    }

    fn icon(&self) -> &str {
        "rotate"
    }

    fn parameters(&self) -> &[ParameterDescriptor] {
        &self.parameters
    }

    fn apply(
        &self,
        image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<ImageBuffer, ModuleError> {
        let operation = parameters.choice(OPERATION)?;
        let Some((_, transform, _)) = OPERATIONS.iter().find(|(id, _, _)| *id == operation) else {
            return Err(ModuleError::InvalidParameter {
                id: OPERATION.to_string(),
                reason: format!("Unknown rotate operation: {operation}."),
            });
        };
        let transform = *transform;
        let (source_width, source_height) = (image.width(), image.height());
        let (width, height) = if transform.swaps_axes() {
            (source_height, source_width)
        } else {
            (source_width, source_height)
        };

        let source = image.pixels();
        let source_plane = image.pixels_per_channel();
        let mut pixels = Vec::with_capacity(source.len());
        for channel in 0..image.channel_count() {
            let base = channel * source_plane;
            for y in 0..height {
                for x in 0..width {
                    let (from_x, from_y) =
                        transform.source_pixel(x as i64, y as i64, source_width, source_height);
                    pixels.push(source[base + from_y as usize * source_width + from_x as usize]);
                }
            }
        }
        let mut result = ImageBuffer::new(width, height, image.channel_count(), pixels)
            .expect("a turned image has the values of the original")
            .with_metadata(image.metadata.clone());
        // The sky stays where it is; the pixels that show it move.
        match &image.metadata.wcs {
            Some(wcs) => {
                result.metadata.wcs = Some(wcs.transformed(transform, source_width, source_height));
            }
            None => result.metadata.remove_world_coordinates(),
        }
        if let Some(pattern) = image.metadata.bayer_pattern {
            // The pattern is relative to the buffer's top-left pixel, which now holds a different source pixel.
            result.metadata.bayer_pattern =
                Some(pattern.transformed(transform, source_width, source_height));
        }
        Ok(result)
    }
}
