//! Handing an image to GraXpert and taking the result back (SIDEREA-250, Swift: `ExternalToolHandoffTests`). Temp folders only,
//! the program itself is never started.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, SystemTime};

use stack_core::ImageBuffer;
use stack_io::{FitsReader, FitsWriter, ImageFormatRegistry, ImageReader, ImageWriter, XisfWriter};
use stack_session::{CancelToken, ExternalToolHandoff, FileSettleDetector, HandoffError};

fn directory(name: &str) -> PathBuf {
    let path = std::env::temp_dir()
        .join(format!("siderea-handoff-{}", std::process::id()))
        .join(name);
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn gradient(width: usize, height: usize, channels: usize) -> ImageBuffer {
    let count = width * height * channels;
    let pixels = (0..count).map(|i| i as f32 / count as f32).collect();
    ImageBuffer::new(width, height, channels, pixels).unwrap()
}

fn set_date(path: &Path, base: SystemTime, seconds: i64) {
    let date = if seconds >= 0 {
        base + Duration::from_secs(seconds as u64)
    } else {
        base - Duration::from_secs(seconds.unsigned_abs())
    };
    File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(date)
        .unwrap();
}

fn write(
    image: &ImageBuffer,
    name: &str,
    folder: &Path,
    base: SystemTime,
    seconds: i64,
) -> PathBuf {
    let path = folder.join(name);
    FitsWriter.write(image, &path).unwrap();
    set_date(&path, base, seconds);
    path
}

fn names(paths: &[PathBuf]) -> Vec<String> {
    paths
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect()
}

fn ago(seconds: u64) -> SystemTime {
    SystemTime::now() - Duration::from_secs(seconds)
}

#[test]
fn send_writes_a_linear_fits_that_reads_back_unchanged_under_a_safe_name() {
    let folder = directory("send");
    let handoff = ExternalToolHandoff::graxpert(&folder);
    let mut image = gradient(4, 3, 1);
    image.metadata.exposure_time = Some(120.0);
    let path = handoff.send(&image, "M31/stack: final?").unwrap();
    assert_eq!(path, folder.join("M31_stack_ final_.fits"));
    let back = FitsReader.read(&path).unwrap();
    assert_eq!(back.pixels(), image.pixels());
    assert_eq!(back.metadata.exposure_time, Some(120.0));
    // A second send replaces the first; an empty name still makes a file.
    handoff.send(&image, "M31/stack: final?").unwrap();
    assert_eq!(
        handoff.send(&image, "  ").unwrap(),
        folder.join("image.fits")
    );
}

#[test]
fn a_result_named_like_graxpert_comes_first_and_the_sent_and_older_files_are_not_candidates() {
    let folder = directory("named");
    let handoff = ExternalToolHandoff::graxpert(&folder);
    let base = ago(1000);
    let image = gradient(4, 3, 1);
    write(&image, "old.fits", &folder, base, -50);
    let sent = write(&image, "m31.fits", &folder, base, 0);
    write(&image, "other.fits", &folder, base, 20);
    write(&image, "m31_GraXpert.fits", &folder, base, 10);
    fs::write(folder.join("notes.txt"), b"note").unwrap();
    assert_eq!(
        names(&handoff.result_candidates(&sent)),
        ["m31_GraXpert.fits", "other.fits"]
    );
}

#[test]
fn no_result_yet_means_no_candidates() {
    let folder = directory("none");
    let sent = write(&gradient(4, 3, 1), "m31.fits", &folder, ago(100), 0);
    assert!(
        ExternalToolHandoff::graxpert(&folder)
            .result_candidates(&sent)
            .is_empty()
    );
    // A folder that does not exist is no result either.
    assert!(
        ExternalToolHandoff::graxpert(folder.join("gone"))
            .result_candidates(&sent)
            .is_empty()
    );
}

#[test]
fn fits_xisf_and_tiff_files_are_candidates_and_other_extensions_are_not() {
    let folder = directory("extensions");
    let base = ago(1000);
    let sent = write(&gradient(4, 3, 1), "m31.fits", &folder, base, 0);
    for (name, offset) in [
        ("a.xisf", 10),
        ("b.tif", 20),
        ("c.fit", 30),
        ("d.txt", 40),
        ("e.TIFF", 50),
    ] {
        let path = folder.join(name);
        fs::write(&path, b"x").unwrap();
        set_date(&path, base, offset);
    }
    assert_eq!(
        names(&ExternalToolHandoff::graxpert(&folder).result_candidates(&sent)),
        ["e.TIFF", "c.fit", "b.tif", "a.xisf"]
    );
}

#[test]
fn a_file_still_growing_is_not_settled_until_its_size_stops_changing() {
    let folder = directory("settle");
    let path = folder.join("result.fits");
    let mut detector = FileSettleDetector::default();
    let missing = detector.is_settled(&path);
    fs::write(&path, vec![0u8; 100]).unwrap();
    let first_sight = detector.is_settled(&path);
    fs::write(&path, vec![0u8; 200]).unwrap();
    let grown = detector.is_settled(&path);
    let steady = detector.is_settled(&path);
    fs::write(&path, b"").unwrap();
    let empty = detector.is_settled(&path);
    assert_eq!(
        [missing, first_sight, grown, steady, empty],
        [false, false, false, true, false]
    );
}

#[test]
fn adopting_keeps_the_metadata_of_the_original_and_the_pixels_of_the_result() {
    let folder = directory("adopt");
    let mut original = gradient(4, 3, 1);
    original.metadata.filter = Some("L".to_owned());
    original.metadata.exposure_time = Some(300.0);
    original
        .metadata
        .header_cards
        .insert("TELESCOP".to_owned(), "'Refractor 80'".to_owned());
    let mut processed = gradient(4, 3, 1);
    processed.pixels_mut().iter_mut().for_each(|v| *v -= 0.05);
    processed
        .metadata
        .header_cards
        .insert("TELESCOP".to_owned(), "'Other'".to_owned());
    let path = write(
        &processed,
        "m31_GraXpert.fits",
        &folder,
        SystemTime::now(),
        0,
    );
    let adopted = ExternalToolHandoff::graxpert(&folder)
        .adopt(&path, &original, &ImageFormatRegistry::portable())
        .unwrap();
    assert_eq!(adopted.pixels(), processed.pixels());
    assert_eq!(adopted.metadata, original.metadata);
}

#[test]
fn an_xisf_result_is_adopted_and_a_color_result_keeps_values_outside_zero_to_one() {
    let folder = directory("xisf");
    let mut original = gradient(4, 3, 3);
    original.metadata.filter = Some("Ha".to_owned());
    let mut processed = gradient(4, 3, 3);
    for (index, value) in processed.pixels_mut().iter_mut().enumerate() {
        *value = index as f32 * 0.1 - 1.5;
    }
    let path = folder.join("m31_GraXpert.xisf");
    XisfWriter.write(&processed, &path).unwrap();
    let adopted = ExternalToolHandoff::graxpert(&folder)
        .adopt(&path, &original, &ImageFormatRegistry::portable())
        .unwrap();
    assert_eq!(adopted.pixels(), processed.pixels());
    assert_eq!(adopted.metadata, original.metadata);
}

#[test]
fn a_result_of_another_size_or_channel_count_is_refused() {
    let folder = directory("mismatch");
    let handoff = ExternalToolHandoff::graxpert(&folder);
    let formats = ImageFormatRegistry::portable();
    let wide = write(
        &gradient(5, 3, 1),
        "wide.fits",
        &folder,
        SystemTime::now(),
        0,
    );
    assert_eq!(
        handoff.adopt(&wide, &gradient(4, 3, 1), &formats),
        Err(HandoffError::SizeMismatch {
            expected: "4 × 3".to_owned(),
            found: "5 × 3".to_owned()
        })
    );
    let color = write(
        &gradient(4, 3, 3),
        "color.fits",
        &folder,
        SystemTime::now(),
        0,
    );
    let error = handoff
        .adopt(&color, &gradient(4, 3, 1), &formats)
        .unwrap_err();
    assert_eq!(
        error,
        HandoffError::ChannelMismatch {
            expected: 1,
            found: 3
        }
    );
    assert!(error.to_string().contains("3 color channels"));
}

#[test]
fn a_file_that_is_no_image_or_has_no_reader_is_reported_as_unreadable() {
    let folder = directory("unreadable");
    let handoff = ExternalToolHandoff::graxpert(&folder);
    let formats = ImageFormatRegistry::portable();
    let broken = folder.join("r.fits");
    fs::write(&broken, b"not an image").unwrap();
    match handoff.adopt(&broken, &gradient(4, 3, 1), &formats) {
        Err(HandoffError::Unreadable { file, .. }) => assert_eq!(file, "r.fits"),
        other => panic!("{other:?}"),
    }
    // The portable registry has no TIFF reader.
    let tiff = folder.join("r.tif");
    fs::write(&tiff, b"II*\0").unwrap();
    match handoff.adopt(&tiff, &gradient(4, 3, 1), &formats) {
        Err(HandoffError::Unreadable { file, .. }) => assert_eq!(file, "r.tif"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn wait_for_result_returns_the_finished_file_and_stops_when_cancelled() {
    let folder = directory("wait");
    let handoff = ExternalToolHandoff::graxpert(&folder);
    let base = ago(100);
    let image = gradient(4, 3, 1);
    let sent = write(&image, "m31.fits", &folder, base, 0);
    write(&image, "m31_GraXpert.fits", &folder, base, 10);
    let found = handoff.wait_for_result(&sent, Duration::from_millis(10), &CancelToken::new());
    assert_eq!(found.unwrap().file_name().unwrap(), "m31_GraXpert.fits");

    let empty = directory("wait-empty");
    let sent = write(&image, "x.fits", &empty, base, 0);
    let token = CancelToken::new();
    let waiting = {
        let token = Arc::clone(&token);
        thread::spawn(move || {
            ExternalToolHandoff::graxpert(&empty).wait_for_result(
                &sent,
                Duration::from_millis(10),
                &token,
            )
        })
    };
    thread::sleep(Duration::from_millis(50));
    token.cancel();
    assert_eq!(waiting.join().unwrap(), None);
}
