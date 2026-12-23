//! Test modules and helpers shared by the session tests. The session crate must not depend on `stack-modules`, so the
//! modules the tests need are small ones written here.

#![allow(dead_code)]

use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, ThreadId};
use std::time::{Duration, Instant};

use stack_core::{
    ImageBuffer, ModuleCategory, ModuleError, ModuleRegistry, ParameterDescriptor, ParameterOption,
    ParameterValue, ParameterValues, ProcessingModule,
};
use stack_session::{Session, SessionOptions, SessionSnapshot};

/// A flat gray 1-channel image.
pub fn image(width: usize, height: usize, value: f32) -> ImageBuffer {
    ImageBuffer::filled(width, height, 1, value).unwrap()
}

pub fn brightness(image: &ImageBuffer) -> f32 {
    image.pixels()[0]
}

/// The brightness in tenths, to compare sums of 0.1 steps exactly.
pub fn tenths(image: &ImageBuffer) -> i32 {
    (brightness(image) * 10.0).round() as i32
}

pub fn registry(modules: Vec<Box<dyn ProcessingModule>>) -> Arc<ModuleRegistry> {
    Arc::new(ModuleRegistry::new(modules).unwrap())
}

/// A session over a 4 x 4 image of brightness 0 and the modules every test needs; the preview waits `debounce`.
pub fn session_with(modules: Vec<Box<dyn ProcessingModule>>, debounce: Duration) -> Session {
    let session = Session::with_options(
        registry(modules),
        SessionOptions {
            preview_debounce: debounce,
        },
    );
    session.start(image(4, 4, 0.0));
    session
}

pub fn session(gate: &Arc<Gate>) -> Session {
    session_with(standard_modules(gate), Duration::from_millis(10))
}

pub fn standard_modules(gate: &Arc<Gate>) -> Vec<Box<dyn ProcessingModule>> {
    vec![
        Box::new(AddModule::new()),
        Box::new(FailingModule),
        Box::new(GatedModule { gate: gate.clone() }),
        Box::new(RadiusModule::new()),
    ]
}

pub fn add(amount: f64) -> ParameterValues {
    let mut values = ParameterValues::new();
    values.set("amount", ParameterValue::Number(amount));
    values
}

/// Polls until `condition` holds, for at most five seconds.
pub fn wait_until(mut condition: impl FnMut() -> bool) {
    let start = Instant::now();
    while !condition() {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "the condition did not hold within five seconds"
        );
        thread::sleep(Duration::from_millis(5));
    }
}

/// Gives a job that must NOT deliver time to do so wrongly.
pub fn settle() {
    thread::sleep(Duration::from_millis(150));
}

pub fn snapshot(session: &Session) -> SessionSnapshot {
    session.snapshot()
}

/// Lets a test hold a module inside `apply` until it has changed the session.
#[derive(Default)]
pub struct Gate {
    state: Mutex<(bool, bool)>,
    changed: Condvar,
}

impl Gate {
    pub fn new() -> Arc<Gate> {
        Arc::new(Gate::default())
    }

    /// Called by the module: signals that it is running, then blocks until `open`.
    fn pass(&self) {
        let mut state = self.state.lock().unwrap();
        state.0 = true;
        self.changed.notify_all();
        while !state.1 {
            state = self.changed.wait(state).unwrap();
        }
    }

    pub fn wait_until_entered(&self) {
        let mut state = self.state.lock().unwrap();
        while !state.0 {
            state = self.changed.wait(state).unwrap();
        }
    }

    pub fn open(&self) {
        self.state.lock().unwrap().1 = true;
        self.changed.notify_all();
    }
}

/// Adds the `amount` parameter (default 0.1) to every pixel, so each history step is recognizable by its brightness.
pub struct AddModule {
    parameters: Vec<ParameterDescriptor>,
    pub threads: Arc<Mutex<Vec<ThreadId>>>,
}

impl AddModule {
    pub fn new() -> AddModule {
        AddModule {
            parameters: vec![ParameterDescriptor::number(
                "amount", "Amount", -1.0, 1.0, 0.1,
            )],
            threads: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

impl ProcessingModule for AddModule {
    fn id(&self) -> &str {
        "test.add"
    }
    fn name(&self) -> &str {
        "Add"
    }
    fn category(&self) -> ModuleCategory {
        ModuleCategory::Intensity
    }
    fn icon(&self) -> &str {
        "sliders"
    }
    fn parameters(&self) -> &[ParameterDescriptor] {
        &self.parameters
    }
    fn apply(
        &self,
        image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<ImageBuffer, ModuleError> {
        self.threads.lock().unwrap().push(thread::current().id());
        let amount = parameters.number("amount")? as f32;
        let mut result = image.clone();
        for value in result.pixels_mut() {
            *value += amount;
        }
        Ok(result)
    }
}

pub struct FailingModule;

impl ProcessingModule for FailingModule {
    fn id(&self) -> &str {
        "test.fail"
    }
    fn name(&self) -> &str {
        "Fail"
    }
    fn category(&self) -> ModuleCategory {
        ModuleCategory::Intensity
    }
    fn icon(&self) -> &str {
        "sliders"
    }
    fn parameters(&self) -> &[ParameterDescriptor] {
        &[]
    }
    fn apply(&self, _: &ImageBuffer, _: &ParameterValues) -> Result<ImageBuffer, ModuleError> {
        Err(ModuleError::InvalidParameter {
            id: "x".into(),
            reason: "nope".into(),
        })
    }
}

/// Adds 1 to every pixel once the gate opens.
pub struct GatedModule {
    pub gate: Arc<Gate>,
}

impl ProcessingModule for GatedModule {
    fn id(&self) -> &str {
        "test.gated"
    }
    fn name(&self) -> &str {
        "Gated"
    }
    fn category(&self) -> ModuleCategory {
        ModuleCategory::Intensity
    }
    fn icon(&self) -> &str {
        "sliders"
    }
    fn parameters(&self) -> &[ParameterDescriptor] {
        &[]
    }
    fn apply(&self, image: &ImageBuffer, _: &ParameterValues) -> Result<ImageBuffer, ModuleError> {
        self.gate.pass();
        let mut result = image.clone();
        for value in result.pixels_mut() {
            *value += 1.0;
        }
        Ok(result)
    }
}

/// Writes the radius it receives into the first pixel, so a test can see how the session scaled it.
pub struct RadiusModule {
    parameters: Vec<ParameterDescriptor>,
}

impl RadiusModule {
    pub fn new() -> RadiusModule {
        RadiusModule {
            parameters: vec![
                ParameterDescriptor::number("radius", "Radius", 0.0, 100.0, 1.0).pixels(),
            ],
        }
    }
}

impl ProcessingModule for RadiusModule {
    fn id(&self) -> &str {
        "test.radius"
    }
    fn name(&self) -> &str {
        "Radius"
    }
    fn category(&self) -> ModuleCategory {
        ModuleCategory::Detail
    }
    fn icon(&self) -> &str {
        "sliders"
    }
    fn parameters(&self) -> &[ParameterDescriptor] {
        &self.parameters
    }
    fn apply(
        &self,
        image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<ImageBuffer, ModuleError> {
        let mut result = image.clone();
        result.pixels_mut()[0] = parameters.number("radius")? as f32;
        Ok(result)
    }
}

/// A pixel length whose range starts at 1, like an erosion size.
pub struct SizeModule {
    parameters: Vec<ParameterDescriptor>,
}

impl SizeModule {
    pub fn new() -> SizeModule {
        SizeModule {
            parameters: vec![
                ParameterDescriptor::number("size", "Size", 1.0, 50.0, 1.0)
                    .step(1.0)
                    .pixels(),
            ],
        }
    }
}

impl ProcessingModule for SizeModule {
    fn id(&self) -> &str {
        "test.size"
    }
    fn name(&self) -> &str {
        "Size"
    }
    fn category(&self) -> ModuleCategory {
        ModuleCategory::Detail
    }
    fn icon(&self) -> &str {
        "sliders"
    }
    fn parameters(&self) -> &[ParameterDescriptor] {
        &self.parameters
    }
    fn apply(&self, image: &ImageBuffer, _: &ParameterValues) -> Result<ImageBuffer, ModuleError> {
        Ok(image.clone())
    }
}

/// Adds 1 to every pixel and asks for the full-resolution region preview. `fails_to_settle` makes
/// `parameters_for_region_preview` fail.
pub struct RegionProbeModule {
    pub wants_region: bool,
    pub fails_to_settle: bool,
}

impl ProcessingModule for RegionProbeModule {
    fn id(&self) -> &str {
        "test.region-probe"
    }
    fn name(&self) -> &str {
        "Probe"
    }
    fn category(&self) -> ModuleCategory {
        ModuleCategory::Detail
    }
    fn icon(&self) -> &str {
        "sliders"
    }
    fn parameters(&self) -> &[ParameterDescriptor] {
        &[]
    }
    fn previews_full_resolution_region(&self) -> bool {
        self.wants_region
    }
    fn parameters_for_region_preview(
        &self,
        _: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<ParameterValues, ModuleError> {
        if self.fails_to_settle {
            return Err(ModuleError::InvalidParameter {
                id: "x".into(),
                reason: "no stars".into(),
            });
        }
        Ok(parameters.clone())
    }
    fn apply(&self, image: &ImageBuffer, _: &ParameterValues) -> Result<ImageBuffer, ModuleError> {
        let mut result = image.clone();
        for value in result.pixels_mut() {
            *value += 1.0;
        }
        Ok(result)
    }
}

/// Refuses every value, with a sentence for the user.
pub struct RefusingModule;

impl ProcessingModule for RefusingModule {
    fn id(&self) -> &str {
        "test.refuse"
    }
    fn name(&self) -> &str {
        "Refuse"
    }
    fn category(&self) -> ModuleCategory {
        ModuleCategory::Intensity
    }
    fn icon(&self) -> &str {
        "sliders"
    }
    fn parameters(&self) -> &[ParameterDescriptor] {
        &[]
    }
    fn apply(&self, _: &ImageBuffer, _: &ParameterValues) -> Result<ImageBuffer, ModuleError> {
        Err(ModuleError::InvalidParameter {
            id: "x".into(),
            reason: "Highlights must be above shadows.".into(),
        })
    }
}

/// Reads its values without failing, so a test sees what a replay handed over: an `amount` that is not a number becomes -1.
pub struct MixedModule {
    parameters: Vec<ParameterDescriptor>,
}

impl MixedModule {
    pub fn new() -> MixedModule {
        MixedModule {
            parameters: vec![
                ParameterDescriptor::number("amount", "Amount", 0.0, 1.0, 0.1),
                ParameterDescriptor::choice(
                    "mode",
                    "Mode",
                    vec![
                        ParameterOption::new("a", "A"),
                        ParameterOption::new("b", "B"),
                    ],
                    "a",
                ),
                ParameterDescriptor::toggle("flag", "Flag", false),
            ],
        }
    }
}

impl ProcessingModule for MixedModule {
    fn id(&self) -> &str {
        "test.mixed"
    }
    fn name(&self) -> &str {
        "Mixed"
    }
    fn category(&self) -> ModuleCategory {
        ModuleCategory::Intensity
    }
    fn icon(&self) -> &str {
        "sliders"
    }
    fn parameters(&self) -> &[ParameterDescriptor] {
        &self.parameters
    }
    fn apply(
        &self,
        image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<ImageBuffer, ModuleError> {
        let amount = match parameters.get("amount") {
            Some(ParameterValue::Number(value)) => *value as f32,
            _ => -1.0,
        };
        let mut result = image.clone();
        for value in result.pixels_mut() {
            *value += amount;
        }
        Ok(result)
    }
}

/// A geometry step: cuts the `left` columns off the image (Crop). Its painted mask is carried by running it through `apply`.
pub struct CropLeftModule {
    parameters: Vec<ParameterDescriptor>,
}

impl CropLeftModule {
    pub fn new() -> CropLeftModule {
        CropLeftModule {
            parameters: vec![ParameterDescriptor::number(
                "left", "Left", 0.0, 1000.0, 0.0,
            )],
        }
    }
}

impl ProcessingModule for CropLeftModule {
    fn id(&self) -> &str {
        "test.crop-left"
    }
    fn name(&self) -> &str {
        "Crop Left"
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
        let left = parameters.number("left")? as usize;
        let width = image.width() - left;
        let mut pixels = Vec::new();
        for channel in 0..image.channel_count() {
            for y in 0..image.height() {
                let start = channel * image.pixels_per_channel() + y * image.width() + left;
                pixels.extend_from_slice(&image.pixels()[start..start + width]);
            }
        }
        Ok(ImageBuffer::new(width, image.height(), image.channel_count(), pixels).unwrap())
    }
}

/// Takes a mask like any module (no override of `supports_mask`, not geometry) but hands back an image of half the width,
/// which a mask cannot be blended into.
pub struct NarrowingModule;

impl ProcessingModule for NarrowingModule {
    fn id(&self) -> &str {
        "test.narrowing"
    }
    fn name(&self) -> &str {
        "Narrowing"
    }
    fn category(&self) -> ModuleCategory {
        ModuleCategory::Detail
    }
    fn icon(&self) -> &str {
        "sliders"
    }
    fn parameters(&self) -> &[ParameterDescriptor] {
        &[]
    }
    fn apply(&self, image: &ImageBuffer, _: &ParameterValues) -> Result<ImageBuffer, ModuleError> {
        Ok(ImageBuffer::filled(
            image.width() / 2,
            image.height(),
            image.channel_count(),
            0.7,
        )
        .unwrap())
    }
}

/// A session over a gray image of `width x height` with the test modules of the mask tests.
pub fn mask_session(width: usize, height: usize, channels: usize) -> Session {
    let session = Session::with_options(
        registry(vec![
            Box::new(AddModule::new()),
            Box::new(CropLeftModule::new()),
            Box::new(NarrowingModule),
        ]),
        SessionOptions {
            preview_debounce: Duration::from_millis(5),
        },
    );
    session.start(ImageBuffer::filled(width, height, channels, 0.2).unwrap());
    session
}
