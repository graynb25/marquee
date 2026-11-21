use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use tauri::State;
use tauri_plugin_opener::OpenerExt;

use crate::db::media::{self, MediaPlaybackRecord, MediaServerRecord};
use crate::domain::{
    MediaItemPage, MediaProgressInput, MediaProgressResult, MediaServerAddInput,
    MediaServerBrowseInput, MediaServerHealth, MediaServerSummary,
};
use crate::error::{AppError, AppResult};
use crate::jellyfin::client::{PlaybackReport, PlaybackReportEvent};
use crate::jellyfin::service::{jellyfin_web_url, page_items, rewrite_page_image_urls};
use crate::jellyfin::url::normalize_server_url;
use crate::player::{PlaybackPlan, PlaybackSourceLink};
use crate::security::keyring::{
    delete_media_server_token, media_server_token_present, read_media_server_token,
    write_media_server_token,
};
use crate::state::AppState;

static SERVER_SEQ: AtomicU64 = AtomicU64::new(1);

pub async fn list_summaries(state: &AppState) -> AppResult<Vec<MediaServerSummary>> {
    let rows = state.db.run(|conn| media::list_servers(conn)).await?;
    tokio::task::spawn_blocking(move || rows.into_iter().map(summary).collect())
        .await
        .map_err(|_| AppError::internal("The media server list worker stopped unexpectedly."))
}

fn summary(row: MediaServerRecord) -> MediaServerSummary {
    let token_present = media_server_token_present(&row.id);
    MediaServerSummary {
        id: row.id,
        kind: row.kind,
        name: row.name,
        base_url: row.base_url,
        user_id: row.user_id,
        user_name: row.user_name,
        version: row.server_version,
        created_at: row.created_at,
        last_seen_at: row.last_seen_at,
        token_present,
    }
}

#[tauri::command]
pub async fn media_server_list(state: State<'_, AppState>) -> AppResult<Vec<MediaServerSummary>> {
    list_summaries(&state).await
}

#[tauri::command]
pub async fn media_server_add(
    input: MediaServerAddInput,
    state: State<'_, AppState>,
) -> AppResult<MediaServerSummary> {
    let username = input.username.trim();
    if username.is_empty() {
        return Err(AppError::media_server_invalid(
            "Enter the Jellyfin username.",
        ));
    }
    if username.len() > 256 {
        return Err(AppError::media_server_invalid(
            "That Jellyfin username is too long.",
        ));
    }
    if input.password.is_empty() {
        return Err(AppError::media_server_invalid(
            "Enter the Jellyfin password.",
        ));
    }
    if input.password.len() > 4096 {
        return Err(AppError::media_server_invalid(
            "That Jellyfin password is too long.",
        ));
    }

    let normalized = normalize_server_url(&input.base_url, input.allow_private_network)?;
    let client =
        crate::jellyfin::client::JellyfinClient::new(normalized.url.clone(), state.version)?;
    let public = client.public_info().await?;
    let session = client.authenticate(username, &input.password).await?;
    let token = session.token().to_string();
    let user_id = session.user_id.clone();
    let user_name = session.user_name.clone();

    let duplicate = state
        .db
        .run({
            let base_url = normalized.display.clone();
            let user_id = user_id.clone();
            move |conn| media::find_server(conn, &base_url, &user_id)
        })
        .await?;
    if let Some(existing) = duplicate {
        return Err(AppError::media_server_invalid(format!(
            "That Jellyfin account is already connected as {existing}."
        )));
    }

    let id = new_server_id(&normalized.display, &user_id);
    let name = input
        .name
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| public.server_name.clone());
    let name = if name.is_empty() {
        "Jellyfin".to_string()
    } else {
        name
    };
    let now = crate::db::now_secs();
    let record = MediaServerRecord {
        id: id.clone(),
        kind: "jellyfin".to_string(),
        name: name.clone(),
        base_url: normalized.display.clone(),
        user_id: user_id.clone(),
        user_name: Some(user_name.clone()),
        server_version: Some(public.version.clone()).filter(|value| !value.is_empty()),
        created_at: now,
        last_seen_at: Some(now),
    };

    let token_for_keyring = token.clone();
    let keyring_id = id.clone();
    tokio::task::spawn_blocking(move || write_media_server_token(&keyring_id, &token_for_keyring))
        .await
        .map_err(|_| AppError::keyring_unavailable())??;

    let inserted = state
        .db
        .run({
            let record = record.clone();
            move |conn| media::insert_server(conn, &record)
        })
        .await;
    if let Err(error) = inserted {
        let keyring_id = id.clone();
        let _ = tokio::task::spawn_blocking(move || delete_media_server_token(&keyring_id)).await;
        return Err(error);
    }

    state.jellyfin.invalidate(&id);

    tracing::info!(
        server_id = %id,
        host = %host_label(&normalized.display),
        private_network = normalized.is_private,
        insecure_http = normalized.insecure_http,
        "Jellyfin server connected"
    );

    Ok(MediaServerSummary {
        id,
        kind: record.kind,
        name: record.name,
        base_url: record.base_url,
        user_id: record.user_id,
        user_name: record.user_name,
        version: record.server_version,
        created_at: record.created_at,
        last_seen_at: record.last_seen_at,
        token_present: true,
    })
}

#[tauri::command]
pub async fn media_server_test(
    server_id: String,
    state: State<'_, AppState>,
) -> AppResult<MediaServerHealth> {
    let row = state
        .db
        .run({
            let id = server_id.clone();
            move |conn| media::get_server(conn, &id)
        })
        .await?
        .ok_or_else(|| AppError::not_found("That Jellyfin server is not connected."))?;

    let token = read_token(&server_id).await?;
    let health = state
        .jellyfin
        .test_connection(&row, &token, state.version)
        .await?;
    state
        .db
        .run({
            let id = row.id.clone();
            let version = health.version.clone();
            let checked_at = health.checked_at;
            move |conn| media::update_health(conn, &id, None, Some(&version), checked_at)
        })
        .await?;
    state.jellyfin.invalidate(&server_id);

    Ok(MediaServerHealth {
        server_id,
        ok: true,
        server_name: health.server_name,
        version: health.version,
        user_name: health.user_name,
        checked_at: health.checked_at,
        message: "Jellyfin accepted the stored access token.".to_string(),
    })
}

#[tauri::command]
pub async fn media_server_remove(server_id: String, state: State<'_, AppState>) -> AppResult<()> {
    let exists = state
        .db
        .run({
            let id = server_id.clone();
            move |conn| media::get_server(conn, &id)
        })
        .await?
        .is_some();
    if !exists {
        return Err(AppError::not_found(
            "That Jellyfin server is not connected.",
        ));
    }

    let keyring_id = server_id.clone();
    tokio::task::spawn_blocking(move || delete_media_server_token(&keyring_id))
        .await
        .map_err(|_| AppError::keyring_unavailable())??;

    state
        .db
        .run({
            let id = server_id.clone();
            move |conn| media::delete_server(conn, &id)
        })
        .await?;
    state.proxy.shutdown(&server_id);
    state.jellyfin.invalidate(&server_id);
    tracing::info!(%server_id, "Jellyfin server removed");
    Ok(())
}

#[tauri::command]
pub async fn media_server_browse(
    input: MediaServerBrowseInput,
    state: State<'_, AppState>,
) -> AppResult<MediaItemPage> {
    if input.server_id.trim().is_empty() {
        return Err(AppError::media_server_invalid(
            "Choose a Jellyfin server first.",
        ));
    }
    let row = state
        .db
        .run({
            let id = input.server_id.clone();
            move |conn| media::get_server(conn, &id)
        })
        .await?
        .ok_or_else(|| AppError::not_found("That Jellyfin server is not connected."))?;

    let token = read_token(&row.id).await?;
    let mut page = state
        .jellyfin
        .browse(&row, &token, &input, state.version)
        .await?;

    let cached = page_items(&page);
    let server_id = row.id.clone();
    let fetched_at = page.fetched_at;
    state
        .db
        .run(move |conn| {
            media::upsert_items(conn, &server_id, &cached, fetched_at)?;
            media::update_health(conn, &server_id, None, None, fetched_at)
        })
        .await?;

    // Direct URLs are stored first; the response carries proxy URLs so an
    // authenticated image loads without a token in its query string.
    match (
        url::Url::parse(&row.base_url),
        state.proxy.ensure(&row.id, &row.base_url, &token).await,
    ) {
        (Ok(base), Ok(proxy_base)) => rewrite_page_image_urls(&mut page, &base, &proxy_base),
        (Err(_), _) => {}
        (_, Err(error)) => {
            tracing::warn!(code = error.code.as_str(), "media image proxy unavailable");
        }
    }

    Ok(page)
}

#[tauri::command]
pub async fn media_playback_plan(
    server_id: String,
    item_id: String,
    state: State<'_, AppState>,
) -> AppResult<PlaybackPlan> {
    let item_id = item_id.trim();
    if item_id.is_empty() || item_id.len() > 200 {
        return Err(AppError::media_playback_rejected(
            "Choose a Jellyfin item to play.",
        ));
    }
    let row = connected_server(&state, &server_id).await?;
    let item_id = crate::domain::parse_media_item_id(&row.id, item_id).to_string();
    let token = read_token(&row.id).await?;
    let proxy_base = state.proxy.ensure(&row.id, &row.base_url, &token).await?;
    let local = load_playback(&state, &row.id, &item_id).await?;
    let default_quality = state
        .db
        .run(|conn| crate::db::settings::load(conn))
        .await?
        .default_quality;
    state
        .jellyfin
        .playback_plan(
            &row,
            &token,
            &item_id,
            &proxy_base,
            local.as_ref(),
            &default_quality,
            state.version,
        )
        .await
}

#[tauri::command]
pub async fn media_progress_set(
    input: MediaProgressInput,
    state: State<'_, AppState>,
) -> AppResult<MediaProgressResult> {
    let event = match input.event.trim() {
        "playing" => PlaybackReportEvent::Playing,
        "progress" => PlaybackReportEvent::Progress,
        "stopped" => PlaybackReportEvent::Stopped,
        _ => {
            return Err(AppError::media_playback_rejected(
                "The playback event must be playing, progress or stopped.",
            ))
        }
    };
    let row = connected_server(&state, &input.server_id).await?;
    let item_id = crate::domain::parse_media_item_id(&row.id, input.item_id.trim()).to_string();
    if item_id.is_empty() || item_id.len() > 128 {
        return Err(AppError::media_playback_rejected(
            "The Jellyfin item id is not valid.",
        ));
    }
    let duration_sec = input.duration_sec.clamp(0, 100 * 60 * 60);
    let position_sec = if duration_sec > 0 {
        input.position_sec.clamp(0, duration_sec)
    } else {
        input.position_sec.clamp(0, 100 * 60 * 60)
    };
    let played = input.played.unwrap_or(false)
        || (duration_sec > 0
            && position_sec.saturating_mul(100) >= duration_sec.saturating_mul(90));
    let now = crate::db::now_secs();
    let record = MediaPlaybackRecord {
        server_id: row.id.clone(),
        item_id: item_id.clone(),
        position_sec,
        duration_sec,
        played,
        play_session_id: input.play_session_id.clone(),
        updated_at: now,
    };
    state
        .db
        .run({
            let record = record.clone();
            move |conn| media::save_playback(conn, &record)
        })
        .await?;

    let token = read_token(&row.id).await?;
    let report = PlaybackReport {
        item_id: &item_id,
        media_source_id: input.media_source_id.as_deref(),
        play_session_id: input.play_session_id.as_deref(),
        position_sec,
        paused: input.paused && event != PlaybackReportEvent::Stopped,
    };
    let reported = match state
        .jellyfin
        .report_progress(&row, &token, event, &report, state.version)
        .await
    {
        Ok(()) => true,
        Err(error) => {
            tracing::warn!(
                code = error.code.as_str(),
                event = event.as_str(),
                "Jellyfin progress report failed"
            );
            false
        }
    };

    Ok(MediaProgressResult {
        server_id: row.id,
        item_id,
        position_sec,
        duration_sec,
        played,
        reported,
        message: if reported {
            None
        } else {
            Some(
                "Playback continues; Jellyfin did not acknowledge the last progress report."
                    .to_string(),
            )
        },
    })
}

#[tauri::command]
pub async fn media_playback_open(
    server_id: String,
    item_id: String,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> AppResult<PlaybackSourceLink> {
    let row = connected_server(&state, &server_id).await?;
    let item_id = crate::domain::parse_media_item_id(&row.id, item_id.trim());
    let url = jellyfin_web_url(&row.base_url, item_id)?;
    let display_host = url::Url::parse(&url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_string))
        .unwrap_or_else(|| "jellyfin".to_string());
    app.opener()
        .open_url(url.clone(), None::<&str>)
        .map_err(|_| AppError::opener_error("Your default browser could not be opened."))?;
    tracing::info!(server_id = %row.id, "opened the Jellyfin web item page");
    Ok(PlaybackSourceLink { url, display_host })
}

async fn connected_server(state: &AppState, server_id: &str) -> AppResult<MediaServerRecord> {
    let id = server_id.trim();
    if id.is_empty() {
        return Err(AppError::media_playback_rejected(
            "Choose a connected Jellyfin server first.",
        ));
    }
    let row = state
        .db
        .run({
            let id = id.to_string();
            move |conn| media::get_server(conn, &id)
        })
        .await?
        .ok_or_else(|| AppError::not_found("That Jellyfin server is not connected."))?;
    if row.kind != "jellyfin" {
        return Err(AppError::media_playback_rejected(
            "Only a Jellyfin library can play in this player.",
        ));
    }
    Ok(row)
}

async fn load_playback(
    state: &AppState,
    server_id: &str,
    item_id: &str,
) -> AppResult<Option<MediaPlaybackRecord>> {
    state
        .db
        .run({
            let server_id = server_id.to_string();
            let item_id = item_id.to_string();
            move |conn| media::get_playback(conn, &server_id, &item_id)
        })
        .await
}

async fn read_token(server_id: &str) -> AppResult<String> {
    let id = server_id.to_string();
    let token = tokio::task::spawn_blocking(move || read_media_server_token(&id))
        .await
        .map_err(|_| AppError::keyring_unavailable())??;
    token.ok_or_else(|| {
        AppError::media_server_auth("No Jellyfin access token is stored. Connect the server again.")
    })
}

fn new_server_id(base_url: &str, user_id: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_nanos())
        .unwrap_or_default();
    let seq = SERVER_SEQ.fetch_add(1, Ordering::Relaxed);
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in format!("{base_url}|{user_id}|{nanos}|{seq}").bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("jf_{hash:016x}")
}

fn host_label(base_url: &str) -> String {
    url::Url::parse(base_url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_string))
        .unwrap_or_else(|| "unknown-host".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_ids_are_text_and_unique() {
        let first = new_server_id("http://192.168.1.2:8096", "user");
        let second = new_server_id("http://192.168.1.2:8096", "user");
        assert!(first.starts_with("jf_"));
        assert_ne!(first, second);
    }

    #[test]
    fn host_label_never_contains_userinfo() {
        assert_eq!(
            host_label("http://192.168.1.2:8096/jellyfin"),
            "192.168.1.2"
        );
        assert_eq!(host_label("not a url"), "unknown-host");
    }
}
