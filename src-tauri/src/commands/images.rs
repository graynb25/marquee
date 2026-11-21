use tauri::State;

use crate::error::{AppError, AppResult};
use crate::image_cache::{ImageCacheStats, ResolvedImage};
use crate::state::AppState;

#[tauri::command]
pub async fn image_cache_resolve(
    source: String,
    width: Option<u32>,
    state: State<'_, AppState>,
) -> AppResult<ResolvedImage> {
    state.images.resolve(&source, width).await
}

#[tauri::command]
pub async fn image_cache_stats(state: State<'_, AppState>) -> AppResult<ImageCacheStats> {
    let images = state.images.clone();
    tokio::task::spawn_blocking(move || images.stats())
        .await
        .map_err(|_| AppError::internal("The image cache worker stopped unexpectedly."))?
}
