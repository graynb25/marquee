use tauri::State;

use crate::calendar::{build_entries, build_window};
use crate::db::catalog;
use crate::db::settings;
use crate::domain::{CalendarInput, CalendarPayload};
use crate::error::{AppError, AppResult};
use crate::state::AppState;

#[tauri::command]
pub async fn calendar(
    input: CalendarInput,
    state: State<'_, AppState>,
) -> AppResult<CalendarPayload> {
    if !state.tmdb.has_key() {
        return Err(AppError::no_tmdb_key());
    }

    let settings = state.db.run(|conn| settings::load(conn)).await?;
    let region = settings::validate_region(
        input
            .region
            .as_deref()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or(&settings.region),
    )?;
    let window = build_window(&input)?;

    let refs = state
        .db
        .run(|conn| catalog::library_series_refs(conn, 40))
        .await?;

    let mut fetched = Vec::new();
    let mut stale = false;
    let mut first_error: Option<AppError> = None;
    for (title_id, tmdb_id) in refs {
        match state.tmdb.air_dates(tmdb_id, &settings.language).await {
            Ok(value) => {
                stale |= value.stale;
                fetched.push((title_id, value.value));
            }
            Err(error) => {
                tracing::warn!(
                    code = error.code.as_str(),
                    "calendar air date refresh failed for one title"
                );
                stale = true;
                first_error.get_or_insert(error);
            }
        }
    }

    if fetched.is_empty() {
        if let Some(error) = first_error {
            return Err(error);
        }
        return Ok(CalendarPayload {
            entries: Vec::new(),
            window_start: window.start_utc,
            window_end: window.end_utc,
            from_date: window.from_date,
            to_date: window.to_date,
            region,
            timezone_offset: window.timezone_offset_minutes,
            source: "TMDB".to_string(),
            stale: false,
            demo: false,
        });
    }

    let region_for_load = region.clone();
    let ids = fetched
        .iter()
        .map(|(title_id, _)| *title_id)
        .collect::<Vec<_>>();
    let summaries = state
        .db
        .run(move |conn| catalog::load_summaries(conn, &ids, &region_for_load))
        .await?;

    let titles = summaries
        .into_iter()
        .zip(fetched)
        .map(|(title, (_, air))| (title, air));
    let entries = build_entries(titles.collect(), &window);

    Ok(CalendarPayload {
        entries,
        window_start: window.start_utc,
        window_end: window.end_utc,
        from_date: window.from_date,
        to_date: window.to_date,
        region,
        timezone_offset: window.timezone_offset_minutes,
        source: "TMDB".to_string(),
        stale,
        demo: false,
    })
}
