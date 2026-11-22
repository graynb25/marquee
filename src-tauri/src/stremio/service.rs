use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tokio::sync::Semaphore;

use crate::db::catalog;
use crate::db::now_secs;
use crate::db::stremio::{self, StremioAddonRecord};
use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::stremio::client::{self, ValidatedManifest};
use crate::stremio::resolve::{self, StremioStreamItem, MAX_PARALLEL_ADDONS, STREAMS_TIMEOUT_SECS};

/// One installed addon as seen over IPC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StremioAddonInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub manifest_url: String,
    pub resources: Vec<String>,
    pub types: Vec<String>,
    pub prefixes: Vec<String>,
    pub enabled: bool,
    pub installed_at: i64,
    pub updated_at: i64,
}

/// Stream query input. The WebView supplies a title id only, never a URL.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StremioStreamsInput {
    pub title_id: String,
    pub season: Option<i64>,
    pub episode: Option<i64>,
}

/// Combined stream entries across every enabled addon. Playable entries come
/// first. Handoff entries carry only an external URL for the browser.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StremioStreamsResult {
    pub video_id: String,
    pub stremio_type: String,
    pub streams: Vec<StremioStreamItem>,
}

/// Fresh manifest check for one addon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StremioAddonHealth {
    pub addon_id: String,
    pub ok: bool,
    pub checked_at: i64,
    pub duration_ms: i64,
    pub message: String,
}

#[derive(Clone)]
pub struct StremioService {
    db: Db,
    version: String,
}

impl StremioService {
    pub fn new(db: Db, version: &'static str) -> Self {
        Self {
            db,
            version: version.to_string(),
        }
    }

    /// Add a user supplied addon. The manifest URL is validated, fetched and
    /// rechecked before anything is stored. No URL from the WebView is trusted.
    pub async fn add(&self, manifest_url: String) -> AppResult<StremioAddonInfo> {
        let url = client::validate_manifest_url(&manifest_url)?;
        let canonical = url.to_string();
        let manifest = client::fetch_manifest(&url, &self.version).await?;
        let now = now_secs();
        let record = record_for(&manifest, &canonical, now);
        let info = info_for(&record)?;
        self.db
            .run(move |conn| {
                if stremio::list_addons(conn)?
                    .into_iter()
                    .any(|row| row.manifest_url == canonical && row.id != record.id)
                {
                    return Err(AppError::validation("That manifest URL is already added."));
                }
                let mut stored = record.clone();
                if let Some(existing) = stremio::get_addon(conn, &stored.id)? {
                    stored.enabled = existing.enabled;
                    stored.installed_at = existing.installed_at;
                }
                stremio::upsert_addon(conn, &stored)?;
                stremio::insert_log(conn, &stored.id, "info", "The addon manifest was added.")?;
                Ok(())
            })
            .await?;
        Ok(info)
    }

    pub async fn list(&self) -> AppResult<Vec<StremioAddonInfo>> {
        let rows = self.db.run(|conn| stremio::list_addons(conn)).await?;
        rows.iter().map(info_for).collect()
    }

    pub async fn remove(&self, addon_id: String) -> AppResult<()> {
        let id = check_addon_id(&addon_id)?;
        self.db
            .run(move |conn| stremio::remove_addon(conn, &id))
            .await
    }

    pub async fn toggle(&self, addon_id: String, enabled: bool) -> AppResult<StremioAddonInfo> {
        let id = check_addon_id(&addon_id)?;
        let db = self.db.clone();
        db.run(move |conn| {
            stremio::set_enabled(conn, &id, enabled)?;
            let row = stremio::get_addon(conn, &id)?
                .ok_or_else(|| AppError::not_found("That Stremio addon is not installed."))?;
            stremio::insert_log(
                conn,
                &id,
                "info",
                if enabled {
                    "The addon was enabled."
                } else {
                    "The addon was disabled."
                },
            )?;
            info_for(&row)
        })
        .await
    }

    /// Resolve streams for a local title across every enabled addon. The title
    /// id maps to a stored IMDb id; episodes append season and episode. At most
    /// four addons run at once inside one 8 second budget. Playable entries
    /// sort first.
    pub async fn streams(&self, input: StremioStreamsInput) -> AppResult<StremioStreamsResult> {
        let title_id = input.title_id.trim().to_string();
        if title_id.is_empty() || title_id.len() > 256 {
            return Err(AppError::validation("That title id is not valid."));
        }
        let (kind, imdb_id) = self
            .db
            .run(move |conn| {
                let internal = catalog::resolve_title_id(conn, &title_id)?;
                let kind = stremio::title_kind(conn, internal)?;
                let imdb = stremio::imdb_id_for_title(conn, internal)?;
                Ok::<_, AppError>((kind, imdb))
            })
            .await?;
        let stremio_type = resolve::stremio_type_for_title_kind(&kind)?;
        let Some(imdb) = imdb_id else {
            return Err(AppError::validation(
                "That title has no IMDb id yet, so no addon stream can be matched.",
            ));
        };
        let video_id = resolve::video_id_for(&imdb, stremio_type, input.season, input.episode)?;

        let addons: Vec<StremioAddonRecord> = self
            .db
            .run(|conn| {
                Ok(stremio::list_addons(conn)?
                    .into_iter()
                    .filter(|row| row.enabled)
                    .collect())
            })
            .await?;
        if addons.is_empty() {
            return Ok(StremioStreamsResult {
                video_id,
                stremio_type: stremio_type.to_string(),
                streams: Vec::new(),
            });
        }

        let http = resolve::streams_client(&self.version)?;
        let semaphore = Arc::new(Semaphore::new(MAX_PARALLEL_ADDONS));
        let jobs = addons.iter().map(|addon| {
            let http = http.clone();
            let permit_source = Arc::clone(&semaphore);
            let base = client::addon_base_url(
                &reqwest::Url::parse(&addon.manifest_url).expect("stored manifest URL parses"),
            );
            let addon_id = addon.id.clone();
            let addon_name = addon.name.clone();
            let stremio_type = stremio_type.to_string();
            let video_id = video_id.clone();
            async move {
                let _permit = permit_source.acquire_owned().await.ok();
                let result =
                    resolve::fetch_addon_streams(&http, &base, &stremio_type, &video_id).await;
                (addon_id, addon_name, result)
            }
        });
        let gathered = tokio::time::timeout(
            Duration::from_secs(STREAMS_TIMEOUT_SECS),
            futures_util::future::join_all(jobs),
        )
        .await
        .map_err(|_| {
            AppError::new(
                crate::error::ErrorCode::NetworkTimeout,
                "The addons did not answer in time.",
            )
        })?;

        let mut streams = Vec::new();
        let mut failures = Vec::new();
        for (addon_id, addon_name, result) in gathered {
            match result {
                Ok(body) => {
                    streams.extend(resolve::map_stream_response(&addon_id, &addon_name, &body));
                }
                Err(error) => failures.push((addon_id, error.message.clone())),
            }
        }
        resolve::sort_streams(&mut streams);

        if !failures.is_empty() {
            let db = self.db.clone();
            db.run(move |conn| {
                for (addon_id, reason) in &failures {
                    let _ = stremio::insert_log(conn, addon_id, "warn", reason);
                }
                Ok(())
            })
            .await?;
        }

        Ok(StremioStreamsResult {
            video_id,
            stremio_type: stremio_type.to_string(),
            streams,
        })
    }

    /// Re-fetch the stored manifest and report whether the addon answers.
    /// A failure returns ok false, never an error, unless the id is unknown.
    pub async fn health(&self, addon_id: String) -> AppResult<StremioAddonHealth> {
        let id = check_addon_id(&addon_id)?;
        let row = self
            .db
            .run(move |conn| stremio::get_addon(conn, &id))
            .await?
            .ok_or_else(|| AppError::not_found("That Stremio addon is not installed."))?;
        let url = client::validate_manifest_url(&row.manifest_url)
            .map_err(|_| AppError::extension_invalid("The stored manifest URL is not usable."))?;
        let started = Instant::now();
        let outcome = client::fetch_manifest(&url, &self.version).await;
        let duration_ms = started.elapsed().as_millis().min(i64::MAX as u128) as i64;
        let checked_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|value| value.as_secs() as i64)
            .unwrap_or_default();
        let (ok, message) = match outcome {
            Ok(_) => (
                true,
                "The addon answered with a valid manifest.".to_string(),
            ),
            Err(error) => (false, error.message.clone()),
        };
        let level = if ok { "info" } else { "error" };
        let logged = message.clone();
        let addon = row.id.clone();
        self.db
            .run(move |conn| stremio::insert_log(conn, &addon, level, &logged))
            .await?;
        Ok(StremioAddonHealth {
            addon_id: row.id,
            ok,
            checked_at,
            duration_ms,
            message,
        })
    }
}

fn check_addon_id(value: &str) -> AppResult<String> {
    let trimmed = value.trim().to_string();
    if trimmed.is_empty() || trimmed.len() > 128 {
        return Err(AppError::validation("That addon id is not valid."));
    }
    Ok(trimmed)
}

fn record_for(manifest: &ValidatedManifest, manifest_url: &str, now: i64) -> StremioAddonRecord {
    StremioAddonRecord {
        id: manifest.id.clone(),
        manifest_url: manifest_url.to_string(),
        name: manifest.name.clone(),
        version: manifest.version.clone(),
        manifest_json: manifest.raw_json.clone(),
        resources_json: serde_json::to_string(&manifest.resources)
            .unwrap_or_else(|_| "[]".to_string()),
        types_json: serde_json::to_string(&manifest.types).unwrap_or_else(|_| "[]".to_string()),
        prefixes_json: serde_json::to_string(&manifest.prefixes)
            .unwrap_or_else(|_| "[]".to_string()),
        enabled: true,
        installed_at: now,
        updated_at: now,
    }
}

fn info_for(row: &StremioAddonRecord) -> AppResult<StremioAddonInfo> {
    let resources: Vec<String> = serde_json::from_str(&row.resources_json)
        .map_err(|_| AppError::internal("A stored addon row could not be read."))?;
    let types: Vec<String> = serde_json::from_str(&row.types_json)
        .map_err(|_| AppError::internal("A stored addon row could not be read."))?;
    let prefixes: Vec<String> = serde_json::from_str(&row.prefixes_json)
        .map_err(|_| AppError::internal("A stored addon row could not be read."))?;
    Ok(StremioAddonInfo {
        id: row.id.clone(),
        name: row.name.clone(),
        version: row.version.clone(),
        manifest_url: row.manifest_url.clone(),
        resources,
        types,
        prefixes,
        enabled: row.enabled,
        installed_at: row.installed_at,
        updated_at: row.updated_at,
    })
}
