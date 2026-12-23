//! The safe wrapper against the CC0 Nikon D40 file of the Swift tests.

use std::path::{Path, PathBuf};

use stack_libraw::{FILE_UNSUPPORTED, RawFile};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/raw/nikon-d40.nef")
}

#[test]
fn a_file_is_described_after_opening_and_decoded_after_unpacking() {
    let mut file = RawFile::open(&fixture()).unwrap();
    let info = file.info();
    assert_eq!((info.width, info.height), (3039, 2014));
    assert_eq!(info.color_description, "RGBG");
    assert_eq!((info.make.as_str(), info.model.as_str()), ("Nikon", "D40"));
    assert_eq!(info.exif_clock, "2019:12:25 11:50:21");
    assert!(
        file.raw_bitmap().is_none(),
        "nothing is decoded before unpack"
    );

    file.unpack().unwrap();
    let info = file.info();
    assert_eq!(info.maximum, 4095);
    let bitmap = file.raw_bitmap().expect("a raw bitmap");
    let corner = info.top_margin * bitmap.pitch + info.left_margin;
    assert_eq!(bitmap.samples[corner], 1779);
    assert_eq!(bitmap.samples.len(), bitmap.pitch * info.raw_height);
}

#[test]
fn an_unknown_file_gives_libraws_status() {
    let path = std::env::temp_dir().join(format!("stack-libraw-{}.nef", std::process::id()));
    std::fs::write(&path, "this is not a camera file. ".repeat(200)).unwrap();
    let result = RawFile::open(&path);
    std::fs::remove_file(&path).ok();
    let error = result.err().expect("an error");
    assert_eq!(error.code, FILE_UNSUPPORTED);
    assert!(!error.message.is_empty());
}

#[test]
fn a_path_with_a_nul_byte_is_an_error() {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let path = Path::new(std::ffi::OsStr::from_bytes(b"a\0b.nef"));
        assert!(RawFile::open(path).is_err());
    }
}

#[test]
fn a_file_moves_to_another_thread() {
    let file = RawFile::open(&fixture()).unwrap();
    let width = std::thread::spawn(move || file.info().width)
        .join()
        .unwrap();
    assert_eq!(width, 3039);
}

#[test]
fn the_host_can_tell_its_local_time() {
    // 2019-12-25 10:50:21 UTC: whatever the zone, the local hour is within a day of it and the date is plausible.
    let [year, month, ..] = stack_libraw::host_local_time(1_577_271_021).expect("local time");
    assert_eq!((year, month), (2019, 12));
}
