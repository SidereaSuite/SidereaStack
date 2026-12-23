//! The measuring points of the benchmark (SIDEREA-256), in the order and under the names of the Swift program.

use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use serde_json::{Value, json};
use stack_core::threads;
use stack_core::{
    BayerPattern, Deconvolution, DeconvolutionSettings, ImageBuffer, Interpolation, NoiseEstimate,
    ParameterKind, ParameterValues, RichardsonLucy, SimilarityTransform, StarDetector, StarRemoval,
};
use stack_io::{FitsWriter, ImageFormatRegistry, ImageWriter};
use stack_modules::builtin_modules;
use stack_stacking::step::{StackingContext, StackingStep};
use stack_stacking::{AlignmentStep, IntegrationStep};

use crate::options::Options;
use crate::random::SeededGenerator;
use crate::star_field::StarField;
use crate::timing::{Measurement, padded};

struct Bench {
    options: Options,
    measurements: Vec<Measurement>,
    skipped: Vec<String>,
    failures: Vec<(String, String)>,
}

impl Bench {
    /// Times `work` `options.runs` times. `megapixels` is what one run processes, for the throughput column.
    fn run(&mut self, name: &str, megapixels: f64, mut work: impl FnMut() -> Result<(), String>) {
        if !self.options.selects(name) {
            return;
        }
        let mut seconds = Vec::new();
        for _ in 0..self.options.runs {
            let started = Instant::now();
            if let Err(error) = work() {
                println!("{} failed: {error}", padded(name));
                self.failures.push((name.to_string(), error));
                return;
            }
            seconds.push(started.elapsed().as_secs_f64());
        }
        let measurement = Measurement {
            name: name.to_string(),
            megapixels,
            seconds,
        };
        println!("{}", measurement.line());
        self.measurements.push(measurement);
    }
}

fn failed(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// Runs everything; `Ok(false)` when a benchmark failed.
pub fn perform(options: Options) -> Result<bool, String> {
    if let Some(count) = options.threads {
        threads::set_limit(Some(count));
    }
    let (width, height) = (options.width, options.height);
    if width <= 40 || height <= 40 {
        return Err("The image must be larger than 40 x 40 pixels.".to_string());
    }
    let megapixels = (width * height) as f64 / 1e6;
    let cores = threads::available();
    let threads_note = if threads::limit() < cores {
        format!(", {} of {cores} cores in use", threads::limit())
    } else {
        String::new()
    };
    println!(
        "Siderea benchmark (Rust) — {width}×{height} ({megapixels:.1} MP), {} runs, {cores} cores{threads_note}",
        options.runs
    );
    println!(
        "Throughput counts pixel positions (not samples): an RGB image of 24 MP counts 24 MP.\n"
    );
    println!(
        "{}       min      median      throughput",
        padded("Benchmark")
    );

    let mut bench = Bench {
        options: options.clone(),
        measurements: Vec::new(),
        skipped: Vec::new(),
        failures: Vec::new(),
    };
    let field = StarField::new(width, height, 400);
    let mono = field
        .render(width, height, 1, 0.0, 0.0, 1)
        .map_err(failed)?;
    let rgb = field
        .render(width, height, 3, 0.0, 0.0, 2)
        .map_err(failed)?;
    let mut mosaic = mono.clone();
    mosaic.metadata.bayer_pattern = Some(BayerPattern::Rggb);

    println!("\n— Core");
    core_benchmarks(&mut bench, &mono, &rgb, &mosaic, megapixels);
    deconvolution_benchmarks(&mut bench, &mono, &rgb, megapixels);

    println!("\n— Modules (default parameters)");
    for module in builtin_modules() {
        let name = format!("module {}", module.id().replace("builtin.", ""));
        if module
            .parameters()
            .iter()
            .any(|parameter| matches!(parameter.kind, ParameterKind::Image))
        {
            if options.selects(&name) {
                println!("{} skipped (needs a second image)", padded(&name));
                bench.skipped.push(name);
            }
            continue;
        }
        let input = if module.id() == "builtin.debayer" {
            &mosaic
        } else {
            &rgb
        };
        let parameters = ParameterValues::from_defaults(module.parameters());
        bench.run(&name, megapixels, || {
            black_box(module.apply(input, &parameters).map_err(failed)?);
            Ok(())
        });
    }

    let mut frame_seconds = None;
    if !options.skip_stacking {
        frame_seconds = Some(stacking_benchmarks(&mut bench, &field, megapixels)?);
    }

    if let Some(path) = &options.json {
        write_json(path, &bench, frame_seconds, cores)?;
    }
    if bench.failures.is_empty() {
        Ok(true)
    } else {
        println!("\n{} benchmark(s) failed.", bench.failures.len());
        Ok(false)
    }
}

fn core_benchmarks(
    bench: &mut Bench,
    mono: &ImageBuffer,
    rgb: &ImageBuffer,
    mosaic: &ImageBuffer,
    megapixels: f64,
) {
    let (width, height) = (rgb.width(), rgb.height());
    bench.run("downsampled(factor: 4) RGB", megapixels, || {
        black_box(rgb.downsampled_by(4).map_err(failed)?);
        Ok(())
    });
    bench.run("channelStatistics RGB", megapixels, || {
        black_box(rgb.channel_statistics());
        Ok(())
    });
    bench.run("gaussianBlurred σ=2 RGB", megapixels, || {
        black_box(rgb.gaussian_blurred(2.0));
        Ok(())
    });
    bench.run("gaussianBlurred σ=8 RGB", megapixels, || {
        black_box(rgb.gaussian_blurred(8.0));
        Ok(())
    });
    bench.run("starletTransform 5 layers, 1 channel", megapixels, || {
        black_box(rgb.starlet_transform(0, 5).map_err(failed)?);
        Ok(())
    });
    let rotation = SimilarityTransform {
        scale: 1.0,
        rotation: 0.5_f64.to_radians(),
        tx: 3.2,
        ty: -1.7,
    };
    bench.run("resampled bilinear (rotate 0.5°) RGB", megapixels, || {
        black_box(
            rgb.resampled(rotation, Interpolation::Bilinear, None, false)
                .map_err(failed)?,
        );
        Ok(())
    });
    bench.run("resampled lanczos3 (rotate 0.5°) RGB", megapixels, || {
        black_box(
            rgb.resampled(rotation, Interpolation::Lanczos3, None, false)
                .map_err(failed)?,
        );
        Ok(())
    });
    bench.run("debayered RGGB", megapixels, || {
        black_box(mosaic.debayered(BayerPattern::Rggb).map_err(failed)?);
        Ok(())
    });
    bench.run("StarDetector.detect mono", megapixels, || {
        black_box(StarDetector::default().detect(mono));
        Ok(())
    });

    // Remove Stars (SIDEREA-168) on a realistic number of stars: the 400 of the default field, and a dense field of 15 000.
    // Like the Swift program the stars are detected up front whatever the filter says, so that the name carries their number.
    let removal_detector = StarDetector {
        detection_sigma: 4.0,
        max_stars: 20_000,
        max_elongation: 5.0,
        ..StarDetector::default()
    };
    let removal_stars = StarRemoval::removable(&removal_detector.detect(rgb));
    bench.run(
        &format!("StarRemoval.starless RGB ({} stars)", removal_stars.len()),
        megapixels,
        || {
            black_box(StarRemoval::starless(rgb, &removal_stars, 3.0, 1.0));
            Ok(())
        },
    );
    let Ok(dense_rgb) = StarField::new(width, height, 15_000).render(width, height, 3, 0.0, 0.0, 3)
    else {
        return;
    };
    let dense_stars = StarRemoval::removable(&removal_detector.detect(&dense_rgb));
    bench.run(
        &format!(
            "StarRemoval.starless RGB dense ({} stars)",
            dense_stars.len()
        ),
        megapixels,
        || {
            black_box(StarRemoval::starless(&dense_rgb, &dense_stars, 3.0, 1.0));
            Ok(())
        },
    );
}

/// Deconvolution (SIDEREA-195): the parts, the whole image, and what the live preview runs (the PSF of the whole image, then a crop).
fn deconvolution_benchmarks(
    bench: &mut Bench,
    mono: &ImageBuffer,
    rgb: &ImageBuffer,
    megapixels: f64,
) {
    let (width, height) = (mono.width(), mono.height());
    let mono_plane = mono.pixels()[mono.channel_range(0)].to_vec();
    if bench.options.selects("deconvolution") || bench.options.selects("richardson") {
        let measured = Deconvolution::measure_psf(mono).map_or("none".to_string(), |estimate| {
            format!(
                "FWHM {:.2} px from {} stars",
                estimate.fwhm, estimate.star_count
            )
        });
        println!("(PSF measured on the synthetic field: {measured}, true FWHM 3.53 px)");
    }
    bench.run("PSFEstimator via detect + measure mono", megapixels, || {
        black_box(Deconvolution::measure_psf(mono));
        Ok(())
    });
    bench.run("NoiseEstimate.sigma mono", megapixels, || {
        black_box(NoiseEstimate::sigma(&mono_plane, width, height));
        Ok(())
    });
    bench.run("RichardsonLucy 1 iteration, 1 channel", megapixels, || {
        black_box(
            RichardsonLucy::restore(&mono_plane, width, height, 1.5, 1.0, 0.006, 0.5)
                .map_err(failed)?,
        );
        Ok(())
    });
    bench.run("Deconvolution.apply mono, defaults", megapixels, || {
        black_box(Deconvolution::apply(mono, &DeconvolutionSettings::default()).map_err(failed)?);
        Ok(())
    });
    bench.run(
        "Deconvolution.apply RGB luminance, defaults",
        megapixels,
        || {
            black_box(
                Deconvolution::apply(rgb, &DeconvolutionSettings::default()).map_err(failed)?,
            );
            Ok(())
        },
    );
    // An elongated PSF (SIDEREA-195 review) runs the two-dimensional kernel: FWHM 3.5, ellipticity 1.3 at 30° (sigma major 1.68 px, radius 6).
    let elliptical = DeconvolutionSettings {
        manual_fwhm: Some(3.5),
        manual_ellipticity: 1.3,
        manual_angle: 30.0_f64.to_radians(),
        ..DeconvolutionSettings::default()
    };
    bench.run(
        "Deconvolution.apply mono, elliptical PSF 1.3 (manual)",
        megapixels,
        || {
            black_box(Deconvolution::apply(mono, &elliptical).map_err(failed)?);
            Ok(())
        },
    );
    let round = DeconvolutionSettings {
        manual_fwhm: Some(3.5),
        ..DeconvolutionSettings::default()
    };
    bench.run(
        "Deconvolution.apply mono, round PSF (manual)",
        megapixels,
        || {
            black_box(Deconvolution::apply(mono, &round).map_err(failed)?);
            Ok(())
        },
    );
    let preview_megapixels = ((1800 + 128) * (1200 + 128)) as f64 / 1e6;
    bench.run(
        "Deconvolution preview crop 1800×1200 RGB, manual PSF",
        preview_megapixels,
        || {
            let crop = rgb
                .cropped(2000, 1500, 1800 + 128, 1200 + 128)
                .map_err(failed)?;
            black_box(Deconvolution::apply(&crop, &round).map_err(failed)?);
            Ok(())
        },
    );
}

/// A folder of the benchmark's own that is removed when it goes out of scope.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The file-based stacking benchmarks; returns the seconds it took to write the test frames.
fn stacking_benchmarks(
    bench: &mut Bench,
    field: &StarField,
    megapixels: f64,
) -> Result<f64, String> {
    let options = bench.options.clone();
    let (width, height) = (options.width, options.height);
    println!(
        "\n— Stacking ({} mono frames as FITS on disk)",
        options.frames
    );
    let directory = Scratch(std::env::temp_dir().join(format!(
        "siderea-benchmark-rust-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos())
    )));
    std::fs::create_dir_all(&directory.0).map_err(failed)?;

    let mut generator = SeededGenerator::new(7);
    let mut frames: Vec<PathBuf> = Vec::new();
    let started = Instant::now();
    for index in 0..options.frames {
        let (dx, dy) = (
            generator.double_closed(-6.0, 6.0),
            generator.double_closed(-6.0, 6.0),
        );
        let frame = field
            .render(width, height, 1, dx, dy, 100 + index as u64)
            .map_err(failed)?;
        let path = directory.0.join(format!("frame-{index:03}.fits"));
        FitsWriter.write(&frame, &path).map_err(failed)?;
        frames.push(path);
    }
    let write_seconds = started.elapsed().as_secs_f64();
    println!("(test frames generated and written in {write_seconds:.1} s)");

    let stack_megapixels = megapixels * options.frames as f64;
    let context = StackingContext::new(&directory.0, Arc::new(ImageFormatRegistry::portable()))
        .with_max_concurrent_frames(
            StackingContext::default_concurrent_frames().min(threads::limit()),
        );
    bench.run(
        "IntegrationStep normalized, sigma clip",
        stack_megapixels,
        || {
            black_box(
                IntegrationStep::default()
                    .run(&frames, &context)
                    .map_err(failed)?,
            );
            Ok(())
        },
    );
    bench.run("IntegrationStep no normalization", stack_megapixels, || {
        let step = IntegrationStep {
            normalizes: false,
            ..IntegrationStep::default()
        };
        black_box(step.run(&frames, &context).map_err(failed)?);
        Ok(())
    });
    bench.run(
        "AlignmentStep (detect, match, resample)",
        stack_megapixels,
        || {
            black_box(
                AlignmentStep::default()
                    .run(&frames, &context)
                    .map_err(failed)?,
            );
            Ok(())
        },
    );
    Ok(write_seconds)
}

fn write_json(
    path: &Path,
    bench: &Bench,
    frame_seconds: Option<f64>,
    cores: usize,
) -> Result<(), String> {
    let options = &bench.options;
    let document: Value = json!({
        "program": "stack-benchmark",
        "version": env!("CARGO_PKG_VERSION"),
        "width": options.width,
        "height": options.height,
        "runs": options.runs,
        "frames": options.frames,
        "filter": options.filter,
        "skipStacking": options.skip_stacking,
        "cores": cores,
        "threads": threads::limit(),
        "frameWriteSeconds": frame_seconds,
        "results": bench.measurements.iter().map(Measurement::to_json).collect::<Vec<_>>(),
        "skipped": bench.skipped,
        "failures": bench.failures.iter().map(|(name, error)| json!({"name": name, "error": error})).collect::<Vec<_>>(),
    });
    let text = serde_json::to_string_pretty(&document).map_err(failed)?;
    std::fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))
}
