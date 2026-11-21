use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::db::now_secs;
use crate::error::{AppError, AppResult};

pub const DEFAULT_REGION: &str = "US";
pub const DEFAULT_LANGUAGE: &str = "en-US";
pub const DEFAULT_THEME: &str = "dark";

const SETTINGS_KEY: &str = "app";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub region: String,
    pub language: String,
    pub theme: String,
    pub onboarding_complete: bool,
    pub subscribed_providers: Vec<String>,
    pub local_servers: Vec<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            region: DEFAULT_REGION.to_string(),
            language: DEFAULT_LANGUAGE.to_string(),
            theme: DEFAULT_THEME.to_string(),
            onboarding_complete: false,
            subscribed_providers: Vec::new(),
            local_servers: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SettingsPatch {
    pub region: Option<String>,
    pub language: Option<String>,
    pub theme: Option<String>,
    pub onboarding_complete: Option<bool>,
    pub subscribed_providers: Option<Vec<String>>,
    pub local_servers: Option<Vec<String>>,
}

impl AppSettings {
    pub fn apply(&mut self, patch: SettingsPatch) -> AppResult<()> {
        if let Some(region) = patch.region {
            self.region = validate_region(&region)?;
        }
        if let Some(language) = patch.language {
            self.language = validate_language(&language)?;
        }
        if let Some(theme) = patch.theme {
            self.theme = validate_theme(&theme)?;
        }
        if let Some(onboarding_complete) = patch.onboarding_complete {
            self.onboarding_complete = onboarding_complete;
        }
        if let Some(providers) = patch.subscribed_providers {
            self.subscribed_providers = validate_slugs(providers, "subscribed providers")?;
        }
        if let Some(servers) = patch.local_servers {
            self.local_servers = validate_slugs(servers, "local servers")?;
        }
        Ok(())
    }
}

pub fn load(conn: &Connection) -> AppResult<AppSettings> {
    let raw = conn
        .query_row(
            "SELECT value_json FROM settings WHERE key = ?1",
            [SETTINGS_KEY],
            |row| row.get::<_, String>(0),
        )
        .optional()?;

    match raw {
        Some(value) => match serde_json::from_str(&value) {
            Ok(settings) => Ok(settings),
            Err(error) => {
                tracing::warn!(%error, "settings row is not valid JSON; using defaults");
                Ok(AppSettings::default())
            }
        },
        None => Ok(AppSettings::default()),
    }
}

pub fn save(conn: &Connection, settings: &AppSettings) -> AppResult<()> {
    let value = serde_json::to_string(settings)?;
    conn.execute(
        "INSERT INTO settings (key, value_json, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
        rusqlite::params![SETTINGS_KEY, value, now_secs()],
    )?;
    Ok(())
}

pub fn validate_region(value: &str) -> AppResult<String> {
    let region = value.trim().to_ascii_uppercase();
    let valid = region.len() == 2
        && region
            .chars()
            .all(|character| character.is_ascii_alphabetic());
    if !valid {
        return Err(AppError::validation(
            "Region must be a two letter ISO 3166-1 code, for example US or GB.",
        ));
    }
    Ok(region)
}

pub fn validate_language(value: &str) -> AppResult<String> {
    let language = value.trim();
    let valid = !language.is_empty()
        && language.len() <= 35
        && language
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-');
    if !valid {
        return Err(AppError::validation(
            "Language must be a BCP-47 tag, for example en-US.",
        ));
    }
    Ok(language.to_string())
}

pub fn validate_theme(value: &str) -> AppResult<String> {
    let theme = value.trim().to_ascii_lowercase();
    if theme != DEFAULT_THEME {
        return Err(AppError::validation(
            "Marquee v1 ships the Ember dark theme only.",
        ));
    }
    Ok(theme)
}

fn validate_slugs(values: Vec<String>, label: &str) -> AppResult<Vec<String>> {
    if values.len() > 64 {
        return Err(AppError::validation(format!(
            "Too many {label}; the limit is 64."
        )));
    }

    let mut result = Vec::new();
    for value in values {
        let slug = value.trim().to_string();
        let valid = !slug.is_empty()
            && slug.len() <= 64
            && slug.chars().all(|character| {
                character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.')
            });
        if !valid {
            return Err(AppError::validation(format!(
                "One of the {label} is not a valid slug."
            )));
        }
        if !result.contains(&slug) {
            result.push(slug);
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_v1_contract() {
        let settings = AppSettings::default();
        assert_eq!(settings.region, "US");
        assert_eq!(settings.language, "en-US");
        assert_eq!(settings.theme, "dark");
        assert!(!settings.onboarding_complete);
        assert!(settings.subscribed_providers.is_empty());
    }

    #[test]
    fn patch_validates_region_and_theme() {
        let mut settings = AppSettings::default();
        let error = settings
            .apply(SettingsPatch {
                region: Some("USA".to_string()),
                ..SettingsPatch::default()
            })
            .expect_err("three letters are invalid");
        assert_eq!(error.code, crate::error::ErrorCode::Validation);

        let error = settings
            .apply(SettingsPatch {
                theme: Some("light".to_string()),
                ..SettingsPatch::default()
            })
            .expect_err("light theme is not in v1");
        assert_eq!(error.code, crate::error::ErrorCode::Validation);

        settings
            .apply(SettingsPatch {
                region: Some("gb".to_string()),
                subscribed_providers: Some(vec!["netflix".into(), "netflix".into()]),
                ..SettingsPatch::default()
            })
            .expect("valid patch");
        assert_eq!(settings.region, "GB");
        assert_eq!(settings.subscribed_providers, vec!["netflix"]);
    }

    #[test]
    fn settings_round_trip() {
        let db = crate::db::Db::open_in_memory().expect("db");
        db.with_conn(|conn| {
            let mut settings = load(conn)?;
            settings.region = "CA".to_string();
            settings.onboarding_complete = true;
            save(conn, &settings)?;
            assert_eq!(load(conn)?, settings);
            Ok(())
        })
        .expect("settings round trip");
    }
}
