//! The Rust side of the six-window measurement of `tauri/PERFORMANCE.md` (SIDEREA-248), without a web view:
//!
//!   cargo run --release -p stack-app --example bench_windows -- <file.fits> <file.fits> ...
//!
//! It opens every file into a window of `Documents`, tiles them on a 1200 x 800 surface, moves a window a thousand times, and asks for the
//! tile of every window together while all of them zoom in, as the web view does with six windows on the surface. What the web view adds
//! (the transfer of the bytes and the drawing on the canvas) is measured by `SIDEREA_NEXT_BENCH=<a.fits>,<b.fits>,...` in the app itself.

use std::path::PathBuf;
use std::time::Instant;

use serde_json::{Value, json};
use stack_app_lib::documents::Documents;
use uuid::Uuid;

const DPR: f64 = 2.0;

fn median(values: &mut [f64]) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

fn percentile95(values: &mut [f64]) -> f64 {
    values.sort_by(f64::total_cmp);
    values[((values.len() as f64 * 0.95).ceil() as usize - 1).min(values.len() - 1)]
}

fn memory(documents: &Documents) -> String {
    documents.usage().memory_bytes.map_or_else(
        || "unknown".to_string(),
        |bytes| format!("{:.0} MB", bytes as f64 / 1_048_576.0),
    )
}

fn main() {
    let files: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).collect();
    if files.len() < 2 {
        eprintln!("usage: bench_windows <file.fits> <file.fits> ...");
        std::process::exit(2);
    }
    let documents = Documents::new().expect("documents");
    documents.set_canvas_size(1200.0, 800.0);
    println!("memory before opening: {}", memory(&documents));

    let mut windows: Vec<(Uuid, u64, f64, f64)> = Vec::new();
    for file in &files {
        let started = Instant::now();
        let opened = documents.open(file).expect("open");
        println!(
            "opened {} in {:.0} ms",
            file.file_name().and_then(|n| n.to_str()).unwrap_or("?"),
            started.elapsed().as_secs_f64() * 1000.0
        );
        let id: Uuid = stack_app_lib::documents::parse_id(&opened.id).expect("id");
        windows.push((
            id,
            opened.document.generation,
            opened.document.width as f64,
            opened.document.height as f64,
        ));
    }
    println!(
        "memory with {} windows open: {}",
        windows.len(),
        memory(&documents)
    );

    documents.edit(|desktops, canvas| desktops.update_active(|layout| layout.tile(canvas)));
    let canvas: Value = documents.canvas();
    let frames: Vec<(f64, f64)> = canvas["desktops"][0]["windows"]
        .as_array()
        .expect("windows")
        .iter()
        .map(|window| {
            (
                window["display"]["width"].as_f64().unwrap_or(0.0),
                window["display"]["height"].as_f64().unwrap_or(0.0) - 32.0,
            )
        })
        .collect();
    println!(
        "tiled: areas {}",
        frames
            .iter()
            .map(|(w, h)| format!("{w:.0}x{h:.0}"))
            .collect::<Vec<_>>()
            .join(" ")
    );

    // Moving a window: the command that answers the new arrangement.
    let first = windows[0].0;
    let mut moves = Vec::new();
    for i in 0..1000 {
        let started = Instant::now();
        documents.edit(|desktops, canvas| {
            desktops.update_active(|layout| {
                layout.move_to(first, f64::from(i % 300), f64::from(i % 200), canvas);
            });
        });
        moves.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    println!(
        "move window (1000 commands, the arrangement answered): median {:.3} ms, p95 {:.3} ms, max {:.3} ms",
        median(&mut moves.clone()),
        percentile95(&mut moves.clone()),
        moves.iter().copied().fold(0.0, f64::max)
    );

    // Zoom in on all windows at once, twice: the first pass builds the pyramid levels on demand, the second one finds them. Every step asks for the tile of every window, all together on threads (the web view sends them
    // at once and `spawn_blocking` runs them side by side).
    for pass in [
        "first pass (pyramid levels built on demand)",
        "second pass (levels cached)",
    ] {
        let mut totals = Vec::new();
        let mut single = Vec::new();
        for step in 0..10 {
            // Device pixels per image pixel, from about the Fit view of a tile (0.1) to 100 %.
            let scale = 0.1 * 1.3_f64.powi(step);
            let started = Instant::now();
            std::thread::scope(|scope| {
                let handles: Vec<_> = windows
                    .iter()
                    .zip(&frames)
                    .map(|(&(id, generation, width, height), &(area_w, area_h))| {
                        let documents = &documents;
                        scope.spawn(move || {
                            let out_w = (area_w * DPR).ceil() as u32;
                            let out_h = (area_h * DPR).ceil() as u32;
                            let request: stack_app_lib::workspace::RenderRequestDto =
                                serde_json::from_value(json!({
                                    "generation": generation,
                                    "x0": width / 2.0 - f64::from(out_w) / (2.0 * scale),
                                    "y0": height / 2.0 - f64::from(out_h) / (2.0 * scale),
                                    "scale": scale,
                                    "outW": out_w,
                                    "outH": out_h,
                                }))
                                .expect("request");
                            let at = Instant::now();
                            let rgba = documents
                                .workspace(id)
                                .expect("workspace")
                                .render(&request)
                                .expect("render");
                            assert_eq!(rgba.len(), out_w as usize * out_h as usize * 4);
                            at.elapsed().as_secs_f64() * 1000.0
                        })
                    })
                    .collect();
                for handle in handles {
                    single.push(handle.join().expect("thread"));
                }
            });
            let total = started.elapsed().as_secs_f64() * 1000.0;
            println!(
                "zoom step {} (scale {:.3}): {} tiles together {:.1} ms",
                step + 1,
                scale,
                windows.len(),
                total
            );
            totals.push(total);
        }
        println!(
            "summary zoom of {} windows together, {pass}: median {:.1} ms, p95 {:.1} ms, max {:.1} ms; one tile median {:.1} ms, max {:.1} ms",
            windows.len(),
            median(&mut totals.clone()),
            percentile95(&mut totals.clone()),
            totals.iter().copied().fold(0.0, f64::max),
            median(&mut single.clone()),
            single.iter().copied().fold(0.0, f64::max)
        );
    }
    println!("memory after the measurement: {}", memory(&documents));
}
