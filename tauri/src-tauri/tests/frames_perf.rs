//! How long the Frames step takes with 5,000 frames (SIDEREA-257): import, the table, a sort and a page of rows. Ignored by default (it
//! writes 5,000 files and prints numbers); run it with
//! `cargo test --release -p stack-app --test frames_perf -- --ignored --nocapture`.

mod frames_support;

use std::time::Instant;

use frames_support::{Events, Spec, TempDir, add_and_wait, project, write_frame};
use stack_app_lib::frames::table::{SortDto, TableRequest};

#[test]
#[ignore = "writes 5,000 files and prints timings"]
fn five_thousand_frames_import_sort_and_page_quickly() {
    let root = TempDir::new();
    let folder = root.join("sky");
    for index in 0..5000 {
        let spec = Spec::light()
            .filter(["L", "R", "G", "B"][index % 4])
            .exposure([60.0, 120.0, 180.0, 300.0][index % 4])
            .size(8, 8)
            .night(&format!("2026-04-{:02}T22:00:00", 10 + index % 20));
        write_frame(&folder, &format!("frame_{index:05}.fits"), &spec);
    }
    let (_, state) = project(&root, "Big");
    let events = Events::default();

    let started = Instant::now();
    add_and_wait(&state, vec![folder], &events);
    println!("import of 5000 frames: {:?}", started.elapsed());
    assert_eq!(state.snapshot().total, 5000);

    let plain = TableRequest::default();
    let started = Instant::now();
    let table = state.table(&plain).unwrap();
    println!("table (first, builds the rows): {:?}", started.elapsed());
    assert_eq!(table.count, 5000);

    for key in ["exposure", "name", "captured", "filter"] {
        let sorted = TableRequest {
            sort: Some(SortDto {
                key: key.into(),
                ascending: false,
            }),
            ..TableRequest::default()
        };
        let started = Instant::now();
        let table = state.table(&sorted).unwrap();
        let sort_time = started.elapsed();
        let started = Instant::now();
        let page = state.rows(&sorted, 2000, 2100).unwrap();
        let urls = state.urls(&sorted).unwrap();
        println!(
            "sort by {key}: {sort_time:?}; page of 100 rows + all urls: {:?}",
            started.elapsed()
        );
        assert_eq!((table.count, page.len(), urls.len()), (5000, 100, 5000));
    }

    let started = Instant::now();
    let snapshot = state.snapshot();
    println!("snapshot (sidebar, summary): {:?}", started.elapsed());
    assert_eq!(snapshot.total, 5000);
}
