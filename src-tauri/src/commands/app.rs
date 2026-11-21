use serde::Serialize;
use tauri::State;

use crate::db::catalog;
use crate::db::settings::{self, AppSettings, SettingsPatch};
use crate::domain::{Bootstrap, SourceState, TmdbKeyResult, TmdbTestResult};
use crate::error::{AppError, AppResult};
use crate::security::keyring::{delete_tmdb_key, write_tmdb_key, Credential};
use crate::state::AppState;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: &'static str,
    pub version: &'static str,
    pub platform: &'static str,
    pub arch: &'static str,
    pub demo: bool,
    pub schema_version: i64,
    pub tmdb_key_present: bool,
}

#[tauri::command]
pub async fn app_info(state: State<'_, AppState>) -> AppResult<AppInfo> {
    Ok(AppInfo {
        name: "Marquee",
        version: state.version,
        platform: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        demo: state.demo_mode(),
        schema_version: state.db.schema_version(),
        tmdb_key_present: state.tmdb.has_key(),
    })
}

#[tauri::command]
pub async fn bootstrap(state: State<'_, AppState>) -> AppResult<Bootstrap> {
    let settings = state.db.run(|conn| settings::load(conn)).await?;
    let subscribed = settings.subscribed_providers.clone();
    let providers = state
        .db
        .run(move |conn| catalog::providers_list(conn, &subscribed))
        .await?;
    let media_servers = crate::commands::media::list_summaries(&state).await?;

    Ok(Bootstrap {
        app_version: state.version.to_string(),
        schema_version: state.db.schema_version(),
        demo_mode: state.demo_mode(),
        region: settings.region.clone(),
        language: settings.language.clone(),
        theme: settings.theme.clone(),
        onboarding_complete: settings.onboarding_complete,
        sources: SourceState {
            tmdb_enabled: state.tmdb.has_key(),
            subscribed_providers: settings.subscribed_providers.clone(),
            local_servers: settings.local_servers.clone(),
        },
        tmdb_key_present: state.tmdb.has_key(),
        tmdb_key_kind: state.key_kind().as_str().to_string(),
        settings,
        providers,
        media_servers,
    })
}

#[tauri::command]
pub async fn settings_get(state: State<'_, AppState>) -> AppResult<AppSettings> {
    state.db.run(|conn| settings::load(conn)).await
}

#[tauri::command]
pub async fn settings_update(
    patch: SettingsPatch,
    state: State<'_, AppState>,
) -> AppResult<AppSettings> {
    state
        .db
        .run(move |conn| {
            let mut current = settings::load(conn)?;
            current.apply(patch)?;
            settings::save(conn, &current)?;
            Ok(current)
        })
        .await
}

#[tauri::command]
pub async fn tmdb_set_key(key: String, state: State<'_, AppState>) -> AppResult<TmdbKeyResult> {
    let credential = Credential::from_key(&key)?;
    let secret = credential.secret().to_string();
    let key_kind = credential.kind();

    tokio::task::spawn_blocking(move || write_tmdb_key(&secret))
        .await
        .map_err(|_| AppError::keyring_unavailable())??;

    state.tmdb.set_credential(credential);
    Ok(TmdbKeyResult {
        key_present: true,
        key_kind: key_kind.as_str().to_string(),
        demo_mode: false,
    })
}

#[tauri::command]
pub async fn tmdb_test_key(
    key: Option<String>,
    state: State<'_, AppState>,
) -> AppResult<TmdbTestResult> {
    let provided = key.filter(|value| !value.trim().is_empty());
    let key_kind = match provided.as_deref() {
        Some(value) => Credential::from_key(value)?.kind(),
        None => state.key_kind(),
    };

    let checked = state.tmdb.test_key(provided.as_deref()).await?;
    Ok(TmdbTestResult {
        ok: true,
        key_kind: key_kind.as_str().to_string(),
        message: "TMDB accepted the key.".to_string(),
        checked_at: checked.fetched_at,
    })
}

#[tauri::command]
pub async fn tmdb_clear_key(state: State<'_, AppState>) -> AppResult<TmdbKeyResult> {
    tokio::task::spawn_blocking(delete_tmdb_key)
        .await
        .map_err(|_| AppError::keyring_unavailable())??;

    state.tmdb.clear_credential();
    Ok(TmdbKeyResult {
        key_present: false,
        key_kind: "none".to_string(),
        demo_mode: true,
    })
}
