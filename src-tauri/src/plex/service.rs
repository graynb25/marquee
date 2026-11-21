use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use url::Url;

use crate::db::media::MediaServerRecord;
use crate::db::now_secs;
use crate::domain::{parse_media_item_id_for, MediaItemDto, MediaItemPage, MediaServerBrowseInput};
use crate::error::{AppError, AppResult};
use crate::plex::client::{plex_image_path_allowed, section_item, PlexClient, PlexSection};

pub const LIBRARY_PAGE_TTL_SECS: u64 = 30;

#[derive(Debug, Clone)]
pub struct PlexHealth {
    pub server_name: String,
    pub version: String,
    pub movie_libraries: i64,
    pub show_libraries: i64,
    pub checked_at: i64,
}

struct PageEntry {
    inserted: Instant,
    page: MediaItemPage,
}

struct SectionEntry {
    inserted: Instant,
    sections: Vec<PlexSection>,
}

pub struct PlexService {
    pages: Mutex<HashMap<String, PageEntry>>,
    sections: Mutex<HashMap<String, SectionEntry>>,
}

impl Default for PlexService {
    fn default() -> Self {
        Self::new()
    }
}

impl PlexService {
    pub fn new() -> Self {
        Self {
            pages: Mutex::new(HashMap::new()),
            sections: Mutex::new(HashMap::new()),
        }
    }

    pub fn invalidate(&self, server_id: &str) {
        if let Ok(mut pages) = self.pages.lock() {
            pages.retain(|key, _| !key.starts_with(&format!("{server_id}|")));
        }
        if let Ok(mut sections) = self.sections.lock() {
            sections.remove(server_id);
        }
    }

    pub async fn test_connection(
        &self,
        server: &MediaServerRecord,
        token: &str,
        version: &str,
    ) -> AppResult<PlexHealth> {
        let client = client_for(server, version)?;
        let info = client.server_info(token).await?;
        let sections = client.sections(token).await?;
        if !server.user_id.is_empty() && info.machine_id != server.user_id {
            return Err(AppError::media_server_auth(
                "The stored Plex token belongs to another server. Connect the server again.",
            ));
        }
        let movie_libraries = sections
            .iter()
            .filter(|section| section.section_type == "movie")
            .count() as i64;
        let show_libraries = sections
            .iter()
            .filter(|section| section.section_type == "show")
            .count() as i64;
        self.store_sections(&server.id, sections);
        Ok(PlexHealth {
            server_name: info.name,
            version: info.version,
            movie_libraries,
            show_libraries,
            checked_at: now_secs(),
        })
    }

    pub async fn browse(
        &self,
        server: &MediaServerRecord,
        token: &str,
        input: &MediaServerBrowseInput,
        version: &str,
    ) -> AppResult<MediaItemPage> {
        let page = input.page.unwrap_or(1).clamp(1, 500);
        let per_page = input.per_page.unwrap_or(40).clamp(1, 100);
        let parent_id = input
            .parent_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(|value| parse_media_item_id_for("plex", &server.id, value).to_string());
        let query = input
            .query
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string);
        if let Some(query) = query.as_deref() {
            if query.len() > 200 {
                return Err(AppError::media_server_invalid(
                    "Plex searches are limited to 200 characters.",
                ));
            }
            return Err(AppError::media_server_invalid(
                "Plex search arrives with the Plex player. Browse a library for now.",
            ));
        }

        let key = format!(
            "{}|{}|{}|{}|{}",
            server.id,
            parent_id.as_deref().unwrap_or_default(),
            query.as_deref().unwrap_or_default(),
            page,
            per_page
        );
        if let Some(cached) = self.cached_page(&key) {
            return Ok(cached);
        }

        let client = client_for(server, version)?;
        let sections = self.sections(server, token, version).await?;
        let start = (page - 1) * per_page;

        let (parent, items, total) = match parent_id.as_deref() {
            None => {
                let items = sections
                    .iter()
                    .map(|section| section_item(&server.id, section))
                    .collect::<Vec<_>>();
                let total = items.len() as i64;
                (None, items, total)
            }
            Some(item_id) => {
                if let Some(section) = sections.iter().find(|section| section.key == item_id) {
                    let parent = section_item(&server.id, section);
                    let raw = client
                        .section_items(token, section, start, per_page)
                        .await?;
                    (Some(parent), raw.items, raw.total)
                } else {
                    let parent = client.metadata(token, item_id).await?;
                    let items = match parent.kind.as_str() {
                        "series" => client.all_leaves(token, &parent.item_id).await?,
                        "season" => client.children(token, &parent.item_id, "episode").await?,
                        _ => Vec::new(),
                    };
                    let total = items.len() as i64;
                    let start_index = start.min(items.len() as i64) as usize;
                    let end_index = (start + per_page).min(items.len() as i64) as usize;
                    (Some(parent), items[start_index..end_index].to_vec(), total)
                }
            }
        };

        let result = MediaItemPage {
            server_id: server.id.clone(),
            parent_id,
            parent,
            items,
            page,
            has_next: start + per_page < total,
            total,
            source: "Plex".to_string(),
            stale: false,
            fetched_at: now_secs(),
        };
        self.store_page(key, result.clone());
        Ok(result)
    }

    async fn sections(
        &self,
        server: &MediaServerRecord,
        token: &str,
        version: &str,
    ) -> AppResult<Vec<PlexSection>> {
        if let Ok(cache) = self.sections.lock() {
            if let Some(entry) = cache.get(&server.id) {
                if entry.inserted.elapsed() <= Duration::from_secs(LIBRARY_PAGE_TTL_SECS) {
                    return Ok(entry.sections.clone());
                }
            }
        }
        let sections = client_for(server, version)?.sections(token).await?;
        self.store_sections(&server.id, sections.clone());
        Ok(sections)
    }

    fn store_sections(&self, server_id: &str, sections: Vec<PlexSection>) {
        if let Ok(mut cache) = self.sections.lock() {
            cache.insert(
                server_id.to_string(),
                SectionEntry {
                    inserted: Instant::now(),
                    sections,
                },
            );
            if cache.len() > 16 {
                let now = Instant::now();
                cache.retain(|_, entry| {
                    now.duration_since(entry.inserted) <= Duration::from_secs(LIBRARY_PAGE_TTL_SECS)
                });
            }
        }
    }

    fn cached_page(&self, key: &str) -> Option<MediaItemPage> {
        let cache = self.pages.lock().ok()?;
        let entry = cache.get(key)?;
        if entry.inserted.elapsed() > Duration::from_secs(LIBRARY_PAGE_TTL_SECS) {
            return None;
        }
        let mut page = entry.page.clone();
        page.stale = false;
        Some(page)
    }

    fn store_page(&self, key: String, page: MediaItemPage) {
        if let Ok(mut cache) = self.pages.lock() {
            cache.insert(
                key,
                PageEntry {
                    inserted: Instant::now(),
                    page,
                },
            );
            if cache.len() > 64 {
                let now = Instant::now();
                cache.retain(|_, entry| {
                    now.duration_since(entry.inserted) <= Duration::from_secs(LIBRARY_PAGE_TTL_SECS)
                });
            }
        }
    }
}

fn client_for(server: &MediaServerRecord, version: &str) -> AppResult<PlexClient> {
    let base_url = Url::parse(&server.base_url)
        .map_err(|_| AppError::media_server_invalid("The stored Plex address is invalid."))?;
    PlexClient::new(base_url, version).map(|client| client.for_server(&server.id))
}

/// Replace the direct Plex image URLs with authenticated loopback proxy URLs
/// after the page is persisted. The proxy URL carries only its own path token,
/// never the Plex token.
pub fn rewrite_page_image_urls(page: &mut MediaItemPage, base: &Url, proxy_base: &str) {
    fn rewrite(item: &mut MediaItemDto, base: &Url, proxy_base: &str) {
        if let Some(url) = item.poster_url.as_deref() {
            item.poster_url = proxy_media_url(proxy_base, base, url);
        }
        if let Some(url) = item.backdrop_url.as_deref() {
            item.backdrop_url = proxy_media_url(proxy_base, base, url);
        }
    }
    if let Some(parent) = page.parent.as_mut() {
        rewrite(parent, base, proxy_base);
    }
    for item in &mut page.items {
        rewrite(item, base, proxy_base);
    }
}

fn proxy_media_url(proxy_base: &str, base: &Url, direct: &str) -> Option<String> {
    let url = Url::parse(direct).ok()?;
    if url.scheme() != base.scheme()
        || url.host_str() != base.host_str()
        || url.port_or_known_default() != base.port_or_known_default()
    {
        return None;
    }
    let prefix = base.path().trim_end_matches('/');
    let relative = if prefix.is_empty() {
        url.path().trim_start_matches('/')
    } else {
        url.path().strip_prefix(prefix)?.trim_start_matches('/')
    };
    if !plex_image_path_allowed(relative) {
        return None;
    }
    let mut output = format!("{proxy_base}/{relative}");
    if let Some(query) = url.query().filter(|value| !value.is_empty()) {
        output.push('?');
        output.push_str(query);
    }
    Some(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jellyfin::mock::{MockJellyfin, Reply};

    fn server(base_url: &str) -> MediaServerRecord {
        MediaServerRecord {
            id: "px_test".to_string(),
            kind: "plex".to_string(),
            name: "Living Room Plex".to_string(),
            base_url: base_url.to_string(),
            user_id: "machine-1".to_string(),
            user_name: None,
            server_version: Some("1.41.4".to_string()),
            movie_libraries: Some(1),
            show_libraries: Some(1),
            created_at: 100,
            last_seen_at: None,
        }
    }

    fn mock_server() -> MockJellyfin {
        MockJellyfin::start(|request| {
            if request.path == "/" {
                Reply::json(
                    200,
                    r#"{"MediaContainer":{"friendlyName":"Living Room Plex","version":"1.41.4","machineIdentifier":"machine-1"}}"#,
                )
            } else if request.path == "/library/sections" {
                Reply::json(
                    200,
                    r#"{"MediaContainer":{"size":2,"Directory":[
                        {"key":"1","type":"movie","title":"Films"},
                        {"key":"2","type":"show","title":"Shows"}
                    ]}}"#,
                )
            } else if request.path.starts_with("/library/sections/1/all?") {
                Reply::json(
                    200,
                    r#"{"MediaContainer":{"size":1,"totalSize":1,"Video":[{
                        "ratingKey":"1001","type":"movie","title":"A Film","year":2024,
                        "duration":7200000,"thumb":"/library/metadata/1001/thumb"
                    }]}}"#,
                )
            } else if request.path == "/library/metadata/2001" {
                Reply::json(
                    200,
                    r#"{"MediaContainer":{"Directory":[{
                        "ratingKey":"2001","type":"show","title":"A Show","year":2020,
                        "leafCount":3,"viewedLeafCount":1
                    }]}}"#,
                )
            } else if request.path == "/library/metadata/2001/allLeaves" {
                Reply::json(
                    200,
                    r#"{"MediaContainer":{"size":3,"Video":[
                        {"ratingKey":"2101","type":"episode","title":"One","parentIndex":1,
                         "index":1,"parentRatingKey":"2200","grandparentRatingKey":"2001",
                         "duration":2700000},
                        {"ratingKey":"2102","type":"episode","title":"Two","parentIndex":1,
                         "index":2,"parentRatingKey":"2200","grandparentRatingKey":"2001",
                         "duration":2700000},
                        {"ratingKey":"2103","type":"episode","title":"Three","parentIndex":2,
                         "index":1,"parentRatingKey":"2202","grandparentRatingKey":"2001",
                         "duration":2700000}
                    ]}}"#,
                )
            } else {
                Reply::status(404)
            }
        })
    }

    #[tokio::test]
    async fn test_connection_reports_name_version_and_library_counts() {
        let mock = mock_server();
        let service = PlexService::new();
        let row = server(mock.base_url().as_str().trim_end_matches('/'));
        let health = service
            .test_connection(&row, "plex-secret", "0.67.0")
            .await
            .expect("health");
        assert_eq!(health.server_name, "Living Room Plex");
        assert_eq!(health.version, "1.41.4");
        assert_eq!(health.movie_libraries, 1);
        assert_eq!(health.show_libraries, 1);
        for request in mock.requests() {
            assert!(!request.path.contains("plex-secret"));
        }
    }

    #[tokio::test]
    async fn browse_starts_with_sections_then_reads_a_movie_library() {
        let mock = mock_server();
        let service = PlexService::new();
        let row = server(mock.base_url().as_str().trim_end_matches('/'));

        let views = service
            .browse(&row, "tok", &MediaServerBrowseInput::default(), "0.67.0")
            .await
            .expect("views");
        assert_eq!(views.source, "Plex");
        assert_eq!(views.items.len(), 2);
        assert_eq!(views.items[0].kind, "view");
        assert_eq!(views.items[0].library_type.as_deref(), Some("movie"));
        assert_eq!(views.items[1].library_type.as_deref(), Some("show"));

        let input = MediaServerBrowseInput {
            server_id: "px_test".to_string(),
            parent_id: Some("1".to_string()),
            ..MediaServerBrowseInput::default()
        };
        let movies = service
            .browse(&row, "tok", &input, "0.67.0")
            .await
            .expect("movies");
        assert_eq!(
            movies.parent.as_ref().map(|item| item.title.as_str()),
            Some("Films")
        );
        assert_eq!(movies.items.len(), 1);
        assert_eq!(movies.items[0].kind, "movie");
        assert_eq!(movies.items[0].item_id, "1001");

        let before = mock.requests().len();
        let cached = service
            .browse(&row, "tok", &input, "0.67.0")
            .await
            .expect("cached");
        assert_eq!(cached.items.len(), 1);
        assert_eq!(mock.requests().len(), before);
    }

    #[tokio::test]
    async fn show_detail_returns_all_episodes_across_pages() {
        let mock = mock_server();
        let service = PlexService::new();
        let row = server(mock.base_url().as_str().trim_end_matches('/'));
        let first = service
            .browse(
                &row,
                "tok",
                &MediaServerBrowseInput {
                    server_id: "px_test".to_string(),
                    parent_id: Some("2001".to_string()),
                    per_page: Some(2),
                    ..MediaServerBrowseInput::default()
                },
                "0.67.0",
            )
            .await
            .expect("show");
        assert_eq!(
            first.parent.as_ref().map(|item| item.kind.as_str()),
            Some("series")
        );
        assert_eq!(first.items.len(), 2);
        assert_eq!(first.total, 3);
        assert!(first.has_next);
        assert_eq!(first.items[0].season, Some(1));
        assert_eq!(first.items[1].episode, Some(2));

        let second = service
            .browse(
                &row,
                "tok",
                &MediaServerBrowseInput {
                    server_id: "px_test".to_string(),
                    parent_id: Some("2001".to_string()),
                    page: Some(2),
                    per_page: Some(2),
                    ..MediaServerBrowseInput::default()
                },
                "0.67.0",
            )
            .await
            .expect("page two");
        assert_eq!(second.items.len(), 1);
        assert_eq!(second.items[0].season, Some(2));
        assert!(!second.has_next);
    }

    #[tokio::test]
    async fn a_token_for_another_server_is_rejected() {
        let mock = mock_server();
        let service = PlexService::new();
        let mut row = server(mock.base_url().as_str().trim_end_matches('/'));
        row.user_id = "machine-other".to_string();
        let error = service
            .test_connection(&row, "tok", "0.67.0")
            .await
            .expect_err("wrong server");
        assert_eq!(error.code, crate::error::ErrorCode::MediaServerAuth);
    }

    #[test]
    fn proxy_urls_keep_the_token_out_and_reject_other_paths() {
        let base = Url::parse("http://192.168.1.20:32400").expect("base");
        let rewrite = |direct: &str| proxy_media_url("http://127.0.0.1:9/abc", &base, direct);
        assert_eq!(
            rewrite("http://192.168.1.20:32400/library/metadata/1001/thumb?width=300").as_deref(),
            Some("http://127.0.0.1:9/abc/library/metadata/1001/thumb?width=300")
        );
        assert!(rewrite("http://192.168.1.20:32400/library/sections/1/all").is_none());
        assert!(rewrite("http://192.168.1.20:32400/library/metadata/1001/children").is_none());
        assert!(rewrite("http://evil.example/library/metadata/1001/thumb").is_none());
    }
}
