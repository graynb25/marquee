use serde_json::Value;
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

use crate::domain::{ExtVerifyInput, ExtVerifyResult, ProgressSummary};
use crate::error::{AppError, AppResult};
use crate::ext::aether::AetherImportResult;
use crate::ext::install::ExtensionInspect;
use crate::ext::manifest::ExtensionOp;
use crate::ext::pstream::{PstreamPlanInput, PstreamProgressInput};
use crate::ext::service::{
    ExtensionHealth, ExtensionInfo, ExtensionLogEntry, ExtensionOpenResult, ExtensionRunResult,
};
use crate::player::PlaybackPlan;
use crate::state::AppState;

#[tauri::command]
pub async fn extension_list(state: State<'_, AppState>) -> AppResult<Vec<ExtensionInfo>> {
    state.extensions.list().await
}

#[tauri::command]
pub async fn extension_inspect(
    path: String,
    state: State<'_, AppState>,
) -> AppResult<ExtensionInspect> {
    state.extensions.inspect(path).await
}

#[tauri::command]
pub async fn extension_install(
    token: String,
    consent: bool,
    state: State<'_, AppState>,
) -> AppResult<ExtensionInfo> {
    state.extensions.install(token, consent).await
}

#[tauri::command]
pub async fn extension_remove(extension_id: String, state: State<'_, AppState>) -> AppResult<()> {
    state.extensions.remove(extension_id).await
}

#[tauri::command]
pub async fn extension_toggle(
    extension_id: String,
    enabled: bool,
    state: State<'_, AppState>,
) -> AppResult<ExtensionInfo> {
    state.extensions.toggle(extension_id, enabled).await
}

#[tauri::command]
pub async fn extension_health(
    extension_id: String,
    state: State<'_, AppState>,
) -> AppResult<ExtensionHealth> {
    state.extensions.health(extension_id).await
}

#[tauri::command]
pub async fn extension_run(
    extension_id: String,
    op: String,
    args: Option<Value>,
    state: State<'_, AppState>,
) -> AppResult<ExtensionRunResult> {
    // An embed link is only ever a URL the package itself returned from
    // `pstream.resolve`, which Rust reads. A page must not name one, so the
    // second stage is reachable through `extension_plan` alone.
    if ExtensionOp::parse(&op) == Some(ExtensionOp::PstreamEmbed) {
        return Err(AppError::validation(
            "Use extension_plan to resolve a source link. The page never names a URL.",
        ));
    }
    state.extensions.run(extension_id, op, args).await
}

#[tauri::command]
pub async fn extension_open(
    extension_id: String,
    external_url: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<ExtensionOpenResult> {
    let resolved = state.extensions.open(extension_id, external_url).await?;
    app.opener()
        .open_url(resolved.url.clone(), None::<&str>)
        .map_err(|_| AppError::opener_error("Your default browser could not be opened."))?;
    Ok(resolved)
}

#[tauri::command]
pub async fn extension_logs(
    extension_id: String,
    limit: Option<u32>,
    state: State<'_, AppState>,
) -> AppResult<Vec<ExtensionLogEntry>> {
    state.extensions.logs(extension_id, limit).await
}

#[tauri::command]
pub async fn extension_plan(
    input: PstreamPlanInput,
    state: State<'_, AppState>,
) -> AppResult<PlaybackPlan> {
    state
        .extensions
        .plan(state.pstream_proxy.clone(), input)
        .await
}

#[tauri::command]
pub async fn extension_verify(
    input: ExtVerifyInput,
    state: State<'_, AppState>,
) -> AppResult<ExtVerifyResult> {
    state
        .extensions
        .verify(state.pstream_proxy.clone(), input)
        .await
}

#[tauri::command]
pub async fn extension_progress(
    input: PstreamProgressInput,
    state: State<'_, AppState>,
) -> AppResult<ProgressSummary> {
    state.extensions.progress(input).await
}

#[tauri::command]
pub async fn aether_pack_import(
    source: String,
    state: State<'_, AppState>,
) -> AppResult<AetherImportResult> {
    let version = state.version.to_string();
    state.extensions.aether_import(source, version).await
}

#[tauri::command]
pub async fn cloudstream_preview(
    source: String,
    state: State<'_, AppState>,
) -> AppResult<crate::ext::cloudstream::CloudstreamPreview> {
    let version = state.version.to_string();
    state.extensions.cloudstream_preview(source, version).await
}

#[tauri::command]
pub async fn cloudstream_import(
    source: String,
    consent: bool,
    state: State<'_, AppState>,
) -> AppResult<AetherImportResult> {
    let version = state.version.to_string();
    state
        .extensions
        .cloudstream_import(source, version, consent)
        .await
}

#[tauri::command]
pub async fn fork_registry_preview(
    source: String,
    state: State<'_, AppState>,
) -> AppResult<crate::ext::fork::ForkRegistryPreview> {
    let version = state.version.to_string();
    state
        .extensions
        .fork_registry_preview(source, version)
        .await
}

#[tauri::command]
pub async fn fork_registry_import(
    source: String,
    state: State<'_, AppState>,
) -> AppResult<AetherImportResult> {
    let version = state.version.to_string();
    state.extensions.fork_registry_import(source, version).await
}
