use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{AppError, AppResult};
use crate::ext::manifest::StreamKind;
use crate::ext::net::public_https_url;
use crate::ext::package::ExtPackage;

const MAX_ROWS: usize = 500;
const MAX_ID_BYTES: usize = 2048;
const MAX_TITLE_BYTES: usize = 4096;
const MAX_OVERVIEW_BYTES: usize = 32 * 1024;
const MAX_URL_BYTES: usize = 4096;
const MAX_LICENSE_BYTES: usize = 512;
const MAX_PROVIDER_BYTES: usize = 200;
const MAX_REGIONS: usize = 40;
const MAX_RUNTIME_SEC: u32 = 60 * 60 * 24 * 30;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogItem {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub year: Option<u32>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub overview: Option<String>,
    #[serde(default)]
    pub runtime_sec: Option<u32>,
    #[serde(default)]
    pub artwork_url: Option<String>,
    pub license_label: String,
    pub license_url: String,
    pub source_page: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AvailabilityItem {
    pub id: String,
    pub regions: Vec<String>,
    pub monetization: String,
    pub provider: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamItem {
    pub id: String,
    pub url: String,
    pub kind: StreamKind,
    pub license_label: String,
    pub license_url: String,
    pub source_page: String,
    #[serde(default)]
    pub source_name: String,
}

#[derive(Debug, Clone, Default)]
pub struct Validated<T> {
    pub value: T,
    pub dropped: usize,
    pub warnings: Vec<String>,
}

pub fn validate_catalog(value: &Value) -> AppResult<Validated<Vec<CatalogItem>>> {
    let rows = value
        .get("items")
        .and_then(Value::as_array)
        .ok_or_else(|| AppError::extension_invalid("catalog result has no items array."))?;
    let mut result = Validated {
        value: Vec::new(),
        dropped: 0,
        warnings: Vec::new(),
    };
    if rows.len() > MAX_ROWS {
        result.dropped += rows.len() - MAX_ROWS;
        result
            .warnings
            .push(format!("catalog result was truncated to {MAX_ROWS} rows."));
    }
    for (index, row) in rows.iter().take(MAX_ROWS).enumerate() {
        match serde_json::from_value::<CatalogItem>(row.clone()) {
            Ok(item) => match validate_catalog_item(&item) {
                Ok(item) => result.value.push(item),
                Err(reason) => {
                    result.dropped += 1;
                    result
                        .warnings
                        .push(format!("dropped catalog row {}: {reason}", index + 1));
                }
            },
            Err(_) => {
                result.dropped += 1;
                result.warnings.push(format!(
                    "dropped catalog row {}: it does not match the extension API.",
                    index + 1
                ));
            }
        }
    }
    Ok(result)
}

pub fn validate_metadata(value: &Value) -> AppResult<CatalogItem> {
    let item: CatalogItem = serde_json::from_value(value.clone()).map_err(|_| {
        AppError::extension_invalid("metadata result does not match the extension API.")
    })?;
    validate_catalog_item(&item).map_err(AppError::extension_invalid)
}

pub fn validate_availability(value: &Value) -> AppResult<Validated<Vec<AvailabilityItem>>> {
    let rows = value
        .get("items")
        .and_then(Value::as_array)
        .ok_or_else(|| AppError::extension_invalid("availability result has no items array."))?;
    let mut result = Validated {
        value: Vec::new(),
        dropped: 0,
        warnings: Vec::new(),
    };
    if rows.len() > MAX_ROWS {
        result.dropped += rows.len() - MAX_ROWS;
        result.warnings.push(format!(
            "availability result was truncated to {MAX_ROWS} rows."
        ));
    }
    for (index, row) in rows.iter().take(MAX_ROWS).enumerate() {
        match serde_json::from_value::<AvailabilityItem>(row.clone()) {
            Ok(item) => {
                if validate_availability_item(&item).is_some() {
                    result.value.push(item);
                } else {
                    result.dropped += 1;
                    result.warnings.push(format!(
                        "dropped availability row {}: invalid item.",
                        index + 1
                    ));
                }
            }
            Err(_) => {
                result.dropped += 1;
                result.warnings.push(format!(
                    "dropped availability row {}: it does not match the extension API.",
                    index + 1
                ));
            }
        }
    }
    Ok(result)
}

pub fn validate_stream(package: &ExtPackage, value: &Value) -> AppResult<StreamItem> {
    let stream: StreamItem = serde_json::from_value(value.clone()).map_err(|_| {
        AppError::extension_invalid("stream result does not match the extension API.")
    })?;
    validate_id(&stream.id).map_err(AppError::extension_invalid)?;
    if stream.url.len() > MAX_URL_BYTES || stream.url.trim_start().starts_with('-') {
        return Err(AppError::extension_denied("The stream URL is not safe."));
    }
    if !package.manifest.stream.kinds.contains(&stream.kind) {
        return Err(AppError::extension_denied(
            "The stream kind is not declared in the manifest.",
        ));
    }
    if !package.manifest.allows_media_url(&stream.url) {
        return Err(AppError::extension_denied(
            "The stream URL is not in the manifest media origins.",
        ));
    }
    let label = clean_text(&stream.license_label, MAX_LICENSE_BYTES)
        .ok_or_else(|| AppError::extension_invalid("The stream result needs a license label."))?;
    if public_https_url(&stream.license_url).is_none() {
        return Err(AppError::extension_invalid(
            "The stream license URL must be public https.",
        ));
    }
    if public_https_url(&stream.source_page).is_none() {
        return Err(AppError::extension_invalid(
            "The stream source page must be public https.",
        ));
    }
    if clean_text(&stream.source_name, MAX_PROVIDER_BYTES).is_none() {
        return Err(AppError::extension_invalid(
            "The stream result needs a source name.",
        ));
    }
    Ok(StreamItem {
        license_label: label,
        ..stream
    })
}

pub fn validate_health_value(value: &Value) -> (bool, String) {
    let ok = value.get("ok").and_then(Value::as_bool).unwrap_or(true);
    let message = value
        .get("message")
        .and_then(Value::as_str)
        .and_then(|value| clean_text(value, 512))
        .unwrap_or_else(|| {
            if ok {
                "The extension loaded and answered its health check.".to_string()
            } else {
                "The extension reported an unhealthy state.".to_string()
            }
        });
    (ok, message)
}

fn validate_catalog_item(item: &CatalogItem) -> Result<CatalogItem, String> {
    let id = validate_id(&item.id)?;
    let title = clean_text(&item.title, MAX_TITLE_BYTES).ok_or("missing title")?;
    let kind = match item.kind.as_deref() {
        None | Some("") => "movie".to_string(),
        Some("movie") => "movie".to_string(),
        Some("series") => "series".to_string(),
        Some("clip") => "clip".to_string(),
        Some(_) => return Err("kind must be movie, series or clip".to_string()),
    };
    let overview = match item.overview.as_deref() {
        Some(value) if value.len() > MAX_OVERVIEW_BYTES => {
            return Err("overview is too long".to_string())
        }
        Some(value) => value.to_string(),
        None => String::new(),
    };
    let year = item.year.unwrap_or(0);
    if year > 3000 {
        return Err("year is not plausible".to_string());
    }
    let runtime_sec = item.runtime_sec.unwrap_or(0);
    if runtime_sec > MAX_RUNTIME_SEC {
        return Err("runtimeSec is too large".to_string());
    }
    let artwork_url = match item.artwork_url.as_deref() {
        None | Some("") => String::new(),
        Some(value) => {
            if value.len() > MAX_URL_BYTES || public_https_url(value).is_none() {
                return Err("artworkUrl must be public https".to_string());
            }
            value.to_string()
        }
    };
    let license_label =
        clean_text(&item.license_label, MAX_LICENSE_BYTES).ok_or("missing licenseLabel")?;
    if public_https_url(&item.license_url).is_none() {
        return Err("licenseUrl must be public https".to_string());
    }
    if public_https_url(&item.source_page).is_none() {
        return Err("sourcePage must be public https".to_string());
    }
    Ok(CatalogItem {
        id,
        title,
        year: Some(year),
        kind: Some(kind),
        overview: Some(overview),
        runtime_sec: Some(runtime_sec),
        artwork_url: Some(artwork_url),
        license_label,
        license_url: item.license_url.clone(),
        source_page: item.source_page.clone(),
    })
}

fn validate_availability_item(item: &AvailabilityItem) -> Option<()> {
    if validate_id(&item.id).is_err() {
        return None;
    }
    if item.regions.is_empty() || item.regions.len() > MAX_REGIONS {
        return None;
    }
    if item
        .regions
        .iter()
        .any(|region| region.len() != 2 || !region.chars().all(|c| c.is_ascii_uppercase()))
    {
        return None;
    }
    if item.monetization != "free" && item.monetization != "library" {
        return None;
    }
    clean_text(&item.provider, MAX_PROVIDER_BYTES)?;
    Some(())
}

fn validate_id(value: &str) -> Result<String, String> {
    let value = value.trim();
    if value.is_empty() || value.len() > MAX_ID_BYTES || value.chars().any(|c| c.is_control()) {
        return Err("id must be a non-empty string".to_string());
    }
    Ok(value.to_string())
}

fn clean_text(value: &str, max_bytes: usize) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.len() > max_bytes {
        return None;
    }
    if trimmed
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\t')
    {
        return None;
    }
    Some(trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ext::builtin::sample_package;
    use serde_json::json;

    fn sample() -> ExtPackage {
        sample_package().expect("sample")
    }

    #[test]
    fn catalog_keeps_good_rows_and_drops_bad_ones() {
        let value = json!({
            "items": [
                {
                    "id": "public-domain:one",
                    "title": "One",
                    "year": 1968,
                    "kind": "movie",
                    "overview": "ok",
                    "runtimeSec": 90,
                    "artworkUrl": "https://archive.org/services/img/one",
                    "licenseLabel": "Public domain",
                    "licenseUrl": "https://creativecommons.org/publicdomain/mark/1.0/",
                    "sourcePage": "https://archive.org/details/one"
                },
                {
                    "id": 7,
                    "title": "Numeric id",
                    "licenseLabel": "x",
                    "licenseUrl": "https://example.com/license",
                    "sourcePage": "https://example.com/source"
                },
                {
                    "id": "bad-url",
                    "title": "Bad URL",
                    "licenseLabel": "x",
                    "licenseUrl": "http://example.com/license",
                    "sourcePage": "https://example.com/source"
                }
            ]
        });
        let result = validate_catalog(&value).expect("catalog");
        assert_eq!(result.value.len(), 1);
        assert_eq!(result.dropped, 2);
        assert_eq!(result.warnings.len(), 2);
        assert_eq!(result.value[0].id, "public-domain:one");
    }

    #[test]
    fn catalog_without_items_is_invalid() {
        assert_eq!(
            validate_catalog(&json!({ "items": "nope" }))
                .expect_err("invalid")
                .code
                .as_str(),
            "EXT_INVALID"
        );
    }

    #[test]
    fn metadata_requires_a_legal_https_item() {
        let value = json!({
            "id": "public-domain:one",
            "title": "One",
            "year": 1968,
            "kind": "movie",
            "overview": "ok",
            "runtimeSec": 90,
            "artworkUrl": "",
            "licenseLabel": "CC0",
            "licenseUrl": "https://creativecommons.org/publicdomain/zero/1.0/",
            "sourcePage": "https://archive.org/details/one"
        });
        assert!(validate_metadata(&value).is_ok());
        let mut bad = value;
        bad["licenseLabel"] = json!("");
        assert!(validate_metadata(&bad).is_err());
    }

    #[test]
    fn availability_requires_free_or_library_rows() {
        let value = json!({
            "items": [
                { "id": "public-domain:one", "regions": ["US"], "monetization": "free", "provider": "Internet Archive" },
                { "id": "public-domain:two", "regions": ["US"], "monetization": "rent", "provider": "Paid" }
            ]
        });
        let result = validate_availability(&value).expect("availability");
        assert_eq!(result.value.len(), 1);
        assert_eq!(result.dropped, 1);
    }

    #[test]
    fn stream_must_stay_inside_the_manifest_media_origins() {
        let package = sample();
        let value = json!({
            "id": "public-domain:night-of-the-living-dead-1968",
            "url": "https://media.w3.org/2010/05/sintel/trailer.mp4",
            "kind": "mp4",
            "licenseLabel": "CC BY 3.0",
            "licenseUrl": "https://creativecommons.org/licenses/by/3.0/",
            "sourcePage": "https://media.w3.org/2010/05/sintel/",
            "sourceName": "W3C"
        });
        assert!(validate_stream(&package, &value).is_ok());

        let mut bad = value.clone();
        bad["url"] = json!("https://netflix.com/watch/1.mp4");
        assert_eq!(
            validate_stream(&package, &bad)
                .expect_err("denied")
                .code
                .as_str(),
            "EXT_DENIED"
        );

        let mut http = value;
        http["url"] = json!("http://media.w3.org/trailer.mp4");
        assert_eq!(
            validate_stream(&package, &http)
                .expect_err("denied")
                .code
                .as_str(),
            "EXT_DENIED"
        );
    }

    #[test]
    fn stream_rejects_undeclared_kinds_and_missing_licenses() {
        let package = sample();
        let base = json!({
            "id": "public-domain:night-of-the-living-dead-1968",
            "url": "https://media.w3.org/2010/05/sintel/trailer.mp4",
            "kind": "hls",
            "licenseLabel": "CC BY 3.0",
            "licenseUrl": "https://creativecommons.org/licenses/by/3.0/",
            "sourcePage": "https://media.w3.org/2010/05/sintel/",
            "sourceName": "W3C"
        });
        assert!(validate_stream(&package, &base).is_err());

        let mut no_license = base;
        no_license["kind"] = json!("mp4");
        no_license["licenseLabel"] = json!("");
        assert!(validate_stream(&package, &no_license).is_err());
    }
}
