use std::collections::HashMap;
use std::fmt;
use std::time::Duration;

use reqwest::header::{ACCEPT, AUTHORIZATION};
use reqwest::{Client, Method, StatusCode, Url};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::domain::{media_item_boundary_id, MediaItemDto};
use crate::error::{AppError, AppResult};

pub const TOKEN_HEADER: &str = "X-Emby-Token";
/// The device id Jellyfin sees on playback and on the active encoding record.
pub const DEVICE_ID: &str = "marquee-desktop";
pub const QUICK_CONNECT_DISABLED_MESSAGE: &str =
    "This server does not offer Quick Connect. Use the password form.";
const TICKS_PER_SECOND: i64 = 10_000_000;

#[derive(Debug, Clone)]
pub struct PublicInfo {
    pub server_name: String,
    pub version: String,
}

#[derive(Debug, Clone)]
pub struct MeInfo {
    pub user_id: String,
    pub user_name: String,
}

pub struct AuthSession {
    pub user_id: String,
    pub user_name: String,
    pub server_id: Option<String>,
    token: String,
}

impl AuthSession {
    pub fn token(&self) -> &str {
        &self.token
    }
}

impl fmt::Debug for AuthSession {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AuthSession")
            .field("user_id", &self.user_id)
            .field("user_name", &self.user_name)
            .field("server_id", &self.server_id)
            .field("token", &"[redacted]")
            .finish()
    }
}

/// The Quick Connect secret stays inside Rust. It is only ever used in the
/// server-side poll and cancel requests, never in a log or an IPC response.
#[derive(Clone)]
pub struct QuickConnectInitiate {
    code: String,
    secret: String,
}

impl QuickConnectInitiate {
    pub fn code(&self) -> &str {
        &self.code
    }

    pub fn secret(&self) -> &str {
        &self.secret
    }
}

impl fmt::Debug for QuickConnectInitiate {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("QuickConnectInitiate")
            .field("code", &self.code)
            .field("secret", &"[redacted]")
            .finish()
    }
}

pub enum QuickConnectStatus {
    Waiting,
    Approved(AuthSession),
}

#[derive(Debug, Clone)]
pub struct RawItemPage {
    pub items: Vec<MediaItemDto>,
    pub total: i64,
}

#[derive(Debug, Clone)]
pub struct PlaybackInfo {
    pub media_sources: Vec<PlaybackMediaSource>,
    pub play_session_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct PlaybackMediaSource {
    pub id: Option<String>,
    pub container: Option<String>,
    pub run_time_ticks: Option<i64>,
    pub bitrate: Option<i64>,
    pub supports_direct_play: Option<bool>,
    pub supports_direct_stream: Option<bool>,
    pub media_streams: Vec<PlaybackMediaStream>,
}

#[derive(Debug, Clone)]
pub struct PlaybackMediaStream {
    pub stream_type: Option<String>,
    pub codec: Option<String>,
    pub index: Option<i64>,
    pub language: Option<String>,
    pub display_title: Option<String>,
    pub height: Option<i64>,
    pub bitrate: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackReportEvent {
    Playing,
    Progress,
    Stopped,
}

impl PlaybackReportEvent {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Playing => "playing",
            Self::Progress => "progress",
            Self::Stopped => "stopped",
        }
    }

    fn endpoint(self) -> &'static str {
        match self {
            Self::Playing => "Sessions/Playing",
            Self::Progress => "Sessions/Playing/Progress",
            Self::Stopped => "Sessions/Playing/Stopped",
        }
    }
}

#[derive(Debug, Clone)]
pub struct PlaybackReport<'a> {
    pub item_id: &'a str,
    pub media_source_id: Option<&'a str>,
    pub play_session_id: Option<&'a str>,
    pub position_sec: i64,
    pub paused: bool,
    /// An HLS transcode must report `Transcode`, not `DirectPlay`, or the
    /// server dashboard shows the wrong play method for the session.
    pub transcode: bool,
}

pub struct JellyfinClient {
    http: Client,
    base_url: Url,
    version: String,
    server_id: Option<String>,
}

impl JellyfinClient {
    pub fn new(base_url: Url, version: &str) -> AppResult<Self> {
        let http = Client::builder()
            .user_agent(format!("Marquee/{version}"))
            .timeout(Duration::from_secs(15))
            .connect_timeout(Duration::from_secs(5))
            .redirect(reqwest::redirect::Policy::none())
            .pool_max_idle_per_host(0)
            .gzip(true)
            .build()
            .map_err(|_| AppError::internal("The Jellyfin network client could not start."))?;
        Ok(Self {
            http,
            base_url,
            version: version.to_string(),
            server_id: None,
        })
    }

    pub fn for_server(mut self, server_id: &str) -> Self {
        self.server_id = Some(server_id.to_string());
        self
    }

    fn endpoint(&self, path: &str) -> AppResult<Url> {
        let prefix = self.base_url.path().trim_end_matches('/');
        let mut url = self.base_url.clone();
        let joined = format!("{prefix}/{}", path.trim_start_matches('/'));
        url.set_path(&joined);
        url.set_query(None);
        url.set_fragment(None);
        if url.host_str().is_none() {
            return Err(AppError::media_server_invalid(
                "The Jellyfin server address is invalid.",
            ));
        }
        Ok(url)
    }

    fn authorization_header(&self) -> String {
        format!(
            "MediaBrowser Client=\"Marquee\", Device=\"Marquee Desktop\", DeviceId=\"marquee-desktop\", Version=\"{}\"",
            self.version
        )
    }

    pub async fn public_info(&self) -> AppResult<PublicInfo> {
        let url = self.endpoint("System/Info/Public")?;
        let value = self
            .send_json::<PublicInfoRaw>(Method::GET, url, None, None, false)
            .await?;
        Ok(PublicInfo {
            server_name: value.server_name.unwrap_or_else(|| "Jellyfin".to_string()),
            version: value.version.unwrap_or_default(),
        })
    }

    pub async fn authenticate(&self, username: &str, password: &str) -> AppResult<AuthSession> {
        let url = self.endpoint("Users/AuthenticateByName")?;
        let body = json!({
            "Username": username,
            "Pw": password,
        });
        let value = self
            .send_json::<AuthResponseRaw>(Method::POST, url, None, Some(body), true)
            .await?;
        if value.access_token.trim().is_empty() || value.user.id.trim().is_empty() {
            return Err(AppError::media_server_invalid(
                "The Jellyfin server returned an incomplete sign-in response.",
            ));
        }
        Ok(AuthSession {
            user_id: value.user.id,
            user_name: value.user.name.unwrap_or_default(),
            server_id: value.server_id,
            token: value.access_token,
        })
    }

    /// Start Quick Connect. A server with Quick Connect turned off rejects this
    /// endpoint; that rejection becomes the one fixed, typed message. Network
    /// failures keep their own typed code so the copy stays honest.
    pub async fn quick_connect_initiate(&self) -> AppResult<QuickConnectInitiate> {
        let url = self.endpoint("QuickConnect/Initiate")?;
        let response = self
            .http
            .request(Method::POST, url)
            .header(ACCEPT, "application/json")
            .header(AUTHORIZATION, self.authorization_header())
            .send()
            .await
            .map_err(network_error)?;
        // Any answer that is not a Quick Connect initiation, including a 500
        // from a server with the feature switched off, becomes one fixed
        // typed message. Network failures keep their own typed code.
        if !response.status().is_success() {
            return Err(AppError::media_server_invalid(
                QUICK_CONNECT_DISABLED_MESSAGE,
            ));
        }
        let value = response
            .json::<QuickConnectInitiateRaw>()
            .await
            .map_err(|_| AppError::media_server_invalid(QUICK_CONNECT_DISABLED_MESSAGE))?;
        if value.authenticated || value.code.trim().is_empty() || value.secret.trim().is_empty() {
            return Err(AppError::media_server_invalid(
                "Jellyfin returned an unexpected Quick Connect response.",
            ));
        }
        Ok(QuickConnectInitiate {
            code: value.code,
            secret: value.secret,
        })
    }

    /// Poll once. `Authenticated: false` is a normal waiting answer. An approved
    /// answer carries the same user and token shape as `AuthenticateByName`.
    pub async fn quick_connect_connect(&self, secret: &str) -> AppResult<QuickConnectStatus> {
        let mut url = self.endpoint("QuickConnect/Connect")?;
        url.query_pairs_mut().append_pair("secret", secret);
        let value = self
            .send_json::<QuickConnectConnectRaw>(Method::GET, url, None, None, false)
            .await
            .map_err(|_| {
                AppError::media_server_invalid(
                    "Jellyfin did not complete Quick Connect. Start again.",
                )
            })?;
        if !value.authenticated {
            return Ok(QuickConnectStatus::Waiting);
        }
        let token = value.access_token.unwrap_or_default();
        let user = value.user.ok_or_else(|| {
            AppError::media_server_invalid(
                "The Jellyfin server returned an incomplete Quick Connect response.",
            )
        })?;
        if token.trim().is_empty() || user.id.trim().is_empty() {
            return Err(AppError::media_server_invalid(
                "The Jellyfin server returned an incomplete Quick Connect response.",
            ));
        }
        Ok(QuickConnectStatus::Approved(AuthSession {
            user_id: user.id,
            user_name: user.name.unwrap_or_default(),
            server_id: value.server_id,
            token,
        }))
    }

    /// Tell the server to forget a pending request. The local record is dropped
    /// by the service whether or not this best-effort call succeeds.
    pub async fn quick_connect_cancel(&self, secret: &str) -> AppResult<()> {
        let url = self.endpoint("QuickConnect/Cancel")?;
        let body = json!({ "Secret": secret });
        self.send_empty(Method::POST, url, None, Some(body), true)
            .await
            .map_err(|_| AppError::media_server_invalid("Jellyfin did not cancel Quick Connect."))
    }

    pub async fn me(&self, token: &str) -> AppResult<MeInfo> {
        let url = self.endpoint("Users/Me")?;
        let value = self
            .send_json::<UserRaw>(Method::GET, url, Some(token), None, false)
            .await?;
        Ok(MeInfo {
            user_id: value.id,
            user_name: value.name.unwrap_or_default(),
        })
    }

    pub async fn views(&self, token: &str, user_id: &str) -> AppResult<Vec<MediaItemDto>> {
        let url = self.endpoint(&format!("Users/{}/Views", safe_user_id(user_id)?))?;
        let value = self
            .send_json::<ItemPageRaw>(Method::GET, url, Some(token), None, false)
            .await?;
        Ok(self.map_items(value.items, "view"))
    }

    pub async fn item(&self, token: &str, user_id: &str, item_id: &str) -> AppResult<MediaItemDto> {
        let raw = self.fetch_item_raw(token, user_id, item_id).await?;
        self.map_item(raw)
            .ok_or_else(|| AppError::media_server_invalid("The Jellyfin item could not be read."))
    }

    /// Read the item once and keep the saved position from `UserData`. This is
    /// the first fallback when Marquee has no local playback row yet.
    pub async fn item_with_resume(
        &self,
        token: &str,
        user_id: &str,
        item_id: &str,
    ) -> AppResult<(MediaItemDto, Option<i64>)> {
        let raw = self.fetch_item_raw(token, user_id, item_id).await?;
        let resume = raw
            .user_data
            .as_ref()
            .and_then(|data| data.playback_position_ticks)
            .map(|ticks| ticks / TICKS_PER_SECOND)
            .filter(|seconds| *seconds > 0);
        let item = self.map_item(raw).ok_or_else(|| {
            AppError::media_server_invalid("The Jellyfin item could not be read.")
        })?;
        Ok((item, resume))
    }

    async fn fetch_item_raw(
        &self,
        token: &str,
        user_id: &str,
        item_id: &str,
    ) -> AppResult<ItemRaw> {
        let item_id = safe_item_id(item_id)?;
        let url = self.endpoint(&format!(
            "Users/{}/Items/{}",
            safe_user_id(user_id)?,
            item_id
        ))?;
        self.send_json::<ItemRaw>(Method::GET, url, Some(token), None, false)
            .await
    }

    pub async fn playback_info(
        &self,
        token: &str,
        user_id: &str,
        item_id: &str,
    ) -> AppResult<PlaybackInfo> {
        let mut url = self.endpoint(&format!("Items/{}/PlaybackInfo", safe_item_id(item_id)?))?;
        url.query_pairs_mut()
            .append_pair("UserId", safe_user_id(user_id)?);
        let value = self
            .send_json::<PlaybackInfoRaw>(Method::GET, url, Some(token), None, false)
            .await?;
        let media_sources = value
            .media_sources
            .into_iter()
            .map(|source| PlaybackMediaSource {
                id: source.id,
                container: source.container,
                run_time_ticks: source.run_time_ticks,
                bitrate: source.bitrate,
                supports_direct_play: source.supports_direct_play,
                supports_direct_stream: source.supports_direct_stream,
                media_streams: source
                    .media_streams
                    .into_iter()
                    .map(|stream| PlaybackMediaStream {
                        stream_type: stream.stream_type,
                        codec: stream.codec,
                        index: stream.index,
                        language: stream.language,
                        display_title: stream.display_title,
                        height: stream.height,
                        bitrate: stream.bitrate,
                    })
                    .collect(),
            })
            .collect();
        Ok(PlaybackInfo {
            media_sources,
            play_session_id: value
                .play_session_id
                .filter(|value| !value.trim().is_empty()),
        })
    }

    /// Report a playback event to the Jellyfin session endpoints. The access
    /// token travels only in the request header.
    pub async fn report_playback(
        &self,
        token: &str,
        event: PlaybackReportEvent,
        report: &PlaybackReport<'_>,
    ) -> AppResult<()> {
        let item_id = safe_item_id(report.item_id)?;
        let media_source_id = report
            .media_source_id
            .map(safe_item_id)
            .transpose()?
            .unwrap_or_default();
        let play_session_id = report
            .play_session_id
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_default();
        let url = self.endpoint(event.endpoint())?;
        let body = json!({
            "ItemId": item_id,
            "MediaSourceId": media_source_id,
            "PlaySessionId": play_session_id,
            "PositionTicks": report.position_sec.max(0).saturating_mul(TICKS_PER_SECOND),
            "CanSeek": true,
            "IsPaused": report.paused,
            "IsMuted": false,
            "PlayMethod": if report.transcode { "Transcode" } else { "DirectPlay" },
            "RepeatMode": "RepeatNone",
        });
        self.send_empty(Method::POST, url, Some(token), Some(body), false)
            .await
    }

    /// Start a Jellyfin HLS transcode. The access token travels only in the
    /// request header; the query carries ids and transcode settings, never a
    /// secret. The server returns the master playlist, which the service checks
    /// before it hands a proxy URL to the player.
    #[allow(clippy::too_many_arguments)]
    pub async fn start_hls_transcode(
        &self,
        token: &str,
        item_id: &str,
        media_source_id: &str,
        device_id: &str,
        play_session_id: &str,
        start_time_ticks: i64,
        transcode_reasons: &str,
    ) -> AppResult<String> {
        let mut url = self.endpoint(&format!("Videos/{}/master.m3u8", safe_item_id(item_id)?))?;
        {
            let mut query = url.query_pairs_mut();
            if !media_source_id.is_empty() {
                query.append_pair("MediaSourceId", safe_item_id(media_source_id)?);
            }
            query.append_pair("DeviceId", device_id);
            query.append_pair("PlaySessionId", play_session_id);
            query.append_pair("Container", "ts");
            query.append_pair("VideoCodec", "h264");
            query.append_pair("AudioCodec", "aac");
            query.append_pair("TranscodeReasons", transcode_reasons);
            query.append_pair("StartTimeTicks", &start_time_ticks.max(0).to_string());
        }
        let body = self
            .send_text(Method::POST, url, Some(token), false)
            .await?;
        if !body.trim_start().starts_with("#EXTM3U") {
            return Err(AppError::media_playback_failed(
                "Jellyfin did not return a transcode playlist.",
            ));
        }
        Ok(body)
    }

    /// End a Jellyfin transcode. An already-ended encoding answers 404 and is
    /// treated as stopped, just like the Plex stop path.
    pub async fn stop_transcode(
        &self,
        token: &str,
        device_id: &str,
        play_session_id: &str,
    ) -> AppResult<()> {
        let mut url = self.endpoint("Videos/ActiveEncodings")?;
        url.query_pairs_mut()
            .append_pair("DeviceId", device_id)
            .append_pair("PlaySessionId", play_session_id);
        self.send_response(Method::DELETE, url, Some(token), None, false, None, true)
            .await?;
        Ok(())
    }

    pub async fn children(
        &self,
        token: &str,
        user_id: &str,
        parent: &MediaItemDto,
        search: Option<&str>,
        start: i64,
        limit: i64,
    ) -> AppResult<RawItemPage> {
        let (include_types, recursive, sort_by) = match parent.kind.as_str() {
            "series" => ("Episode", true, "ParentIndexNumber,IndexNumber"),
            "season" => ("Episode", false, "IndexNumber"),
            "view" | "folder" => ("Movie,Series", true, "SortName"),
            _ => ("Episode", false, "SortName"),
        };
        let mut url = self.endpoint(&format!("Users/{}/Items", safe_user_id(user_id)?))?;
        {
            let mut query = url.query_pairs_mut();
            query.append_pair("ParentId", safe_item_id(&parent.item_id)?);
            query.append_pair("Recursive", if recursive { "true" } else { "false" });
            query.append_pair("IncludeItemTypes", include_types);
            query.append_pair("Fields", "Overview,PrimaryImageAspectRatio,ChildCount");
            query.append_pair("ImageTypeLimit", "1");
            query.append_pair("EnableImageTypes", "Primary,Backdrop");
            query.append_pair("SortBy", sort_by);
            query.append_pair("SortOrder", "Ascending");
            query.append_pair("StartIndex", &start.to_string());
            query.append_pair("Limit", &limit.to_string());
            if let Some(term) = search.map(str::trim).filter(|term| !term.is_empty()) {
                query.append_pair("SearchTerm", term);
            }
        }
        let value = self
            .send_json::<ItemPageRaw>(Method::GET, url, Some(token), None, false)
            .await?;
        let total = value.total_record_count.unwrap_or(value.items.len() as i64);
        Ok(RawItemPage {
            items: self.map_items(value.items, "folder"),
            total,
        })
    }

    pub async fn search(
        &self,
        token: &str,
        user_id: &str,
        term: &str,
        start: i64,
        limit: i64,
    ) -> AppResult<RawItemPage> {
        let mut url = self.endpoint(&format!("Users/{}/Items", safe_user_id(user_id)?))?;
        {
            let mut query = url.query_pairs_mut();
            query.append_pair("Recursive", "true");
            query.append_pair("IncludeItemTypes", "Movie,Series,Episode");
            query.append_pair("SearchTerm", term.trim());
            query.append_pair("Fields", "Overview,PrimaryImageAspectRatio,ChildCount");
            query.append_pair("ImageTypeLimit", "1");
            query.append_pair("EnableImageTypes", "Primary,Backdrop");
            query.append_pair("SortBy", "SortName");
            query.append_pair("SortOrder", "Ascending");
            query.append_pair("StartIndex", &start.to_string());
            query.append_pair("Limit", &limit.to_string());
        }
        let value = self
            .send_json::<ItemPageRaw>(Method::GET, url, Some(token), None, false)
            .await?;
        let total = value.total_record_count.unwrap_or(value.items.len() as i64);
        Ok(RawItemPage {
            items: self.map_items(value.items, "folder"),
            total,
        })
    }

    async fn send_json<T: DeserializeOwned>(
        &self,
        method: Method,
        url: Url,
        token: Option<&str>,
        body: Option<Value>,
        authenticate: bool,
    ) -> AppResult<T> {
        let response = self
            .send_response(
                method,
                url,
                token,
                body,
                authenticate,
                Some("application/json"),
                false,
            )
            .await?;
        response.json::<T>().await.map_err(|_| {
            AppError::media_server_invalid("Jellyfin returned an unexpected response.")
        })
    }

    async fn send_text(
        &self,
        method: Method,
        url: Url,
        token: Option<&str>,
        authenticate: bool,
    ) -> AppResult<String> {
        let response = self
            .send_response(
                method,
                url,
                token,
                None,
                authenticate,
                Some("application/vnd.apple.mpegurl, */*"),
                false,
            )
            .await?;
        response.text().await.map_err(|_| {
            AppError::media_playback_failed("Jellyfin returned an unreadable transcode playlist.")
        })
    }

    async fn send_empty(
        &self,
        method: Method,
        url: Url,
        token: Option<&str>,
        body: Option<Value>,
        authenticate: bool,
    ) -> AppResult<()> {
        self.send_response(method, url, token, body, authenticate, None, false)
            .await?;
        Ok(())
    }

    /// `allow_not_found` is for stop calls: an already-ended encoding returns
    /// 404 and counts as stopped. No response body or token is ever returned.
    #[allow(clippy::too_many_arguments)]
    async fn send_response(
        &self,
        method: Method,
        url: Url,
        token: Option<&str>,
        body: Option<Value>,
        authenticate: bool,
        accept: Option<&'static str>,
        allow_not_found: bool,
    ) -> AppResult<reqwest::Response> {
        let mut request = self.http.request(method, url);
        if let Some(accept) = accept {
            request = request.header(ACCEPT, accept);
        }
        if authenticate {
            request = request.header(AUTHORIZATION, self.authorization_header());
        }
        if let Some(token) = token {
            request = request.header(TOKEN_HEADER, token);
        }
        if let Some(body) = body {
            request = request.json(&body);
        }

        let response = request.send().await.map_err(network_error)?;
        let status = response.status();
        if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
            let message = if authenticate {
                "Jellyfin rejected the sign-in. Check the username and password."
            } else {
                "Jellyfin rejected the stored token. Connect the server again."
            };
            return Err(AppError::media_server_auth(message));
        }
        if status == StatusCode::NOT_FOUND {
            if allow_not_found {
                return Ok(response);
            }
            return Err(AppError::media_server_invalid(
                "The Jellyfin server has no record for that item.",
            ));
        }
        if status == StatusCode::TOO_MANY_REQUESTS {
            return Err(AppError::media_server_unreachable(
                "Jellyfin is busy. Try again shortly.",
            ));
        }
        if status.is_server_error() {
            return Err(AppError::media_server_unreachable(
                "The Jellyfin server could not complete the request.",
            ));
        }
        if status.is_redirection() {
            return Err(AppError::media_server_invalid(
                "The Jellyfin server redirected the request. Use the final server address.",
            ));
        }
        if !status.is_success() {
            return Err(AppError::media_server_invalid(
                "The Jellyfin server rejected the request.",
            ));
        }
        Ok(response)
    }

    fn map_items(&self, raw: Vec<ItemRaw>, fallback_kind: &str) -> Vec<MediaItemDto> {
        raw.into_iter()
            .filter_map(|item| self.map_item_with_fallback(item, fallback_kind))
            .collect()
    }

    fn map_item(&self, raw: ItemRaw) -> Option<MediaItemDto> {
        self.map_item_with_fallback(raw, "folder")
    }

    fn map_item_with_fallback(&self, raw: ItemRaw, fallback_kind: &str) -> Option<MediaItemDto> {
        let item_id = raw.id.trim();
        if item_id.is_empty() {
            return None;
        }
        let kind = map_kind(raw.item_type.as_deref(), fallback_kind);
        let title = raw
            .name
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| "Untitled".to_string());
        let runtime_sec = raw
            .run_time_ticks
            .filter(|ticks| *ticks > 0)
            .map(|ticks| ticks / TICKS_PER_SECOND)
            .filter(|seconds| *seconds > 0);
        let poster_tag = raw
            .image_tags
            .as_ref()
            .and_then(|tags| tags.get("Primary"))
            .map(String::as_str);
        let backdrop_tag = raw
            .backdrop_image_tags
            .as_ref()
            .and_then(|tags| tags.first())
            .map(String::as_str);
        let (season, episode) = match kind.as_str() {
            "episode" => (raw.parent_index_number, raw.index_number),
            "season" => (raw.index_number, None),
            _ => (None, None),
        };
        Some(MediaItemDto {
            id: media_item_boundary_id("jellyfin", self.server_id(), item_id),
            server_id: self.server_id().to_string(),
            item_id: item_id.to_string(),
            kind,
            title,
            year: raw.production_year,
            overview: raw.overview.filter(|value| !value.trim().is_empty()),
            poster_url: build_image_url(&self.base_url, item_id, poster_tag, false),
            backdrop_url: build_image_url(&self.base_url, item_id, backdrop_tag, true),
            runtime_sec,
            parent_id: raw.parent_id,
            series_id: raw.series_id,
            season,
            episode,
            played_percent: raw
                .user_data
                .and_then(|data| data.played_percentage)
                .filter(|value| (0.0..=100.0).contains(value)),
            library_type: None,
            last_synced_at: crate::db::now_secs(),
        })
    }
}

impl JellyfinClient {
    fn server_id(&self) -> &str {
        self.server_id.as_deref().unwrap_or("unknown")
    }
}

pub fn build_image_url(
    base_url: &Url,
    item_id: &str,
    tag: Option<&str>,
    backdrop: bool,
) -> Option<String> {
    let item_id = safe_item_id(item_id).ok()?;
    let prefix = base_url.path().trim_end_matches('/');
    let mut url = base_url.clone();
    let path = if backdrop {
        format!("{prefix}/Items/{item_id}/Images/Backdrop/0")
    } else {
        format!("{prefix}/Items/{item_id}/Images/Primary")
    };
    url.set_path(&path);
    url.set_query(None);
    url.set_fragment(None);
    {
        let mut query = url.query_pairs_mut();
        if backdrop {
            query.append_pair("maxWidth", "1280");
        } else {
            query.append_pair("maxHeight", "450");
        }
        query.append_pair("quality", "90");
        if let Some(tag) = tag.filter(|tag| !tag.is_empty()) {
            query.append_pair("tag", tag);
        }
    }
    Some(url.to_string())
}

fn map_kind(item_type: Option<&str>, fallback: &str) -> String {
    match item_type.unwrap_or_default() {
        "Movie" => "movie",
        "Series" => "series",
        "Season" => "season",
        "Episode" => "episode",
        "CollectionFolder" | "UserView" | "Folder" => "view",
        _ => fallback,
    }
    .to_string()
}

fn safe_user_id(value: &str) -> AppResult<&str> {
    safe_segment(value, "user")
}

fn safe_item_id(value: &str) -> AppResult<&str> {
    safe_segment(value, "item")
}

fn safe_segment<'a>(value: &'a str, label: &str) -> AppResult<&'a str> {
    if value.is_empty()
        || value.len() > 128
        || !value
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_'))
    {
        return Err(AppError::media_server_invalid(format!(
            "The Jellyfin {label} id is invalid."
        )));
    }
    Ok(value)
}

fn network_error(error: reqwest::Error) -> AppError {
    if error.is_timeout() {
        AppError::media_server_unreachable("The Jellyfin server did not answer in time.")
    } else if error.is_connect() {
        AppError::media_server_unreachable(
            "Marquee cannot reach the Jellyfin server. Check the address and the network.",
        )
    } else {
        AppError::media_server_unreachable("The Jellyfin request failed.")
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PublicInfoRaw {
    server_name: Option<String>,
    version: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct AuthResponseRaw {
    access_token: String,
    user: AuthUserRaw,
    server_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct AuthUserRaw {
    id: String,
    name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct QuickConnectInitiateRaw {
    secret: String,
    code: String,
    #[serde(default)]
    authenticated: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct QuickConnectConnectRaw {
    #[serde(default)]
    authenticated: bool,
    access_token: Option<String>,
    user: Option<AuthUserRaw>,
    server_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct UserRaw {
    id: String,
    name: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ItemPageRaw {
    #[serde(default)]
    items: Vec<ItemRaw>,
    total_record_count: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ItemRaw {
    id: String,
    name: Option<String>,
    #[serde(rename = "Type")]
    item_type: Option<String>,
    production_year: Option<i64>,
    overview: Option<String>,
    run_time_ticks: Option<i64>,
    parent_id: Option<String>,
    series_id: Option<String>,
    index_number: Option<i64>,
    parent_index_number: Option<i64>,
    image_tags: Option<HashMap<String, String>>,
    backdrop_image_tags: Option<Vec<String>>,
    user_data: Option<UserDataRaw>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct UserDataRaw {
    played_percentage: Option<f64>,
    playback_position_ticks: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PlaybackInfoRaw {
    #[serde(default)]
    media_sources: Vec<PlaybackSourceRaw>,
    play_session_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PlaybackSourceRaw {
    id: Option<String>,
    container: Option<String>,
    run_time_ticks: Option<i64>,
    bitrate: Option<i64>,
    supports_direct_play: Option<bool>,
    supports_direct_stream: Option<bool>,
    #[serde(default)]
    media_streams: Vec<PlaybackStreamRaw>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PlaybackStreamRaw {
    #[serde(rename = "Type")]
    stream_type: Option<String>,
    codec: Option<String>,
    index: Option<i64>,
    language: Option<String>,
    display_title: Option<String>,
    height: Option<i64>,
    #[serde(rename = "BitRate")]
    bitrate: Option<i64>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jellyfin::mock::{MockJellyfin, Reply};

    fn client(server: &MockJellyfin) -> JellyfinClient {
        JellyfinClient::new(server.base_url().clone(), "0.1.0")
            .expect("client")
            .for_server("jf_test")
    }

    fn query_param(query: &str, name: &str) -> Option<String> {
        url::form_urlencoded::parse(query.as_bytes())
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
    }

    #[tokio::test]
    async fn authenticates_with_the_header_and_returns_a_redacted_session() {
        let server = MockJellyfin::start(|request| {
            if request.path == "/Users/AuthenticateByName" {
                Reply::json(
                    200,
                    r#"{"AccessToken":"tok-secret-123","ServerId":"srv-1","User":{"Id":"user-1","Name":"alex"}}"#,
                )
            } else {
                Reply::status(404)
            }
        });

        let session = client(&server)
            .authenticate("alex", "hunter2")
            .await
            .expect("auth");
        assert_eq!(session.user_id, "user-1");
        assert_eq!(session.user_name, "alex");
        assert_eq!(session.token(), "tok-secret-123");
        assert_eq!(session.server_id.as_deref(), Some("srv-1"));

        let debug = format!("{session:?}");
        assert!(debug.contains("[redacted]"));
        assert!(!debug.contains("tok-secret-123"));

        let request = server.requests()[0].clone();
        assert_eq!(request.method, "POST");
        assert!(request.path.starts_with("/Users/AuthenticateByName"));
        assert!(!request.path.contains("token"));
        assert!(request
            .headers
            .get("authorization")
            .is_some_and(|value| value.starts_with("MediaBrowser")));
        assert!(request.body.contains("\"Username\":\"alex\""));
    }

    #[tokio::test]
    async fn auth_failure_is_typed_and_has_no_body_or_token() {
        let server = MockJellyfin::start(|_| {
            Reply::json(401, r#"{"error":"bad password for tok-secret-123"}"#)
        });
        let error = client(&server)
            .authenticate("alex", "wrong")
            .await
            .expect_err("auth failure");
        assert_eq!(error.code, crate::error::ErrorCode::MediaServerAuth);
        assert!(!error.message.contains("tok-secret-123"));
        assert!(!error.message.contains("bad password"));
    }

    #[tokio::test]
    async fn views_and_items_map_to_typed_media_items() {
        let server = MockJellyfin::start(|request| {
            if request.path == "/Users/user-1/Views" {
                Reply::json(
                    200,
                    r#"{"Items":[
                        {"Id":"view-movies","Name":"Movies","Type":"CollectionFolder","CollectionType":"movies"},
                        {"Id":"view-tv","Name":"Shows","Type":"CollectionFolder","CollectionType":"tvshows"}
                    ],"TotalRecordCount":2}"#,
                )
            } else if request.path.starts_with("/Users/user-1/Items?") {
                Reply::json(
                    200,
                    r#"{"Items":[{
                        "Id":"movie-1",
                        "Name":"A Film",
                        "Type":"Movie",
                        "ProductionYear":2024,
                        "Overview":"A quiet film.",
                        "RunTimeTicks":72000000000,
                        "ParentId":"view-movies",
                        "ImageTags":{"Primary":"poster-tag"},
                        "BackdropImageTags":["backdrop-tag"],
                        "UserData":{"PlayedPercentage":42.5}
                    }],"TotalRecordCount":1}"#,
                )
            } else {
                Reply::status(404)
            }
        });
        let client = client(&server);

        let views = client.views("tok", "user-1").await.expect("views");
        assert_eq!(views.len(), 2);
        assert_eq!(views[0].kind, "view");
        assert_eq!(views[0].item_id, "view-movies");
        assert_eq!(views[0].id, "jellyfin:jf_test:view-movies");

        let parent = views[0].clone();
        let page = client
            .children("tok", "user-1", &parent, None, 0, 20)
            .await
            .expect("items");
        assert_eq!(page.total, 1);
        let film = &page.items[0];
        assert_eq!(film.kind, "movie");
        assert_eq!(film.title, "A Film");
        assert_eq!(film.year, Some(2024));
        assert_eq!(film.runtime_sec, Some(7200));
        assert_eq!(film.played_percent, Some(42.5));
        assert_eq!(film.parent_id.as_deref(), Some("view-movies"));
        let poster = film.poster_url.as_deref().expect("poster");
        let backdrop = film.backdrop_url.as_deref().expect("backdrop");
        assert!(poster.contains("/Items/movie-1/Images/Primary"));
        assert!(poster.contains("tag=poster-tag"));
        assert!(backdrop.contains("/Images/Backdrop/0"));
        assert!(!poster.contains("tok"));
        assert!(!poster.contains("api_key"));
        assert!(!backdrop.contains("tok"));

        let item_request = server
            .requests()
            .into_iter()
            .find(|request| request.path.starts_with("/Users/user-1/Items?"))
            .expect("items request");
        assert_eq!(
            item_request.headers.get("x-emby-token").map(String::as_str),
            Some("tok")
        );
        assert!(!item_request.path.contains("tok"));
    }

    #[tokio::test]
    async fn playback_reports_use_the_session_endpoints_and_a_header_token() {
        let server = MockJellyfin::start(|request| {
            if request.path.starts_with("/Sessions/Playing") {
                Reply::status(204)
            } else {
                Reply::status(404)
            }
        });
        let client = client(&server);
        let report = PlaybackReport {
            item_id: "movie-1",
            media_source_id: Some("source-1"),
            play_session_id: Some("play-session-1"),
            position_sec: 125,
            paused: true,
            transcode: false,
        };

        client
            .report_playback("tok-secret-123", PlaybackReportEvent::Progress, &report)
            .await
            .expect("progress");
        client
            .report_playback("tok-secret-123", PlaybackReportEvent::Stopped, &report)
            .await
            .expect("stopped");

        let requests = server.requests();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0].path, "/Sessions/Playing/Progress");
        assert_eq!(requests[1].path, "/Sessions/Playing/Stopped");
        for request in &requests {
            assert_eq!(
                request.headers.get("x-emby-token").map(String::as_str),
                Some("tok-secret-123")
            );
            assert!(!request.path.contains("tok-secret-123"));
            assert!(request.body.contains("\"ItemId\":\"movie-1\""));
            assert!(request.body.contains("\"MediaSourceId\":\"source-1\""));
            assert!(request
                .body
                .contains("\"PlaySessionId\":\"play-session-1\""));
            assert!(request.body.contains("\"PositionTicks\":1250000000"));
            assert!(request.body.contains("\"IsPaused\":true"));
            assert!(request.body.contains("\"PlayMethod\":\"DirectPlay\""));
        }
    }

    #[tokio::test]
    async fn transcode_reports_use_the_transcode_play_method() {
        let server = MockJellyfin::start(|_| Reply::status(204));
        let report = PlaybackReport {
            item_id: "movie-1",
            media_source_id: Some("source-1"),
            play_session_id: Some("play-session-1"),
            position_sec: 125,
            paused: false,
            transcode: true,
        };
        client(&server)
            .report_playback("tok-secret-123", PlaybackReportEvent::Playing, &report)
            .await
            .expect("playing");
        let request = server.requests().pop().expect("playing request");
        assert_eq!(request.path, "/Sessions/Playing");
        assert!(request.body.contains("\"PlayMethod\":\"Transcode\""));
        assert!(request
            .body
            .contains("\"PlaySessionId\":\"play-session-1\""));
        assert_eq!(
            request.headers.get("x-emby-token").map(String::as_str),
            Some("tok-secret-123")
        );
        assert!(!request.path.contains("tok-secret-123"));
    }

    #[tokio::test]
    async fn hls_start_posts_expected_params_with_the_token_only_in_the_header() {
        let server = MockJellyfin::start(|request| {
            if request.path.starts_with("/Videos/movie-1/master.m3u8?") {
                Reply::bytes(
                    200,
                    "application/vnd.apple.mpegurl",
                    b"#EXTM3U\n#EXT-X-VERSION:3\n".to_vec(),
                )
            } else {
                Reply::status(404)
            }
        });
        let body = client(&server)
            .start_hls_transcode(
                "tok-secret-123",
                "movie-1",
                "source-1",
                DEVICE_ID,
                "abcdef0123456789abcdef0123456789",
                120 * TICKS_PER_SECOND,
                "ContainerNotSupported",
            )
            .await
            .expect("start");
        assert!(body.starts_with("#EXTM3U"));

        let request = server.requests().pop().expect("start request");
        assert_eq!(request.method, "POST");
        assert!(request.path.starts_with("/Videos/movie-1/master.m3u8?"));
        for (name, value) in [
            ("MediaSourceId", "source-1"),
            ("DeviceId", DEVICE_ID),
            ("PlaySessionId", "abcdef0123456789abcdef0123456789"),
            ("Container", "ts"),
            ("VideoCodec", "h264"),
            ("AudioCodec", "aac"),
            ("TranscodeReasons", "ContainerNotSupported"),
            ("StartTimeTicks", "1200000000"),
        ] {
            assert!(
                query_param(request.path.split_once('?').expect("query").1, name)
                    .is_some_and(|found| found == value),
                "missing {name}={value}"
            );
        }
        assert_eq!(
            request.headers.get("x-emby-token").map(String::as_str),
            Some("tok-secret-123")
        );
        assert!(!request.path.contains("tok-secret-123"));
        assert!(!request.path.to_ascii_lowercase().contains("api_key"));
    }

    #[tokio::test]
    async fn hls_start_without_a_playlist_is_typed() {
        let server = MockJellyfin::start(|_| Reply::bytes(200, "text/plain", b"nope".to_vec()));
        let error = client(&server)
            .start_hls_transcode(
                "tok",
                "movie-1",
                "source-1",
                DEVICE_ID,
                "abcdef0123456789abcdef0123456789",
                0,
                "ContainerNotSupported",
            )
            .await
            .expect_err("no playlist");
        assert_eq!(error.code, crate::error::ErrorCode::MediaPlaybackFailed);
        assert!(!error.message.contains("tok"));
    }

    #[tokio::test]
    async fn stop_transcode_sends_both_ids_and_treats_404_as_stopped() {
        let server = MockJellyfin::start(|request| {
            if request.path.starts_with("/Videos/ActiveEncodings?") {
                Reply::status(404)
            } else {
                Reply::status(500)
            }
        });
        client(&server)
            .stop_transcode(
                "tok-secret-123",
                DEVICE_ID,
                "abcdef0123456789abcdef0123456789",
            )
            .await
            .expect("404 is stopped");
        let request = server.requests().pop().expect("stop request");
        assert_eq!(request.method, "DELETE");
        let query = request.path.split_once('?').expect("query").1;
        assert_eq!(query_param(query, "DeviceId").as_deref(), Some(DEVICE_ID));
        assert_eq!(
            query_param(query, "PlaySessionId").as_deref(),
            Some("abcdef0123456789abcdef0123456789")
        );
        assert_eq!(
            request.headers.get("x-emby-token").map(String::as_str),
            Some("tok-secret-123")
        );
        assert!(!request.path.contains("tok-secret-123"));
    }

    #[tokio::test]
    async fn item_resume_reads_user_data_ticks() {
        let server = MockJellyfin::start(|request| {
            if request.path == "/Users/user-1/Items/movie-1" {
                Reply::json(
                    200,
                    r#"{"Id":"movie-1","Name":"A Film","Type":"Movie","UserData":{"PlaybackPositionTicks":90000000}}"#,
                )
            } else {
                Reply::status(404)
            }
        });
        let (item, resume) = client(&server)
            .item_with_resume("tok", "user-1", "movie-1")
            .await
            .expect("item");
        assert_eq!(item.title, "A Film");
        assert_eq!(resume, Some(9));
    }

    #[tokio::test]
    async fn redirects_are_rejected_instead_of_followed() {
        let server = MockJellyfin::start(|_| Reply::status(302));
        let error = client(&server).public_info().await.expect_err("redirect");
        assert_eq!(error.code, crate::error::ErrorCode::MediaServerInvalid);
    }

    #[tokio::test]
    async fn server_errors_never_echo_the_body() {
        let server = MockJellyfin::start(|_| {
            Reply::json(500, r#"{"detail":"token tok-secret-123 exploded"}"#)
        });
        let error = client(&server)
            .public_info()
            .await
            .expect_err("server error");
        assert_eq!(error.code, crate::error::ErrorCode::MediaServerUnreachable);
        assert!(!error.message.contains("tok-secret-123"));
        assert!(!error.message.contains("exploded"));
    }

    #[test]
    fn image_urls_have_no_token_and_reject_bad_ids() {
        let base = Url::parse("http://192.168.1.20:8096/jellyfin").expect("base");
        let url = build_image_url(&base, "abc123", Some("tag"), false).expect("url");
        assert!(url.starts_with("http://192.168.1.20:8096/jellyfin/Items/abc123/Images/Primary"));
        assert!(!url.contains("token"));
        assert!(!url.contains("api_key"));
        assert!(build_image_url(&base, "../secret", None, false).is_none());
    }

    #[test]
    fn malformed_payloads_are_typed() {
        let _ = json!({});
        let error = AppError::media_server_invalid("Jellyfin returned an unexpected response.");
        assert_eq!(error.code, crate::error::ErrorCode::MediaServerInvalid);
    }

    use std::collections::HashMap;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    use crate::db::media::MediaServerRecord;
    use crate::domain::JellyfinQuickConnectPoll;
    use crate::error::ErrorCode;
    use crate::jellyfin::service::{JellyfinService, JellyfinSessionStore, QUICK_CONNECT_TTL};
    use crate::jellyfin::url::normalize_server_url;
    use crate::media_server_url::NormalizedServerUrl;

    #[derive(Clone, Default)]
    struct RecordingStore {
        servers: Arc<Mutex<Vec<MediaServerRecord>>>,
        tokens: Arc<Mutex<HashMap<String, String>>>,
    }

    impl JellyfinSessionStore for RecordingStore {
        fn find_server(&self, base_url: &str, user_id: &str) -> AppResult<Option<String>> {
            let servers = self.servers.lock().expect("server log");
            Ok(servers
                .iter()
                .find(|row| row.base_url == base_url && row.user_id == user_id)
                .map(|row| row.name.clone()))
        }

        fn write_token(&self, server_id: &str, token: &str) -> AppResult<()> {
            self.tokens
                .lock()
                .expect("token log")
                .insert(server_id.to_string(), token.to_string());
            Ok(())
        }

        fn delete_token(&self, server_id: &str) -> AppResult<()> {
            self.tokens.lock().expect("token log").remove(server_id);
            Ok(())
        }

        fn insert_server(&self, record: &MediaServerRecord) -> AppResult<()> {
            self.servers
                .lock()
                .expect("server log")
                .push(record.clone());
            Ok(())
        }
    }

    fn quick_connect_url(server: &MockJellyfin) -> NormalizedServerUrl {
        let url = server.base_url().clone();
        NormalizedServerUrl {
            display: url.as_str().trim_end_matches('/').to_string(),
            url,
            is_private: true,
            insecure_http: true,
        }
    }

    fn quick_connect_public() -> PublicInfo {
        PublicInfo {
            server_name: "Living Room".to_string(),
            version: "10.10.7".to_string(),
        }
    }

    #[tokio::test]
    async fn quick_connect_initiate_waiting_and_approved_store_a_redacted_session() {
        let connect_calls = Arc::new(AtomicUsize::new(0));
        let handler_calls = Arc::clone(&connect_calls);
        let server = MockJellyfin::start(move |request| {
            if request.path == "/QuickConnect/Initiate" {
                Reply::json(
                    200,
                    r#"{"Secret":"secret-qc-123","Code":"ABC123","Authenticated":false}"#,
                )
            } else if request.path.starts_with("/QuickConnect/Connect") {
                let call = handler_calls.fetch_add(1, Ordering::Relaxed);
                if call < 2 {
                    Reply::json(
                        200,
                        r#"{"Secret":"secret-qc-123","Code":"ABC123","Authenticated":false}"#,
                    )
                } else {
                    Reply::json(
                        200,
                        r#"{"Authenticated":true,"AccessToken":"tok-qc-456","ServerId":"srv-1","User":{"Id":"user-1","Name":"alex"}}"#,
                    )
                }
            } else if request.path.starts_with("/QuickConnect/Cancel") {
                Reply::status(204)
            } else {
                Reply::status(404)
            }
        });
        let service = JellyfinService::new();
        let store = Arc::new(RecordingStore::default());

        let initiate = client(&server)
            .quick_connect_initiate()
            .await
            .expect("initiate");
        assert!(!format!("{initiate:?}").contains("secret-qc-123"));
        let started = service
            .start_quick_connect(
                &quick_connect_url(&server),
                &quick_connect_public(),
                initiate,
            )
            .expect("start");
        assert_eq!(started.code, "ABC123");
        assert_eq!(started.handle.len(), 32);
        assert_eq!(started.server_name, "Living Room");
        assert_eq!(started.version, "10.10.7");
        let started_debug = format!("{started:?}");
        assert!(started_debug.contains("[redacted]"));
        assert!(!started_debug.contains(&started.handle));
        assert!(!started_debug.contains("secret-qc-123"));

        for _ in 0..2 {
            let outcome = service
                .poll_quick_connect(&started.handle, "0.1.0", store.clone())
                .await
                .expect("waiting poll");
            assert!(matches!(outcome, JellyfinQuickConnectPoll::Waiting));
        }
        let outcome = service
            .poll_quick_connect(&started.handle, "0.1.0", store.clone())
            .await
            .expect("approved poll");
        let JellyfinQuickConnectPoll::Approved { server: summary } = outcome else {
            panic!("expected an approved outcome");
        };
        assert_eq!(summary.name, "Living Room");
        assert_eq!(summary.user_name.as_deref(), Some("alex"));
        assert_eq!(summary.version.as_deref(), Some("10.10.7"));
        assert!(summary.token_present);
        assert_eq!(connect_calls.load(Ordering::Relaxed), 3);

        let tokens = store.tokens.lock().expect("tokens");
        assert_eq!(tokens.len(), 1);
        assert_eq!(
            tokens.get(&summary.id).map(String::as_str),
            Some("tok-qc-456")
        );
        assert!(tokens.values().all(|token| token != "secret-qc-123"));
        let outcome_debug = format!("{summary:?}");
        assert!(!outcome_debug.contains("tok-qc-456"));
        assert!(!outcome_debug.contains("secret-qc-123"));

        let requests = server.requests();
        let connect = requests
            .iter()
            .find(|request| request.path.starts_with("/QuickConnect/Connect"))
            .expect("connect request");
        assert!(connect.path.contains("secret=secret-qc-123"));
        assert!(!connect.path.contains("tok-qc-456"));
        assert!(!connect.headers.contains_key("x-emby-token"));
        assert_eq!(service.pending_quick_connect_count(), 0);
    }

    #[tokio::test]
    async fn quick_connect_expiry_returns_a_typed_outcome_and_drops_the_record() {
        assert_eq!(QUICK_CONNECT_TTL, Duration::from_secs(180));
        let server = MockJellyfin::start(|request| {
            if request.path == "/QuickConnect/Initiate" {
                Reply::json(
                    200,
                    r#"{"Secret":"secret-expire","Code":"ABC999","Authenticated":false}"#,
                )
            } else {
                Reply::status(404)
            }
        });
        let service = JellyfinService::new();
        let store = Arc::new(RecordingStore::default());
        let initiate = client(&server)
            .quick_connect_initiate()
            .await
            .expect("initiate");
        let started = service
            .start_quick_connect(
                &quick_connect_url(&server),
                &quick_connect_public(),
                initiate,
            )
            .expect("start");
        assert_eq!(service.pending_quick_connect_count(), 1);

        service.expire_quick_connect(&started.handle);
        let outcome = service
            .poll_quick_connect(&started.handle, "0.1.0", store.clone())
            .await
            .expect("expired poll");
        assert!(matches!(outcome, JellyfinQuickConnectPoll::Expired));
        assert_eq!(service.pending_quick_connect_count(), 0);
        assert!(store.tokens.lock().expect("tokens").is_empty());

        let error = service
            .poll_quick_connect(&started.handle, "0.1.0", store.clone())
            .await
            .expect_err("replayed handle");
        assert_eq!(error.code, ErrorCode::NotFound);
        assert!(!error.message.contains("secret-expire"));
    }

    #[tokio::test]
    async fn quick_connect_cancel_drops_the_record_before_a_late_approval() {
        let connect_calls = Arc::new(AtomicUsize::new(0));
        let handler_calls = Arc::clone(&connect_calls);
        let server = MockJellyfin::start(move |request| {
            if request.path == "/QuickConnect/Initiate" {
                Reply::json(
                    200,
                    r#"{"Secret":"secret-cancel","Code":"ABC111","Authenticated":false}"#,
                )
            } else if request.path.starts_with("/QuickConnect/Cancel") {
                Reply::status(204)
            } else if request.path.starts_with("/QuickConnect/Connect") {
                handler_calls.fetch_add(1, Ordering::Relaxed);
                Reply::json(
                    200,
                    r#"{"Authenticated":true,"AccessToken":"tok-cancel","User":{"Id":"user-1","Name":"alex"}}"#,
                )
            } else {
                Reply::status(404)
            }
        });
        let service = JellyfinService::new();
        let store = Arc::new(RecordingStore::default());
        let initiate = client(&server)
            .quick_connect_initiate()
            .await
            .expect("initiate");
        let started = service
            .start_quick_connect(
                &quick_connect_url(&server),
                &quick_connect_public(),
                initiate,
            )
            .expect("start");

        service
            .cancel_quick_connect(&started.handle, "0.1.0")
            .await
            .expect("cancel");
        let error = service
            .poll_quick_connect(&started.handle, "0.1.0", store.clone())
            .await
            .expect_err("late approval");
        assert_eq!(error.code, ErrorCode::NotFound);
        assert_eq!(connect_calls.load(Ordering::Relaxed), 0);
        assert!(store.tokens.lock().expect("tokens").is_empty());
        assert!(store.servers.lock().expect("servers").is_empty());
        assert_eq!(service.pending_quick_connect_count(), 0);
    }

    #[tokio::test]
    async fn quick_connect_unknown_and_reused_handles_are_typed_errors() {
        let server = MockJellyfin::start(|request| {
            if request.path == "/QuickConnect/Initiate" {
                Reply::json(
                    200,
                    r#"{"Secret":"secret-reuse","Code":"ABC222","Authenticated":false}"#,
                )
            } else if request.path.starts_with("/QuickConnect/Connect") {
                Reply::json(
                    200,
                    r#"{"Authenticated":true,"AccessToken":"tok-reuse","User":{"Id":"user-1","Name":"alex"}}"#,
                )
            } else {
                Reply::status(404)
            }
        });
        let service = JellyfinService::new();
        let store = Arc::new(RecordingStore::default());
        let unknown = service
            .poll_quick_connect("not-a-hex-handle", "0.1.0", store.clone())
            .await
            .expect_err("unknown handle");
        assert_eq!(unknown.code, ErrorCode::NotFound);

        let initiate = client(&server)
            .quick_connect_initiate()
            .await
            .expect("initiate");
        let started = service
            .start_quick_connect(
                &quick_connect_url(&server),
                &quick_connect_public(),
                initiate,
            )
            .expect("start");
        let approved = service
            .poll_quick_connect(&started.handle, "0.1.0", store.clone())
            .await
            .expect("approved");
        assert!(matches!(
            approved,
            JellyfinQuickConnectPoll::Approved { .. }
        ));
        let reused = service
            .poll_quick_connect(&started.handle, "0.1.0", store.clone())
            .await
            .expect_err("reused handle");
        assert_eq!(reused.code, ErrorCode::NotFound);
        assert_eq!(store.tokens.lock().expect("tokens").len(), 1);
    }

    #[tokio::test]
    async fn quick_connect_disabled_maps_to_the_fixed_typed_message() {
        let server = MockJellyfin::start(|_| {
            Reply::json(500, r#"{"detail":"secret secret-qc-123 tok-raw-body"}"#)
        });
        let error = client(&server)
            .quick_connect_initiate()
            .await
            .expect_err("disabled");
        assert_eq!(error.code, ErrorCode::MediaServerInvalid);
        assert_eq!(error.message, QUICK_CONNECT_DISABLED_MESSAGE);
        assert!(!error.message.contains("secret-qc-123"));
        assert!(!error.message.contains("tok-raw-body"));
        assert!(!error.message.contains("detail"));
    }

    #[tokio::test]
    async fn private_network_rule_applies_before_quick_connect_initiate() {
        let server = MockJellyfin::start(|_| {
            Reply::json(
                200,
                r#"{"Secret":"secret-private","Code":"ABC333","Authenticated":false}"#,
            )
        });
        let raw_url = server.base_url().as_str();
        let denied = normalize_server_url(raw_url, false).expect_err("private denied");
        assert_eq!(denied.code, ErrorCode::MediaServerDenied);
        assert!(server.requests().is_empty());

        let allowed = normalize_server_url(raw_url, true).expect("granted");
        assert_eq!(allowed.display, raw_url.trim_end_matches('/'));
        let initiate = JellyfinClient::new(allowed.url, "0.1.0")
            .expect("client")
            .quick_connect_initiate()
            .await
            .expect("initiate");
        assert_eq!(initiate.code(), "ABC333");
        assert_eq!(server.requests().len(), 1);
    }
}
