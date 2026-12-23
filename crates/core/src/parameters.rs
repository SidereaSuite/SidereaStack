//! Swift: `Parameters.swift` (`ParameterKind`, `ParameterDescriptor`, `ParameterValue`, `ParameterValues`).
//!
//! A module declares its parameters as [`ParameterDescriptor`]s; the inspector draws one control per kind from them and
//! needs no code of the module. Descriptors serialize to JSON for that (camelCase keys, see the tests in
//! `tests/parameters.rs`). The values a module runs with are [`ParameterValues`]; their JSON is what the Swift app stores
//! in histories and edit projects (`{"number": 1.5}`, `{"choice": "rggb"}`, `{"toggle": true}`, `{"image": {…}}`,
//! `{"curve": {…}}`, `{"spectralCurve": {…}}`), so saved files stay readable.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::ImageBuffer;
use crate::module::ModuleError;
use crate::spectral_curve::ImportedSpectralCurve;
use crate::tone_curve::ToneCurveSet;

/// How a number parameter is laid out along its slider. The number field always shows the real value; only the slider
/// position differs. `Logarithmic` needs a range with a positive lower bound and suits parameters whose useful values
/// span orders of magnitude.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ParameterScale {
    Linear,
    Logarithmic,
}

impl ParameterScale {
    /// Slider position (0...1) of `value` within `min...max`. Values outside the range are clamped.
    pub fn position_of(self, value: f64, min: f64, max: f64) -> f64 {
        let clamped = value.clamp(min, max);
        match self {
            ParameterScale::Linear => (clamped - min) / (max - min),
            ParameterScale::Logarithmic => {
                assert!(
                    min > 0.0,
                    "A logarithmic scale needs a positive lower bound"
                );
                (clamped / min).ln() / (max / min).ln()
            }
        }
    }

    /// The value at slider position `position` (0...1, clamped). Inverse of [`ParameterScale::position_of`]; the
    /// endpoints map exactly to the range bounds.
    pub fn value_at_position(self, position: f64, min: f64, max: f64) -> f64 {
        let position = position.clamp(0.0, 1.0);
        if position == 0.0 {
            return min;
        }
        if position == 1.0 {
            return max;
        }
        match self {
            ParameterScale::Linear => min + position * (max - min),
            ParameterScale::Logarithmic => {
                assert!(
                    min > 0.0,
                    "A logarithmic scale needs a positive lower bound"
                );
                min * (max / min).powf(position)
            }
        }
    }
}

/// The unit of a number parameter, for values the app must adapt when it shows a downsampled preview.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ParameterUnit {
    /// A length in image pixels: [`ParameterValues::scaling_pixels`] rescales it for a smaller copy of the image
    /// (rounded to whole pixels only if the parameter steps by whole pixels).
    Pixels,
}

/// The role of a parameter as a level in the image's value range. The app draws a vertical line for it in the
/// histogram while the module is open, without knowing which module it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HistogramMarker {
    Shadows,
    Midtones,
    Highlights,
}

/// The colour channel a per-channel parameter belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ParameterChannel {
    Red,
    Green,
    Blue,
}

impl ParameterChannel {
    pub const ALL: [ParameterChannel; 3] = [
        ParameterChannel::Red,
        ParameterChannel::Green,
        ParameterChannel::Blue,
    ];

    /// The channel's index in an RGB image.
    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(index: usize) -> Option<ParameterChannel> {
        Self::ALL.get(index).copied()
    }

    /// The id of the per-channel copy of the parameter `base`: "shadows" becomes "shadows.red" for red, and stays
    /// "shadows" for `None` (the linked parameter).
    pub fn parameter_id(base: &str, channel: Option<ParameterChannel>) -> String {
        match channel {
            None => base.to_string(),
            Some(ParameterChannel::Red) => format!("{base}.red"),
            Some(ParameterChannel::Green) => format!("{base}.green"),
            Some(ParameterChannel::Blue) => format!("{base}.blue"),
        }
    }
}

/// The option of a choice parameter of the same module that switches a curve parameter to one curve per channel.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CurveChannelSwitch {
    pub parameter_id: String,
    pub option_id: String,
}

/// One entry of a choice parameter.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
pub struct ParameterOption {
    /// Stable key stored in [`ParameterValue::Choice`]; never shown.
    pub id: String,
    /// The English text, which is also the key of its translation.
    pub label: String,
}

impl ParameterOption {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> ParameterOption {
        ParameterOption {
            id: id.into(),
            label: label.into(),
        }
    }
}

/// Shows a parameter only while a choice parameter of the same module has the given option, e.g. the per-channel levels
/// only while "Channels" is "Separate".
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParameterCondition {
    pub parameter_id: String,
    pub option_id: String,
}

impl ParameterCondition {
    pub fn new(
        parameter_id: impl Into<String>,
        option_id: impl Into<String>,
    ) -> ParameterCondition {
        ParameterCondition {
            parameter_id: parameter_id.into(),
            option_id: option_id.into(),
        }
    }

    pub fn is_met_by(&self, values: &ParameterValues) -> bool {
        matches!(
            values.get(&self.parameter_id),
            Some(ParameterValue::Choice(option)) if *option == self.option_id
        )
    }
}

/// The kinds of parameters a module can declare. The app renders one control per kind, so adding a kind here means
/// adding a matching control to the UI.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ParameterKind {
    /// A slider and a number field over `min...max`. `step` only applies to a linear scale.
    Number {
        min: f64,
        max: f64,
        #[serde(skip_serializing_if = "Option::is_none")]
        step: Option<f64>,
        scale: ParameterScale,
    },
    /// One of a fixed list of options, shown as a menu.
    Choice { options: Vec<ParameterOption> },
    /// An on/off option, shown as a switch.
    Toggle,
    /// Another open image, shown as a menu of the open images. The module gets its pixels through
    /// [`ParameterValues::resolved_image`].
    Image,
    /// Free-form tone curves for the channels of an image ([`ToneCurveSet`]), edited with a curve editor. `per_channel`
    /// names the choice parameter and option that make the red, green and blue curves count; without it (or while
    /// another option is chosen) the editor shows only the master curve.
    Curve {
        #[serde(skip_serializing_if = "Option::is_none")]
        per_channel: Option<CurveChannelSwitch>,
    },
    /// A curve over the wavelength that the user imports from a file ([`ImportedSpectralCurve`]); the app reads the
    /// file, the module never does.
    SpectralCurve,
}

/// The value of one parameter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ParameterValue {
    Number(f64),
    /// The `id` of the selected [`ParameterOption`].
    Choice(String),
    /// The state of a toggle parameter (`true` = on).
    Toggle(bool),
    /// The chosen image of an image parameter, `None` while none is chosen. Only a reference, never pixels.
    Image(Option<ImageReference>),
    /// The curves of a curve parameter: one per channel assignment, plus the pivot the presets turn around.
    Curve(ToneCurveSet),
    /// The curve of a spectral curve parameter, `None` while none is imported. The samples are stored with the step,
    /// not a file path.
    SpectralCurve(Option<ImportedSpectralCurve>),
}

/// Points at another open image without holding its pixels. An edit project stores the `title` and the `path` of the
/// file the image was opened from (`None` for an image that has none); the app finds the open image again by path
/// first, then by title. The runtime identity of a document (Swift: `documentID`) is not part of this crate.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ImageReference {
    /// How the image is named in the app (document title or file name).
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

/// Declares one user-editable parameter of a module. The inspector UI is generated from these.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParameterDescriptor {
    /// Stable key, unique within its module.
    pub id: String,
    /// The English text, which is also the key of its translation.
    pub label: String,
    pub kind: ParameterKind,
    #[serde(rename = "default")]
    pub default_value: ParameterValue,
    /// Set when the parameter is a shadows/midtones/highlights level; the histogram marks it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub histogram_marker: Option<HistogramMarker>,
    /// Set when the number is a physical quantity the app needs to know about, e.g. pixels.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<ParameterUnit>,
    /// Set when the parameter belongs to one colour channel (the red level of a separate-channels stretch); `None` for
    /// a parameter that applies to all channels or to a linked image.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub channel: Option<ParameterChannel>,
    /// When set, the parameter only counts (and is only shown) while the condition holds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shown_when: Option<ParameterCondition>,
}

impl ParameterDescriptor {
    fn with_kind(
        id: &str,
        label: &str,
        kind: ParameterKind,
        default_value: ParameterValue,
    ) -> ParameterDescriptor {
        ParameterDescriptor {
            id: id.to_string(),
            label: label.to_string(),
            kind,
            default_value,
            histogram_marker: None,
            unit: None,
            channel: None,
            shown_when: None,
        }
    }

    /// A number parameter with a linear slider over `min...max`; refine it with [`ParameterDescriptor::step`],
    /// [`ParameterDescriptor::logarithmic`], [`ParameterDescriptor::pixels`] and the other builder methods.
    pub fn number(
        id: &str,
        label: &str,
        min: f64,
        max: f64,
        default_value: f64,
    ) -> ParameterDescriptor {
        Self::with_kind(
            id,
            label,
            ParameterKind::Number {
                min,
                max,
                step: None,
                scale: ParameterScale::Linear,
            },
            ParameterValue::Number(default_value),
        )
    }

    /// A choice parameter. Panics if `default_option` is not one of `options`, which is a mistake in the module.
    pub fn choice(
        id: &str,
        label: &str,
        options: Vec<ParameterOption>,
        default_option: &str,
    ) -> ParameterDescriptor {
        assert!(
            options.iter().any(|option| option.id == default_option),
            "The default of '{id}' is not one of its options"
        );
        Self::with_kind(
            id,
            label,
            ParameterKind::Choice { options },
            ParameterValue::Choice(default_option.to_string()),
        )
    }

    pub fn toggle(id: &str, label: &str, default_value: bool) -> ParameterDescriptor {
        Self::with_kind(
            id,
            label,
            ParameterKind::Toggle,
            ParameterValue::Toggle(default_value),
        )
    }

    /// Tone curves, starting as `default_value` (usually [`ToneCurveSet::start`]).
    pub fn curve(
        id: &str,
        label: &str,
        default_value: ToneCurveSet,
        per_channel: Option<CurveChannelSwitch>,
    ) -> ParameterDescriptor {
        Self::with_kind(
            id,
            label,
            ParameterKind::Curve { per_channel },
            ParameterValue::Curve(default_value),
        )
    }

    /// A spectral curve the user imports; none is imported at first.
    pub fn spectral_curve(id: &str, label: &str) -> ParameterDescriptor {
        Self::with_kind(
            id,
            label,
            ParameterKind::SpectralCurve,
            ParameterValue::SpectralCurve(None),
        )
    }

    /// Another open image; none is chosen at first.
    pub fn image(id: &str, label: &str) -> ParameterDescriptor {
        Self::with_kind(id, label, ParameterKind::Image, ParameterValue::Image(None))
    }

    /// The descriptor with its label and the labels of its options run through `translate` (the English text is the key).
    pub fn translated(&self, translate: &dyn Fn(&str) -> String) -> ParameterDescriptor {
        let mut result = self.clone();
        result.label = translate(&self.label);
        if let ParameterKind::Choice { options } = &mut result.kind {
            for option in options {
                option.label = translate(&option.label);
            }
        }
        result
    }

    /// The step of the slider and the arrows of a number parameter. Panics on another kind.
    pub fn step(mut self, step: f64) -> ParameterDescriptor {
        match &mut self.kind {
            ParameterKind::Number { step: slot, .. } => *slot = Some(step),
            _ => panic!("'{}' is not a number parameter", self.id),
        }
        self
    }

    /// A slider that works on log(value), for values that span orders of magnitude. Panics on another kind than a number
    /// or on a range without a positive lower bound.
    pub fn logarithmic(mut self) -> ParameterDescriptor {
        match &mut self.kind {
            ParameterKind::Number { min, scale, .. } => {
                assert!(
                    *min > 0.0,
                    "The logarithmic range of '{}' needs a positive lower bound",
                    self.id
                );
                *scale = ParameterScale::Logarithmic;
            }
            _ => panic!("'{}' is not a number parameter", self.id),
        }
        self
    }

    /// Marks a number as a length in image pixels, which the app rescales for a downsampled preview.
    pub fn pixels(mut self) -> ParameterDescriptor {
        self.unit = Some(ParameterUnit::Pixels);
        self
    }

    pub fn histogram_marker(mut self, marker: HistogramMarker) -> ParameterDescriptor {
        self.histogram_marker = Some(marker);
        self
    }

    pub fn for_channel(mut self, channel: Option<ParameterChannel>) -> ParameterDescriptor {
        self.channel = channel;
        self
    }

    pub fn shown_when(mut self, condition: Option<ParameterCondition>) -> ParameterDescriptor {
        self.shown_when = condition;
        self
    }
}

/// The concrete values a module is applied with, keyed by [`ParameterDescriptor::id`]. It stores as the plain map of
/// ids to [`ParameterValue`]s.
///
/// Besides the stored values it can carry the pixels of the images its `Image` values point at
/// ([`ParameterValues::resolving_images`]). Those are transient: not part of equality, not serialized
/// ([`ParameterValues::stripping_resolved_images`]); only the references are stored.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(from = "BTreeMap<String, ParameterValue>")]
pub struct ParameterValues {
    entries: BTreeMap<String, ParameterValue>,
    images: BTreeMap<String, Arc<ImageBuffer>>,
}

impl From<BTreeMap<String, ParameterValue>> for ParameterValues {
    fn from(entries: BTreeMap<String, ParameterValue>) -> ParameterValues {
        ParameterValues {
            entries,
            images: BTreeMap::new(),
        }
    }
}

impl Serialize for ParameterValues {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.entries.serialize(serializer)
    }
}

impl PartialEq for ParameterValues {
    fn eq(&self, other: &ParameterValues) -> bool {
        self.entries == other.entries
    }
}

impl ParameterValues {
    pub fn new() -> ParameterValues {
        ParameterValues::default()
    }

    /// The default of every descriptor.
    pub fn from_defaults(descriptors: &[ParameterDescriptor]) -> ParameterValues {
        descriptors
            .iter()
            .map(|descriptor| (descriptor.id.clone(), descriptor.default_value.clone()))
            .collect::<BTreeMap<_, _>>()
            .into()
    }

    /// Values as stored, e.g. read from a file.
    pub fn entries(&self) -> &BTreeMap<String, ParameterValue> {
        &self.entries
    }

    pub fn get(&self, id: &str) -> Option<&ParameterValue> {
        self.entries.get(id)
    }

    pub fn set(&mut self, id: impl Into<String>, value: ParameterValue) {
        self.entries.insert(id.into(), value);
    }

    fn missing_or_mistyped(id: &str, expected: &'static str) -> ModuleError {
        ModuleError::WrongParameter {
            id: id.to_string(),
            expected,
        }
    }

    /// Reads a number parameter. A missing or mistyped value is an error: it is a mistake of the module or of the file
    /// the values came from.
    pub fn number(&self, id: &str) -> Result<f64, ModuleError> {
        match self.entries.get(id) {
            Some(ParameterValue::Number(value)) => Ok(*value),
            _ => Err(Self::missing_or_mistyped(id, "a number")),
        }
    }

    /// Reads a choice parameter (the selected option's id).
    pub fn choice(&self, id: &str) -> Result<&str, ModuleError> {
        match self.entries.get(id) {
            Some(ParameterValue::Choice(value)) => Ok(value),
            _ => Err(Self::missing_or_mistyped(id, "a choice")),
        }
    }

    /// Reads a toggle parameter.
    pub fn bool(&self, id: &str) -> Result<bool, ModuleError> {
        match self.entries.get(id) {
            Some(ParameterValue::Toggle(value)) => Ok(*value),
            _ => Err(Self::missing_or_mistyped(id, "a toggle")),
        }
    }

    /// Reads a curve parameter.
    pub fn curves(&self, id: &str) -> Result<&ToneCurveSet, ModuleError> {
        match self.entries.get(id) {
            Some(ParameterValue::Curve(value)) => Ok(value),
            _ => Err(Self::missing_or_mistyped(id, "a curve")),
        }
    }

    /// The pixels of the image the image parameter `id` points at, or `None` when none is chosen or the app could not
    /// find it. The module turns `None` into a [`ModuleError`] with a message for the user.
    pub fn resolved_image(&self, id: &str) -> Option<&ImageBuffer> {
        self.images.get(id).map(Arc::as_ref)
    }

    /// These values carrying `images` (by parameter id) for [`ParameterValues::resolved_image`].
    pub fn resolving_images(self, images: BTreeMap<String, ImageBuffer>) -> ParameterValues {
        self.resolving_shared_images(
            images
                .into_iter()
                .map(|(id, image)| (id, Arc::new(image)))
                .collect(),
        )
    }

    /// [`ParameterValues::resolving_images`] for images the app already holds behind an `Arc` (the current image of another
    /// window): the pixels are shared, not copied, however often the values are cloned for a preview or a step.
    pub fn resolving_shared_images(
        mut self,
        images: BTreeMap<String, Arc<ImageBuffer>>,
    ) -> ParameterValues {
        self.images = images;
        self
    }

    /// A copy whose carried images went through `transform`, e.g. shrunk like the image the module runs on (Swift:
    /// `mappingImages`).
    pub fn mapping_images(
        &self,
        transform: impl Fn(&ImageBuffer) -> ImageBuffer,
    ) -> ParameterValues {
        let mut result = self.clone();
        result.images = self
            .images
            .iter()
            .map(|(id, image)| (id.clone(), Arc::new(transform(image))))
            .collect();
        result
    }

    /// These values without the carried pixels, for storing: history and edit projects keep only the references.
    pub fn stripping_resolved_images(mut self) -> ParameterValues {
        self.images.clear();
        self
    }

    /// A copy with every `Pixels` number multiplied by `factor`, so a module that takes pixel lengths gives the same
    /// result on an image shrunk by `1 / factor`. A parameter whose step is a whole number (a margin, a size) is rounded
    /// to whole pixels; one without a whole-pixel step (a blur radius) keeps its fractional value. The result never falls
    /// below the lower bound of the parameter's range.
    pub fn scaling_pixels(
        &self,
        descriptors: &[ParameterDescriptor],
        factor: f64,
    ) -> ParameterValues {
        let mut result = self.clone();
        for descriptor in descriptors
            .iter()
            .filter(|descriptor| descriptor.unit == Some(ParameterUnit::Pixels))
        {
            if let Some((scaled, lower_bound)) = self.scaled_pixels(descriptor, factor) {
                result.set(
                    descriptor.id.clone(),
                    ParameterValue::Number(scaled.max(lower_bound)),
                );
            }
        }
        result
    }

    /// Whether [`ParameterValues::scaling_pixels`] had to raise a pixel length to its range's lower bound, which makes a
    /// module run on the shrunk copy do more than the real image would (a 1 px erosion at a quarter of the size erodes
    /// 4 px).
    pub fn has_pixels_below_lower_bound(
        &self,
        descriptors: &[ParameterDescriptor],
        factor: f64,
    ) -> bool {
        descriptors.iter().any(|descriptor| {
            descriptor.unit == Some(ParameterUnit::Pixels)
                && self
                    .scaled_pixels(descriptor, factor)
                    .is_some_and(|(scaled, lower_bound)| scaled < lower_bound)
        })
    }

    /// The stored pixel length times `factor` (rounded for a whole-pixel step) and the lower bound of its range.
    fn scaled_pixels(&self, descriptor: &ParameterDescriptor, factor: f64) -> Option<(f64, f64)> {
        let Some(ParameterValue::Number(value)) = self.entries.get(&descriptor.id) else {
            return None;
        };
        let ParameterKind::Number { min, step, .. } = &descriptor.kind else {
            return None;
        };
        let mut scaled = value * factor;
        if step.is_some_and(|step| step.round() == step) {
            scaled = scaled.round();
        }
        Some((scaled, *min))
    }
}
