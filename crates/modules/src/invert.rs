//! Swift: `InvertModule`.

use stack_core::{
    ImageBuffer, ModuleCategory, ModuleError, ParameterDescriptor, ParameterValues,
    ProcessingModule,
};

/// Mirrors every pixel value: v becomes 1 - v.
pub struct InvertModule;

impl InvertModule {
    pub const ID: &'static str = "builtin.invert";

    pub fn new() -> InvertModule {
        InvertModule
    }
}

impl Default for InvertModule {
    fn default() -> InvertModule {
        InvertModule::new()
    }
}

impl ProcessingModule for InvertModule {
    fn id(&self) -> &str {
        Self::ID
    }

    fn name(&self) -> &str {
        "Invert"
    }

    fn category(&self) -> ModuleCategory {
        ModuleCategory::Intensity
    }

    fn icon(&self) -> &str {
        "invert"
    }

    fn parameters(&self) -> &[ParameterDescriptor] {
        &[]
    }

    fn apply(
        &self,
        image: &ImageBuffer,
        _parameters: &ParameterValues,
    ) -> Result<ImageBuffer, ModuleError> {
        let mut result = image.clone();
        for value in result.pixels_mut() {
            *value = 1.0 - *value;
        }
        Ok(result)
    }
}
