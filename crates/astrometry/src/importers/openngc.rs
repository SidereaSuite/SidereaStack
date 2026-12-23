//! Swift: `OpenNGCImport.swift`. Reads OpenNGC (Mattia Verga, CC-BY-SA 4.0): `NGC.csv` and `addendum.csv`, semicolon separated
//! with a header line.

use std::collections::{HashMap, HashSet};

use super::text_lines;
use crate::deep_sky::{DeepSkyObject, DeepSkyType};
use crate::json_catalog::CatalogSourceInfo;

pub struct OpenNgcImport;

#[derive(Debug, Clone, Default)]
pub struct OpenNgcResult {
    pub objects: Vec<DeepSkyObject>,
    pub rows_read: usize,
    pub skipped: usize,
    /// Keys of the German-names file that matched no object.
    pub unmatched_german_names: Vec<String>,
}

impl OpenNgcImport {
    /// Attribution written into the deep-sky catalog.
    pub fn source_info() -> CatalogSourceInfo {
        CatalogSourceInfo {
            citation: "Mattia Verga, OpenNGC, with German names added by Siderea".to_string(),
            license: "CC-BY-SA-4.0".to_string(),
            source_name: "OpenNGC".to_string(),
            source_url: "https://github.com/mattiaverga/OpenNGC".to_string(),
        }
    }

    /// Parses the German names file: `designation;German name` per line, `#` for comments. Designations are "M 31",
    /// "NGC 7000", "IC 434", "Mel 22".
    pub fn parse_german_names(text: &str) -> Vec<(String, String)> {
        text_lines(text)
            .filter_map(|raw_line| {
                let line = raw_line.trim();
                if line.is_empty() || line.starts_with('#') {
                    return None;
                }
                let (key, name) = line.split_once(';')?;
                Some((key.trim().to_string(), name.trim().to_string()))
            })
            .collect()
    }

    /// Imports the given CSV texts (NGC first, then the addendum); an object seen twice keeps its first row.
    pub fn import_objects(csv_texts: &[&str], german_names: &[(String, String)]) -> OpenNgcResult {
        let mut result = OpenNgcResult::default();
        let mut seen: HashSet<String> = HashSet::new();
        for text in csv_texts {
            let mut columns: HashMap<String, usize> = HashMap::new();
            for raw_line in text_lines(text) {
                let fields: Vec<&str> = raw_line.split(';').collect();
                if columns.is_empty() {
                    for (i, name) in fields.iter().enumerate() {
                        columns.insert((*name).to_string(), i);
                    }
                    continue;
                }
                result.rows_read += 1;
                match OpenNgcImport::object(&fields, &columns) {
                    Some(object) if seen.insert(object.designation.clone()) => {
                        result.objects.push(object);
                    }
                    _ => result.skipped += 1,
                }
            }
        }

        let mut used: HashSet<&str> = HashSet::new();
        let mut index: HashMap<String, usize> = HashMap::new();
        for (i, object) in result.objects.iter().enumerate() {
            index.entry(normalized(&object.designation)).or_insert(i);
            index
                .entry(normalized(&object.short_designation()))
                .or_insert(i);
        }
        for (key, name) in german_names {
            if let Some(&i) = index.get(&normalized(key)) {
                result.objects[i].german_name = Some(name.clone());
                used.insert(key.as_str());
            }
        }
        result.unmatched_german_names = german_names
            .iter()
            .map(|(key, _)| key.clone())
            .filter(|key| !used.contains(key.as_str()))
            .collect();
        result
    }

    /// One data row; `None` for rows that are not usable objects (duplicates, non-existent, plain stars, no coordinates).
    pub(crate) fn object(
        fields: &[&str],
        columns: &HashMap<String, usize>,
    ) -> Option<DeepSkyObject> {
        let value = |name: &str| -> Option<&str> {
            let i = *columns.get(name)?;
            let v = fields.get(i)?.trim();
            (!v.is_empty()).then_some(v)
        };
        let name = value("Name")?;
        let type_code = value("Type")?;
        let ra = value("RA").and_then(sexagesimal)?;
        let dec = value("Dec").and_then(sexagesimal)?;
        let messier = value("M").and_then(|m| m.parse::<u32>().ok());
        let kind = match type_code {
            "Dup" | "NonEx" => return None,
            "G" | "GPair" | "GTrpl" | "GGroup" => DeepSkyType::Galaxy,
            "OCl" => DeepSkyType::OpenCluster,
            "GCl" => DeepSkyType::GlobularCluster,
            "PN" => DeepSkyType::PlanetaryNebula,
            "SNR" => DeepSkyType::SupernovaRemnant,
            "HII" | "EmN" | "Cl+N" => DeepSkyType::EmissionNebula,
            "RfN" => DeepSkyType::ReflectionNebula,
            "DrkN" => DeepSkyType::DarkNebula,
            "*" | "**" | "Nova" => {
                // Stars that got NGC numbers are not deep-sky objects, except the Messier entries (M 40).
                messier?;
                DeepSkyType::Other
            }
            // Neb, Other, *Ass
            _ => DeepSkyType::Other,
        };
        let number = |name: &str| value(name).and_then(|v| v.parse::<f64>().ok());
        let magnitude = value("V-Mag")
            .or_else(|| value("B-Mag"))
            .and_then(|v| v.parse::<f64>().ok());
        let english_name = value("Common names")
            .and_then(|names| names.split(',').next())
            .map(|first| first.trim().to_string());
        let mut object = DeepSkyObject::new(
            &designation_from(name),
            kind,
            round5(ra * 15.0),
            round5(dec),
        );
        object.messier = messier;
        object.magnitude = magnitude;
        object.major_axis_arcmin = number("MajAx");
        object.minor_axis_arcmin = number("MinAx");
        object.position_angle_degrees = number("PosAng");
        object.constellation = value("Const").map(String::from);
        object.english_name = english_name;
        Some(object)
    }
}

fn normalized(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_uppercase()
}

/// "NGC1976" becomes "NGC 1976", "Mel022" becomes "Mel 22"; anything else is kept.
pub fn designation_from(name: &str) -> String {
    let letters: String = name.chars().take_while(|c| c.is_alphabetic()).collect();
    let rest = &name[letters.len()..];
    let digits: String = rest.chars().take_while(|c| c.is_numeric()).collect();
    let Ok(number) = digits.parse::<u64>() else {
        return name.to_string();
    };
    if letters.is_empty() || digits.is_empty() {
        return name.to_string();
    }
    format!("{letters} {number}{}", &rest[digits.len()..])
}

/// "+27:43:03.6" / "00:08:27.05" to decimal hours or degrees (the sign of the leading part applies to all).
pub fn sexagesimal(text: &str) -> Option<f64> {
    let parts: Vec<&str> = text.split(':').collect();
    if parts.len() != 3 {
        return None;
    }
    let a = parts[0].parse::<f64>().ok()?;
    let b = parts[1].parse::<f64>().ok()?;
    let c = parts[2].parse::<f64>().ok()?;
    let magnitude = a.abs() + b / 60.0 + c / 3600.0;
    Some(if parts[0].starts_with('-') {
        -magnitude
    } else {
        magnitude
    })
}

fn round5(v: f64) -> f64 {
    (v * 100_000.0).round() / 100_000.0
}
