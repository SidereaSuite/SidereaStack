//! Swift: `IAUStarNamesImport.swift`. Reads the IAU Catalog of Star Names (WGSN, `IAU-CSN.txt`): fixed width text, `#`
//! comment lines.
//!
//! Columns (code points): 0-17 name (ASCII), 18-35 name with diacritics, 36-48 designation (`HR 2491`), then whitespace
//! separated: Bayer ID (ASCII), Bayer ID (Greek), constellation, component, WDS, magnitude, band, HIP, HD, RA (deg), Dec
//! (deg), date, notes. Stars without a visual magnitude (the two pulsars) are skipped.

use std::collections::HashMap;

use super::openngc::OpenNgcImport;
use super::text_lines;
use crate::json_catalog::CatalogSourceInfo;
use crate::named_stars::NamedStar;

pub struct IauStarNamesImport;

#[derive(Debug, Clone, Default)]
pub struct IauImportResult {
    pub stars: Vec<NamedStar>,
    pub skipped_lines: usize,
}

impl IauStarNamesImport {
    /// Attribution written into the named-star catalog.
    pub fn source_info() -> CatalogSourceInfo {
        CatalogSourceInfo {
            citation: "IAU Division C Working Group on Star Names (WGSN), https://www.iau.org/public/themes/naming_stars/".to_string(),
            license: "IAU products are released under Creative Commons Attribution (CC BY) when the source is mentioned".to_string(),
            source_name: "IAU Catalog of Star Names".to_string(),
            source_url: "https://www.pas.rochester.edu/~emamajek/WGSN/IAU-CSN.txt".to_string(),
        }
    }

    /// `german_names`: IAU name to German name (`Polaris;Polarstern` lines, see `parse_german_names`).
    pub fn import_stars(text: &str, german_names: &HashMap<String, String>) -> IauImportResult {
        let mut result = IauImportResult::default();
        for line in text_lines(text) {
            if line.starts_with('#') || line.starts_with('$') {
                continue;
            }
            match IauStarNamesImport::star(line, german_names) {
                Some(star) => result.stars.push(star),
                None => result.skipped_lines += 1,
            }
        }
        result
    }

    pub fn parse_german_names(text: &str) -> HashMap<String, String> {
        let mut names = HashMap::new();
        for (key, name) in OpenNgcImport::parse_german_names(text) {
            names.entry(key).or_insert(name);
        }
        names
    }

    pub(crate) fn star(line: &str, german_names: &HashMap<String, String>) -> Option<NamedStar> {
        let scalars: Vec<char> = line.chars().collect();
        if scalars.len() <= 60 {
            return None;
        }
        let slice = |from: usize, to: usize| -> String {
            scalars[from..to.min(scalars.len())]
                .iter()
                .collect::<String>()
                .trim()
                .to_string()
        };
        let name = slice(18, 36);
        let catalog_id = slice(36, 49);
        let rest = slice(49, scalars.len());
        let tokens: Vec<&str> = rest.split([' ', '\t']).filter(|t| !t.is_empty()).collect();
        // The component column may be blank, so the numeric columns are counted back from the date (yyyy-mm-dd).
        if name.is_empty() || tokens.len() < 4 {
            return None;
        }
        let date = tokens.iter().position(|t| {
            t.chars().count() == 10 && t.chars().filter(|c| *c == '-').count() == 2
        })?;
        if date < 9 {
            return None;
        }
        let magnitude = tokens[date - 6].parse::<f64>().ok()?;
        let ra = tokens[date - 2].parse::<f64>().ok()?;
        let dec = tokens[date - 1].parse::<f64>().ok()?;
        let hip = tokens[date - 4];
        let (ascii, greek, constellation) = (tokens[0], tokens[1], tokens[2]);
        let designation = if greek != "_" {
            // Bayer ("α CMa") or Flamsteed number ("80 UMa")
            Some(format!("{greek} {constellation}"))
        } else if ascii != "_" {
            Some(format!("{ascii} {constellation}"))
        } else {
            None
        };
        Some(NamedStar {
            catalog_id: (catalog_id != "_").then_some(catalog_id),
            constellation: constellation.to_string(),
            dec_degrees: dec,
            designation,
            german_name: german_names.get(&name).cloned(),
            hipparcos: hip.parse::<u32>().ok(),
            magnitude,
            name,
            ra_degrees: ra,
        })
    }
}
