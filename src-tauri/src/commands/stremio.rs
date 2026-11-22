use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

use crate::domain::ProgressSummary;
use crate::error::{AppError, AppResult};
use crate::player::PlaybackPlan;
use crate::state::AppState;
use crate::stremio::service::{
    StremioAddonHealth, StremioAddonInfo, StremioOpenResult, StremioPlanInput,
    StremioProgressInput, StremioStreamsInput, StremioStreamsResult,
};

/// Add a user supplied Stremio addon. The manifest URL is validated and the
/// manifest is fetched and rechecked before anything is stored.
#[tauri::command]
pub async fn stremio_addon_add(
    manifest_url: String,
    state: State<'_, AppState>,
) -> AppResult<StremioAddonInfo> {
    state.stremio.add(manifest_url).await
}

#[tauri::command]
pub async fn stremio_addon_list(state: State<'_, AppState>) -> AppResult<Vec<StremioAddonInfo>> {
    state.stremio.list().await
}

#[tauri::command]
pub async fn stremio_addon_remove(addon_id: String, state: State<'_, AppState>) -> AppResult<()> {
    state.stremio.remove(addon_id).await
}

#[tauri::command]
pub async fn stremio_addon_toggle(
    addon_id: String,
    enabled: bool,
    state: State<'_, AppState>,
) -> AppResult<StremioAddonInfo> {
    state.stremio.toggle(addon_id, enabled).await
}

/// Resolve streams for a local title across every enabled addon. The WebView
/// supplies a title id with an optional season and episode, never a URL.
#[tauri::command]
pub async fn stremio_addon_streams(
    input: StremioStreamsInput,
    state: State<'_, AppState>,
) -> AppResult<StremioStreamsResult> {
    state.stremio.streams(input).await
}

#[tauri::command]
pub async fn stremio_addon_health(
    addon_id: String,
    state: State<'_, AppState>,
) -> AppResult<StremioAddonHealth> {
    state.stremio.health(addon_id).await
}

/// Open one addon handoff link in the browser. The URL is validated in Rust.
/// The WebView never opens a link directly.
#[tauri::command]
pub async fn stremio_addon_open(
    addon_id: String,
    external_url: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<StremioOpenResult> {
    let resolved = state.stremio.open_handoff(addon_id, external_url).await?;
    app.opener()
        .open_url(resolved.url.clone(), None::<&str>)
        .map_err(|_| AppError::opener_error("Your default browser could not be opened."))?;
    Ok(resolved)
}

/// Build a playback plan from an addon id and a stream index. The streams are
/// reloaded in Rust and the URL is validated again.
#[tauri::command]
pub async fn stremio_addon_plan(
    input: StremioPlanInput,
    state: State<'_, AppState>,
) -> AppResult<PlaybackPlan> {
    state.stremio.plan(input).await
}

/// Save Stremio progress with origin player. Films complete at 90 percent and
/// episodes at 80 percent. The history row keeps the addon id.
#[tauri::command]
pub async fn stremio_addon_progress_set(
    input: StremioProgressInput,
    state: State<'_, AppState>,
) -> AppResult<ProgressSummary> {
    state.stremio.progress(input).await
}
