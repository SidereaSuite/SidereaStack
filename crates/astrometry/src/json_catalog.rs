//! Swift: `JSONCatalogFile`, `CatalogSourceInfo`, `decodeJSONCatalog` and `encodeJSONCatalog`. The file body of the JSON
//! catalogs (deep-sky objects, named stars); `formatVersion` is checked on load.

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::error::CatalogError;

/// Attribution block of a JSON catalog file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CatalogSourceInfo {
    pub citation: String,
    pub license: String,
    #[serde(rename = "sourceName")]
    pub source_name: String,
    #[serde(rename = "sourceURL")]
    pub source_url: String,
}

#[derive(Serialize, Deserialize)]
struct JsonCatalogFile<Item> {
    #[serde(rename = "formatVersion")]
    format_version: u32,
    items: Vec<Item>,
    source: CatalogSourceInfo,
}

#[derive(Deserialize)]
struct VersionProbe {
    #[serde(rename = "formatVersion")]
    format_version: u32,
}

pub(crate) fn decode<Item: DeserializeOwned>(
    data: &[u8],
    supported: u32,
) -> Result<(Vec<Item>, CatalogSourceInfo), CatalogError> {
    let probe: VersionProbe =
        serde_json::from_slice(data).map_err(|_| CatalogError::NotACatalog)?;
    if probe.format_version != supported {
        return Err(CatalogError::UnsupportedVersion {
            found: probe.format_version,
            supported,
        });
    }
    let file: JsonCatalogFile<Item> = serde_json::from_slice(data)
        .map_err(|_| CatalogError::Malformed("unreadable JSON catalog".to_string()))?;
    Ok((file.items, file.source))
}

/// Compact JSON with the keys in alphabetical order (the item structs declare their fields that way).
pub(crate) fn encode<Item: Serialize>(
    items: Vec<Item>,
    source: &CatalogSourceInfo,
    version: u32,
) -> Vec<u8> {
    let file = JsonCatalogFile {
        format_version: version,
        items,
        source: source.clone(),
    };
    serde_json::to_vec(&file).expect("catalog items serialize")
}
