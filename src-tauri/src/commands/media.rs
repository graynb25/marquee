use std::sync::Arc;
use std::time::Duration;

use tauri::State;
use tauri_plugin_opener::OpenerExt;

use crate::db::media::{self, MediaPlaybackRecord, MediaServerRecord};
use crate::db::Db;
use crate::domain::{
    media_server_display_name, new_media_server_id, summary_from_row, JellyfinQuickConnectPoll,
    JellyfinQuickConnectStart, JellyfinQuickConnectStartInput, MediaItemPage, MediaProgressInput,
    MediaProgressResult, MediaServerAddInput, MediaServerBrowseInput, MediaServerHealth,
    MediaServerSummary,
};
use crate::error::{AppError, AppResult};
use crate::jellyfin::client::{JellyfinClient, PlaybackReport, PlaybackReportEvent, PublicInfo};
use crate::jellyfin::service::{
    complete_jellyfin_sign_in, jellyfin_transcode_session_ids, jellyfin_web_url, page_items,
    rewrite_page_image_urls, JellyfinSessionStore, JellyfinSignInContext,
};
use crate::jellyfin::url::normalize_server_url;
use crate::player::{PlaybackPlan, PlaybackSourceLink};
use crate::plex::auth::{best_connection, first_owned_server, PlexAuthClient, PlexPinStart};
use crate::plex::client::{plex_web_url, safe_burn_in_stream_id, PlexClient};
use crate::plex::service::{
    rewrite_page_image_urls as rewrite_plex_image_urls, PlexPlaybackOptions,
};
use crate::plex::url::{normalize_plex_url, validate_plex_token};
use crate::security::keyring::{
    delete_media_server_token, read_media_server_token, write_media_server_token,
};
use crate::state::AppState;

pub async fn list_summaries(state: &AppState) -> AppResult<Vec<MediaServerSummary>> {
    let rows = state.db.run(|conn| media::list_servers(conn)).await?;
    tokio::task::spawn_blocking(move || rows.into_iter().map(summary_from_row).collect())
        .await
        .map_err(|_| AppError::internal("The media server list worker stopped unexpectedly."))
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
    match server_kind(input.kind.as_deref())? {
        "jellyfin" => add_jellyfin(input, &state).await,
        "plex" => add_plex(input, &state).await,
        _ => Err(AppError::media_server_invalid(
            "Media server kind must be jellyfin or plex.",
        )),
    }
}

#[derive(Clone)]
struct AppJellyfinSessionStore {
    db: Db,
}

impl AppJellyfinSessionStore {
    fn new(db: Db) -> Self {
        Self { db }
    }
}

impl JellyfinSessionStore for AppJellyfinSessionStore {
    fn find_server(&self, base_url: &str, user_id: &str) -> AppResult<Option<String>> {
        self.db
            .with_conn(|conn| media::find_server(conn, base_url, user_id))
    }

    fn write_token(&self, server_id: &str, token: &str) -> AppResult<()> {
        write_media_server_token("jellyfin", server_id, token)
    }

    fn delete_token(&self, server_id: &str) -> AppResult<()> {
        delete_media_server_token("jellyfin", server_id)
    }

    fn insert_server(&self, record: &MediaServerRecord) -> AppResult<()> {
        self.db.with_conn(|conn| media::insert_server(conn, record))
    }
}

#[tauri::command]
pub async fn jellyfin_quick_connect_start(
    input: JellyfinQuickConnectStartInput,
    state: State<'_, AppState>,
) -> AppResult<JellyfinQuickConnectStart> {
    let normalized = normalize_server_url(&input.base_url, input.allow_private_network)?;
    let client = JellyfinClient::new(normalized.url.clone(), state.version)?;
    let public = client.public_info().await?;
    let initiate = client.quick_connect_initiate().await?;
    state
        .jellyfin
        .start_quick_connect(&normalized, &public, initiate)
}

#[tauri::command]
pub async fn jellyfin_quick_connect_poll(
    handle: String,
    state: State<'_, AppState>,
) -> AppResult<JellyfinQuickConnectPoll> {
    let store: Arc<dyn JellyfinSessionStore> =
        Arc::new(AppJellyfinSessionStore::new(state.db.clone()));
    let outcome = state
        .jellyfin
        .poll_quick_connect(&handle, state.version, store)
        .await?;
    if let JellyfinQuickConnectPoll::Approved { server } = &outcome {
        state.jellyfin.invalidate(&server.id);
        state.plex.invalidate(&server.id);
    }
    Ok(outcome)
}

#[tauri::command]
pub async fn jellyfin_quick_connect_cancel(
    handle: String,
    state: State<'_, AppState>,
) -> AppResult<()> {
    state
        .jellyfin
        .cancel_quick_connect(&handle, state.version)
        .await
}

#[tauri::command]
pub async fn plex_pin_start(state: State<'_, AppState>) -> AppResult<PlexPinStart> {
    PlexAuthClient::new(state.version)?.start_pin().await
}

#[tauri::command]
pub async fn plex_pin_complete(
    pin_id: String,
    allow_private_network: bool,
    state: State<'_, AppState>,
) -> AppResult<MediaServerSummary> {
    let pin = pin_id.trim();
    if pin.is_empty() || pin.len() > 32 || !pin.chars().all(|character| character.is_ascii_digit())
    {
        return Err(AppError::media_server_auth(
            "The Plex sign-in code is not valid.",
        ));
    }
    let auth = PlexAuthClient::new(state.version)?;
    let token = auth.wait_for_pin(pin, Duration::from_secs(300)).await?;
    let servers = auth.resources(&token).await?;
    let server = first_owned_server(&servers)?;
    let connection = best_connection(server, allow_private_network)?;
    let input = MediaServerAddInput {
        base_url: connection.uri.clone(),
        kind: Some("plex".to_string()),
        username: String::new(),
        password: String::new(),
        token: Some(server.access_token.clone()),
        name: Some(server.name.clone()),
        allow_private_network,
    };
    add_plex(input, &state).await
}

#[tauri::command]
pub async fn plex_open_link(app: tauri::AppHandle) -> AppResult<()> {
    app.opener()
        .open_url("https://plex.tv/link", None::<&str>)
        .map_err(|_| AppError::opener_error("Your default browser could not be opened."))?;
    Ok(())
}

async fn add_jellyfin(
    input: MediaServerAddInput,
    state: &AppState,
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
    let client = JellyfinClient::new(normalized.url.clone(), state.version)?;
    let public: PublicInfo = client.public_info().await?;
    let session = client.authenticate(username, &input.password).await?;

    // The same keyring write and server row are used by Quick Connect approval.
    let base_url = normalized.display.clone();
    let server_name = public.server_name.clone();
    let version = public.version.clone();
    let requested_name = input.name.clone();
    let host = host_label(&base_url);
    let private_network = normalized.is_private;
    let insecure_http = normalized.insecure_http;
    let store: Arc<dyn JellyfinSessionStore> =
        Arc::new(AppJellyfinSessionStore::new(state.db.clone()));
    let summary = tokio::task::spawn_blocking(move || {
        complete_jellyfin_sign_in(
            store.as_ref(),
            session,
            JellyfinSignInContext {
                base_url: &base_url,
                server_name: &server_name,
                version: &version,
                requested_name: requested_name.as_deref(),
            },
        )
    })
    .await
    .map_err(|_| AppError::internal("The Jellyfin sign-in worker stopped unexpectedly."))??;

    state.jellyfin.invalidate(&summary.id);
    state.plex.invalidate(&summary.id);
    tracing::info!(
        server_id = %summary.id,
        host = %host,
        private_network = private_network,
        insecure_http = insecure_http,
        "Jellyfin server connected"
    );

    Ok(summary)
}

async fn add_plex(input: MediaServerAddInput, state: &AppState) -> AppResult<MediaServerSummary> {
    let token = validate_plex_token(input.token.as_deref().unwrap_or_default())?;
    let normalized = normalize_plex_url(&input.base_url, input.allow_private_network)?;
    let client = PlexClient::new(normalized.url.clone(), state.version)?;
    let info = client.server_info(&token).await?;
    let sections = client.sections(&token).await?;
    let movie_libraries = sections
        .iter()
        .filter(|section| section.section_type == "movie")
        .count() as i64;
    let show_libraries = sections
        .iter()
        .filter(|section| section.section_type == "show")
        .count() as i64;

    let duplicate = state
        .db
        .run({
            let base_url = normalized.display.clone();
            let user_id = info.machine_id.clone();
            move |conn| media::find_server(conn, &base_url, &user_id)
        })
        .await?;
    if let Some(existing) = duplicate {
        return Err(AppError::media_server_invalid(format!(
            "That Plex server is already connected as {existing}."
        )));
    }

    let id = new_media_server_id("plex", &normalized.display, &info.machine_id);
    let name = media_server_display_name(input.name.as_deref(), &info.name, "Plex");
    let now = crate::db::now_secs();
    let record = MediaServerRecord {
        id: id.clone(),
        kind: "plex".to_string(),
        name,
        base_url: normalized.display.clone(),
        user_id: info.machine_id,
        user_name: None,
        server_version: Some(info.version.clone()).filter(|value| !value.is_empty()),
        movie_libraries: Some(movie_libraries),
        show_libraries: Some(show_libraries),
        created_at: now,
        last_seen_at: Some(now),
    };

    store_server(state, &record, "plex", &token).await?;

    tracing::info!(
        server_id = %id,
        host = %host_label(&normalized.display),
        private_network = normalized.is_private,
        insecure_http = normalized.insecure_http,
        "Plex server connected"
    );

    Ok(summary_from_row(record))
}

async fn store_server(
    state: &AppState,
    record: &MediaServerRecord,
    kind: &str,
    token: &str,
) -> AppResult<()> {
    let keyring_kind = kind.to_string();
    let keyring_id = record.id.clone();
    let token = token.to_string();
    tokio::task::spawn_blocking(move || {
        write_media_server_token(&keyring_kind, &keyring_id, &token)
    })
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
        let keyring_kind = kind.to_string();
        let keyring_id = record.id.clone();
        let _ = tokio::task::spawn_blocking(move || {
            delete_media_server_token(&keyring_kind, &keyring_id)
        })
        .await;
        return Err(error);
    }
    state.jellyfin.invalidate(&record.id);
    state.plex.invalidate(&record.id);
    Ok(())
}

fn server_kind(value: Option<&str>) -> AppResult<&'static str> {
    match value
        .unwrap_or("jellyfin")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "" | "jellyfin" => Ok("jellyfin"),
        "plex" => Ok("plex"),
        _ => Err(AppError::media_server_invalid(
            "Media server kind must be jellyfin or plex.",
        )),
    }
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
        .ok_or_else(|| AppError::not_found("That media server is not connected."))?;

    match row.kind.as_str() {
        "jellyfin" => test_jellyfin(row, &state).await,
        "plex" => test_plex(row, &state).await,
        _ => Err(AppError::media_server_invalid(
            "That media server kind is not supported.",
        )),
    }
}

async fn test_jellyfin(row: MediaServerRecord, state: &AppState) -> AppResult<MediaServerHealth> {
    let token = read_token(&row.kind, &row.id).await?;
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
            move |conn| {
                media::update_health(conn, &id, None, Some(&version), None, None, checked_at)
            }
        })
        .await?;
    state.jellyfin.invalidate(&row.id);

    Ok(MediaServerHealth {
        server_id: row.id,
        kind: row.kind,
        ok: true,
        server_name: health.server_name,
        version: health.version,
        user_name: health.user_name,
        movie_libraries: None,
        show_libraries: None,
        checked_at: health.checked_at,
        message: "Jellyfin accepted the stored access token.".to_string(),
    })
}

async fn test_plex(row: MediaServerRecord, state: &AppState) -> AppResult<MediaServerHealth> {
    let token = read_token(&row.kind, &row.id).await?;
    let health = state
        .plex
        .test_connection(&row, &token, state.version)
        .await?;
    state
        .db
        .run({
            let id = row.id.clone();
            let version = health.version.clone();
            let checked_at = health.checked_at;
            let movie_libraries = health.movie_libraries;
            let show_libraries = health.show_libraries;
            move |conn| {
                media::update_health(
                    conn,
                    &id,
                    None,
                    Some(&version),
                    Some(movie_libraries),
                    Some(show_libraries),
                    checked_at,
                )
            }
        })
        .await?;
    state.plex.invalidate(&row.id);

    Ok(MediaServerHealth {
        server_id: row.id,
        kind: row.kind,
        ok: true,
        server_name: health.server_name,
        version: health.version,
        user_name: String::new(),
        movie_libraries: Some(health.movie_libraries),
        show_libraries: Some(health.show_libraries),
        checked_at: health.checked_at,
        message: format!(
            "Plex accepted the stored token. {} and {}.",
            library_label(health.movie_libraries, "movie library", "movie libraries"),
            library_label(health.show_libraries, "show library", "show libraries")
        ),
    })
}

fn library_label(count: i64, singular: &str, plural: &str) -> String {
    if count == 1 {
        format!("1 {singular}")
    } else {
        format!("{count} {plural}")
    }
}

#[tauri::command]
pub async fn media_server_remove(server_id: String, state: State<'_, AppState>) -> AppResult<()> {
    let row = state
        .db
        .run({
            let id = server_id.clone();
            move |conn| media::get_server(conn, &id)
        })
        .await?
        .ok_or_else(|| AppError::not_found("That media server is not connected."))?;

    let keyring_kind = row.kind.clone();
    let keyring_id = server_id.clone();
    tokio::task::spawn_blocking(move || delete_media_server_token(&keyring_kind, &keyring_id))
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
    state.plex.invalidate(&server_id);
    tracing::info!(%server_id, kind = %row.kind, "media server removed");
    Ok(())
}

#[tauri::command]
pub async fn media_server_browse(
    input: MediaServerBrowseInput,
    state: State<'_, AppState>,
) -> AppResult<MediaItemPage> {
    if input.server_id.trim().is_empty() {
        return Err(AppError::media_server_invalid(
            "Choose a media server first.",
        ));
    }
    let row = state
        .db
        .run({
            let id = input.server_id.clone();
            move |conn| media::get_server(conn, &id)
        })
        .await?
        .ok_or_else(|| AppError::not_found("That media server is not connected."))?;

    let token = read_token(&row.kind, &row.id).await?;
    let mut page = match row.kind.as_str() {
        "jellyfin" => {
            state
                .jellyfin
                .browse(&row, &token, &input, state.version)
                .await?
        }
        "plex" => {
            state
                .plex
                .browse(&row, &token, &input, state.version)
                .await?
        }
        _ => {
            return Err(AppError::media_server_invalid(
                "That media server kind is not supported.",
            ))
        }
    };

    let (movie_libraries, show_libraries) = if row.kind == "plex" && input.parent_id.is_none() {
        (
            Some(
                page.items
                    .iter()
                    .filter(|item| item.library_type.as_deref() == Some("movie"))
                    .count() as i64,
            ),
            Some(
                page.items
                    .iter()
                    .filter(|item| item.library_type.as_deref() == Some("show"))
                    .count() as i64,
            ),
        )
    } else {
        (None, None)
    };
    let cached = page_items(&page);
    let server_id = row.id.clone();
    let fetched_at = page.fetched_at;
    let kind = row.kind.clone();
    state
        .db
        .run(move |conn| {
            media::upsert_items(conn, &server_id, &cached, fetched_at)?;
            media::update_health(
                conn,
                &server_id,
                None,
                None,
                movie_libraries,
                show_libraries,
                fetched_at,
            )
        })
        .await?;

    // Direct URLs are stored first; the response carries proxy URLs so an
    // authenticated image loads without a token in its query string.
    match (
        url::Url::parse(&row.base_url),
        state
            .proxy
            .ensure(&row.id, &row.base_url, &token, &kind)
            .await,
    ) {
        (Ok(base), Ok(proxy_base)) => {
            if kind == "plex" {
                rewrite_plex_image_urls(&mut page, &base, &proxy_base);
            } else {
                rewrite_page_image_urls(&mut page, &base, &proxy_base);
            }
        }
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
    subtitle_stream_id: Option<String>,
    start_position_sec: Option<i64>,
    state: State<'_, AppState>,
) -> AppResult<PlaybackPlan> {
    let item_id = item_id.trim();
    if item_id.is_empty() || item_id.len() > 200 {
        return Err(AppError::media_playback_rejected(
            "Choose a media server item to play.",
        ));
    }
    let row = connected_server(&state, &server_id).await?;
    let item_id = crate::domain::parse_media_item_id(&row.id, item_id).to_string();
    let (subtitle_stream_id, start_position_sec) =
        validate_playback_options(&row.kind, subtitle_stream_id.as_deref(), start_position_sec)?;
    let options = PlexPlaybackOptions {
        burn_in_stream_id: subtitle_stream_id.as_deref(),
        start_position_sec,
    };
    let token = read_token(&row.kind, &row.id).await?;
    let proxy_base = state
        .proxy
        .ensure(&row.id, &row.base_url, &token, &row.kind)
        .await?;
    let local = load_playback(&state, &row.id, &item_id).await?;
    let default_quality = state
        .db
        .run(|conn| crate::db::settings::load(conn))
        .await?
        .default_quality;
    match row.kind.as_str() {
        "jellyfin" => {
            let plan = state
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
                .await?;
            if plan.kind == crate::player::PlaybackKind::Hls {
                let session_id = plan.play_session_id.as_deref().ok_or_else(|| {
                    AppError::jellyfin_transcode_required(
                        "The Jellyfin transcode plan has no session id. Open the item in Jellyfin instead.",
                        plan.source_page.clone(),
                    )
                })?;
                let proxied_item_id = plan.item_id.as_deref().unwrap_or(&item_id);
                let session_ids = jellyfin_transcode_session_ids(session_id);
                if let Err(error) =
                    state
                        .proxy
                        .register_jellyfin_transcodes(&row.id, &session_ids, proxied_item_id)
                {
                    tracing::warn!(
                        code = error.code.as_str(),
                        "Jellyfin transcode proxy session was not registered"
                    );
                    let client = JellyfinClient::new(
                        url::Url::parse(&row.base_url).map_err(|_| {
                            AppError::media_server_invalid(
                                "The stored Jellyfin address is invalid.",
                            )
                        })?,
                        state.version,
                    )?;
                    for id in &session_ids {
                        let _ = client
                            .stop_transcode(&token, crate::jellyfin::client::DEVICE_ID, id)
                            .await;
                    }
                    return Err(AppError::jellyfin_transcode_required(
                        "The local Jellyfin transcode proxy could not start. Open the item in Jellyfin instead.",
                        plan.source_page,
                    ));
                }
            }
            Ok(plan)
        }
        "plex" => {
            let plan = state
                .plex
                .playback_plan(
                    &row,
                    &token,
                    &item_id,
                    &proxy_base,
                    local.as_ref(),
                    &default_quality,
                    state.version,
                    options,
                )
                .await?;
            if plan.kind == crate::player::PlaybackKind::Hls {
                let session_id = plan.play_session_id.as_deref().ok_or_else(|| {
                    AppError::plex_transcode_failed(
                        "The Plex transcode plan has no session id. Open the item in Plex instead.",
                        plan.source_page.clone(),
                    )
                })?;
                if let Err(error) = state.proxy.register_plex_transcode(&row.id, session_id) {
                    tracing::warn!(
                        code = error.code.as_str(),
                        "Plex transcode proxy session was not registered"
                    );
                    let _ = state
                        .plex
                        .stop_transcode(&row, &token, session_id, state.version)
                        .await;
                    return Err(AppError::plex_transcode_failed(
                        "The local Plex transcode proxy could not start. Open the item in Plex instead.",
                        plan.source_page,
                    ));
                }
            }
            Ok(plan)
        }
        _ => Err(AppError::media_playback_rejected(
            "Only a Jellyfin or Plex library can play in this player.",
        )),
    }
}

/// Optional plan overrides are Plex-only. The subtitle stream id must be a
/// numeric Plex stream id and the start position is bounded like progress.
fn validate_playback_options(
    kind: &str,
    subtitle_stream_id: Option<&str>,
    start_position_sec: Option<i64>,
) -> AppResult<(Option<String>, Option<i64>)> {
    let subtitle_stream_id = subtitle_stream_id
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if kind != "plex" && (subtitle_stream_id.is_some() || start_position_sec.is_some()) {
        return Err(AppError::media_playback_rejected(
            "Playback replanning is only available for Plex.",
        ));
    }
    if let Some(stream_id) = subtitle_stream_id {
        if !safe_burn_in_stream_id(stream_id) {
            return Err(AppError::media_playback_rejected(
                "The Plex subtitle stream id is not valid.",
            ));
        }
    }
    Ok((
        subtitle_stream_id.map(str::to_string),
        start_position_sec.map(|position| position.clamp(0, 100 * 60 * 60)),
    ))
}

#[tauri::command]
pub async fn media_transcode_stop(
    server_id: String,
    session_id: String,
    state: State<'_, AppState>,
) -> AppResult<()> {
    let row = connected_server(&state, &server_id).await?;
    let session_id = session_id.trim();
    if session_id.is_empty()
        || session_id.len() > 128
        || !session_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
    {
        return Err(AppError::media_playback_rejected(
            "The transcode session id is not valid.",
        ));
    }
    let token = read_token(&row.kind, &row.id).await?;
    let result = match row.kind.as_str() {
        "jellyfin" => {
            let outcome = JellyfinClient::new(
                url::Url::parse(&row.base_url).map_err(|_| {
                    AppError::media_server_invalid("The stored Jellyfin address is invalid.")
                })?,
                state.version,
            )?
            .stop_transcode(&token, crate::jellyfin::client::DEVICE_ID, session_id)
            .await;
            state
                .proxy
                .clear_jellyfin_transcode_session(&row.id, session_id);
            outcome
        }
        "plex" => {
            if !crate::plex::client::safe_transcode_session(session_id) {
                return Err(AppError::media_playback_rejected(
                    "The Plex transcode session id is not valid.",
                ));
            }
            let outcome = state
                .plex
                .stop_transcode(&row, &token, session_id, state.version)
                .await;
            state.proxy.clear_plex_transcode(&row.id);
            outcome
        }
        _ => {
            return Err(AppError::media_playback_rejected(
                "Only a Jellyfin or Plex transcode can be stopped.",
            ))
        }
    };
    result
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
            "The media server item id is not valid.",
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

    let token = read_token(&row.kind, &row.id).await?;
    // The proxy holds the live Jellyfin HLS session. Direct play reports keep
    // the direct-play method, and the WebView cannot set this flag.
    let transcode = input
        .play_session_id
        .as_deref()
        .is_some_and(|session| state.proxy.jellyfin_transcode_has_session(&row.id, session));
    let report = PlaybackReport {
        item_id: &item_id,
        media_source_id: input.media_source_id.as_deref(),
        play_session_id: input.play_session_id.as_deref(),
        position_sec,
        paused: input.paused && event != PlaybackReportEvent::Stopped,
        transcode,
    };
    let result = match row.kind.as_str() {
        "jellyfin" => {
            state
                .jellyfin
                .report_progress(&row, &token, event, &report, transcode, state.version)
                .await
        }
        "plex" => {
            state
                .plex
                .report_progress(
                    &row,
                    &token,
                    event,
                    &item_id,
                    position_sec,
                    duration_sec,
                    played,
                    input.paused && event != PlaybackReportEvent::Stopped,
                    state.version,
                )
                .await
        }
        _ => Err(AppError::media_playback_rejected(
            "Only a Jellyfin or Plex library can report progress.",
        )),
    };
    let reported = match result {
        Ok(()) => true,
        Err(error) => {
            tracing::warn!(
                code = error.code.as_str(),
                event = event.as_str(),
                server_kind = %row.kind,
                "media server progress report failed"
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
                "Playback continues; the media server did not acknowledge the last progress report."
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
    let url = match row.kind.as_str() {
        "plex" => plex_web_url(&row.base_url, &row.user_id, item_id)?,
        _ => jellyfin_web_url(&row.base_url, item_id)?,
    };
    let display_host = url::Url::parse(&url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_string))
        .unwrap_or_else(|| row.kind.clone());
    app.opener()
        .open_url(url.clone(), None::<&str>)
        .map_err(|_| AppError::opener_error("Your default browser could not be opened."))?;
    tracing::info!(server_id = %row.id, kind = %row.kind, "opened the media server web item page");
    Ok(PlaybackSourceLink { url, display_host })
}

async fn connected_server(state: &AppState, server_id: &str) -> AppResult<MediaServerRecord> {
    let id = server_id.trim();
    if id.is_empty() {
        return Err(AppError::media_playback_rejected(
            "Choose a connected media server first.",
        ));
    }
    let row = state
        .db
        .run({
            let id = id.to_string();
            move |conn| media::get_server(conn, &id)
        })
        .await?
        .ok_or_else(|| AppError::not_found("That media server is not connected."))?;
    if row.kind != "jellyfin" && row.kind != "plex" {
        return Err(AppError::media_playback_rejected(
            "Only a Jellyfin or Plex library can play in this player.",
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

async fn read_token(kind: &str, server_id: &str) -> AppResult<String> {
    let kind = kind.to_string();
    let id = server_id.to_string();
    let token = tokio::task::spawn_blocking(move || read_media_server_token(&kind, &id))
        .await
        .map_err(|_| AppError::keyring_unavailable())??;
    token.ok_or_else(|| {
        AppError::media_server_auth("No media server token is stored. Connect the server again.")
    })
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
        let first = new_media_server_id("jellyfin", "http://192.168.1.2:8096", "user");
        let second = new_media_server_id("jellyfin", "http://192.168.1.2:8096", "user");
        let plex = new_media_server_id("plex", "http://192.168.1.3:32400", "machine");
        assert!(first.starts_with("jf_"));
        assert_ne!(first, second);
        assert!(plex.starts_with("px_"));
        assert_ne!(first, plex);
    }

    #[test]
    fn host_label_never_contains_userinfo() {
        assert_eq!(
            host_label("http://192.168.1.2:8096/jellyfin"),
            "192.168.1.2"
        );
        assert_eq!(host_label("not a url"), "unknown-host");
    }

    #[test]
    fn playback_options_are_optional_and_plex_only() {
        assert_eq!(
            validate_playback_options("plex", None, None).expect("defaults"),
            (None, None)
        );
        assert_eq!(
            validate_playback_options("plex", Some(" 52 "), Some(-5)).expect("burn-in"),
            (Some("52".to_string()), Some(0))
        );
        assert_eq!(
            validate_playback_options("plex", None, Some(101 * 60 * 60))
                .expect("bounded start")
                .1,
            Some(100 * 60 * 60)
        );
        assert!(validate_playback_options("plex", Some("abc"), None).is_err());
        assert!(validate_playback_options("plex", Some("0"), None).is_err());
        assert!(validate_playback_options("jellyfin", Some("52"), None).is_err());
        assert!(validate_playback_options("jellyfin", None, Some(30)).is_err());
    }
}
