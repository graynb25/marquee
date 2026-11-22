use tauri::State;

use crate::error::AppResult;
use crate::state::AppState;
use crate::stremio::service::{
    StremioAddonHealth, StremioAddonInfo, StremioStreamsInput, StremioStreamsResult,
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
