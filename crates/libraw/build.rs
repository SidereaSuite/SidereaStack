//! Compiles the vendored LibRaw 0.22.2 (`crates/libraw/vendor/LibRaw`, unmodified, shared with the Swift package)
//! and this crate's own C shim into one static library. The source list and the flags mirror `Package.swift`: all of
//! `src/` (the glue files for DNG SDK and RawSpeed are placeholders), no zlib, JPEG, Jasper or lcms, and no
//! `LIBRAW_NOTHREADS`, so several files can be decoded at once.

use std::path::{Path, PathBuf};

fn collect(dir: &Path, files: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", dir.display()))
        .map(|entry| entry.expect("directory entry").path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "cpp") {
            files.push(path);
        }
    }
}

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let libraw = manifest.join("../../crates/libraw/vendor/LibRaw");
    let mut sources = Vec::new();
    collect(&libraw.join("src"), &mut sources);
    sources.push(manifest.join("src/shim.cpp"));

    let mut build = cc::Build::new();
    build
        .cpp(true)
        .std("c++17")
        .include(&libraw)
        // The vendored files are never edited, so their upstream warnings would only be noise.
        .warnings(false)
        .extra_warnings(false)
        // LibRaw is linked statically; on Windows its API would otherwise be declared __declspec(dllimport).
        .define("LIBRAW_NODLL", None)
        .files(&sources);
    build.compile("siderea_libraw");

    println!("cargo:rerun-if-changed=src/shim.cpp");
    println!("cargo:rerun-if-changed={}", libraw.display());
}
