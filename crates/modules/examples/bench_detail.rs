//! Times the detail modules on a synthetic 24 MP star field, the counterpart of `SidereaBenchmark` (Swift) so the two can
//! be compared back to back. Always run in release mode:
//!
//! ```text
//! cargo run --release -p stack-modules --example bench_detail [-- --runs 3 --filter noise]
//! ```

use std::time::Instant;

use stack_core::{ImageBuffer, ParameterValues, ProcessingModule};
use stack_modules::{DeconvolutionModule, NoiseReductionModule, UnsharpMaskModule};

const WIDTH: usize = 6000;
const HEIGHT: usize = 4000;

/// SplitMix64: deterministic, so every run times the same pixels.
struct Generator(u64);

impl Generator {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// A gradient background, 400 Gaussian stars (sigma 1.5 px) and uniform noise, as the Swift benchmark renders it.
fn render(channels: usize, seed: u64) -> ImageBuffer {
    let mut generator = Generator(42);
    let stars: Vec<(f64, f64, f32)> = (0..400)
        .map(|_| {
            (
                20.0 + generator.unit() * (WIDTH - 40) as f64,
                20.0 + generator.unit() * (HEIGHT - 40) as f64,
                0.05 + generator.unit() as f32 * 0.75,
            )
        })
        .collect();
    let mut generator = Generator(seed);
    let mut plane = vec![0.0_f32; WIDTH * HEIGHT];
    for y in 0..HEIGHT {
        let background = 0.08 + 0.02 * y as f32 / HEIGHT as f32;
        for x in 0..WIDTH {
            plane[y * WIDTH + x] = background + (generator.unit() as f32 * 2.0 - 1.0) * 0.01;
        }
    }
    let radius = 7_i64;
    for &(cx, cy, peak) in &stars {
        let (x0, y0) = (cx as i64 - radius, cy as i64 - radius);
        for y in y0.max(0)..=(y0 + 2 * radius).min(HEIGHT as i64 - 1) {
            for x in x0.max(0)..=(x0 + 2 * radius).min(WIDTH as i64 - 1) {
                let (dx, dy) = (x as f64 - cx, y as f64 - cy);
                plane[y as usize * WIDTH + x as usize] +=
                    peak * (-(dx * dx + dy * dy) / (2.0 * 1.5 * 1.5)).exp() as f32;
            }
        }
    }
    let mut pixels = plane.clone();
    for channel in 1..channels {
        let factor = if channel == 1 { 1.05 } else { 0.9 };
        pixels.extend(plane.iter().map(|v| v * factor));
    }
    ImageBuffer::new(WIDTH, HEIGHT, channels, pixels).expect("valid image")
}

fn bench(name: &str, runs: usize, filter: &Option<String>, work: impl Fn()) {
    if let Some(filter) = filter
        && !name.to_lowercase().contains(filter)
    {
        return;
    }
    let mut seconds: Vec<f64> = (0..runs)
        .map(|_| {
            let start = Instant::now();
            work();
            start.elapsed().as_secs_f64()
        })
        .collect();
    seconds.sort_by(f64::total_cmp);
    println!(
        "{name:<44} {:9.3} s  {:9.3} s",
        seconds[0],
        seconds[seconds.len() / 2]
    );
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    let value_of = |flag: &str| {
        arguments
            .iter()
            .position(|argument| argument == flag)
            .and_then(|index| arguments.get(index + 1))
            .cloned()
    };
    let runs: usize = value_of("--runs").and_then(|v| v.parse().ok()).unwrap_or(3);
    let filter = value_of("--filter").map(|v| v.to_lowercase());

    let mono = render(1, 1);
    let rgb = render(3, 2);
    println!("{:<44} {:>11}  {:>11}", "", "min", "median");

    let run = |module: &dyn ProcessingModule, image: &ImageBuffer| {
        let parameters = ParameterValues::from_defaults(module.parameters());
        std::hint::black_box(module.apply(image, &parameters).expect("module runs"));
    };
    let deconvolution = DeconvolutionModule::new();
    let noise_reduction = NoiseReductionModule::new();
    let unsharp_mask = UnsharpMaskModule::new();
    bench("module deconvolution mono", runs, &filter, || {
        run(&deconvolution, &mono)
    });
    bench("module deconvolution RGB", runs, &filter, || {
        run(&deconvolution, &rgb)
    });
    bench("Deconvolution::measure_psf RGB", runs, &filter, || {
        std::hint::black_box(stack_core::Deconvolution::measure_psf(&rgb));
    });
    bench(
        "Deconvolution::apply RGB, manual PSF 3.5",
        runs,
        &filter,
        || {
            let settings = stack_core::DeconvolutionSettings {
                manual_fwhm: Some(3.5),
                ..stack_core::DeconvolutionSettings::default()
            };
            std::hint::black_box(stack_core::Deconvolution::apply(&rgb, &settings).expect("runs"));
        },
    );
    let plane = mono.channel(0).expect("plane").to_vec();
    bench("NoiseEstimate::sigma mono", runs, &filter, || {
        std::hint::black_box(stack_core::NoiseEstimate::sigma(&plane, WIDTH, HEIGHT));
    });
    bench("RichardsonLucy 1 iteration mono", runs, &filter, || {
        std::hint::black_box(
            stack_core::RichardsonLucy::restore(&plane, WIDTH, HEIGHT, 1.5, 1.0, 0.006, 0.5)
                .expect("runs"),
        );
    });
    bench("module noise-reduction mono", runs, &filter, || {
        run(&noise_reduction, &mono)
    });
    bench("module noise-reduction RGB", runs, &filter, || {
        run(&noise_reduction, &rgb)
    });
    bench("module unsharp-mask RGB", runs, &filter, || {
        run(&unsharp_mask, &rgb)
    });
}
