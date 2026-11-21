use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

use crate::error::{AppError, AppResult};
use crate::player::{self, PlaybackPlan, PlaybackSourceLink};

/// Resolve one of the built-in legal sources. No URL crosses the bridge in.
#[tauri::command]
pub fn player_source(title_id: String) -> AppResult<PlaybackPlan> {
    player::plan_for_title(&title_id)
}

/// Open the verified item page for a built-in source in the default browser.
#[tauri::command]
pub fn player_source_open(title_id: String, app: AppHandle) -> AppResult<PlaybackSourceLink> {
    let link = player::source_page_for_title(&title_id)?;
    app.opener()
        .open_url(link.url.clone(), None::<&str>)
        .map_err(|_| AppError::opener_error("Your default browser could not be opened."))?;
    tracing::info!(host = %link.display_host, "opened a built-in source page");
    Ok(link)
}
