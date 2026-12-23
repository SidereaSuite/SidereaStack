//! One realistic timing of the whole pipeline (SIDEREA-247), run by hand: `cargo test --release -p stack-stacking --test
//! pipeline_benchmark -- --ignored --nocapture`. It writes `SIDEREA_BENCH_FRAMES` (default 20) mono 6000x4000 lights as FITS into the
//! temporary folder (about 96 MB each), runs the pipeline with `saves_disk_space` and no trail removal, prints the time of every step
//! and removes the files. The Swift counterpart is `SidereaBenchmark` (alignment and integration over the same kind of frames).

mod common;
mod pipeline_support;

use std::time::Instant;

use common::TempDir;
use pipeline_support::{Events, SceneRandom};
use stack_core::{FrameType, ImageBuffer, ImageMetadata};
use stack_io::{FitsWriter, ImageFormatRegistry, ImageWriter};
use stack_stacking::cancellation::CancellationFlag;
use stack_stacking::stacking_pipeline::StackingPipeline;
use stack_stacking::stacking_settings::{StackingSettings, TrailRemoval};
use stack_stacking::step::StackingEvent;

const WIDTH: usize = 6000;
const HEIGHT: usize = 4000;

fn frame(index: usize, stars: &[(f64, f64, f32)]) -> ImageBuffer {
    let mut random = SceneRandom(100 + index as u64);
    let shift = ((random.next() - 0.5) * 12.0, (random.next() - 0.5) * 12.0);
    let mut pixels = vec![0f32; WIDTH * HEIGHT];
    for y in 0..HEIGHT {
        let level = 0.08 + 0.02 * y as f32 / HEIGHT as f32;
        for x in 0..WIDTH {
            pixels[y * WIDTH + x] = level + 0.02 * (random.next() - 0.5) as f32;
        }
    }
    for (star_x, star_y, peak) in stars {
        let (cx, cy) = (star_x + shift.0, star_y + shift.1);
        for y in (cy as i64 - 7).max(0)..=(cy as i64 + 7).min(HEIGHT as i64 - 1) {
            for x in (cx as i64 - 7).max(0)..=(cx as i64 + 7).min(WIDTH as i64 - 1) {
                let (dx, dy) = (x as f64 - cx, y as f64 - cy);
                pixels[y as usize * WIDTH + x as usize] +=
                    peak * (-(dx * dx + dy * dy) / 4.5).exp() as f32;
            }
        }
    }
    let metadata = ImageMetadata {
        exposure_time: Some(60.0),
        frame_type: Some(FrameType::Light),
        ..ImageMetadata::default()
    };
    ImageBuffer::new(WIDTH, HEIGHT, 1, pixels)
        .unwrap()
        .with_metadata(metadata)
}

#[test]
#[ignore = "a timing, run by hand"]
fn times_a_stack_of_24_megapixel_lights() {
    let count: usize = std::env::var("SIDEREA_BENCH_FRAMES")
        .ok()
        .and_then(|text| text.parse().ok())
        .unwrap_or(20);
    let root = TempDir::new();
    let mut random = SceneRandom(7);
    let stars: Vec<(f64, f64, f32)> = (0..1500)
        .map(|_| {
            (
                30.0 + random.next() * (WIDTH - 60) as f64,
                30.0 + random.next() * (HEIGHT - 60) as f64,
                (0.2 + 0.6 * random.next()) as f32,
            )
        })
        .collect();
    let write_started = Instant::now();
    let files: Vec<_> = (0..count)
        .map(|index| {
            let path = root.join("lights").join(format!("frame-{index:03}.fits"));
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            FitsWriter.write(&frame(index, &stars), &path).unwrap();
            path
        })
        .collect();
    println!(
        "{count} frames written in {:.1} s",
        write_started.elapsed().as_secs_f64()
    );

    let session = pipeline_support::session_of(&files);
    let settings = StackingSettings {
        trail_removal: TrailRemoval::Off,
        corrects_cosmetics: false,
        saves_disk_space: true,
        cache_directory: Some(root.join("cache")),
        ..StackingSettings::default()
    };
    let events = Events::default();
    let started = Instant::now();
    let sink = events.sink();
    let times = std::sync::Arc::new(std::sync::Mutex::new(Vec::<(String, f64)>::new()));
    let times_sink = std::sync::Arc::clone(&times);
    let run_started = Instant::now();
    let results = StackingPipeline::run(
        &session,
        &settings,
        std::sync::Arc::new(ImageFormatRegistry::portable()),
        &CancellationFlag::new(),
        std::sync::Arc::new(move |event| {
            if let StackingEvent::StepStarted { step, .. }
            | StackingEvent::StepFinished { step, .. } = &event
            {
                times_sink
                    .lock()
                    .unwrap()
                    .push((step.clone(), run_started.elapsed().as_secs_f64()));
            }
            sink(event);
        }),
    )
    .expect("a run");
    println!(
        "pipeline total {:.1} s for {count} frames of {WIDTH}x{HEIGHT}",
        started.elapsed().as_secs_f64()
    );
    let times = times.lock().unwrap();
    for pair in times.chunks(2) {
        if let [start, end] = pair {
            println!("  {:<24} {:6.1} s", start.0, end.1 - start.1);
        }
    }
    assert_eq!(results.len(), 1);
}
