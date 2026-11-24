use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::header::{
    ACCEPT, ACCEPT_ENCODING, ACCESS_CONTROL_ALLOW_HEADERS, ACCESS_CONTROL_ALLOW_METHODS,
    ACCESS_CONTROL_ALLOW_ORIGIN, ACCESS_CONTROL_EXPOSE_HEADERS, ACCESS_CONTROL_MAX_AGE,
    CONTENT_LENGTH, CONTENT_TYPE, HOST, IF_RANGE, RANGE,
};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::any;
use axum::Router;
use futures_util::StreamExt;
use reqwest::Url;
use tokio::sync::{oneshot, Mutex, RwLock};

use crate::error::{AppError, AppResult};

const MAX_CONCURRENT: usize = 8;
const MAX_STREAM_BYTES: u64 = 512 * 1024 * 1024;
const MAX_PLAYLIST_BYTES: u64 = 4 * 1024 * 1024;
const MAX_SUBTITLE_BYTES: u64 = 2 * 1024 * 1024;
const MAX_REDIRECTS: usize = 3;
/// Enough of the body to recognise a `#EXTM3U` playlist even when the host
/// serves it as text/html or text/plain.
const PLAYLIST_PEEK_BYTES: usize = 64;
/// A direct probe asks for media the same way a browser video element does.
/// Some hosts reject the proxy's own Marquee user agent with a 403.
const BROWSER_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36";

const FORWARDED_HEADERS: &[&str] = &[
    "content-type",
    "content-length",
    "content-range",
    "content-encoding",
    "accept-ranges",
    "cache-control",
    "etag",
    "last-modified",
    "content-disposition",
];

#[derive(Debug, Clone)]
struct ProxyEntry {
    url: Url,
    headers: Vec<(String, String)>,
}

/// What a source check asks for. A headered row takes the loopback route so
/// the stored headers and the playlist rewrite apply. A headerless HLS row is
/// fetched directly. An MP4 row asks for one byte, not a whole film.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeKind {
    Hls,
    Mp4,
}

/// A probe has three answers, not two. A row that was not answered in time or
/// was never started is unknown, never dead. Only a definitive status, a
/// connection error or a body that is not media proves a row dead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeState {
    Alive,
    Unknown,
    Dead,
}

#[derive(Debug, Clone)]
pub struct ProbeOutcome {
    pub state: ProbeState,
    /// One safe word or a status number. Never a URL, header or upstream body.
    pub detail: Option<String>,
}

impl ProbeOutcome {
    fn alive() -> Self {
        Self {
            state: ProbeState::Alive,
            detail: None,
        }
    }

    pub(crate) fn unknown(detail: impl Into<String>) -> Self {
        Self {
            state: ProbeState::Unknown,
            detail: Some(detail.into()),
        }
    }

    pub(crate) fn dead(detail: impl Into<String>) -> Self {
        Self {
            state: ProbeState::Dead,
            detail: Some(detail.into()),
        }
    }

    pub fn is_alive(&self) -> bool {
        self.state == ProbeState::Alive
    }
}

struct ProxyBase {
    base_url: String,
}

pub struct PstreamProxy {
    client: reqwest::Client,
    entries: Arc<Mutex<HashMap<String, ProxyEntry>>>,
    base: RwLock<Option<ProxyBase>>,
    permits: Arc<tokio::sync::Semaphore>,
    shutdown: Mutex<Option<oneshot::Sender<()>>>,
}

impl PstreamProxy {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .user_agent(format!("Marquee/{}", env!("CARGO_PKG_VERSION")))
            .connect_timeout(std::time::Duration::from_secs(5))
            .redirect(reqwest::redirect::Policy::none())
            .pool_max_idle_per_host(0)
            .build()
            .expect("pstream proxy client");
        Self {
            client,
            entries: Arc::new(Mutex::new(HashMap::new())),
            base: RwLock::new(None),
            permits: Arc::new(tokio::sync::Semaphore::new(MAX_CONCURRENT)),
            shutdown: Mutex::new(None),
        }
    }

    pub fn register(&self, url: Url, headers: Vec<(String, String)>) -> String {
        let id = crate::proxy::random_hex(8);
        if let Ok(mut entries) = self.entries.try_lock() {
            entries.insert(
                id.clone(),
                ProxyEntry {
                    url,
                    headers: sanitize_headers(headers),
                },
            );
        }
        id
    }

    pub async fn proxy_url_for(&self, id: &str) -> AppResult<String> {
        let base = self.ensure_base().await?;
        Ok(format!("{base}/pstream/{id}"))
    }

    pub async fn ensure_base(&self) -> AppResult<String> {
        {
            let guard = self.base.read().await;
            if let Some(base) = guard.as_ref() {
                return Ok(base.base_url.clone());
            }
        }
        self.start().await
    }

    async fn start(&self) -> AppResult<String> {
        let token = crate::proxy::random_hex(32);
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .map_err(|_| {
                AppError::media_playback_proxy("The extension stream proxy could not start.")
            })?;
        let addr: SocketAddr = listener.local_addr().map_err(|_| {
            AppError::media_playback_proxy("The extension stream proxy has no address.")
        })?;
        let port = addr.port();
        let base_url = format!("http://127.0.0.1:{port}/{token}");
        let state = ProxyState {
            token: token.clone(),
            port,
            entries: Arc::clone(&self.entries),
            client: self.client.clone(),
            permits: Arc::clone(&self.permits),
        };
        let app = Router::new()
            .fallback(any(handle_pstream))
            .with_state(Arc::new(state));
        let (shutdown, signal) = oneshot::channel::<()>();
        tokio::spawn(async move {
            let _ = axum::serve(listener, app)
                .with_graceful_shutdown(async move {
                    let _ = signal.await;
                })
                .await;
        });
        // Keep the sender alive for the lifetime of the proxy. Dropping it
        // here would resolve the graceful-shutdown signal at once and the
        // loopback server would close before the first playlist request.
        *self.shutdown.lock().await = Some(shutdown);
        {
            let mut guard = self.base.write().await;
            *guard = Some(ProxyBase {
                base_url: base_url.clone(),
            });
        }
        Ok(base_url)
    }

    /// Probe one validated source row. The URL and headers come from Rust's
    /// resolve result, never from the page. A probe that runs past its budget
    /// leaves the row unknown: it was slow, not proven dead.
    pub async fn probe(
        &self,
        url: &Url,
        headers: &[(String, String)],
        needs_proxy: bool,
        kind: ProbeKind,
        timeout: Duration,
    ) -> ProbeOutcome {
        match tokio::time::timeout(timeout, self.probe_fetch(url, headers, needs_proxy, kind)).await
        {
            Ok(outcome) => outcome,
            Err(_) => ProbeOutcome::unknown("timeout"),
        }
    }

    async fn probe_fetch(
        &self,
        url: &Url,
        headers: &[(String, String)],
        needs_proxy: bool,
        kind: ProbeKind,
    ) -> ProbeOutcome {
        let (fetch_url, direct) = if needs_proxy || !headers.is_empty() {
            let id = self.register(url.clone(), headers.to_vec());
            match self.proxy_url_for(&id).await {
                Ok(fetch_url) => (fetch_url, false),
                Err(_) => return ProbeOutcome::unknown("unprobed"),
            }
        } else {
            (url.to_string(), true)
        };
        // A fresh builder per attempt keeps the second GET independent of the
        // ranged one. Direct probes look like a browser; proxies already carry
        // the row's stored headers on the upstream fetch.
        let request = |range: bool| {
            let mut request = self
                .client
                .get(&fetch_url)
                .header(ACCEPT_ENCODING, "identity");
            if direct {
                request = request.header(reqwest::header::USER_AGENT, BROWSER_USER_AGENT);
            }
            if range {
                request = request.header(RANGE, "bytes=0-0");
            }
            request
        };
        match kind {
            ProbeKind::Hls => {
                let mut response = match request(false).send().await {
                    Ok(response) => response,
                    Err(_) => return ProbeOutcome::dead("request failed"),
                };
                let status = response.status();
                if status != reqwest::StatusCode::OK {
                    return ProbeOutcome::dead(format!("status {}", status.as_u16()));
                }
                // The proxy has already rewritten this playlist. Its body is
                // the same one the player will get, so sniff it here.
                let prefix = take_prefix(&mut response, PLAYLIST_PEEK_BYTES).await;
                if playlist_prefix(&prefix) {
                    ProbeOutcome::alive()
                } else {
                    ProbeOutcome::dead("not a playlist")
                }
            }
            ProbeKind::Mp4 => {
                let mut response = match request(true).send().await {
                    Ok(response) => response,
                    Err(_) => return ProbeOutcome::dead("request failed"),
                };
                let ranged_status = response.status();
                // Some file hosts reject a one byte Range with 403, 416 or a
                // gateway error while serving the same file to a plain GET.
                // A range rejection says nothing about whether the file plays.
                let retry_plain = ranged_status == reqwest::StatusCode::FORBIDDEN
                    || ranged_status == reqwest::StatusCode::RANGE_NOT_SATISFIABLE
                    || ranged_status.is_server_error();
                if retry_plain {
                    response = match request(false).send().await {
                        Ok(response) => response,
                        Err(_) => return ProbeOutcome::dead("request failed"),
                    };
                }
                let status = response.status();
                if !status.is_success() {
                    return ProbeOutcome::dead(format!("status {}", status.as_u16()));
                }
                let content_type = response
                    .headers()
                    .get(CONTENT_TYPE)
                    .and_then(|value| value.to_str().ok())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                let video_ish = content_type.contains("video/")
                    || content_type.contains("application/octet-stream")
                    || content_type.contains("mp4")
                    || content_type.contains("webm");
                // One byte is enough. Dropping the response here aborts the
                // rest of the download, exactly as a player seek would.
                let prefix = take_prefix(&mut response, 1).await;
                if video_ish || !prefix.is_empty() {
                    ProbeOutcome::alive()
                } else {
                    ProbeOutcome::dead("empty response")
                }
            }
        }
    }
}

impl Default for PstreamProxy {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone)]
struct ProxyState {
    token: String,
    port: u16,
    entries: Arc<Mutex<HashMap<String, ProxyEntry>>>,
    client: reqwest::Client,
    permits: Arc<tokio::sync::Semaphore>,
}

async fn handle_pstream(State(state): State<Arc<ProxyState>>, request: Request) -> Response {
    if !host_allowed(request.headers(), state.port) {
        return plain(StatusCode::FORBIDDEN, "Invalid proxy host.");
    }
    if request.method() == Method::OPTIONS {
        return cors_preflight();
    }
    if *request.method() != Method::GET && *request.method() != Method::HEAD {
        return plain(
            StatusCode::METHOD_NOT_ALLOWED,
            "Only GET and HEAD are proxied.",
        );
    }
    let path = request.uri().path().to_string();
    let Some(id) = request_id(&path, &state.token) else {
        return plain(
            StatusCode::NOT_FOUND,
            "No extension stream matches this path.",
        );
    };
    if query_has_token(request.uri().query()) {
        return plain(
            StatusCode::BAD_REQUEST,
            "The proxy does not accept a token query.",
        );
    }
    let entry = {
        let entries = state.entries.lock().await;
        entries.get(&id).cloned()
    };
    let Some(entry) = entry else {
        return plain(StatusCode::NOT_FOUND, "That extension stream is unknown.");
    };
    let permit = match state.permits.clone().try_acquire_owned() {
        Ok(permit) => permit,
        Err(_) => return plain(StatusCode::SERVICE_UNAVAILABLE, "The proxy is busy."),
    };
    let head = *request.method() == Method::HEAD;
    let is_playlist_hint = entry.url.path().to_ascii_lowercase().ends_with(".m3u8");
    let mut upstream = entry.url.clone();
    for _ in 0..=MAX_REDIRECTS {
        let mut response = match send_upstream(
            &state.client,
            &upstream,
            &entry.headers,
            request.headers(),
            head,
            is_playlist_hint,
        )
        .await
        {
            Ok(response) => response,
            Err(_) => return plain(StatusCode::BAD_GATEWAY, "The stream request failed."),
        };
        if response.status().is_redirection() {
            let Some(location) = response.headers().get(reqwest::header::LOCATION) else {
                return plain(StatusCode::BAD_GATEWAY, "The media redirect had no target.");
            };
            let Ok(location) = location.to_str() else {
                return plain(StatusCode::BAD_GATEWAY, "The media redirect was invalid.");
            };
            let Ok(next) = upstream.join(location) else {
                return plain(StatusCode::BAD_GATEWAY, "The media redirect was invalid.");
            };
            if !same_origin(&upstream, &next) {
                return plain(
                    StatusCode::BAD_GATEWAY,
                    "The media redirect left the server origin.",
                );
            }
            upstream = next;
            continue;
        }
        if head {
            return forward_response(response, head, permit, Vec::new()).await;
        }
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("")
            .to_ascii_lowercase();
        // A youplex style proxy hides the .m3u8 suffix behind /proxy?url= and
        // some file hosts label their playlists as text/html. Read a small
        // prefix so the body can decide what it is before anything is streamed.
        let prefix = take_prefix(&mut response, PLAYLIST_PEEK_BYTES).await;
        let looks_playlist = is_playlist_hint
            || content_type.contains("mpegurl")
            || upstream.path().to_ascii_lowercase().ends_with(".m3u8")
            || playlist_prefix(&prefix);
        if looks_playlist && response.status().is_success() {
            return forward_playlist(response, permit, &state, &entry, &upstream, prefix).await;
        }
        let looks_subtitle = entry.url.path().to_ascii_lowercase().ends_with(".vtt")
            || entry.url.path().to_ascii_lowercase().ends_with(".srt")
            || content_type.contains("vtt")
            || content_type.contains("srt")
            || content_type.contains("text/plain");
        if looks_subtitle && response.status().is_success() {
            return forward_subtitle(response, permit, prefix).await;
        }
        return forward_response(response, head, permit, prefix).await;
    }
    plain(
        StatusCode::BAD_GATEWAY,
        "The media server redirected too many times.",
    )
}

fn request_id(path: &str, token: &str) -> Option<String> {
    let path = path.strip_prefix('/')?;
    let (first, rest) = path.split_once('/')?;
    if !constant_time_eq(first.as_bytes(), token.as_bytes()) {
        return None;
    }
    let rest = rest.strip_prefix("pstream/")?;
    if rest.is_empty() || rest.contains('/') || rest.contains('?') || rest.contains('#') {
        return None;
    }
    if rest.len() != 16 || !rest.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some(rest.to_string())
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for (a, b) in left.iter().zip(right.iter()) {
        diff |= a ^ b;
    }
    diff == 0
}

fn host_allowed(headers: &HeaderMap, port: u16) -> bool {
    headers
        .get(HOST)
        .and_then(|value| value.to_str().ok())
        .map(|value| value == format!("127.0.0.1:{port}") || value == format!("localhost:{port}"))
        .unwrap_or(false)
}

fn query_has_token(query: Option<&str>) -> bool {
    let Some(query) = query else {
        return false;
    };
    url::form_urlencoded::parse(query.as_bytes())
        .any(|(name, _)| name.eq_ignore_ascii_case("X-Plex-Token"))
}

fn sanitize_headers(headers: Vec<(String, String)>) -> Vec<(String, String)> {
    headers
        .into_iter()
        .filter_map(|(name, value)| {
            let name = name.trim().to_ascii_lowercase();
            if !matches!(
                name.as_str(),
                "accept" | "accept-language" | "referer" | "origin" | "user-agent"
            ) {
                return None;
            }
            let cleaned = value.replace(['\r', '\n', '\0'], "").trim().to_string();
            if cleaned.is_empty() || cleaned.len() > 1024 {
                return None;
            }
            Some((name, cleaned))
        })
        .take(16)
        .collect()
}

fn same_origin(left: &Url, right: &Url) -> bool {
    left.scheme() == right.scheme()
        && left.host_str() == right.host_str()
        && left.port_or_known_default() == right.port_or_known_default()
}

async fn send_upstream(
    client: &reqwest::Client,
    url: &Url,
    headers: &[(String, String)],
    incoming: &HeaderMap,
    head: bool,
    is_playlist: bool,
) -> Result<reqwest::Response, reqwest::Error> {
    let method = if head {
        reqwest::Method::HEAD
    } else {
        reqwest::Method::GET
    };
    let mut request = client
        .request(method, url.clone())
        .header(ACCEPT_ENCODING, "identity");
    for (name, value) in headers {
        request = request.header(name.as_str(), value.as_str());
    }
    if !is_playlist {
        if let Some(value) = incoming.get(RANGE) {
            request = request.header(RANGE, value);
        }
        if let Some(value) = incoming.get(IF_RANGE) {
            request = request.header(IF_RANGE, value);
        }
    }
    if headers.is_empty() {
        request = request.header(ACCEPT, "*/*");
    }
    request.send().await
}

/// Pull a small prefix off the front of a response. The caller carries it into
/// the buffered or streaming forwarder so no byte is lost.
async fn take_prefix(response: &mut reqwest::Response, want: usize) -> Vec<u8> {
    let mut prefix = Vec::with_capacity(want);
    while prefix.len() < want {
        match response.chunk().await {
            Ok(Some(chunk)) => prefix.extend_from_slice(&chunk),
            _ => break,
        }
    }
    prefix
}

/// A BOM and leading blank lines are legal before the first HLS tag.
fn playlist_prefix(prefix: &[u8]) -> bool {
    let body = prefix.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(prefix);
    let body = body
        .iter()
        .position(|byte| !byte.is_ascii_whitespace())
        .map(|index| &body[index..])
        .unwrap_or(body);
    body.starts_with(b"#EXTM3U")
}

fn forwarded_headers(response: &reqwest::Response) -> HeaderMap {
    let mut headers = HeaderMap::new();
    for name in FORWARDED_HEADERS.iter().copied() {
        if let Some(value) = response.headers().get(name) {
            if let Ok(name) = name.parse::<axum::http::HeaderName>() {
                if let Ok(value) = HeaderValue::from_bytes(value.as_bytes()) {
                    headers.insert(name, value);
                }
            }
        }
    }
    headers.insert(ACCESS_CONTROL_ALLOW_ORIGIN, HeaderValue::from_static("*"));
    headers.insert(
        ACCESS_CONTROL_EXPOSE_HEADERS,
        HeaderValue::from_static("Content-Length, Content-Range, Accept-Ranges"),
    );
    headers
}

async fn forward_response(
    response: reqwest::Response,
    head: bool,
    permit: tokio::sync::OwnedSemaphorePermit,
    prefix: Vec<u8>,
) -> Response {
    let status =
        StatusCode::from_u16(response.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
    let headers = forwarded_headers(&response);
    let cap = MAX_STREAM_BYTES;
    if response.content_length().is_some_and(|length| length > cap) {
        return plain(
            StatusCode::BAD_GATEWAY,
            "The extension response is too large.",
        );
    }
    if head {
        return build_response(status, headers, Body::empty());
    }
    let stream = response
        .bytes_stream()
        .map(|item| item.map(|bytes| bytes.to_vec()));
    let limited = futures_util::stream::try_unfold(
        (stream, cap, permit, Some(prefix)),
        |(mut stream, remaining, permit, first)| async move {
            let bytes = match first {
                Some(bytes) => bytes,
                None => match stream.next().await {
                    None => return Ok(None),
                    Some(Err(_)) => return Err(std::io::Error::other("upstream stream failed")),
                    Some(Ok(bytes)) => bytes,
                },
            };
            if bytes.len() as u64 > remaining {
                return Err(std::io::Error::other("upstream body exceeded the cap"));
            }
            let left = remaining - bytes.len() as u64;
            Ok(Some((bytes, (stream, left, permit, None))))
        },
    );
    build_response(status, headers, Body::from_stream(limited))
}

async fn forward_subtitle(
    response: reqwest::Response,
    permit: tokio::sync::OwnedSemaphorePermit,
    prefix: Vec<u8>,
) -> Response {
    let _permit = permit;
    let status =
        StatusCode::from_u16(response.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
    let mut headers = forwarded_headers(&response);
    headers.remove(CONTENT_LENGTH);
    headers.remove("content-encoding");
    headers.remove("content-range");
    headers.remove("accept-ranges");
    headers.insert(
        CONTENT_TYPE,
        HeaderValue::from_static("text/vtt; charset=utf-8"),
    );
    if response
        .content_length()
        .is_some_and(|length| length > MAX_SUBTITLE_BYTES)
    {
        return plain(
            StatusCode::BAD_GATEWAY,
            "The extension subtitle is too large.",
        );
    }
    let rest = match response.bytes().await {
        Ok(bytes) => bytes,
        Err(_) => return plain(StatusCode::BAD_GATEWAY, "The subtitle request failed."),
    };
    let mut bytes = Vec::with_capacity(prefix.len() + rest.len());
    bytes.extend_from_slice(&prefix);
    bytes.extend_from_slice(&rest);
    if bytes.len() as u64 > MAX_SUBTITLE_BYTES {
        return plain(
            StatusCode::BAD_GATEWAY,
            "The extension subtitle is too large.",
        );
    }
    let text = match String::from_utf8(bytes.to_vec()) {
        Ok(text) => text,
        Err(_) => {
            return plain(
                StatusCode::BAD_GATEWAY,
                "The extension subtitle is not text.",
            )
        }
    };
    let Some(vtt) = srt_to_vtt(&text) else {
        return plain(
            StatusCode::BAD_GATEWAY,
            "The extension subtitle is not WebVTT or SRT.",
        );
    };
    if let Ok(length) = HeaderValue::from_str(&vtt.len().to_string()) {
        headers.insert(CONTENT_LENGTH, length);
    }
    build_response(status, headers, Body::from(vtt))
}

async fn forward_playlist(
    response: reqwest::Response,
    permit: tokio::sync::OwnedSemaphorePermit,
    state: &ProxyState,
    entry: &ProxyEntry,
    upstream: &Url,
    prefix: Vec<u8>,
) -> Response {
    let _permit = permit;
    let status =
        StatusCode::from_u16(response.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
    let mut headers = forwarded_headers(&response);
    if response
        .content_length()
        .is_some_and(|length| length > MAX_PLAYLIST_BYTES)
    {
        return plain(
            StatusCode::BAD_GATEWAY,
            "The extension playlist is too large.",
        );
    }
    let rest = match response.bytes().await {
        Ok(bytes) => bytes,
        Err(_) => return plain(StatusCode::BAD_GATEWAY, "The stream request failed."),
    };
    let mut bytes = Vec::with_capacity(prefix.len() + rest.len());
    bytes.extend_from_slice(&prefix);
    bytes.extend_from_slice(&rest);
    if bytes.len() as u64 > MAX_PLAYLIST_BYTES {
        return plain(
            StatusCode::BAD_GATEWAY,
            "The extension playlist is too large.",
        );
    }
    let text = match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(_) => {
            return plain(
                StatusCode::BAD_GATEWAY,
                "The extension playlist is not text.",
            )
        }
    };
    let proxy_base = format!("http://127.0.0.1:{}/{}", state.port, state.token);
    let rewritten = match rewrite_playlist(
        &text,
        upstream,
        &proxy_base,
        &state.entries,
        &entry.headers,
    )
    .await
    {
        Ok(rewritten) => rewritten,
        Err(()) => {
            return plain(
                StatusCode::BAD_GATEWAY,
                "The extension playlist pointed outside its origin.",
            )
        }
    };
    if let Ok(length) = HeaderValue::from_str(&rewritten.len().to_string()) {
        headers.insert(CONTENT_LENGTH, length);
    }
    // A host that serves a playlist as text/html would otherwise hand the
    // player a rewritten manifest with a lying content type.
    let is_mpegurl = headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.to_ascii_lowercase().contains("mpegurl"));
    if !is_mpegurl {
        headers.insert(
            CONTENT_TYPE,
            HeaderValue::from_static("application/vnd.apple.mpegurl"),
        );
    }
    build_response(status, headers, Body::from(rewritten))
}

async fn rewrite_playlist(
    body: &str,
    playlist_url: &Url,
    proxy_base: &str,
    entries: &Arc<Mutex<HashMap<String, ProxyEntry>>>,
    headers: &[(String, String)],
) -> Result<String, ()> {
    let mut output = String::with_capacity(body.len() + 128);
    let mut wrote = false;
    for line in body.lines() {
        if wrote {
            output.push('\n');
        }
        let rewritten =
            rewrite_playlist_line(line, playlist_url, proxy_base, entries, headers).await?;
        output.push_str(&rewritten);
        wrote = true;
    }
    if body.ends_with('\n') && wrote {
        output.push('\n');
    }
    Ok(output)
}

async fn rewrite_playlist_line(
    line: &str,
    playlist_url: &Url,
    proxy_base: &str,
    entries: &Arc<Mutex<HashMap<String, ProxyEntry>>>,
    headers: &[(String, String)],
) -> Result<String, ()> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Ok(line.to_string());
    }
    if trimmed.starts_with('#') {
        if !line.contains("URI=\"") {
            return Ok(line.to_string());
        }
        let mut out = String::with_capacity(line.len() + 64);
        let mut cursor = 0;
        while let Some(relative) = line[cursor..].find("URI=\"") {
            let start = cursor + relative + 5;
            let Some(end_relative) = line[start..].find('"') else {
                return Err(());
            };
            let end = start + end_relative;
            out.push_str(&line[cursor..start]);
            let rewritten = register_rewritten_url(
                &line[start..end],
                playlist_url,
                proxy_base,
                entries,
                headers,
            )
            .await?;
            out.push_str(&rewritten);
            cursor = end;
        }
        out.push_str(&line[cursor..]);
        return Ok(out);
    }
    register_rewritten_url(trimmed, playlist_url, proxy_base, entries, headers).await
}

async fn register_rewritten_url(
    raw: &str,
    playlist_url: &Url,
    proxy_base: &str,
    entries: &Arc<Mutex<HashMap<String, ProxyEntry>>>,
    headers: &[(String, String)],
) -> Result<String, ()> {
    let mut trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(raw.to_string());
    }
    // `./720.m3u8` is a sibling reference, not an escape. Strip the leading
    // dot segments before the checks below; `../` is still rejected.
    while let Some(rest) = trimmed.strip_prefix("./") {
        trimmed = rest;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("data:") || lower.starts_with("skd:") {
        return Err(());
    }
    if trimmed.contains('#') {
        return Err(());
    }
    if let Some((scheme, _)) = trimmed.split_once(':') {
        if !scheme.is_empty()
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
            && (lower.starts_with("http://") || lower.starts_with("https://"))
        {
            let url = Url::parse(trimmed).map_err(|_| ())?;
            if url.scheme() != "https" {
                return Err(());
            }
            if !same_origin_for_hls(playlist_url, &url) {
                return Err(());
            }
            let id = crate::proxy::random_hex(8);
            {
                let mut guard = entries.lock().await;
                guard.insert(
                    id.clone(),
                    ProxyEntry {
                        url,
                        headers: headers.to_vec(),
                    },
                );
            }
            return Ok(format!("{proxy_base}/pstream/{id}"));
        }
        if !scheme.is_empty()
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        {
            return Err(());
        }
    }
    if trimmed
        .split('/')
        .any(|segment| segment == ".." || segment == ".")
    {
        return Err(());
    }
    let (path, query) = match trimmed.split_once('?') {
        Some((path, query)) => (path, Some(query)),
        None => (trimmed, None),
    };
    if path.is_empty() {
        return Err(());
    }
    let mut resolved = playlist_url.clone();
    if let Some(base) = playlist_url.path().rsplit_once('/') {
        let prefix = base.0;
        let mut url = playlist_url.clone();
        let joined = if path.starts_with('/') {
            path.to_string()
        } else if prefix.is_empty() || prefix == "/" {
            format!("/{path}")
        } else {
            format!("{prefix}/{path}")
        };
        url.set_path(&joined);
        url.set_query(query);
        url.set_fragment(None);
        resolved = url;
    }
    if resolved.scheme() != "https" && !resolved.scheme().starts_with("http") {
        return Err(());
    }
    let id = crate::proxy::random_hex(8);
    {
        let mut guard = entries.lock().await;
        guard.insert(
            id.clone(),
            ProxyEntry {
                url: resolved,
                headers: headers.to_vec(),
            },
        );
    }
    Ok(format!("{proxy_base}/pstream/{id}"))
}

fn same_origin_for_hls(playlist: &Url, candidate: &Url) -> bool {
    playlist.scheme() == candidate.scheme()
        && playlist.host_str() == candidate.host_str()
        && playlist.port_or_known_default() == candidate.port_or_known_default()
}

fn srt_to_vtt(body: &str) -> Option<String> {
    let text = body
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let trimmed = text.trim_start();
    if trimmed.to_ascii_uppercase().starts_with("WEBVTT") {
        let mut output = trimmed.to_string();
        if !output.ends_with('\n') {
            output.push('\n');
        }
        return Some(output);
    }
    let mut cues = Vec::new();
    for block in text.split("\n\n") {
        let lines: Vec<&str> = block
            .lines()
            .map(str::trim_end)
            .filter(|line| !line.trim().is_empty())
            .collect();
        if lines.is_empty() {
            continue;
        }
        let start = if lines[0]
            .trim()
            .chars()
            .all(|character| character.is_ascii_digit())
            && lines.len() > 1
        {
            1
        } else {
            0
        };
        let Some(time) = lines.get(start) else {
            continue;
        };
        let time_parts: Vec<&str> = time.split_whitespace().collect();
        if time_parts.len() < 3 || time_parts[1] != "-->" {
            continue;
        }
        let mut cue = format!(
            "{} --> {} line:85%",
            time_parts[0].replace(',', "."),
            time_parts[2].replace(',', ".")
        );
        for line in &lines[start + 1..] {
            cue.push('\n');
            cue.push_str(line);
        }
        cues.push(cue);
    }
    if cues.is_empty() {
        return None;
    }
    Some(format!("WEBVTT\n\n{}\n", cues.join("\n\n")))
}

fn plain(status: StatusCode, message: &'static str) -> Response {
    let mut response = (status, message).into_response();
    response
        .headers_mut()
        .insert(ACCESS_CONTROL_ALLOW_ORIGIN, HeaderValue::from_static("*"));
    response
}

fn cors_preflight() -> Response {
    let mut response = StatusCode::NO_CONTENT.into_response();
    let headers = response.headers_mut();
    headers.insert(
        ACCESS_CONTROL_ALLOW_METHODS,
        HeaderValue::from_static("GET, HEAD"),
    );
    headers.insert(
        ACCESS_CONTROL_ALLOW_HEADERS,
        HeaderValue::from_static("Range, If-Range"),
    );
    headers.insert(ACCESS_CONTROL_MAX_AGE, HeaderValue::from_static("600"));
    response
}

fn build_response(status: StatusCode, headers: HeaderMap, body: Body) -> Response {
    let mut response = Response::new(body);
    *response.status_mut() = status;
    for (name, value) in headers.iter() {
        response.headers_mut().insert(name.clone(), value.clone());
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proxy_ids_use_the_token_path_shape() {
        assert!(request_id("/abc123/pstream/0123456789abcdef", "abc123").is_some());
        assert!(request_id("/wrong/pstream/0123456789abcdef", "abc123").is_none());
        assert!(request_id("/abc123/pstream/short", "abc123").is_none());
        assert!(request_id("/abc123/pstream/0123456789abcdef/extra", "abc123").is_none());
    }

    #[test]
    fn header_allowlist_keeps_proxy_safe() {
        let cleaned = sanitize_headers(vec![
            ("Referer".to_string(), "https://example.com/".to_string()),
            ("X-Evil".to_string(), "drop".to_string()),
            ("Origin".to_string(), "https://example.com\r\n".to_string()),
            ("User-Agent".to_string(), "".to_string()),
        ]);
        assert_eq!(cleaned.len(), 2);
        assert!(cleaned.iter().all(|(name, _)| name != "x-evil"));
        assert!(cleaned.iter().all(|(_, value)| !value.contains('\n')));
    }

    fn youplex_param(path: &str, name: &str) -> Option<String> {
        let query = path.split_once('?')?.1;
        url::form_urlencoded::parse(query.as_bytes())
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
    }

    fn encode_once(value: &str) -> String {
        url::form_urlencoded::byte_serialize(value.as_bytes()).collect()
    }

    const REFERER: &str = "https://api.youplex.site/";

    fn youplex_query(target: &str) -> String {
        format!(
            "url={}&ref=https%3A%2F%2Fyouplex.site%2F&direct=true&exp=1732384800&sig=a1b2c3d4",
            encode_once(target)
        )
    }

    /// A mock that answers the signed youplex proxy shape. The playlist it
    /// returns names its variants and segments with relative `proxy?url=...`
    /// URLs whose `url` value is a target carrying its own query string. The
    /// target is already percent encoded once; embedding it in the outer `url`
    /// parameter encodes it a second time, just like the live proxy.
    #[tokio::test]
    async fn pstream_proxy_rewrites_nested_queries_and_plays_hls_segments() {
        use crate::jellyfin::mock::{MockJellyfin, Reply};

        // This target is itself a youplex proxy URL with a full query string.
        // Its own values are encoded once, so the outer `url` carries %253A.
        let inner = "https://api.youplex.site/proxy?url=https%3A%2F%2Fcs.cno.global%2Fhls%2Fseg0.ts&ref=https%3A%2F%2Fyouplex.site%2F&direct=true&exp=1732384800&sig=a1b2c3d4";
        assert!(youplex_query(inner).contains("%253A"));

        let mock = MockJellyfin::start(move |request| {
            let target = youplex_param(&request.path, "url").unwrap_or_default();
            if target.contains("master.m3u8") {
                let body = format!(
                    "#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-STREAM-INF:BANDWIDTH=1000000\nproxy?{}\n",
                    youplex_query("https://cs.cno.global/hls/720.m3u8")
                );
                Reply::bytes_with_headers(
                    200,
                    "application/vnd.apple.mpegurl",
                    body.into_bytes(),
                    vec![],
                )
            } else if target.contains("720.m3u8") {
                let body = format!(
                    "#EXTM3U\n#EXT-X-VERSION:3\n#EXTINF:4.000,\nproxy?{}\n",
                    youplex_query(inner)
                );
                Reply::bytes_with_headers(
                    200,
                    "application/vnd.apple.mpegurl",
                    body.into_bytes(),
                    vec![],
                )
            } else {
                Reply::bytes(200, "video/mp2t", vec![0, 1, 2, 3])
            }
        });
        let playlist_url = Url::parse(&format!(
            "{}/proxy?{}",
            mock.base_url().as_str().trim_end_matches('/'),
            youplex_query("https://cs.cno.global/hls/master.m3u8")
        ))
        .expect("playlist url");
        let proxy = PstreamProxy::new();
        let id = proxy.register(
            playlist_url,
            vec![("referer".to_string(), REFERER.to_string())],
        );
        let loopback = proxy.proxy_url_for(&id).await.expect("loopback");

        let client = reqwest::Client::new();
        let response = client.get(&loopback).send().await.expect("playlist fetch");
        assert_eq!(response.status(), reqwest::StatusCode::OK);
        let body = response.text().await.expect("playlist body");
        assert!(body.starts_with("#EXTM3U"), "playlist body: {body}");
        assert!(
            body.contains("/pstream/"),
            "variant was not rewritten: {body}"
        );
        assert!(!body.contains("youplex.site"), "upstream leaked: {body}");
        let rewritten_variant = body
            .lines()
            .map(str::trim)
            .find(|line| line.starts_with("http://127.0.0.1"))
            .expect("rewritten variant url");
        let variant_response = client
            .get(rewritten_variant)
            .send()
            .await
            .expect("variant fetch");
        let variant_body = variant_response.text().await.expect("variant body");
        assert!(variant_body.starts_with("#EXTM3U"));
        assert!(
            !variant_body.contains("youplex.site"),
            "segment leaked: {variant_body}"
        );
        let rewritten_segment = variant_body
            .lines()
            .map(str::trim)
            .find(|line| line.starts_with("http://127.0.0.1"))
            .expect("rewritten segment url");

        let segment = client
            .get(rewritten_segment)
            .send()
            .await
            .expect("segment fetch")
            .bytes()
            .await
            .expect("segment bytes");
        assert_eq!(segment.as_ref(), &[0, 1, 2, 3]);

        let requests = mock.requests();
        let variant_request = requests
            .iter()
            .find(|request| {
                youplex_param(&request.path, "url").as_deref()
                    == Some("https://cs.cno.global/hls/720.m3u8")
            })
            .expect("upstream variant request carried the full target");
        assert_eq!(
            variant_request.headers.get("referer").map(String::as_str),
            Some(REFERER),
            "the stored referer must reach the upstream variant fetch"
        );
        let upstream = requests
            .iter()
            .find(|request| youplex_param(&request.path, "url").as_deref() == Some(inner))
            .expect("upstream segment request carried the full target");
        assert_eq!(
            upstream.headers.get("referer").map(String::as_str),
            Some(REFERER),
            "the stored referer must reach the upstream segment fetch"
        );
        let playlist = requests
            .iter()
            .find(|request| {
                youplex_param(&request.path, "url").as_deref()
                    == Some("https://cs.cno.global/hls/master.m3u8")
            })
            .expect("upstream playlist request");
        assert_eq!(
            playlist.headers.get("referer").map(String::as_str),
            Some(REFERER),
            "the stored referer must reach the upstream playlist fetch"
        );
    }

    /// The caption route shares the proxy. A proxied SRT with nested query
    /// parameters must come back as WebVTT, and the upstream must see the full
    /// target and the stored referer.
    #[tokio::test]
    async fn pstream_proxy_converts_caption_with_nested_query() {
        use crate::jellyfin::mock::{MockJellyfin, Reply};

        let srt_target = "https://api.youplex.site/proxy?url=https%3A%2F%2Fcdn.example.com%2Ffilm.srt&ref=https%3A%2F%2Fyouplex.site%2F&direct=true&exp=1732384800&sig=a1b2c3d4";
        let srt = "1\n00:00:01,000 --> 00:00:02,000\nHello\n";
        let expected = srt_target.to_string();
        let mock = MockJellyfin::start(move |request| {
            assert_eq!(
                youplex_param(&request.path, "url").as_deref(),
                Some(expected.as_str())
            );
            Reply::bytes(200, "text/plain", srt.as_bytes().to_vec())
        });
        let caption_url = Url::parse(&format!(
            "{}/proxy?{}",
            mock.base_url().as_str().trim_end_matches('/'),
            youplex_query(srt_target)
        ))
        .expect("caption url");
        let proxy = PstreamProxy::new();
        let id = proxy.register(
            caption_url,
            vec![("referer".to_string(), REFERER.to_string())],
        );
        let loopback = proxy.proxy_url_for(&id).await.expect("loopback");

        let response = reqwest::Client::new()
            .get(&loopback)
            .send()
            .await
            .expect("caption fetch");
        assert_eq!(response.status(), reqwest::StatusCode::OK);
        let body = response.text().await.expect("caption body");
        assert!(body.starts_with("WEBVTT"), "caption body: {body}");
        assert!(body.contains("00:00:01.000 --> 00:00:02.000 line:85%"));

        let requests = mock.requests();
        let upstream = requests
            .iter()
            .find(|request| youplex_param(&request.path, "url").as_deref() == Some(srt_target))
            .expect("upstream caption request carried the full target");
        assert_eq!(
            upstream.headers.get("referer").map(String::as_str),
            Some(REFERER),
            "the stored referer must reach the upstream caption fetch"
        );
    }

    #[test]
    fn srt_conversion_keeps_webvtt_and_rejects_plain_text() {
        let srt = "1\n00:00:01,000 --> 00:00:02,000\nHi\n";
        let vtt = srt_to_vtt(srt).expect("srt");
        assert!(vtt.starts_with("WEBVTT\n\n"));
        assert!(vtt.contains("00:00:01.000 --> 00:00:02.000 line:85%"));
        let passthrough =
            srt_to_vtt("WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nHi\n").expect("webvtt");
        assert_eq!(passthrough, "WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nHi\n");
        assert!(srt_to_vtt("plain text").is_none());
    }

    /// The live oneshows master is served as `text/html` and names its variants
    /// with `./720.m3u8` style relative paths. A playlist must be recognised by
    /// its `#EXTM3U` body even when the content type lies, and a leading `./`
    /// is a normal sibling reference, not a path escape.
    #[tokio::test]
    async fn pstream_proxy_rewrites_html_typed_master_with_relative_variants() {
        use crate::jellyfin::mock::{MockJellyfin, Reply};

        let master_target = "https://media.example.com/hls/master.m3u8";
        let mock = MockJellyfin::start(move |request| {
            let target = youplex_param(&request.path, "url").unwrap_or_default();
            if target == master_target {
                Reply::bytes_with_headers(
                    200,
                    "text/html; charset=UTF-8",
                    b"#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-STREAM-INF:BANDWIDTH=800000\n./720.m3u8\n"
                        .to_vec(),
                    vec![],
                )
            } else if request.path.starts_with("/720.m3u8") {
                Reply::bytes_with_headers(
                    200,
                    "text/html; charset=UTF-8",
                    b"#EXTM3U\n#EXT-X-VERSION:3\n#EXTINF:4.000,\nseg0.ts\n".to_vec(),
                    vec![],
                )
            } else if request.path.contains("seg0.ts") {
                Reply::bytes(200, "video/mp2t", vec![9, 8, 7, 6])
            } else {
                Reply::status(404)
            }
        });
        let playlist_url = Url::parse(&format!(
            "{}/proxy?{}",
            mock.base_url().as_str().trim_end_matches('/'),
            youplex_query(master_target)
        ))
        .expect("playlist url");
        let proxy = PstreamProxy::new();
        let id = proxy.register(
            playlist_url,
            vec![("referer".to_string(), REFERER.to_string())],
        );
        let loopback = proxy.proxy_url_for(&id).await.expect("loopback");

        let client = reqwest::Client::new();
        let response = client.get(&loopback).send().await.expect("master fetch");
        assert_eq!(response.status(), reqwest::StatusCode::OK);
        let body = response.text().await.expect("master body");
        assert!(
            body.starts_with("#EXTM3U") && body.contains("/pstream/"),
            "html typed master was not rewritten: {body}"
        );
        let variant = body
            .lines()
            .map(str::trim)
            .find(|line| line.starts_with("http://127.0.0.1"))
            .expect("rewritten relative variant");
        let variant_response = client.get(variant).send().await.expect("variant fetch");
        assert_eq!(variant_response.status(), reqwest::StatusCode::OK);
        let variant_body = variant_response.text().await.expect("variant body");
        let segment = variant_body
            .lines()
            .map(str::trim)
            .find(|line| line.starts_with("http://127.0.0.1"))
            .expect("rewritten segment");
        let bytes = client
            .get(segment)
            .send()
            .await
            .expect("segment fetch")
            .bytes()
            .await
            .expect("segment bytes");
        assert_eq!(bytes.as_ref(), &[9, 8, 7, 6]);
    }

    /// A media playlist can carry an init map, an AES key URI, byte ranges and
    /// discontinuity markers. The URI attributes must be rewritten with the
    /// same nested query rule as plain segment lines, and the loopback must
    /// keep Range and 206 forwarding for the segment fetch.
    #[tokio::test]
    async fn pstream_proxy_rewrites_map_key_and_ranges_with_nested_queries() {
        use crate::jellyfin::mock::{MockJellyfin, Reply};

        let map = "https://media.example.com/hls/init.mp4";
        let key = "https://media.example.com/hls/key.bin";
        let target = "https://media.example.com/hls/master.m3u8";
        let mock = MockJellyfin::start(move |request| {
            let wanted = youplex_param(&request.path, "url").unwrap_or_default();
            if wanted == target {
                let body = format!(
                    "#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-MAP:URI=\"proxy?{}\"\n\
                     #EXT-X-KEY:METHOD=AES-128,URI=\"proxy?{}\"\n\
                     #EXT-X-DISCONTINUITY\n#EXTINF:4.000,\n#EXT-X-BYTERANGE:512@0\nproxy?{}\n",
                    youplex_query(map),
                    youplex_query(key),
                    youplex_query("https://media.example.com/hls/seg0.ts")
                );
                Reply::bytes(200, "application/vnd.apple.mpegurl", body.into_bytes())
            } else if wanted == map {
                Reply::bytes(200, "video/mp4", vec![1, 2, 3, 4])
            } else if wanted == key {
                Reply::bytes(200, "application/octet-stream", vec![5, 6, 7, 8])
            } else if request.headers.get("range").map(String::as_str) == Some("bytes=0-1") {
                Reply::bytes_with_headers(
                    206,
                    "video/mp2t",
                    vec![9, 9],
                    vec![
                        ("Accept-Ranges".to_string(), "bytes".to_string()),
                        ("Content-Range".to_string(), "bytes 0-1/4".to_string()),
                    ],
                )
            } else {
                Reply::bytes_with_headers(
                    200,
                    "video/mp2t",
                    vec![9, 9, 9, 9],
                    vec![("Accept-Ranges".to_string(), "bytes".to_string())],
                )
            }
        });
        let playlist_url = Url::parse(&format!(
            "{}/proxy?{}",
            mock.base_url().as_str().trim_end_matches('/'),
            youplex_query(target)
        ))
        .expect("playlist url");
        let proxy = PstreamProxy::new();
        let id = proxy.register(
            playlist_url,
            vec![("referer".to_string(), REFERER.to_string())],
        );
        let loopback = proxy.proxy_url_for(&id).await.expect("loopback");
        let client = reqwest::Client::new();
        let body = client
            .get(&loopback)
            .send()
            .await
            .expect("playlist fetch")
            .text()
            .await
            .expect("playlist body");
        assert!(
            body.contains("#EXT-X-MAP:URI=\"http://127.0.0.1"),
            "map: {body}"
        );
        assert!(
            body.contains("#EXT-X-KEY:METHOD=AES-128,URI=\"http://127.0.0.1"),
            "key: {body}"
        );
        assert!(
            body.contains("#EXT-X-BYTERANGE:512@0"),
            "byterange lost: {body}"
        );
        assert!(
            body.contains("#EXT-X-DISCONTINUITY"),
            "discontinuity lost: {body}"
        );
        assert_eq!(
            body.matches("/pstream/").count(),
            3,
            "map, key and segment must all rewrite: {body}"
        );
        let rewritten: Vec<String> = body
            .match_indices("http://127.0.0.1")
            .map(|(start, _)| {
                let rest = &body[start..];
                let end = rest
                    .find(|c: char| c == '"' || c.is_whitespace())
                    .unwrap_or(rest.len());
                rest[..end].to_string()
            })
            .collect();
        assert_eq!(rewritten.len(), 3, "map, key and segment urls: {body}");
        for url in &rewritten {
            let status = client.get(url).send().await.expect("uri fetch").status();
            assert_eq!(status, reqwest::StatusCode::OK);
        }
        let segment = rewritten[2].clone();
        let ranged = client
            .get(&segment)
            .header(reqwest::header::RANGE, "bytes=0-1")
            .send()
            .await
            .expect("ranged fetch");
        assert_eq!(ranged.status(), reqwest::StatusCode::PARTIAL_CONTENT);
        assert_eq!(
            ranged.headers().get("content-range").unwrap(),
            "bytes 0-1/4"
        );
    }

    /// The rewrite must keep rejecting escapes and foreign hosts.
    #[tokio::test]
    async fn playlist_rewrite_rejects_escape_and_foreign_host() {
        let entries = Arc::new(Mutex::new(HashMap::new()));
        let playlist = Url::parse("https://api.example.com/hls/master.m3u8").expect("playlist");
        for raw in ["../secret.m3u8", "a/../../secret.m3u8", "./../secret.m3u8"] {
            assert!(
                register_rewritten_url(raw, &playlist, "http://127.0.0.1:9/token", &entries, &[])
                    .await
                    .is_err(),
                "escape was accepted: {raw}"
            );
        }
        assert!(
            register_rewritten_url(
                "https://evil.example.com/seg.ts",
                &playlist,
                "http://127.0.0.1:9/token",
                &entries,
                &[]
            )
            .await
            .is_err(),
            "foreign host was accepted"
        );
        assert!(
            entries.lock().await.is_empty(),
            "a rejected url was registered"
        );
    }
}
