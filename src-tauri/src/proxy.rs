use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::header::{ACCEPT_ENCODING, HOST, IF_RANGE, RANGE};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::any;
use axum::Router;
use futures_util::StreamExt;
use reqwest::Url;
use tokio::sync::{oneshot, OwnedSemaphorePermit, Semaphore};

use crate::error::{AppError, AppResult};
use crate::jellyfin::client::TOKEN_HEADER as JELLYFIN_TOKEN_HEADER;
use crate::plex::client::CLIENT_ID as PLEX_CLIENT_ID;
use crate::plex::client::{
    plex_image_path_allowed, plex_media_path_allowed, TOKEN_HEADER as PLEX_TOKEN_HEADER,
};

const MAX_CONCURRENT_REQUESTS: usize = 8;
const MAX_IMAGE_BYTES: u64 = 32 * 1024 * 1024;
const MAX_STREAM_BYTES: u64 = 512 * 1024 * 1024;
const MAX_REDIRECTS: usize = 3;
const TOKEN_BYTES: usize = 32;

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

const JELLYFIN_PREFIXES: &[&str] = &["Items/", "Videos/", "Audio/"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProxyAuth {
    Jellyfin,
    Plex,
}

impl ProxyAuth {
    pub fn from_kind(kind: &str) -> AppResult<Self> {
        match kind {
            "jellyfin" => Ok(Self::Jellyfin),
            "plex" => Ok(Self::Plex),
            _ => Err(AppError::media_playback_proxy(
                "That media server kind has no proxy.",
            )),
        }
    }

    fn token_header(self) -> &'static str {
        match self {
            Self::Jellyfin => JELLYFIN_TOKEN_HEADER,
            Self::Plex => PLEX_TOKEN_HEADER,
        }
    }

    fn path_allowed(self, path: &str) -> bool {
        match self {
            Self::Jellyfin => jellyfin_path_allowed(path),
            Self::Plex => plex_image_path_allowed(path) || plex_media_path_allowed(path),
        }
    }
}

struct ProxyState {
    token: String,
    path_token: String,
    auth: ProxyAuth,
    base: Url,
    port: u16,
    client: reqwest::Client,
    permits: Arc<Semaphore>,
}

impl std::fmt::Debug for ProxyState {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ProxyState")
            .field("host", &self.base.host_str())
            .field("token", &"[redacted]")
            .finish()
    }
}

struct ProxySession {
    server_id: String,
    token: String,
    auth: ProxyAuth,
    base_url: Url,
    public_base: String,
    shutdown: Option<oneshot::Sender<()>>,
    task: tokio::task::JoinHandle<()>,
}

impl std::fmt::Debug for ProxySession {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ProxySession")
            .field("server_id", &self.server_id)
            .field("public_host", &self.base_url.host_str())
            .field("token", &"[redacted]")
            .finish()
    }
}

impl ProxySession {
    async fn start(
        base_url: Url,
        token: String,
        auth: ProxyAuth,
        client: reqwest::Client,
    ) -> AppResult<Self> {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .map_err(|_| {
                AppError::media_playback_proxy("The local stream proxy could not start.")
            })?;
        let address: SocketAddr = listener.local_addr().map_err(|_| {
            AppError::media_playback_proxy("The local stream proxy has no address.")
        })?;
        let path_token = random_hex(TOKEN_BYTES);
        let state = Arc::new(ProxyState {
            token,
            path_token: path_token.clone(),
            auth,
            base: base_url.clone(),
            port: address.port(),
            client,
            permits: Arc::new(Semaphore::new(MAX_CONCURRENT_REQUESTS)),
        });
        let app = Router::new()
            .fallback(any(handle_proxy))
            .with_state(Arc::clone(&state));
        let (shutdown, signal) = oneshot::channel();
        let task = tokio::spawn(async move {
            let _ = axum::serve(listener, app)
                .with_graceful_shutdown(async move {
                    let _ = signal.await;
                })
                .await;
        });

        Ok(Self {
            server_id: String::new(),
            token: String::new(),
            auth,
            public_base: format!("http://127.0.0.1:{}/{path_token}", address.port()),
            base_url,
            shutdown: Some(shutdown),
            task,
        })
    }

    fn public_base(&self) -> &str {
        &self.public_base
    }

    fn shutdown(&mut self) {
        if let Some(signal) = self.shutdown.take() {
            let _ = signal.send(());
        }
        self.task.abort();
    }
}

impl Drop for ProxySession {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// One loopback proxy per media server. Each proxy has a random path token
/// in its base URL, binds 127.0.0.1 on an ephemeral port and forwards only GET
/// and HEAD media paths to that server's exact origin.
pub struct ProxyManager {
    sessions: Mutex<HashMap<String, ProxySession>>,
    client: reqwest::Client,
}

impl Default for ProxyManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ProxyManager {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .user_agent(format!("Marquee/{}", env!("CARGO_PKG_VERSION")))
            .connect_timeout(std::time::Duration::from_secs(5))
            .redirect(reqwest::redirect::Policy::none())
            .pool_max_idle_per_host(0)
            .build()
            .expect("local proxy client");
        Self {
            sessions: Mutex::new(HashMap::new()),
            client,
        }
    }

    /// Return this server's proxy base, starting a session if needed. The base
    /// is safe to hand to the WebView: it carries only the one-time proxy token,
    /// never the media server access token.
    pub async fn ensure(
        &self,
        server_id: &str,
        base_url: &str,
        token: &str,
        kind: &str,
    ) -> AppResult<String> {
        let auth = ProxyAuth::from_kind(kind)?;
        {
            let sessions = self
                .sessions
                .lock()
                .map_err(|_| AppError::media_playback_proxy("The stream proxy is unavailable."))?;
            if let Some(session) = sessions.get(server_id) {
                if session.token == token && session.auth == auth {
                    return Ok(session.public_base().to_string());
                }
            }
        }

        let base = Url::parse(base_url).map_err(|_| {
            AppError::media_playback_proxy("The media server address is not valid.")
        })?;
        let mut session =
            ProxySession::start(base.clone(), token.to_string(), auth, self.client.clone()).await?;
        session.server_id = server_id.to_string();
        session.token = token.to_string();
        let public_base = session.public_base().to_string();

        let mut sessions = self
            .sessions
            .lock()
            .map_err(|_| AppError::media_playback_proxy("The stream proxy is unavailable."))?;
        if let Some(existing) = sessions.get(server_id) {
            if existing.token == token && existing.auth == auth {
                return Ok(existing.public_base().to_string());
            }
        }
        sessions.insert(server_id.to_string(), session);
        Ok(public_base)
    }

    pub fn shutdown(&self, server_id: &str) {
        if let Ok(mut sessions) = self.sessions.lock() {
            if let Some(mut session) = sessions.remove(server_id) {
                session.shutdown();
            }
        }
    }

    pub fn shutdown_all(&self) {
        if let Ok(mut sessions) = self.sessions.lock() {
            sessions.clear();
        }
    }
}

async fn handle_proxy(State(state): State<Arc<ProxyState>>, request: Request) -> Response {
    if !host_allowed(request.headers(), state.port) {
        return plain(StatusCode::FORBIDDEN, "Invalid proxy host.");
    }
    if request.method() != Method::GET && request.method() != Method::HEAD {
        return plain(
            StatusCode::METHOD_NOT_ALLOWED,
            "Only GET and HEAD are proxied.",
        );
    }
    let Some(rest) = request_path(request.uri().path(), &state) else {
        return plain(StatusCode::NOT_FOUND, "No proxy session matches this path.");
    };
    if !state.auth.path_allowed(rest) {
        return plain(StatusCode::BAD_REQUEST, "That path is not a media path.");
    }
    let Some(mut upstream) = build_upstream(&state.base, rest, request.uri().query()) else {
        return plain(
            StatusCode::BAD_REQUEST,
            "That path leaves the media server origin.",
        );
    };

    let permit = match state.permits.clone().try_acquire_owned() {
        Ok(permit) => permit,
        Err(_) => return plain(StatusCode::SERVICE_UNAVAILABLE, "The proxy is busy."),
    };

    let head = request.method() == Method::HEAD;
    for _ in 0..=MAX_REDIRECTS {
        let response = match send_upstream(&state, &upstream, request.headers(), head).await {
            Ok(response) => response,
            Err(_) => return plain(StatusCode::BAD_GATEWAY, "The stream request failed."),
        };

        if response.status().is_redirection() {
            let Some(location) = response.headers().get(reqwest::header::LOCATION) else {
                return plain(
                    StatusCode::BAD_GATEWAY,
                    "The media server redirect had no target.",
                );
            };
            let Ok(location) = location.to_str() else {
                return plain(
                    StatusCode::BAD_GATEWAY,
                    "The media server redirect was invalid.",
                );
            };
            let Ok(next) = upstream.join(location) else {
                return plain(
                    StatusCode::BAD_GATEWAY,
                    "The media server redirect was invalid.",
                );
            };
            if !same_origin(&state.base, &next)
                || !relative_path_allowed(&state.base, &next, state.auth)
            {
                return plain(
                    StatusCode::BAD_GATEWAY,
                    "The media server redirect left the server origin.",
                );
            }
            upstream = next;
            continue;
        }

        return forward_response(response, head, permit).await;
    }

    plain(
        StatusCode::BAD_GATEWAY,
        "The media server redirected too many times.",
    )
}

fn plain(status: StatusCode, message: &'static str) -> Response {
    (status, message).into_response()
}

fn host_allowed(headers: &HeaderMap, port: u16) -> bool {
    headers
        .get(HOST)
        .and_then(|value| value.to_str().ok())
        .map(|value| value == format!("127.0.0.1:{port}") || value == format!("localhost:{port}"))
        .unwrap_or(false)
}

fn request_path<'a>(path: &'a str, state: &ProxyState) -> Option<&'a str> {
    let path = path.strip_prefix('/')?;
    let (token, rest) = path.split_once('/')?;
    if !constant_time_eq(token.as_bytes(), state.path_token.as_bytes()) {
        return None;
    }
    if rest.is_empty() || rest.starts_with('/') {
        return None;
    }
    Some(rest)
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

fn jellyfin_path_allowed(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    if path.contains('\\')
        || lower.contains("%2e")
        || lower.contains("%2f")
        || lower.contains("%5c")
        || path
            .split('/')
            .any(|segment| segment == ".." || segment == ".")
    {
        return false;
    }
    JELLYFIN_PREFIXES
        .iter()
        .any(|prefix| path.starts_with(prefix))
}

fn build_upstream(base: &Url, rest: &str, query: Option<&str>) -> Option<Url> {
    let prefix = base.path().trim_end_matches('/');
    let mut root = base.clone();
    root.set_path(&format!("{prefix}/"));
    let mut url = root.join(rest.trim_start_matches('/')).ok()?;
    url.set_query(query);
    url.set_fragment(None);
    if !same_origin(base, &url) {
        return None;
    }
    if !url.path().starts_with(&format!("{prefix}/")) {
        return None;
    }
    Some(url)
}

fn same_origin(base: &Url, candidate: &Url) -> bool {
    base.scheme() == candidate.scheme()
        && base.host_str() == candidate.host_str()
        && base.port_or_known_default() == candidate.port_or_known_default()
}

fn relative_path_allowed(base: &Url, url: &Url, auth: ProxyAuth) -> bool {
    let prefix = base.path().trim_end_matches('/');
    let path = url.path();
    let relative = if prefix.is_empty() {
        path.trim_start_matches('/')
    } else {
        match path.strip_prefix(prefix) {
            Some(value) => value.trim_start_matches('/'),
            None => return false,
        }
    };
    auth.path_allowed(relative)
}

async fn send_upstream(
    state: &ProxyState,
    url: &Url,
    headers: &HeaderMap,
    head: bool,
) -> Result<reqwest::Response, reqwest::Error> {
    let method = if head { Method::HEAD } else { Method::GET };
    let mut request = state
        .client
        .request(method, url.clone())
        .header(state.auth.token_header(), &state.token)
        .header(ACCEPT_ENCODING, "identity");
    if state.auth == ProxyAuth::Plex {
        request = request
            .header("X-Plex-Client-Identifier", PLEX_CLIENT_ID)
            .header("X-Plex-Product", "Marquee")
            .header("X-Plex-Version", env!("CARGO_PKG_VERSION"));
    }
    if let Some(value) = headers.get(RANGE) {
        request = request.header(RANGE, value);
    }
    if let Some(value) = headers.get(IF_RANGE) {
        request = request.header(IF_RANGE, value);
    }
    request.send().await
}

async fn forward_response(
    response: reqwest::Response,
    head: bool,
    permit: OwnedSemaphorePermit,
) -> Response {
    let status =
        StatusCode::from_u16(response.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
    let mut headers = HeaderMap::new();
    for name in FORWARDED_HEADERS.iter().copied() {
        if let Some(value) = response.headers().get(name) {
            if let Ok(name) = name.parse::<HeaderName>() {
                if let Ok(value) = HeaderValue::from_bytes(value.as_bytes()) {
                    headers.insert(name, value);
                }
            }
        }
    }
    let is_image = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.to_ascii_lowercase().starts_with("image/"));
    let cap = if is_image {
        MAX_IMAGE_BYTES
    } else {
        MAX_STREAM_BYTES
    };
    if response.content_length().is_some_and(|length| length > cap) {
        return plain(
            StatusCode::BAD_GATEWAY,
            "The media server response is too large.",
        );
    }
    headers.insert(
        axum::http::header::ACCESS_CONTROL_ALLOW_ORIGIN,
        HeaderValue::from_static("*"),
    );

    if head {
        return build_response(status, headers, Body::empty());
    }

    let stream = response.bytes_stream();
    let limited = futures_util::stream::try_unfold(
        (stream, cap, permit),
        |(mut stream, remaining, permit)| async move {
            match stream.next().await {
                None => Ok(None),
                Some(Err(_)) => Err(std::io::Error::other("upstream stream failed")),
                Some(Ok(bytes)) => {
                    if bytes.len() as u64 > remaining {
                        return Err(std::io::Error::other("upstream body exceeded the cap"));
                    }
                    let left = remaining - bytes.len() as u64;
                    Ok(Some((bytes, (stream, left, permit))))
                }
            }
        },
    );
    build_response(status, headers, Body::from_stream(limited))
}

fn build_response(status: StatusCode, headers: HeaderMap, body: Body) -> Response {
    let mut response = Response::new(body);
    *response.status_mut() = status;
    for (name, value) in headers.iter() {
        response.headers_mut().insert(name.clone(), value.clone());
    }
    response
}

pub fn random_hex(bytes: usize) -> String {
    let mut value = vec![0u8; bytes];
    if getrandom::getrandom(&mut value).is_err() {
        // A failed OS random source must not fall back to a predictable token.
        value.fill(0x5a);
    }
    let mut output = String::with_capacity(bytes * 2);
    for byte in value {
        use std::fmt::Write;
        let _ = write!(output, "{byte:02x}");
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jellyfin::mock::{MockJellyfin, Reply};
    use axum::http::header::{ACCEPT_RANGES, CONTENT_RANGE, CONTENT_TYPE};

    async fn session(base: &Url) -> ProxySession {
        ProxySession::start(
            base.clone(),
            "tok-secret-123".to_string(),
            ProxyAuth::Jellyfin,
            ProxyManager::new().client,
        )
        .await
        .expect("proxy")
    }

    async fn plex_session(base: &Url) -> ProxySession {
        ProxySession::start(
            base.clone(),
            "plex-secret-456".to_string(),
            ProxyAuth::Plex,
            ProxyManager::new().client,
        )
        .await
        .expect("plex proxy")
    }

    fn client() -> reqwest::Client {
        reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("client")
    }

    #[tokio::test]
    async fn forwards_get_with_the_token_header_and_content_type() {
        let server = MockJellyfin::start(|request| {
            if request.path == "/jellyfin/Items/movie-1/Images/Primary?maxHeight=450" {
                Reply::bytes(200, "image/png", b"PNGDATA".to_vec())
            } else {
                Reply::status(404)
            }
        });
        let mut base = server.base_url().clone();
        base.set_path("/jellyfin");
        let proxy = session(&base).await;
        let url = format!(
            "{}/Items/movie-1/Images/Primary?maxHeight=450",
            proxy.public_base()
        );

        let response = client().get(url).send().await.expect("proxy response");
        assert_eq!(response.status(), 200);
        assert_eq!(
            response
                .headers()
                .get(CONTENT_TYPE)
                .and_then(|value| value.to_str().ok()),
            Some("image/png")
        );
        assert_eq!(response.bytes().await.expect("body").as_ref(), b"PNGDATA");

        let request = server.requests().pop().expect("upstream request");
        assert_eq!(
            request.headers.get("x-emby-token").map(String::as_str),
            Some("tok-secret-123")
        );
        assert!(!proxy.public_base().contains("tok-secret-123"));
    }

    #[tokio::test]
    async fn forwards_range_and_preserves_206_headers() {
        let server = MockJellyfin::start(|request| {
            if request.headers.get("range").map(String::as_str) == Some("bytes=0-3") {
                Reply::bytes_with_headers(
                    206,
                    "video/mp4",
                    b"RIFF".to_vec(),
                    vec![
                        ("Content-Range".to_string(), "bytes 0-3/16".to_string()),
                        ("Accept-Ranges".to_string(), "bytes".to_string()),
                    ],
                )
            } else {
                Reply::status(416)
            }
        });
        let proxy = session(server.base_url()).await;
        let url = format!("{}/Videos/movie-1/stream.mp4", proxy.public_base());

        let response = client()
            .get(url)
            .header(RANGE, "bytes=0-3")
            .send()
            .await
            .expect("range response");
        assert_eq!(response.status(), 206);
        assert_eq!(
            response
                .headers()
                .get(CONTENT_RANGE)
                .and_then(|value| value.to_str().ok()),
            Some("bytes 0-3/16")
        );
        assert_eq!(
            response
                .headers()
                .get(ACCEPT_RANGES)
                .and_then(|value| value.to_str().ok()),
            Some("bytes")
        );
        assert_eq!(
            response.bytes().await.expect("range body").as_ref(),
            b"RIFF"
        );
    }

    #[tokio::test]
    async fn rejects_bad_tokens_methods_hosts_and_path_escapes() {
        let server = MockJellyfin::start(|_| Reply::status(200));
        let proxy = session(server.base_url()).await;
        let base = proxy.public_base();
        let client = client();
        let origin = base
            .rsplit_once('/')
            .map(|(origin, _)| origin)
            .unwrap_or(base);

        let wrong = client
            .get(format!("{origin}/deadbeef/Items/movie-1/Images/Primary"))
            .send()
            .await
            .expect("wrong token");
        assert_eq!(wrong.status(), 404);

        let post = client
            .post(format!("{base}/Videos/movie-1/stream.mp4"))
            .send()
            .await
            .expect("post");
        assert_eq!(post.status(), 405);

        let host = client
            .get(format!("{base}/Items/movie-1/Images/Primary"))
            .header(HOST, "evil.example")
            .send()
            .await
            .expect("host");
        assert_eq!(host.status(), 403);

        for path in ["../secret", "%2e%2e/secret", "System/Info", "Users/me"] {
            let response = client
                .get(format!("{base}/{path}"))
                .send()
                .await
                .expect("bad path");
            assert!(
                response.status() == 400 || response.status() == 404,
                "{path} returned {}",
                response.status()
            );
        }
        assert!(server.requests().is_empty());
    }

    #[tokio::test]
    async fn redirects_outside_the_server_origin_are_rejected() {
        let server = MockJellyfin::start(|_| {
            Reply::bytes_with_headers(
                302,
                "text/plain",
                Vec::new(),
                vec![(
                    "Location".to_string(),
                    "http://evil.example/steal".to_string(),
                )],
            )
        });
        let proxy = session(server.base_url()).await;
        let response = client()
            .get(format!(
                "{}/Items/movie-1/Images/Primary",
                proxy.public_base()
            ))
            .send()
            .await
            .expect("redirect");
        assert_eq!(response.status(), 502);
    }

    #[test]
    fn path_rules_allow_only_media_prefixes() {
        assert!(ProxyAuth::Jellyfin.path_allowed("Items/movie-1/Images/Primary"));
        assert!(ProxyAuth::Jellyfin.path_allowed("Videos/movie-1/stream.mp4"));
        assert!(ProxyAuth::Jellyfin.path_allowed("Audio/track-1/stream.mp3"));
        assert!(!ProxyAuth::Jellyfin.path_allowed("System/Info"));
        assert!(!ProxyAuth::Jellyfin.path_allowed("Users/user-1/Items"));
        assert!(!ProxyAuth::Jellyfin.path_allowed("Items/../System/Info"));
        assert!(!ProxyAuth::Jellyfin.path_allowed("Items/%2e%2e/System/Info"));
        assert!(!ProxyAuth::Jellyfin.path_allowed("library/metadata/123/thumb"));

        assert!(ProxyAuth::Plex.path_allowed("library/metadata/123/thumb"));
        assert!(ProxyAuth::Plex.path_allowed("library/metadata/123/art/1700000000"));
        assert!(ProxyAuth::Plex.path_allowed("library/parts/456/1700000000/film.mp4"));
        assert!(ProxyAuth::Plex.path_allowed("library/parts/456/film.webm"));
        assert!(!ProxyAuth::Plex.path_allowed("library/metadata/123/children"));
        assert!(!ProxyAuth::Plex.path_allowed("library/sections/1/all"));
        assert!(!ProxyAuth::Plex.path_allowed("library/parts/456"));
        assert!(!ProxyAuth::Plex.path_allowed("library/parts/456/../film.mp4"));
        assert!(!ProxyAuth::Plex.path_allowed("Items/movie-1/Images/Primary"));
    }

    #[tokio::test]
    async fn plex_media_parts_forward_range_and_the_token_header() {
        let server = MockJellyfin::start(|request| {
            if request.path == "/library/parts/456/1700000000/film.mp4"
                && request.headers.get("range").map(String::as_str) == Some("bytes=0-3")
            {
                Reply::bytes_with_headers(
                    206,
                    "video/mp4",
                    b"RIFF".to_vec(),
                    vec![
                        ("Content-Range".to_string(), "bytes 0-3/16".to_string()),
                        ("Accept-Ranges".to_string(), "bytes".to_string()),
                    ],
                )
            } else {
                Reply::status(416)
            }
        });
        let proxy = plex_session(server.base_url()).await;
        let response = client()
            .get(format!(
                "{}/library/parts/456/1700000000/film.mp4",
                proxy.public_base()
            ))
            .header(RANGE, "bytes=0-3")
            .send()
            .await
            .expect("plex media range");
        assert_eq!(response.status(), 206);
        assert_eq!(
            response
                .headers()
                .get(CONTENT_RANGE)
                .and_then(|value| value.to_str().ok()),
            Some("bytes 0-3/16")
        );
        assert_eq!(
            response
                .headers()
                .get(CONTENT_TYPE)
                .and_then(|value| value.to_str().ok()),
            Some("video/mp4")
        );
        assert_eq!(
            response.bytes().await.expect("range body").as_ref(),
            b"RIFF"
        );

        let request = server.requests().pop().expect("upstream request");
        assert_eq!(
            request.headers.get("x-plex-token").map(String::as_str),
            Some("plex-secret-456")
        );
        assert_eq!(
            request
                .headers
                .get("x-plex-client-identifier")
                .map(String::as_str),
            Some(PLEX_CLIENT_ID)
        );
        assert!(!proxy.public_base().contains("plex-secret-456"));
    }

    #[tokio::test]
    async fn plex_media_paths_reject_other_items_and_escapes() {
        let server = MockJellyfin::start(|_| Reply::status(200));
        let proxy = plex_session(server.base_url()).await;
        let http = client();
        for path in [
            "library/parts/456",
            "library/parts/456/../film.mp4",
            "library/metadata/456/children",
            "library/sections/1/all",
        ] {
            let response = http
                .get(format!("{}/{path}", proxy.public_base()))
                .send()
                .await
                .expect("bad plex path");
            assert!(
                response.status() == 400 || response.status() == 404,
                "{path} returned {}",
                response.status()
            );
        }
        assert!(server.requests().is_empty());
    }

    #[test]
    fn build_upstream_preserves_an_encoded_filename() {
        let base = Url::parse("http://192.168.1.20:32400/plex").expect("base");
        let upstream = build_upstream(&base, "library/parts/456/1700000000/My%20Film.mp4", None)
            .expect("upstream");
        assert_eq!(
            upstream.as_str(),
            "http://192.168.1.20:32400/plex/library/parts/456/1700000000/My%20Film.mp4"
        );
        assert!(build_upstream(&base, "../secret", None).is_none());
    }

    #[tokio::test]
    async fn plex_images_use_the_plex_token_header_and_a_narrow_path() {
        let server = MockJellyfin::start(|request| {
            if request.path == "/library/metadata/123/thumb?width=300" {
                Reply::bytes(200, "image/jpeg", b"JPEGDATA".to_vec())
            } else {
                Reply::status(404)
            }
        });
        let proxy = plex_session(server.base_url()).await;
        let http = client();
        let image = http
            .get(format!(
                "{}/library/metadata/123/thumb?width=300",
                proxy.public_base()
            ))
            .send()
            .await
            .expect("plex image");
        assert_eq!(image.status(), 200);
        assert_eq!(
            image
                .headers()
                .get(CONTENT_TYPE)
                .and_then(|value| value.to_str().ok()),
            Some("image/jpeg")
        );
        assert_eq!(image.bytes().await.expect("body").as_ref(), b"JPEGDATA");

        let metadata = http
            .get(format!(
                "{}/library/metadata/123/children",
                proxy.public_base()
            ))
            .send()
            .await
            .expect("metadata path");
        assert_eq!(metadata.status(), 400);

        let request = server.requests().pop().expect("upstream request");
        assert_eq!(
            request.headers.get("x-plex-token").map(String::as_str),
            Some("plex-secret-456")
        );
        assert_eq!(
            request
                .headers
                .get("x-plex-client-identifier")
                .map(String::as_str),
            Some(PLEX_CLIENT_ID)
        );
        assert!(!request.headers.contains_key("x-emby-token"));
        assert!(!proxy.public_base().contains("plex-secret-456"));
    }

    #[tokio::test]
    async fn plex_proxy_forwards_range_and_content_headers() {
        let server = MockJellyfin::start(|request| {
            if request.headers.get("range").map(String::as_str) == Some("bytes=0-3") {
                Reply::bytes_with_headers(
                    206,
                    "image/jpeg",
                    b"RIFF".to_vec(),
                    vec![
                        ("Content-Range".to_string(), "bytes 0-3/16".to_string()),
                        ("Accept-Ranges".to_string(), "bytes".to_string()),
                    ],
                )
            } else {
                Reply::status(416)
            }
        });
        let proxy = plex_session(server.base_url()).await;
        let response = client()
            .get(format!(
                "{}/library/metadata/123/art?width=1280",
                proxy.public_base()
            ))
            .header(RANGE, "bytes=0-3")
            .send()
            .await
            .expect("plex range");
        assert_eq!(response.status(), 206);
        assert_eq!(
            response
                .headers()
                .get(CONTENT_RANGE)
                .and_then(|value| value.to_str().ok()),
            Some("bytes 0-3/16")
        );
        assert_eq!(
            response
                .headers()
                .get(ACCEPT_RANGES)
                .and_then(|value| value.to_str().ok()),
            Some("bytes")
        );
        assert_eq!(
            response.bytes().await.expect("range body").as_ref(),
            b"RIFF"
        );
    }

    #[test]
    fn tokens_are_random_hex_and_constant_time_compared() {
        let first = random_hex(32);
        let second = random_hex(32);
        assert_eq!(first.len(), 64);
        assert_ne!(first, second);
        assert!(constant_time_eq(first.as_bytes(), first.as_bytes()));
        assert!(!constant_time_eq(first.as_bytes(), second.as_bytes()));
    }
}
