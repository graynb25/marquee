use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use url::Url;

use crate::db::media::MediaServerRecord;
use crate::db::now_secs;
use crate::domain::{MediaItemDto, MediaItemPage, MediaServerBrowseInput};
use crate::error::{AppError, AppResult};
use crate::jellyfin::client::JellyfinClient;

pub const LIBRARY_PAGE_TTL_SECS: u64 = 30;

#[derive(Debug, Clone)]
pub struct HealthSnapshot {
    pub server_name: String,
    pub version: String,
    pub user_name: String,
    pub checked_at: i64,
}

struct CacheEntry {
    inserted: Instant,
    page: MediaItemPage,
}

pub struct JellyfinService {
    cache: Mutex<HashMap<String, CacheEntry>>,
}

impl Default for JellyfinService {
    fn default() -> Self {
        Self::new()
    }
}

impl JellyfinService {
    pub fn new() -> Self {
        Self {
            cache: Mutex::new(HashMap::new()),
        }
    }

    pub fn invalidate(&self, server_id: &str) {
        if let Ok(mut cache) = self.cache.lock() {
            cache.retain(|key, _| !key.starts_with(&format!("{server_id}|")));
        }
    }

    pub async fn test_connection(
        &self,
        server: &MediaServerRecord,
        token: &str,
        version: &str,
    ) -> AppResult<HealthSnapshot> {
        let base_url = Url::parse(&server.base_url).map_err(|_| {
            AppError::media_server_invalid("The stored Jellyfin address is invalid.")
        })?;
        let client = JellyfinClient::new(base_url, version)?.for_server(&server.id);
        let public = client.public_info().await?;
        let me = client.me(token).await?;
        if !server.user_id.is_empty() && me.user_id != server.user_id {
            return Err(AppError::media_server_auth(
                "The stored Jellyfin token belongs to another account. Connect the server again.",
            ));
        }
        Ok(HealthSnapshot {
            server_name: public.server_name,
            version: public.version,
            user_name: me.user_name,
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
            .map(|value| crate::domain::parse_media_item_id(&server.id, value).to_string());
        let query = input
            .query
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string);
        if let Some(query) = query.as_deref() {
            if query.len() > 200 {
                return Err(AppError::media_server_invalid(
                    "Jellyfin searches are limited to 200 characters.",
                ));
            }
        }

        let key = format!(
            "{}|{}|{}|{}|{}",
            server.id,
            parent_id.as_deref().unwrap_or_default(),
            query.as_deref().unwrap_or_default(),
            page,
            per_page
        );
        if let Some(cached) = self.cached(&key) {
            return Ok(cached);
        }

        let base_url = Url::parse(&server.base_url).map_err(|_| {
            AppError::media_server_invalid("The stored Jellyfin address is invalid.")
        })?;
        let client = JellyfinClient::new(base_url, version)?.for_server(&server.id);
        let start = (page - 1) * per_page;

        let (parent, items, total) = match parent_id.as_deref() {
            Some(item_id) => {
                let parent = client.item(token, &server.user_id, item_id).await?;
                let items = if matches!(
                    parent.kind.as_str(),
                    "view" | "folder" | "series" | "season"
                ) {
                    client
                        .children(
                            token,
                            &server.user_id,
                            &parent,
                            query.as_deref(),
                            start,
                            per_page,
                        )
                        .await?
                } else {
                    crate::jellyfin::client::RawItemPage {
                        items: Vec::new(),
                        total: 0,
                    }
                };
                (Some(parent), items.items, items.total)
            }
            None => match query.as_deref() {
                Some(term) => {
                    let found = client
                        .search(token, &server.user_id, term, start, per_page)
                        .await?;
                    (None, found.items, found.total)
                }
                None => {
                    let views = client.views(token, &server.user_id).await?;
                    (None, views, 0)
                }
            },
        };

        let total = if total == 0 && parent_id.is_none() && query.is_none() {
            items.len() as i64
        } else {
            total
        };
        let result = MediaItemPage {
            server_id: server.id.clone(),
            parent_id,
            parent,
            items,
            page,
            has_next: start + per_page < total,
            total,
            source: "Jellyfin".to_string(),
            stale: false,
            fetched_at: now_secs(),
        };
        self.store(key, result.clone());
        Ok(result)
    }

    fn cached(&self, key: &str) -> Option<MediaItemPage> {
        let cache = self.cache.lock().ok()?;
        let entry = cache.get(key)?;
        if entry.inserted.elapsed() > Duration::from_secs(LIBRARY_PAGE_TTL_SECS) {
            return None;
        }
        let mut page = entry.page.clone();
        page.stale = false;
        Some(page)
    }

    fn store(&self, key: String, page: MediaItemPage) {
        if let Ok(mut cache) = self.cache.lock() {
            cache.insert(
                key,
                CacheEntry {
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

/// Flatten a page for persistence. The parent item is cached with the children
/// so an item detail route can read the same record offline.
pub fn page_items(page: &MediaItemPage) -> Vec<MediaItemDto> {
    let mut items = Vec::new();
    if let Some(parent) = &page.parent {
        items.push(parent.clone());
    }
    items.extend(page.items.iter().cloned());
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jellyfin::mock::{MockJellyfin, Reply};

    fn server(base_url: &str) -> MediaServerRecord {
        MediaServerRecord {
            id: "jf_test".to_string(),
            kind: "jellyfin".to_string(),
            name: "Living Room".to_string(),
            base_url: base_url.to_string(),
            user_id: "user-1".to_string(),
            user_name: Some("alex".to_string()),
            server_version: Some("10.10.7".to_string()),
            created_at: 100,
            last_seen_at: None,
        }
    }

    #[tokio::test]
    async fn browse_reads_views_then_items_and_caches_the_page() {
        let mock = MockJellyfin::start(|request| {
            if request.path == "/Users/user-1/Views" {
                Reply::json(
                    200,
                    r#"{"Items":[{"Id":"view-movies","Name":"Movies","Type":"CollectionFolder"}],"TotalRecordCount":1}"#,
                )
            } else if request.path.starts_with("/Users/user-1/Items?") {
                Reply::json(
                    200,
                    r#"{"Items":[{"Id":"movie-1","Name":"A Film","Type":"Movie","RunTimeTicks":60000000}],"TotalRecordCount":1}"#,
                )
            } else if request.path == "/Users/user-1/Items/view-movies" {
                Reply::json(
                    200,
                    r#"{"Id":"view-movies","Name":"Movies","Type":"CollectionFolder"}"#,
                )
            } else {
                Reply::status(404)
            }
        });
        let service = JellyfinService::new();
        let row = server(mock.base_url().as_str().trim_end_matches('/'));

        let views = service
            .browse(&row, "tok", &MediaServerBrowseInput::default(), "0.1.0")
            .await
            .expect("views");
        assert_eq!(views.items.len(), 1);
        assert_eq!(views.items[0].kind, "view");
        assert_eq!(views.source, "Jellyfin");

        let input = MediaServerBrowseInput {
            server_id: "jf_test".to_string(),
            parent_id: Some("view-movies".to_string()),
            ..MediaServerBrowseInput::default()
        };
        let page = service
            .browse(&row, "tok", &input, "0.1.0")
            .await
            .expect("items");
        assert_eq!(
            page.parent.as_ref().map(|item| item.kind.as_str()),
            Some("view")
        );
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.items[0].runtime_sec, Some(6));

        let before = mock.requests().len();
        let cached = service
            .browse(&row, "tok", &input, "0.1.0")
            .await
            .expect("cached items");
        assert_eq!(cached.items.len(), 1);
        assert_eq!(mock.requests().len(), before);
    }

    #[tokio::test]
    async fn test_connection_reports_public_info_and_user() {
        let mock = MockJellyfin::start(|request| match request.path.as_str() {
            "/System/Info/Public" => Reply::json(
                200,
                r#"{"ServerName":"Living Room","Version":"10.10.7","Id":"srv-1"}"#,
            ),
            "/Users/Me" => Reply::json(200, r#"{"Id":"user-1","Name":"alex"}"#),
            _ => Reply::status(404),
        });
        let service = JellyfinService::new();
        let row = server(mock.base_url().as_str().trim_end_matches('/'));
        let health = service
            .test_connection(&row, "tok", "0.1.0")
            .await
            .expect("health");
        assert_eq!(health.server_name, "Living Room");
        assert_eq!(health.version, "10.10.7");
        assert_eq!(health.user_name, "alex");
        let me = mock
            .requests()
            .into_iter()
            .find(|request| request.path == "/Users/Me")
            .expect("me request");
        assert_eq!(
            me.headers.get("x-emby-token").map(String::as_str),
            Some("tok")
        );
    }
}
