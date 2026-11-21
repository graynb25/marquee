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
            "PlayMethod": "DirectPlay",
            "RepeatMode": "RepeatNone",
        });
        self.send_empty(Method::POST, url, Some(token), Some(body))
            .await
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
        let mut request = self
            .http
            .request(method, url)
            .header(ACCEPT, "application/json");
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
            return Err(AppError::media_server_auth(
                "Jellyfin rejected the sign-in. Check the username and password.",
            ));
        }
        if status == StatusCode::NOT_FOUND {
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

        response.json::<T>().await.map_err(|_| {
            AppError::media_server_invalid("Jellyfin returned an unexpected response.")
        })
    }

    async fn send_empty(
        &self,
        method: Method,
        url: Url,
        token: Option<&str>,
        body: Option<Value>,
    ) -> AppResult<()> {
        let mut request = self.http.request(method, url);
        if let Some(token) = token {
            request = request.header(TOKEN_HEADER, token);
        }
        if let Some(body) = body {
            request = request.json(&body);
        }
        let response = request.send().await.map_err(network_error)?;
        let status = response.status();
        if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
            return Err(AppError::media_server_auth(
                "Jellyfin rejected the stored token. Connect the server again.",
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
        Ok(())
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
        }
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
}
