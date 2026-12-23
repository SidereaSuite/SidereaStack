//! Swift: `RawConversionStepTests` (`RawFrameTests.swift`): the Nikon D40 NEF of the LibRaw reader tests, converted to FITS sensor data.
//! Not ported here: `RawFrameSessionTests` (the session sorts RAW files by folder: the frame import) and `RawStepListTests` (the
//! step list of `StackingPipeline.steps`).

mod step_a_support;

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use stack_core::BayerPattern;
use stack_io::{FitsReader, ImageFormatRegistry, ImageReader};
use stack_stacking::raw_conversion_step::RawConversionStep;
use stack_stacking::step::{StackingStep, StepVariant};
use step_a_support::{Events, TempDir, perform, perform_cached};

/// The CC0 Nikon D40 file (3039 x 2014 visible pixels, BGGR, 1/80 s) of the LibRaw reader tests; it lives in the Swift package.
fn nikon_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/raw/nikon-d40.nef")
}

#[test]
fn writes_the_sensor_data_as_fits_with_bayer_pattern_and_exposure() {
    let parent = TempDir::new();
    let fixture = nikon_fixture();

    let (outputs, header, image) = perform(
        parent.path(),
        ImageFormatRegistry::raw_sensor(),
        &Events::default(),
        |context| {
            let outputs =
                RawConversionStep::default().run(std::slice::from_ref(&fixture), context)?;
            let file = outputs.first().expect("a converted file").clone();
            let bytes = std::fs::read(&file).expect("the converted file");
            let header = String::from_utf8_lossy(&bytes[..2880 * 4]).into_owned();
            Ok((outputs, header, FitsReader.read(&file)?))
        },
    )
    .expect("a run");

    assert_eq!(outputs.len(), 1);
    assert_eq!(
        outputs[0].extension().and_then(|e| e.to_str()),
        Some("fits")
    );
    // FITS stores rows bottom-up: the first stored row is buffer row 2013, an odd one, so BGGR becomes GRBG there.
    assert!(header.contains("BAYERPAT= 'GRBG"), "{header}");
    assert!(header.contains("XBAYROFF= "));
    assert!(header.contains("EXPTIME = "));
    assert!(header.contains("0.0125"));
    assert_eq!(image.width(), 3039);
    assert_eq!(image.height(), 2014);
    assert_eq!(image.channel_count(), 1);
    assert_eq!(image.metadata.bayer_pattern, Some(BayerPattern::Bggr));
    assert_eq!(image.metadata.exposure_time, Some(0.0125));
    assert_eq!(
        image
            .metadata
            .header_cards
            .get("BLACKLVL")
            .map(String::as_str),
        Some("0")
    );
    assert_eq!(
        image
            .metadata
            .header_cards
            .get("WHITELVL")
            .map(String::as_str),
        Some("4095")
    );
    // Top-left raw value 1779 of 4095, unchanged by the FITS round trip.
    assert_eq!(image.pixels()[0], 1779.0_f32 / 4095.0);
}

#[test]
fn a_second_run_with_the_same_cache_takes_the_converted_file_instead_of_reading_the_raw_file_again()
{
    let root = TempDir::new();
    let raw_folder = root.join("lights");
    std::fs::create_dir_all(&raw_folder).expect("a folder");
    let raw = raw_folder.join("IMG_0001.NEF");
    std::fs::copy(nikon_fixture(), &raw).expect("a copy of the fixture");
    let cache = root.join("cache");
    let expected_message = format!(
        "{}: using the saved result",
        RawConversionStep::default().name()
    );

    let convert = |events: &Events| -> Vec<PathBuf> {
        let step = RawConversionStep::default();
        perform_cached(
            root.path(),
            &cache,
            ImageFormatRegistry::raw_sensor(),
            events,
            |context| context.cached_files(&step, std::slice::from_ref(&raw)),
        )
        .expect("a converted file")
    };
    let reused = |events: &Events| {
        events
            .messages()
            .into_iter()
            .filter(|message| message.contains("saved result"))
            .collect::<Vec<_>>()
    };
    let modified = |path: &Path| {
        std::fs::metadata(path)
            .and_then(|m| m.modified())
            .expect("a time")
    };

    let events = Events::default();
    let first = convert(&events);
    let converted = first.first().expect("a converted file").clone();
    let converted_at = modified(&converted);
    assert!(reused(&events).is_empty());

    let events = Events::default();
    let second = convert(&events);
    assert_eq!(second, first);
    assert_eq!(reused(&events), std::slice::from_ref(&expected_message));
    // The file was not written again.
    assert_eq!(modified(&converted), converted_at);

    // The RAW file is replaced (later modification date): the conversion has to run again.
    std::fs::OpenOptions::new()
        .write(true)
        .open(&raw)
        .and_then(|file| file.set_modified(SystemTime::now() + Duration::from_secs(60)))
        .expect("a new modification date");
    let events = Events::default();
    convert(&events);
    assert!(reused(&events).is_empty());
}

#[test]
fn reports_a_defective_raw_file_as_skipped_instead_of_aborting_the_step() {
    let root = TempDir::new();
    let broken = root.join("broken.nef");
    std::fs::write(&broken, "this is not a camera file. ".repeat(200)).expect("a file");
    let fixture = nikon_fixture();
    let events = Events::default();

    let outputs = perform(
        root.path(),
        ImageFormatRegistry::raw_sensor(),
        &events,
        |context| RawConversionStep::default().run(&[broken.clone(), fixture.clone()], context),
    )
    .expect("The step must not fail for one defective frame");

    // The good frame is converted; it keeps its index, so the pipeline can trace it back.
    let names: Vec<_> = outputs
        .iter()
        .map(|output| {
            output
                .file_name()
                .expect("a name")
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(names, ["00001-nikon-d40.fits"]);
    let skipped = events.skipped();
    assert_eq!(skipped.len(), 1);
    assert_eq!(skipped[0].0, broken);
    assert!(
        skipped[0].1.contains("Unsupported file format"),
        "{}",
        skipped[0].1
    );
}

#[test]
fn id_and_name_carry_the_variant() {
    assert_eq!(RawConversionStep::default().id(), "raw");
    assert_eq!(RawConversionStep::default().name(), "Read RAW Files");
    let step = RawConversionStep {
        variant: Some(StepVariant {
            tag: "v1a2b3c4d".to_string(),
            title: "Without darks".to_string(),
        }),
    };
    assert_eq!(step.id(), "raw-v1a2b3c4d");
    assert_eq!(step.name(), "Read RAW Files \u{b7} Without darks");
    assert_ne!(step.cache_key(), RawConversionStep::default().cache_key());
}
