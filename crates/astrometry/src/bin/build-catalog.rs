//! SIDEREA-245: builds the catalog resources of `stack-astrometry` (the Rust counterpart of `scripts/build-catalog`):
//! `stars.sdrstars`, `tycho2-colors.sdrcolors`, `deepsky.json`, `namedstars.json`. It writes with the same encoders the
//! library tests read back, so a file made here is the file the app loads. See `scripts/build-catalog/README.md`.

use std::collections::HashMap;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use stack_astrometry::importers::{
    IauStarNamesImport, OpenNgcImport, StarSource, Tycho2ColorSource,
};
use stack_astrometry::{
    DeepSkyCatalog, NamedStarCatalog, StarColorCatalog, encode_star_catalog,
    encode_star_color_catalog,
};

const USAGE: &str = "usage:
  build-catalog stars --source <neutral-csv|tycho2|gaia-csv> --input <file-or-dir> --mag-limit <mag> --output <stars.sdrstars>
                      [--source-name <s> --source-url <s> --citation <s> --license <s> --epoch <year>]
  build-catalog colors --input <tycho2 folder> --mag-limit <mag> --output <tycho2-colors.sdrcolors>
  build-catalog deepsky --openngc <dir with NGC.csv and addendum.csv> --german-names <file> --output <deepsky.json>
  build-catalog names --iau <IAU-CSN.txt> --german-names <file> --output <namedstars.json>";

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(arguments: Vec<String>) -> Result<(), String> {
    let Some((command, rest)) = arguments.split_first() else {
        return Err(USAGE.to_string());
    };
    let mut options: HashMap<&str, &str> = HashMap::new();
    let mut pairs = rest.chunks(2);
    for pair in &mut pairs {
        match pair {
            [name, value] if name.starts_with("--") => {
                options.insert(&name[2..], value);
            }
            _ => return Err(format!("unexpected argument {}\n{USAGE}", pair[0])),
        }
    }
    let option = |name: &str| -> Result<&str, String> {
        options
            .get(name)
            .copied()
            .ok_or_else(|| format!("missing --{name}\n{USAGE}"))
    };
    let limit = || -> Result<f64, String> {
        option("mag-limit")?
            .parse::<f64>()
            .map_err(|_| "--mag-limit must be a number".to_string())
    };

    match command.as_str() {
        "stars" => {
            let source = StarSource::from_name(option("source")?).ok_or_else(|| {
                format!(
                    "unknown source; choose one of {}",
                    StarSource::ALL.map(StarSource::name).join(", ")
                )
            })?;
            let mut result = source
                .load(Path::new(option("input")?), limit()?)
                .map_err(|e| e.to_string())?;
            println!("{}", result.summary());
            if let Some(v) = options.get("source-name") {
                result.info.source_name = (*v).to_string();
            }
            if let Some(v) = options.get("source-url") {
                result.info.source_url = (*v).to_string();
            }
            if let Some(v) = options.get("citation") {
                result.info.citation = (*v).to_string();
            }
            if let Some(v) = options.get("license") {
                result.info.license = (*v).to_string();
            }
            if let Some(year) = options.get("epoch").and_then(|v| v.parse::<f64>().ok()) {
                result.info.epoch = year;
            }
            // Magnitude histogram, to judge the cut at a glance.
            let mut bins = [0usize; 20];
            for star in &result.stars {
                let bin = (star.magnitude.floor() as i64 + 2).clamp(0, 19) as usize;
                bins[bin] += 1;
            }
            for (k, n) in bins.iter().enumerate().filter(|(_, n)| **n > 0) {
                println!("  mag {:3}..{:3}: {n}", k as i64 - 2, k as i64 - 1);
            }
            write(
                &encode_star_catalog(&result.stars, &result.info),
                option("output")?,
            )
        }
        "colors" => {
            let started = Instant::now();
            let result = Tycho2ColorSource::load(Path::new(option("input")?), limit()?)
                .map_err(|e| e.to_string())?;
            println!("{}", result.summary());
            if result.stars.is_empty() {
                return Err("no usable stars, nothing written".to_string());
            }
            let data = encode_star_color_catalog(&result.stars, &result.info);
            write(&data, option("output")?)?;
            let catalog = StarColorCatalog::from_bytes(&data).map_err(|e| e.to_string())?;
            println!(
                "check: read back {} stars, CRC-32 {:08x}, {:.1} MB, {:.1} s",
                catalog.count,
                catalog.checksum,
                data.len() as f64 / 1_000_000.0,
                started.elapsed().as_secs_f64()
            );
            Ok(())
        }
        "deepsky" => {
            let dir = option("openngc")?;
            let names = OpenNgcImport::parse_german_names(&read(option("german-names")?)?);
            let ngc = read(&format!("{dir}/NGC.csv"))?;
            let addendum = read(&format!("{dir}/addendum.csv"))?;
            let result = OpenNgcImport::import_objects(&[&ngc, &addendum], &names);
            println!(
                "{} rows read, {} objects, {} skipped",
                result.rows_read,
                result.objects.len(),
                result.skipped
            );
            println!(
                "German names: {} given, {} applied",
                names.len(),
                result
                    .objects
                    .iter()
                    .filter(|o| o.german_name.is_some())
                    .count()
            );
            if !result.unmatched_german_names.is_empty() {
                println!(
                    "warning: German names without an object: {}",
                    result.unmatched_german_names.join(", ")
                );
            }
            let catalog = DeepSkyCatalog::new(result.objects, OpenNgcImport::source_info());
            write(&catalog.encoded(), option("output")?)
        }
        "names" => {
            let german = IauStarNamesImport::parse_german_names(&read(option("german-names")?)?);
            let result = IauStarNamesImport::import_stars(&read(option("iau")?)?, &german);
            println!(
                "{} named stars, {} lines skipped",
                result.stars.len(),
                result.skipped_lines
            );
            let catalog = NamedStarCatalog::new(result.stars, IauStarNamesImport::source_info());
            write(&catalog.encoded(), option("output")?)
        }
        _ => Err(USAGE.to_string()),
    }
}

fn read(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))
}

fn write(data: &[u8], path: &str) -> Result<(), String> {
    if let Some(parent) = Path::new(path)
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent).map_err(|e| format!("cannot write {path}: {e}"))?;
    }
    std::fs::write(path, data).map_err(|e| format!("cannot write {path}: {e}"))?;
    println!("wrote {path} ({} bytes)", data.len());
    Ok(())
}
