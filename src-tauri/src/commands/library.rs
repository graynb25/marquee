use tauri::State;

use crate::db::library;
use crate::db::settings;
use crate::domain::{
    ContinueEntryDto, ContinueListInput, HistoryClearResult, HistoryEntryDto, HistoryListInput,
    LibraryEntryDto, LibraryListInput, LibraryUpsertInput, ProgressSetInput, ProgressSummary,
};
use crate::error::AppResult;
use crate::state::AppState;

#[tauri::command]
pub async fn library_list(
    input: Option<LibraryListInput>,
    state: State<'_, AppState>,
) -> AppResult<Vec<LibraryEntryDto>> {
    let settings = state.db.run(|conn| settings::load(conn)).await?;
    let input = input.unwrap_or_default();
    state
        .db
        .run(move |conn| library::library_list(conn, &settings, input))
        .await
}

#[tauri::command]
pub async fn library_upsert(
    input: LibraryUpsertInput,
    state: State<'_, AppState>,
) -> AppResult<LibraryEntryDto> {
    let settings = state.db.run(|conn| settings::load(conn)).await?;
    state
        .db
        .run(move |conn| library::library_upsert(conn, &settings, input))
        .await
}

#[tauri::command]
pub async fn library_remove(title_id: String, state: State<'_, AppState>) -> AppResult<()> {
    state
        .db
        .run(move |conn| library::library_remove(conn, &title_id))
        .await
}

#[tauri::command]
pub async fn progress_set(
    input: ProgressSetInput,
    state: State<'_, AppState>,
) -> AppResult<ProgressSummary> {
    let settings = state.db.run(|conn| settings::load(conn)).await?;
    state
        .db
        .run(move |conn| library::progress_set(conn, &settings, input))
        .await
}

#[tauri::command]
pub async fn continue_list(
    input: Option<ContinueListInput>,
    state: State<'_, AppState>,
) -> AppResult<Vec<ContinueEntryDto>> {
    let settings = state.db.run(|conn| settings::load(conn)).await?;
    let input = input.unwrap_or_default();
    state
        .db
        .run(move |conn| library::continue_list(conn, &settings, input))
        .await
}

#[tauri::command]
pub async fn history_list(
    input: Option<HistoryListInput>,
    state: State<'_, AppState>,
) -> AppResult<Vec<HistoryEntryDto>> {
    let settings = state.db.run(|conn| settings::load(conn)).await?;
    let input = input.unwrap_or_default();
    state
        .db
        .run(move |conn| library::history_list(conn, &settings, input))
        .await
}

#[tauri::command]
pub async fn history_clear(state: State<'_, AppState>) -> AppResult<HistoryClearResult> {
    state.db.run(|conn| library::history_clear(conn)).await
}
