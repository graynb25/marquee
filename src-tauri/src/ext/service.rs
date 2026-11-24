use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use reqwest::Url;
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::sync::{Mutex, Semaphore};

use crate::db;
use crate::db::extensions::{ExtensionLogRow, ExtensionRow};
use crate::db::Db;
use crate::domain::{ExtVerifyInput, ExtVerifyResult, ExtVerifyRow, ProgressSummary};
use crate::error::{AppError, AppResult};
use crate::ext::host::{self, ExtLogger, ExtStorage, HostLimits};
use crate::ext::install::{self, ExtensionInspect, PendingStore};
use crate::ext::manifest::{ExtensionOp, Manifest};
use crate::ext::package::{parse_package, ExtPackage};
use crate::ext::pstream::{tmdb_kind_for, validate_plan_input, validate_progress_input};
use crate::ext::pstream::{PlanKeys, PstreamPlanInput, PstreamProgressInput};
use crate::ext::pstream_proxy::{ProbeKind, PstreamProxy};
use crate::ext::result::{self, AvailabilityItem, CatalogItem, PstreamStream, StreamItem};
use crate::player::{PlaybackKind, PlaybackPlan, PlaybackSubtitle, PlaybackVariant};
use crate::security::keyring::{read_tmdb_key, Credential};
use crate::tmdb::service::TmdbService;

const MAX_CONCURRENT_CALLS: usize = 4;
const MAX_QUERY_BYTES: usize = 200;
const MAX_ARG_ID_BYTES: usize = 2048;

/// Source verification budgets. A row gets eight seconds and four run at once.
/// The twelve second budget stops new probes from starting; it never turns a
/// slow or unprobed row into a dead one.
const VERIFY_PER_ROW_TIMEOUT: Duration = Duration::from_secs(8);
const VERIFY_TOTAL_BUDGET: Duration = Duration::from_secs(12);
const VERIFY_CONCURRENCY: usize = 4;
const VERIFY_CACHE_TTL: Duration = Duration::from_secs(120);

/// The wire keeps `alive` plus a safe detail string. An unknown row is the one
/// whose detail is exactly this token. Status numbers, connection errors and
/// body sniff failures stay dead.
const VERIFY_UNKNOWN_DETAIL: &str = "unverified";

/// The three states the picker and the player share. An unknown row is kept and
/// offered after the alive rows: it was not answered in time, not proven dead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerifyState {
    Alive,
    Unknown,
    Dead,
}

fn verify_state(row: &ExtVerifyRow) -> VerifyState {
    if row.alive {
        VerifyState::Alive
    } else if row.detail.as_deref() == Some(VERIFY_UNKNOWN_DETAIL) {
        VerifyState::Unknown
    } else {
        VerifyState::Dead
    }
}

type VerifyKey = (String, i64, String, i64, i64);

struct CachedVerify {
    result: ExtVerifyResult,
    fetched_at: Instant,
}

struct ProbeTarget {
    index: usize,
    kind: String,
    /// None only when a validated row still cannot be parsed. Such a row is
    /// reported dead without ever touching the network.
    url: Option<Url>,
    headers: Vec<(String, String)>,
    needs_proxy: bool,
    probe_kind: ProbeKind,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub api_version: String,
    pub kind: String,
    pub trust: String,
    pub source: String,
    pub enabled: bool,
    pub capabilities: Vec<String>,
    pub legal_kind: String,
    pub description: String,
    pub storage_kb: u32,
    pub installed_at: i64,
    pub updated_at: i64,
    pub code_sha256: String,
    pub last_error: Option<String>,
    pub last_health: Option<ExtensionHealth>,
    /// Whether the stored code defines `pstream.embed`. False means the package
    /// can only hand a source link to the browser, never play it here.
    pub embed_resolver: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aether: Option<crate::ext::manifest::AetherMeta>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionHealth {
    pub extension_id: String,
    pub ok: bool,
    pub checked_at: i64,
    pub duration_ms: u64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionRunResult {
    pub extension_id: String,
    pub op: String,
    pub items: Vec<CatalogItem>,
    pub availability: Vec<AvailabilityItem>,
    pub metadata: Option<CatalogItem>,
    pub stream: Option<StreamItem>,
    pub pstreams: Vec<PstreamStream>,
    pub embeds: Vec<String>,
    pub embed_resolvers: Vec<Option<String>>,
    pub health: Option<ExtensionHealth>,
    pub dropped: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionOpenResult {
    pub url: String,
    pub display_host: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionLogEntry {
    pub id: i64,
    pub level: String,
    pub message: String,
    pub created_at: i64,
}

pub struct ExtensionService {
    db: Db,
    calls: Arc<Semaphore>,
    locks: Arc<Mutex<HashMap<String, Arc<Mutex<()>>>>>,
    pending: PendingStore,
    /// One season fetch per title and season per process. The DB decides whether
    /// a fetch is needed; this only stops a burst of plan and progress writes
    /// from starting the same slow request together.
    season_fetches: Arc<Mutex<HashSet<(i64, i64)>>>,
    /// Test double for the TMDB credential. Production reads the stored key.
    tmdb_credential: Option<Credential>,
    /// Recent source checks. Reopening the picker does not re-probe upstream.
    verify_cache: Arc<Mutex<HashMap<VerifyKey, CachedVerify>>>,
}

impl ExtensionService {
    pub fn new(db: Db) -> Self {
        Self::with_pending(db, PendingStore::new())
    }

    fn with_pending(db: Db, pending: PendingStore) -> Self {
        Self {
            db,
            calls: Arc::new(Semaphore::new(MAX_CONCURRENT_CALLS)),
            locks: Arc::new(Mutex::new(HashMap::new())),
            pending,
            season_fetches: Arc::new(Mutex::new(HashSet::new())),
            tmdb_credential: None,
            verify_cache: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    #[cfg(test)]
    pub fn with_pending_ttl(db: Db, ttl: std::time::Duration) -> Self {
        Self::with_pending(db, PendingStore::with_ttl(ttl))
    }

    #[cfg(test)]
    fn with_tmdb_credential(db: Db, credential: Credential) -> Self {
        let mut service = Self::with_pending(db, PendingStore::new());
        service.tmdb_credential = Some(credential);
        service
    }

    pub async fn list(&self) -> AppResult<Vec<ExtensionInfo>> {
        self.db
            .run(|conn| {
                let rows = db::extensions::list(conn)?;
                Ok(rows.iter().map(info_from_row).collect())
            })
            .await
    }

    /// Inspect a file without running it. The bytes and manifest stay in the
    /// pending store until the permission sheet's Install action or expiry.
    pub async fn inspect(&self, path: String) -> AppResult<ExtensionInspect> {
        let (bytes, package) = tokio::task::spawn_blocking(move || install::read_and_parse(&path))
            .await
            .map_err(|_| AppError::internal("The package reader stopped unexpectedly."))??;
        let id = package.manifest.id.clone();
        let existing = self
            .db
            .run(move |conn| db::extensions::get(conn, &id))
            .await?;
        let token = self.pending.insert(
            bytes.clone(),
            package.manifest.clone(),
            package.code_sha256(),
        )?;
        install::build_inspect(token, &bytes, &package, existing.as_ref())
    }

    /// Install only from the reviewed pending bytes. Consent is explicit and a
    /// missing or expired token is a typed error.
    pub async fn install(&self, token: String, consent: bool) -> AppResult<ExtensionInfo> {
        if !consent {
            return Err(AppError::extension_consent_required());
        }
        let pending = self.pending.take(&token)?;
        let package = parse_package(&pending.bytes)
            .map_err(|error| AppError::extension_package_invalid(error.message))?;
        if package.manifest.id != pending.manifest.id
            || package.code_sha256() != pending.code_sha256
        {
            return Err(AppError::extension_package_invalid(
                "The inspected package changed before install. Choose the file again.",
            ));
        }
        self.db
            .run(move |conn| {
                let row = db::extensions::install_community(
                    conn,
                    &package.manifest,
                    &package.code,
                    &package.code_sha256(),
                )?;
                Ok(info_from_row(&row))
            })
            .await
    }

    pub async fn remove(&self, extension_id: String) -> AppResult<()> {
        self.db
            .run({
                let id = extension_id.clone();
                move |conn| db::extensions::remove_community(conn, &id)
            })
            .await?;
        // A removed package must never keep serving cached probe results.
        self.verify_cache
            .lock()
            .await
            .retain(|(id, _, _, _, _), _| id != &extension_id);
        Ok(())
    }

    /// Import an Aether pack from a user pasted URL or a local JSON file path.
    /// The pack is fetched in Rust with a 10 second timeout, a 5 MB cap and
    /// three redirect rechecks. Each entry maps to one community pstream
    /// package and is stored disabled by default. No new trust level exists.
    pub async fn aether_import(
        &self,
        source: String,
        app_version: String,
    ) -> AppResult<crate::ext::aether::AetherImportResult> {
        let trimmed = source.trim().to_string();
        if trimmed.is_empty() || trimmed.len() > 4096 {
            return Err(AppError::validation(
                "Enter an Aether pack URL or file path.",
            ));
        }
        let text = if trimmed.to_ascii_lowercase().starts_with("https://") {
            let url = crate::ext::aether::validate_pack_url(&trimmed)?;
            crate::ext::aether::fetch_pack(&url, &app_version).await?
        } else {
            crate::ext::aether::read_pack_file(&trimmed)?
        };
        let (entries, dropped, warnings) = crate::ext::aether::parse_pack(&text)?;
        self.install_valid_entries(
            entries,
            dropped,
            warnings,
            "pack source",
            "Aether pack entry installed disabled by default.",
            "That pack has no usable sources.",
        )
        .await
    }

    /// Preview a providers fork registry without writing. The registry file
    /// is fetched in Rust and read as text. No registry JS runs.
    pub async fn fork_registry_preview(
        &self,
        source: String,
        app_version: String,
    ) -> AppResult<crate::ext::fork::ForkRegistryPreview> {
        let (preview, _) = crate::ext::fork::load_registry(&source, &app_version).await?;
        Ok(preview)
    }

    /// Import a providers fork registry. Each usable entry maps to one
    /// community pstream package and is stored disabled by default.
    pub async fn fork_registry_import(
        &self,
        source: String,
        app_version: String,
    ) -> AppResult<crate::ext::aether::AetherImportResult> {
        let (preview, entries) = crate::ext::fork::load_registry(&source, &app_version).await?;
        if entries.is_empty() {
            return Err(AppError::extension_invalid(
                "That registry has no usable sources.",
            ));
        }
        self.install_valid_entries(
            entries,
            preview.dropped,
            preview.warnings,
            "fork source",
            "Fork registry entry installed disabled by default.",
            "That registry has no usable sources.",
        )
        .await
    }

    async fn install_valid_entries(
        &self,
        entries: Vec<crate::ext::aether::ValidEntry>,
        mut dropped: usize,
        mut warnings: Vec<String>,
        origin_label: &str,
        log_line: &str,
        empty_message: &str,
    ) -> AppResult<crate::ext::aether::AetherImportResult> {
        let mut installed_ids = Vec::new();
        for entry in entries {
            let entry_id = entry.id.clone();
            let (manifest, code) = match crate::ext::aether::entry_to_manifest(&entry) {
                Ok(mapped) => mapped,
                Err(error) => {
                    dropped += 1;
                    warnings.push(format!(
                        "dropped {origin_label} {entry_id}: {}",
                        error.message
                    ));
                    continue;
                }
            };
            let code_sha = {
                use sha2::{Digest, Sha256};
                hex::encode(Sha256::digest(code.as_bytes()))
            };
            let manifest_clone = manifest.clone();
            let code_clone = code.clone();
            let code_sha_clone = code_sha.clone();
            let log_line = log_line.to_string();
            self.db
                .run(move |conn| {
                    let existing = db::extensions::get(conn, &manifest_clone.id)?;
                    let row = db::extensions::install_community(
                        conn,
                        &manifest_clone,
                        &code_clone,
                        &code_sha_clone,
                    )?;
                    if existing.is_none() {
                        db::extensions::set_enabled(conn, &row.id, false)?;
                    }
                    db::extensions::insert_log(conn, &row.id, "info", &log_line)?;
                    Ok::<_, AppError>(())
                })
                .await?;
            installed_ids.push(manifest.id.clone());
        }
        if installed_ids.is_empty() {
            return Err(AppError::extension_invalid(empty_message));
        }
        warnings.sort();
        warnings.dedup();
        Ok(crate::ext::aether::AetherImportResult {
            installed: installed_ids,
            dropped,
            warnings,
        })
    }

    /// Preview a CloudStream plugins.json list without writing. Each row is
    /// marked as Source, Installer or Unsupported. jars never run.
    pub async fn cloudstream_preview(
        &self,
        source: String,
        app_version: String,
    ) -> AppResult<crate::ext::cloudstream::CloudstreamPreview> {
        let (preview, _) = crate::ext::cloudstream::load_plugins(&source, &app_version).await?;
        Ok(preview)
    }

    /// Import a CloudStream plugins.json list. Each usable row maps to one
    /// disabled community package. Installer rows map to guidance only.
    /// Consent is explicit and stored entries stay disabled by default.
    pub async fn cloudstream_import(
        &self,
        source: String,
        app_version: String,
        consent: bool,
    ) -> AppResult<crate::ext::aether::AetherImportResult> {
        if !consent {
            return Err(AppError::extension_consent_required());
        }
        let (preview, entries) =
            crate::ext::cloudstream::load_plugins(&source, &app_version).await?;
        if entries.is_empty() {
            return Err(AppError::extension_invalid(
                "That list has no usable sources. Installer rows map to guidance only.",
            ));
        }
        self.install_cloudstream_entries(entries, preview.dropped, preview.warnings)
            .await
    }

    async fn install_cloudstream_entries(
        &self,
        entries: Vec<crate::ext::cloudstream::CloudstreamPackage>,
        mut dropped: usize,
        mut warnings: Vec<String>,
    ) -> AppResult<crate::ext::aether::AetherImportResult> {
        let mut installed_ids = Vec::new();
        for entry in entries {
            let entry_id = entry.id.clone();
            let (manifest, code) = match crate::ext::cloudstream::package_to_manifest(&entry) {
                Ok(mapped) => mapped,
                Err(error) => {
                    dropped += 1;
                    warnings.push(format!("dropped plugin row {entry_id}: {}", error.message));
                    continue;
                }
            };
            let code_sha = {
                use sha2::{Digest, Sha256};
                hex::encode(Sha256::digest(code.as_bytes()))
            };
            let manifest_clone = manifest.clone();
            let code_clone = code.clone();
            let code_sha_clone = code_sha.clone();
            self.db
                .run(move |conn| {
                    let existing = db::extensions::get(conn, &manifest_clone.id)?;
                    let row = db::extensions::install_community(
                        conn,
                        &manifest_clone,
                        &code_clone,
                        &code_sha_clone,
                    )?;
                    if existing.is_none() {
                        db::extensions::set_enabled(conn, &row.id, false)?;
                    }
                    db::extensions::insert_log(
                        conn,
                        &row.id,
                        "info",
                        "CloudStream row installed disabled by default.",
                    )?;
                    Ok::<_, AppError>(())
                })
                .await?;
            installed_ids.push(manifest.id.clone());
        }
        if installed_ids.is_empty() {
            return Err(AppError::extension_invalid(
                "That list has no usable sources. Installer rows map to guidance only.",
            ));
        }
        warnings.sort();
        warnings.dedup();
        Ok(crate::ext::aether::AetherImportResult {
            installed: installed_ids,
            dropped,
            warnings,
        })
    }

    pub async fn toggle(&self, extension_id: String, enabled: bool) -> AppResult<ExtensionInfo> {
        self.db
            .run(move |conn| {
                if db::extensions::get(conn, &extension_id)?.is_none() {
                    return Err(AppError::not_found("That extension is not installed."));
                }
                db::extensions::set_enabled(conn, &extension_id, enabled)?;
                let row = db::extensions::get(conn, &extension_id)?
                    .ok_or_else(|| AppError::not_found("That extension is not installed."))?;
                Ok(info_from_row(&row))
            })
            .await
    }

    pub async fn logs(
        &self,
        extension_id: String,
        limit: Option<u32>,
    ) -> AppResult<Vec<ExtensionLogEntry>> {
        self.db
            .run(move |conn| {
                ensure_exists(conn, &extension_id)?;
                let rows = db::extensions::list_logs(conn, &extension_id, limit.unwrap_or(50))?;
                Ok(rows.into_iter().map(log_from_row).collect())
            })
            .await
    }

    /// Health is a status probe. A runtime failure is recorded and returned as
    /// `ok: false` so the page can show the last result; an unknown, disabled
    /// or untrusted package is still a typed command error.
    pub async fn health(&self, extension_id: String) -> AppResult<ExtensionHealth> {
        let id = extension_id.clone();
        let permit = self
            .calls
            .acquire()
            .await
            .map_err(|_| AppError::internal("The extension host is unavailable."))?;
        let lock = self.extension_lock(&id).await;
        let _guard = lock.lock().await;
        let db = self.db.clone();
        let result = tokio::task::spawn_blocking(move || health_blocking(&db, &id))
            .await
            .map_err(|_| AppError::internal("The extension worker stopped unexpectedly."));
        drop(permit);
        result?
    }

    pub async fn run(
        &self,
        extension_id: String,
        op: String,
        args: Option<Value>,
    ) -> AppResult<ExtensionRunResult> {
        let op = ExtensionOp::parse(&op).ok_or_else(|| {
            AppError::validation("That extension operation is not part of the .mqx v1 API.")
        })?;
        if op == ExtensionOp::HealthCheck {
            return Err(AppError::validation(
                "Use extension_health for a health check.",
            ));
        }
        let args = normalize_args(op, args)?;
        let args = if matches!(op, ExtensionOp::PstreamResolve | ExtensionOp::PstreamEmbed) {
            self.add_local_pstream_title(args).await?
        } else {
            args
        };

        let id = extension_id.clone();
        let permit = self
            .calls
            .acquire()
            .await
            .map_err(|_| AppError::internal("The extension host is unavailable."))?;
        let lock = self.extension_lock(&id).await;
        let _guard = lock.lock().await;
        let db = self.db.clone();
        let result = tokio::task::spawn_blocking(move || run_blocking(&db, &id, op, args))
            .await
            .map_err(|_| AppError::internal("The extension worker stopped unexpectedly."));
        drop(permit);
        result?
    }

    /// A page may identify a title, but only the local catalogue supplies the
    /// display title and year that a source uses for its own-site search.
    /// Ignore any page-provided copy of those fields.
    async fn add_local_pstream_title(&self, mut args: Value) -> AppResult<Value> {
        let tmdb_id = args.get("tmdbId").and_then(Value::as_u64).unwrap_or(0);
        let media_type = args
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if let Some(object) = args.as_object_mut() {
            object.remove("title");
            object.remove("year");
        }
        if tmdb_id == 0 || (media_type != "movie" && media_type != "series") {
            return Ok(args);
        }
        let kind = tmdb_kind_for(&media_type).to_string();
        let tmdb_text = tmdb_id.to_string();
        let details = self
            .db
            .run(move |conn| {
                use rusqlite::OptionalExtension;
                let internal: Option<i64> = conn
                    .query_row(
                        "SELECT title_id FROM external_ids
                          WHERE source = 'tmdb' AND external_id = ?1 AND kind = ?2 LIMIT 1",
                        rusqlite::params![tmdb_text, kind],
                        |row| row.get(0),
                    )
                    .optional()?;
                let Some(internal) = internal else {
                    return Ok::<_, AppError>(None);
                };
                let (title, year, _, _) = crate::db::stremio::title_meta(conn, internal)?;
                Ok(Some((title, year)))
            })
            .await?;
        if let Some((title, year)) = details {
            args["title"] = serde_json::json!(title);
            args["year"] = serde_json::json!(year);
        }
        Ok(args)
    }

    pub async fn open(
        &self,
        extension_id: String,
        external_url: String,
    ) -> AppResult<ExtensionOpenResult> {
        let trimmed = external_url.trim().to_string();
        if trimmed.is_empty() || trimmed.len() > 4096 {
            return Err(AppError::validation("That link is not valid."));
        }
        let row = self
            .db
            .run(move |conn| db::extensions::get(conn, &extension_id))
            .await?
            .ok_or_else(|| AppError::not_found("That extension is not installed."))?;
        if !row.enabled {
            return Err(AppError::extension_disabled());
        }
        if row.trust != "builtin" && row.trust != "community" {
            return Err(AppError::extension_untrusted());
        }
        let url = crate::ext::net::public_https_url(&trimmed)
            .ok_or_else(|| AppError::extension_denied("That link is not a public https link."))?;
        let display = url.host_str().unwrap_or_default().to_string();
        if display.is_empty() {
            return Err(AppError::extension_invalid("That link has no host."));
        }
        Ok(ExtensionOpenResult {
            url: url.to_string(),
            display_host: display,
        })
    }

    pub async fn plan(
        &self,
        proxy: Arc<PstreamProxy>,
        input: PstreamPlanInput,
    ) -> AppResult<PlaybackPlan> {
        let PlanKeys {
            extension_id,
            media_type,
            season,
            episode,
            stream_index: index,
            embed_index: embed,
            start_position_sec: start,
        } = validate_plan_input(&input)?;
        let tmdb_id = input.tmdb_id;
        let package = self
            .db
            .run({
                let extension_id = extension_id.clone();
                move |conn| {
                    let row = db::extensions::get(conn, &extension_id)?
                        .ok_or_else(|| AppError::not_found("That extension is not installed."))?;
                    if !row.enabled {
                        return Err(AppError::extension_disabled());
                    }
                    if row.trust != "builtin" && row.trust != "community" {
                        return Err(AppError::extension_untrusted());
                    }
                    row.manifest().map(|manifest| (row.name.clone(), manifest))
                }
            })
            .await?;
        let (extension_name, manifest) = package;
        if !manifest.capabilities().contains(&"pstream") {
            return Err(AppError::extension_denied(
                "That extension has no pstream capability.",
            ));
        }
        if manifest.api_version != "1.1" {
            return Err(AppError::extension_denied("Pstream needs apiVersion 1.1."));
        }
        let tmdb_kind = tmdb_kind_for(&media_type).to_string();
        let media_type_for_rows = media_type.clone();
        let resolved = self
            .db
            .run(move |conn| {
                use rusqlite::OptionalExtension;
                let tmdb_text = tmdb_id.to_string();
                let internal: Option<i64> = conn
                    .query_row(
                        "SELECT title_id FROM external_ids
                          WHERE source = 'tmdb' AND external_id = ?1 AND kind = ?2 LIMIT 1",
                        rusqlite::params![tmdb_text, tmdb_kind],
                        |row| row.get(0),
                    )
                    .optional()?;
                let internal = internal.ok_or_else(|| {
                    AppError::not_found("That title is not in the local catalogue yet.")
                })?;
                let boundary = crate::db::stremio::boundary_id_for_title(conn, internal)?;
                let (title, year, runtime_min, _) = crate::db::stremio::title_meta(conn, internal)?;
                let episode_row = match (&media_type_for_rows as &str, season, episode) {
                    ("series", s, e) => crate::db::stremio::episode_row_for(conn, internal, s, e)?,
                    _ => None,
                };
                let imdb = crate::db::stremio::imdb_id_for_title(conn, internal)?;
                Ok::<_, AppError>((
                    internal,
                    boundary,
                    title,
                    year,
                    runtime_min * 60,
                    episode_row,
                    imdb,
                ))
            })
            .await?;
        let (internal_id, boundary, title, year, runtime_sec, episode_row, imdb) = resolved;
        // Extension titles often have no cached episodes, which leaves Up next
        // empty. Fill the one season this plan needs without holding the plan.
        self.ensure_season_episodes(tmdb_id, &media_type, season)
            .await;
        let episode_id = episode_row.map(|(id, _)| id).unwrap_or(0);
        let mut args = serde_json::json!({
            "tmdbId": tmdb_id,
            "type": media_type,
            "title": title,
            "year": year,
        });
        if media_type == "series" {
            args["season"] = serde_json::json!(season);
            args["episode"] = serde_json::json!(episode);
        }
        if let Some(imdb) = imdb {
            args["imdbId"] = serde_json::json!(imdb);
        }
        let run = self
            .run(
                extension_id.clone(),
                "pstream.resolve".to_string(),
                Some(args.clone()),
            )
            .await?;
        // Second stage. A P-Stream family source usually returns embed links
        // rather than a file, so an embed index resolves that link through the
        // package's optional `pstream.embed`. The WebView sends an index; the
        // URL comes from the resolve result Rust just read.
        let embedded = match embed {
            Some(embed_index) => {
                let url = run
                    .embeds
                    .get(embed_index)
                    .ok_or_else(|| AppError::validation("That source link index is not valid."))?;
                let resolver_id = run
                    .embed_resolvers
                    .get(embed_index)
                    .and_then(|id| id.as_deref())
                    .unwrap_or(&extension_id)
                    .to_string();
                let mut embed_args = args.clone();
                embed_args["url"] = serde_json::json!(url);
                Some(
                    self.run(resolver_id, "pstream.embed".to_string(), Some(embed_args))
                        .await?,
                )
            }
            None => None,
        };
        let resolved: &[PstreamStream] = match &embedded {
            Some(result) => &result.pstreams,
            None => &run.pstreams,
        };
        let picked = resolved
            .get(index)
            .ok_or_else(|| AppError::validation("That stream index is not valid."))?;
        let parsed = reqwest::Url::parse(&picked.url)
            .map_err(|_| AppError::playback_rejected("That stream link is not valid."))?;
        if parsed.to_string().len() > 2048 {
            return Err(AppError::playback_rejected("That stream link is too long."));
        }
        let playback_kind = match picked.kind {
            crate::ext::manifest::StreamKind::Mp4 => PlaybackKind::Mp4,
            crate::ext::manifest::StreamKind::Hls => PlaybackKind::Hls,
        };
        let headers: Vec<(String, String)> = picked
            .headers
            .iter()
            .map(|header| (header.name.clone(), header.value.clone()))
            .collect();
        let stream_url = if picked.needs_proxy || !headers.is_empty() {
            let id = proxy.register(parsed.clone(), headers.clone());
            proxy.proxy_url_for(&id).await?
        } else {
            parsed.to_string()
        };
        let mut subtitles: Vec<PlaybackSubtitle> = Vec::new();
        for (caption_index, caption) in picked.captions.iter().take(8).enumerate() {
            let Ok(caption_url) = reqwest::Url::parse(&caption.url) else {
                continue;
            };
            let caption_id = proxy.register(caption_url, headers.clone());
            let Ok(caption_proxy) = proxy.proxy_url_for(&caption_id).await else {
                continue;
            };
            let language = if caption.lang.trim().is_empty() {
                "und".to_string()
            } else {
                caption.lang.trim().to_ascii_lowercase()
            };
            let label = if caption.label.trim().is_empty() {
                if language == "und" {
                    "Subtitles".to_string()
                } else {
                    language.clone()
                }
            } else {
                caption.label.trim().chars().take(64).collect::<String>()
            };
            subtitles.push(PlaybackSubtitle {
                id: format!("pstream-{index}-{caption_index}"),
                language,
                label,
                url: caption_proxy,
                burn_in: false,
            });
        }
        let duration_sec = episode_row.map(|(_, secs)| secs).unwrap_or(runtime_sec);
        let stored =
            self.db
                .run(move |conn| {
                    use rusqlite::OptionalExtension;
                    let stored: Option<(i64, i64, i64)> = conn
                        .query_row(
                            "SELECT position_sec, duration_sec, completed FROM playback_state
                          WHERE title_id = ?1 AND episode_id = ?2",
                            rusqlite::params![internal_id, episode_id],
                            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                        )
                        .optional()?;
                    Ok::<_, AppError>(stored.map(|(position, duration, completed)| {
                        (position, duration, completed == 1)
                    }))
                })
                .await?;
        let resume_position_sec = match start {
            Some(value) => {
                let duration = if duration_sec > 0 {
                    duration_sec
                } else {
                    value.max(1)
                };
                if value > 4 && (duration <= 0 || (value as f64) < (duration as f64) * 0.95) {
                    Some(value)
                } else if value == 0 {
                    Some(0)
                } else {
                    None
                }
            }
            None => stored.and_then(|(position, duration, completed)| {
                if completed {
                    return None;
                }
                let total = if duration > 0 { duration } else { duration_sec };
                if position > 4 && (total <= 0 || (position as f64) < (total as f64) * 0.95) {
                    Some(position)
                } else {
                    None
                }
            }),
        };
        let resume_position_sec = resume_position_sec.filter(|value| *value > 0);
        let kind_label = match playback_kind {
            PlaybackKind::Mp4 => "MP4",
            PlaybackKind::Webm => "WebM",
            PlaybackKind::Hls => "HLS",
        };
        let variant_label = if picked.needs_proxy || !headers.is_empty() {
            format!("{kind_label} via proxy")
        } else {
            format!("{kind_label} source")
        };
        let variant_id = format!("pstream-{index}");
        let variant = PlaybackVariant {
            id: variant_id.clone(),
            label: variant_label,
            url: stream_url.clone(),
            kind: playback_kind,
            height: None,
            bitrate: None,
        };
        let source_page = match embed {
            Some(embed_index) => run.embeds.get(embed_index).cloned().unwrap_or_default(),
            None => run.embeds.first().cloned().unwrap_or_default(),
        };
        let item_id = format!("pstream:{tmdb_id}:{media_type}:{season}:{episode}:{index}");
        Ok(PlaybackPlan {
            title_id: boundary,
            title,
            year,
            url: stream_url,
            kind: playback_kind,
            variants: vec![variant],
            default_variant_id: variant_id,
            duration_sec,
            poster: String::new(),
            subtitles,
            headers: Vec::new(),
            license_label: format!("{extension_name} Pstream stream"),
            license_url: String::new(),
            source_page,
            source_name: extension_id,
            play_session_id: None,
            item_id: Some(item_id),
            server_id: None,
            resume_position_sec,
        })
    }

    /// Re-run the package's resolve from ids alone, then probe every file row
    /// server side. The page never names a URL, a header or a probe target.
    pub async fn verify(
        &self,
        proxy: Arc<PstreamProxy>,
        input: ExtVerifyInput,
    ) -> AppResult<ExtVerifyResult> {
        let extension_id = input.extension_id.trim().to_string();
        if extension_id.is_empty() || extension_id.len() > 128 {
            return Err(AppError::validation("That extension id is not valid."));
        }
        let media_type = input.media_type.trim().to_string();
        let key = (
            extension_id.clone(),
            input.tmdb_id,
            media_type.clone(),
            input.season.unwrap_or_default(),
            input.episode.unwrap_or_default(),
        );
        let args = serde_json::json!({
            "tmdbId": input.tmdb_id,
            "type": media_type,
            "season": input.season,
            "episode": input.episode,
            "imdbId": input.imdb_id,
        });
        normalize_pstream_args(&args)?;
        let id = extension_id.clone();
        self.db
            .run(move |conn| -> AppResult<()> {
                let row = db::extensions::get(conn, &id)?
                    .ok_or_else(|| AppError::not_found("That extension is not installed."))?;
                if !row.enabled {
                    return Err(AppError::extension_disabled());
                }
                if row.trust != "builtin" && row.trust != "community" {
                    return Err(AppError::extension_untrusted());
                }
                let manifest = row.manifest()?;
                if !manifest.capabilities().contains(&"pstream") {
                    return Err(AppError::extension_denied(
                        "That extension has no pstream capability.",
                    ));
                }
                if manifest.api_version != "1.1" {
                    return Err(AppError::extension_denied("Pstream needs apiVersion 1.1."));
                }
                Ok(())
            })
            .await?;
        let run = self
            .run(extension_id, "pstream.resolve".to_string(), Some(args))
            .await?;
        let targets = run
            .pstreams
            .iter()
            .enumerate()
            .map(|(index, row)| {
                let (kind, probe_kind) = match row.kind {
                    crate::ext::manifest::StreamKind::Mp4 => ("mp4".to_string(), ProbeKind::Mp4),
                    crate::ext::manifest::StreamKind::Hls => ("hls".to_string(), ProbeKind::Hls),
                };
                let headers: Vec<(String, String)> = row
                    .headers
                    .iter()
                    .map(|header| (header.name.clone(), header.value.clone()))
                    .collect();
                let parsed = Url::parse(&row.url)
                    .ok()
                    .filter(|url| url.to_string().len() <= 2048);
                let needs_proxy = row.needs_proxy || !headers.is_empty();
                ProbeTarget {
                    index,
                    kind,
                    url: parsed,
                    headers,
                    needs_proxy,
                    probe_kind,
                }
            })
            .collect();
        Ok(verify_targets(
            &self.verify_cache,
            key,
            &proxy,
            targets,
            VERIFY_PER_ROW_TIMEOUT,
            VERIFY_TOTAL_BUDGET,
            VERIFY_CONCURRENCY,
        )
        .await)
    }

    pub async fn progress(&self, input: PstreamProgressInput) -> AppResult<ProgressSummary> {
        let (extension_id, event, season, episode) = validate_progress_input(&input)?;
        let tmdb_id = input.tmdb_id;
        let media_type = input.media_type.trim().to_string();
        let _paused = input.paused;
        let position = input.position_sec.clamp(0, 100 * 60 * 60);
        let duration = input.duration_sec.clamp(0, 100 * 60 * 60);
        let played_hint =
            duration > 0 && position.saturating_mul(100) >= duration.saturating_mul(90);
        self.ensure_season_episodes(tmdb_id, &media_type, season)
            .await;
        let db = self.db.clone();
        db.run(move |conn| {
            use rusqlite::OptionalExtension;
            let tmdb_kind = tmdb_kind_for(&media_type).to_string();
            let tmdb_text = tmdb_id.to_string();
            let internal: Option<i64> = conn
                .query_row(
                    "SELECT title_id FROM external_ids
                      WHERE source = 'tmdb' AND external_id = ?1 AND kind = ?2 LIMIT 1",
                    rusqlite::params![tmdb_text, tmdb_kind],
                    |row| row.get(0),
                )
                .optional()?;
            let internal = internal.ok_or_else(|| {
                AppError::not_found("That title is not in the local catalogue yet.")
            })?;
            let stored_imdb: Option<String> = None;
            let _ = stored_imdb;
            let row = db::extensions::get(conn, &extension_id)?
                .ok_or_else(|| AppError::not_found("That extension is not installed."))?;
            let _ = row;
            let episode_id = if media_type == "series" {
                crate::db::stremio::episode_row_for(conn, internal, season, episode)?
                    .map(|(id, _)| id)
                    .unwrap_or(0)
            } else {
                0
            };
            let completed = if event == "stopped" && played_hint {
                Some(true)
            } else {
                None
            };
            crate::db::stremio::stremio_progress_set(
                conn,
                internal,
                episode_id,
                position,
                duration,
                completed,
                &extension_id,
            )
        })
        .await
    }

    /// Fetch one season's episodes when an extension plan or progress write is
    /// the first one to notice the gap. The fetch runs in the background: a
    /// slow or offline TMDB never delays or fails playback.
    async fn ensure_season_episodes(&self, tmdb_id: i64, media_type: &str, season: i64) {
        if media_type != "series" {
            return;
        }
        if !(0..=99).contains(&season) {
            return;
        }
        if !self.season_fetches.lock().await.insert((tmdb_id, season)) {
            return;
        }
        let db = self.db.clone();
        let credential = self.tmdb_credential.clone();
        tokio::spawn(async move {
            let result = refresh_season_episodes(&db, credential, tmdb_id, season).await;
            if let Err(error) = result {
                tracing::warn!(
                    code = error.code.as_str(),
                    "extension season episode cache refresh failed"
                );
            }
        });
    }

    async fn extension_lock(&self, id: &str) -> Arc<Mutex<()>> {
        let mut locks = self.locks.lock().await;
        locks
            .entry(id.to_string())
            .or_insert_with(|| Arc::new(Mutex::new(())))
            .clone()
    }
}

/// One season per call. The TMDB service is built here so the extension host
/// keeps using the same cached season path as the catalogue command.
async fn refresh_season_episodes(
    db: &Db,
    credential: Option<Credential>,
    tmdb_id: i64,
    season: i64,
) -> AppResult<()> {
    let tmdb_text = tmdb_id.to_string();
    let kind = tmdb_kind_for("series").to_string();
    let internal = db
        .run(move |conn| {
            use rusqlite::OptionalExtension;
            conn.query_row(
                "SELECT title_id FROM external_ids
                  WHERE source = 'tmdb' AND external_id = ?1 AND kind = ?2 LIMIT 1",
                rusqlite::params![tmdb_text, kind],
                |row| row.get::<_, i64>(0),
            )
            .optional()
            .map_err(AppError::from)
        })
        .await?;
    let Some(internal) = internal else {
        return Ok(());
    };
    let cached = db
        .run(move |conn| {
            conn.query_row(
                "SELECT COUNT(*) FROM episodes WHERE title_id = ?1 AND season_number = ?2",
                rusqlite::params![internal, season],
                |row| row.get::<_, i64>(0),
            )
            .map_err(AppError::from)
        })
        .await?;
    if cached > 0 {
        return Ok(());
    }
    let language = db
        .run(|conn| Ok(db::settings::load(conn)?.language))
        .await?;
    let credential = credential.or_else(|| {
        read_tmdb_key()
            .ok()
            .flatten()
            .and_then(|raw| Credential::from_key(&raw).ok())
    });
    let Some(tmdb) = TmdbService::new(db.clone(), env!("CARGO_PKG_VERSION"), credential).ok()
    else {
        return Ok(());
    };
    let fetched = tmdb.season(tmdb_id, season, &language).await?;
    let season_detail = fetched.value;
    db.run(move |conn| crate::db::catalog::upsert_season_detail(conn, internal, &season_detail))
        .await
}

/// One cache lookup per picker resolve. The key leaves out the IMDb id on
/// purpose: season and episode already identify the title row being checked.
async fn verify_targets(
    cache: &Mutex<HashMap<VerifyKey, CachedVerify>>,
    key: VerifyKey,
    proxy: &Arc<PstreamProxy>,
    targets: Vec<ProbeTarget>,
    per_row: Duration,
    total: Duration,
    concurrency: usize,
) -> ExtVerifyResult {
    {
        let guard = cache.lock().await;
        if let Some(entry) = guard.get(&key) {
            if entry.fetched_at.elapsed() < VERIFY_CACHE_TTL {
                return entry.result.clone();
            }
        }
    }
    let result = probe_targets(proxy, targets, per_row, total, concurrency).await;
    let mut guard = cache.lock().await;
    guard.remove(&key);
    // A row that was not verified in time must be tried again on the next
    // open. Caching an unknown answer would keep it from ever being proven.
    if result
        .results
        .iter()
        .any(|row| verify_state(row) == VerifyState::Unknown)
    {
        return result;
    }
    guard.insert(
        key,
        CachedVerify {
            result: result.clone(),
            fetched_at: Instant::now(),
        },
    );
    result
}

/// Four probes at a time, eight seconds each. The twelve second budget only
/// stops new probes from starting: a row is checked as soon as a worker is
/// free, and its answer is written to the result the moment it settles. Rows
/// that never start are unknown, never dead. Completed answers are never
/// discarded by a budget boundary.
async fn probe_targets(
    proxy: &Arc<PstreamProxy>,
    targets: Vec<ProbeTarget>,
    per_row: Duration,
    total: Duration,
    concurrency: usize,
) -> ExtVerifyResult {
    let kinds: HashMap<usize, String> = targets
        .iter()
        .map(|target| (target.index, target.kind.clone()))
        .collect();
    let started = Instant::now();
    let probes = targets.into_iter().map(|target| {
        let proxy = Arc::clone(proxy);
        async move {
            let outcome = if started.elapsed() >= total {
                crate::ext::pstream_proxy::ProbeOutcome::unknown("budget")
            } else {
                match target.url {
                    Some(url) => {
                        proxy
                            .probe(
                                &url,
                                &target.headers,
                                target.needs_proxy,
                                target.probe_kind,
                                per_row,
                            )
                            .await
                    }
                    None => crate::ext::pstream_proxy::ProbeOutcome::dead("invalid row"),
                }
            };
            (target.index, outcome)
        }
    });
    let mut running = futures_util::stream::iter(probes).buffer_unordered(concurrency);
    let mut rows: Vec<ExtVerifyRow> = Vec::new();
    while let Some((index, outcome)) = running.next().await {
        let alive = outcome.is_alive();
        let detail = if outcome.state == crate::ext::pstream_proxy::ProbeState::Unknown {
            Some(VERIFY_UNKNOWN_DETAIL.to_string())
        } else {
            outcome.detail
        };
        rows.push(ExtVerifyRow {
            index,
            kind: kinds.get(&index).cloned().unwrap_or_default(),
            alive,
            detail,
        });
    }
    rows.sort_by_key(|row| row.index);
    ExtVerifyResult {
        results: rows,
        verified_at: db::now_secs(),
    }
}

fn normalize_args(op: ExtensionOp, args: Option<Value>) -> AppResult<Value> {
    let args = args.unwrap_or_else(|| Value::Object(Default::default()));
    if !args.is_object() {
        return Err(AppError::validation(
            "Extension arguments must be a JSON object.",
        ));
    }
    match op {
        ExtensionOp::CatalogSearch => {
            let query = args
                .get("query")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if query.len() > MAX_QUERY_BYTES {
                return Err(AppError::validation("The search query is too long."));
            }
        }
        ExtensionOp::MetadataGet | ExtensionOp::StreamResolve => {
            let id = args.get("id").and_then(Value::as_str).unwrap_or("").trim();
            if id.is_empty() || id.len() > MAX_ARG_ID_BYTES {
                return Err(AppError::validation("A catalog item id is required."));
            }
        }
        ExtensionOp::PstreamResolve => {
            normalize_pstream_args(&args)?;
        }
        ExtensionOp::PstreamEmbed => {
            // `extension_plan` builds this from the package's own resolve
            // output. The page cannot reach this op, but the URL is still
            // checked here so a bug upstream cannot pass an arbitrary target
            // to the scraper.
            let url = args
                .get("url")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("");
            if url.is_empty()
                || url.len() > 2048
                || crate::ext::net::public_https_url(url).is_none()
            {
                return Err(AppError::validation(
                    "A source link must be a public https URL.",
                ));
            }
            normalize_pstream_args(&args)?;
        }
        _ => {}
    }
    Ok(args)
}

fn normalize_pstream_args(args: &Value) -> AppResult<()> {
    let tmdb_id = args.get("tmdbId").and_then(Value::as_u64).unwrap_or(0);
    if tmdb_id == 0 || tmdb_id > 100_000_000 {
        return Err(AppError::validation("A TMDB id is required."));
    }
    let kind = args
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if kind != "movie" && kind != "series" {
        return Err(AppError::validation(
            "A type of movie or series is required.",
        ));
    }
    let season = args.get("season").and_then(Value::as_i64);
    let episode = args.get("episode").and_then(Value::as_i64);
    if kind == "movie" {
        if let Some(s) = season {
            if s != 0 {
                return Err(AppError::validation("A film takes no season."));
            }
        }
        if let Some(e) = episode {
            if e != 0 {
                return Err(AppError::validation("A film takes no episode."));
            }
        }
    } else {
        let s = season.ok_or_else(|| AppError::validation("A series needs a season number."))?;
        let e = episode.ok_or_else(|| AppError::validation("A series needs an episode number."))?;
        if !(0..=99).contains(&s) {
            return Err(AppError::validation("A season must be 0 to 99."));
        }
        if !(1..=999).contains(&e) {
            return Err(AppError::validation("An episode must be 1 to 999."));
        }
    }
    if let Some(imdb) = args.get("imdbId") {
        if !imdb.is_null() {
            let raw = imdb
                .as_str()
                .ok_or_else(|| AppError::validation("An IMDb id must be text."))?;
            check_imdb_id(raw)?;
        }
    }
    Ok(())
}

fn check_imdb_id(raw: &str) -> AppResult<()> {
    let trimmed = raw.trim();
    if trimmed.len() < 3 || trimmed.len() > 32 {
        return Err(AppError::validation("That IMDb id is not usable."));
    }
    let (prefix, digits) = trimmed.split_at(2);
    if prefix != "tt" || digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return Err(AppError::validation("That IMDb id is not usable."));
    }
    Ok(())
}

fn info_from_row(row: &ExtensionRow) -> ExtensionInfo {
    let manifest = Manifest::from_json(&row.manifest_json).ok();
    ExtensionInfo {
        id: row.id.clone(),
        name: row.name.clone(),
        version: row.version.clone(),
        api_version: row.api_version.clone(),
        kind: "provider".to_string(),
        trust: row.trust.clone(),
        source: if row.trust == "builtin" {
            "builtin".to_string()
        } else {
            "sideload".to_string()
        },
        enabled: row.enabled,
        capabilities: manifest
            .as_ref()
            .map(|manifest| {
                manifest
                    .capabilities()
                    .into_iter()
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default(),
        legal_kind: manifest
            .as_ref()
            .map(|manifest| manifest.legal.kind.as_str().to_string())
            .unwrap_or_else(|| "unknown".to_string()),
        description: manifest
            .as_ref()
            .map(|manifest| manifest.metadata.description.clone())
            .unwrap_or_default(),
        storage_kb: row.storage_kb,
        installed_at: row.installed_at,
        updated_at: row.updated_at,
        code_sha256: row.code_sha256.clone(),
        last_error: row.last_error.clone(),
        embed_resolver: defines_embed_resolver(&row.code),
        last_health: row.last_health_at.map(|checked_at| ExtensionHealth {
            extension_id: row.id.clone(),
            ok: row.last_health_ok.unwrap_or(false),
            checked_at,
            duration_ms: 0,
            message: row
                .last_health_message
                .clone()
                .unwrap_or_else(|| "No health result was recorded.".to_string()),
        }),
        aether: manifest
            .as_ref()
            .and_then(|manifest| manifest.aether.clone()),
    }
}

/// Whether stored package code defines the optional second stage. The host
/// dispatches by name, so a literal key in `globalThis.marquee` is the only
/// signal that exists before a call runs.
fn defines_embed_resolver(code: &[u8]) -> bool {
    std::str::from_utf8(code)
        .map(|text| text.contains("pstream.embed"))
        .unwrap_or(false)
}

fn log_from_row(row: ExtensionLogRow) -> ExtensionLogEntry {
    ExtensionLogEntry {
        id: row.id,
        level: row.level,
        message: row.message,
        created_at: row.created_at,
    }
}

fn ensure_exists(conn: &rusqlite::Connection, id: &str) -> AppResult<()> {
    if db::extensions::get(conn, id)?.is_none() {
        return Err(AppError::not_found("That extension is not installed."));
    }
    Ok(())
}

fn load_package(db: &Db, id: &str) -> AppResult<ExtPackage> {
    let row = db
        .with_conn(|conn| db::extensions::get(conn, id))?
        .ok_or_else(|| AppError::not_found("That extension is not installed."))?;
    if !row.enabled {
        return Err(AppError::extension_disabled());
    }
    if row.trust != "builtin" && row.trust != "community" {
        return Err(AppError::extension_untrusted());
    }
    let manifest = row.manifest()?;
    let code = row.code_text()?;
    let digest = hex::encode(Sha256::digest(code.as_bytes()));
    if digest != row.code_sha256 {
        return Err(AppError::extension_invalid(
            "The stored extension code does not match its recorded hash.",
        ));
    }
    Ok(ExtPackage {
        manifest,
        code,
        icon_present: false,
    })
}

fn health_blocking(db: &Db, id: &str) -> AppResult<ExtensionHealth> {
    let package = load_package(db, id)?;
    let storage = Arc::new(DbStorage {
        db: db.clone(),
        extension_id: id.to_string(),
        limit_kb: package.manifest.permissions.storage_kb,
    });
    let logger = Arc::new(DbLogger {
        db: db.clone(),
        extension_id: id.to_string(),
    });
    let started = std::time::Instant::now();
    let output = host::run(
        &package,
        ExtensionOp::HealthCheck,
        &Value::Object(Default::default()),
        storage,
        logger,
        &HostLimits::for_op(ExtensionOp::HealthCheck),
    );
    let checked_at = db::now_secs();
    let health = match output {
        Ok(output) => {
            let (ok, message) = result::validate_health_value(&output.value);
            let _ = db.with_conn(|conn| db::extensions::record_health(conn, id, ok, &message));
            ExtensionHealth {
                extension_id: id.to_string(),
                ok,
                checked_at,
                duration_ms: output.duration_ms,
                message,
            }
        }
        Err(error) => {
            let message = error.message.clone();
            let _ = db.with_conn(|conn| db::extensions::record_health(conn, id, false, &message));
            ExtensionHealth {
                extension_id: id.to_string(),
                ok: false,
                checked_at,
                duration_ms: started.elapsed().as_millis() as u64,
                message: error.message,
            }
        }
    };
    Ok(health)
}

fn run_blocking(db: &Db, id: &str, op: ExtensionOp, args: Value) -> AppResult<ExtensionRunResult> {
    let package = load_package(db, id)?;
    let storage = Arc::new(DbStorage {
        db: db.clone(),
        extension_id: id.to_string(),
        limit_kb: package.manifest.permissions.storage_kb,
    });
    let logger = Arc::new(DbLogger {
        db: db.clone(),
        extension_id: id.to_string(),
    });
    let output = match host::run(
        &package,
        op,
        &args,
        storage,
        logger.clone(),
        &HostLimits::for_op(op),
    ) {
        Ok(output) => output,
        Err(error) => {
            let _ =
                db.with_conn(|conn| db::extensions::set_last_error(conn, id, Some(&error.message)));
            return Err(error);
        }
    };

    let mut run = ExtensionRunResult {
        extension_id: id.to_string(),
        op: op.as_str().to_string(),
        items: Vec::new(),
        availability: Vec::new(),
        metadata: None,
        stream: None,
        pstreams: Vec::new(),
        embeds: Vec::new(),
        embed_resolvers: Vec::new(),
        health: None,
        dropped: 0,
    };

    match op {
        ExtensionOp::CatalogList | ExtensionOp::CatalogSearch => {
            let validated = result::validate_catalog(&output.value)?;
            run.items = validated.value;
            run.dropped = validated.dropped as u32;
            log_warnings(&logger, &validated.warnings);
        }
        ExtensionOp::MetadataGet => {
            run.metadata = Some(result::validate_metadata(&output.value)?);
        }
        ExtensionOp::AvailabilityList => {
            let validated = result::validate_availability(&output.value)?;
            run.availability = validated.value;
            run.dropped = validated.dropped as u32;
            log_warnings(&logger, &validated.warnings);
        }
        ExtensionOp::StreamResolve => {
            run.stream = Some(result::validate_stream(&package, &output.value)?);
        }
        ExtensionOp::PstreamResolve => {
            let validated = result::validate_pstream(&package, &output.value)?;
            run.pstreams = validated.value.streams;
            run.embeds = validated.value.embeds;
            run.embed_resolvers = validated.value.embed_resolvers;
            run.dropped = validated.dropped as u32;
            log_warnings(&logger, &validated.warnings);
        }
        ExtensionOp::PstreamEmbed => {
            // The second stage returns playable files for one embed link. The
            // same row validation applies: public https, inside the declared
            // media origins, mp4 or hls.
            let validated = result::validate_pstream(&package, &output.value)?;
            run.pstreams = validated.value.streams;
            run.dropped = validated.dropped as u32;
            log_warnings(&logger, &validated.warnings);
        }
        ExtensionOp::HealthCheck => {
            return Err(AppError::validation(
                "Use extension_health for a health check.",
            ));
        }
    }

    let _ = db.with_conn(|conn| db::extensions::set_last_error(conn, id, None));
    Ok(run)
}

fn log_warnings(logger: &Arc<DbLogger>, warnings: &[String]) {
    for warning in warnings {
        logger.log("warn", warning);
    }
}

struct DbStorage {
    db: Db,
    extension_id: String,
    limit_kb: u32,
}

impl ExtStorage for DbStorage {
    fn get(&self, key: &str) -> AppResult<Option<String>> {
        self.db
            .with_conn(|conn| db::extensions::storage_get(conn, &self.extension_id, key))
    }

    fn set(&self, key: &str, value: &str) -> AppResult<()> {
        self.db.with_conn(|conn| {
            db::extensions::storage_set(conn, &self.extension_id, key, value, self.limit_kb)
        })
    }

    fn remove(&self, key: &str) -> AppResult<()> {
        self.db
            .with_conn(|conn| db::extensions::storage_remove(conn, &self.extension_id, key))
    }
}

struct DbLogger {
    db: Db,
    extension_id: String,
}

impl ExtLogger for DbLogger {
    fn log(&self, level: &str, message: &str) {
        let _ = self
            .db
            .with_conn(|conn| db::extensions::insert_log(conn, &self.extension_id, level, message));
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

    use super::*;
    use crate::ext::builtin;
    use crate::ext::manifest::{valid_manifest, Capability};
    use crate::ext::package::fixtures::package_zip;

    static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

    struct TempPackage {
        path: PathBuf,
    }

    impl TempPackage {
        fn new(bytes: &[u8]) -> Self {
            let dir = std::env::temp_dir().join("marquee-ext-tests");
            std::fs::create_dir_all(&dir).expect("temp dir");
            let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
            let path = dir.join(format!("package-{seq}.mqx"));
            std::fs::write(&path, bytes).expect("write package");
            Self { path }
        }

        fn path_string(&self) -> String {
            self.path.to_string_lossy().into_owned()
        }
    }

    impl Drop for TempPackage {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.path);
        }
    }

    fn service() -> ExtensionService {
        let db = Db::open_in_memory().expect("db");
        db.with_conn(|conn| builtin::install(conn))
            .expect("install");
        ExtensionService::new(db)
    }

    fn community_manifest() -> Manifest {
        let mut manifest = valid_manifest();
        manifest.id = "app.marquee.community-test".to_string();
        manifest.name = "Community Test".to_string();
        manifest.metadata.description = "A test community package.".to_string();
        manifest.capabilities = vec![
            Capability::Catalog,
            Capability::Metadata,
            Capability::Stream,
        ];
        manifest.permissions.media_origins = vec!["https://example.com".to_string()];
        manifest
    }

    const COMMUNITY_CODE: &str = r#"
globalThis.marquee = {
  "catalog.list"() {
    return { items: [{
      id: "community-test:one",
      title: "One",
      year: 2010,
      kind: "clip",
      overview: "A test clip.",
      runtimeSec: 30,
      artworkUrl: "",
      licenseLabel: "CC0 1.0",
      licenseUrl: "https://creativecommons.org/publicdomain/zero/1.0/",
      sourcePage: "https://example.com/one"
    }] };
  },
  "catalog.search"(args) {
    return { items: [] };
  },
  "metadata.get"() {
    return {
      id: "community-test:one",
      title: "One",
      year: 2010,
      kind: "clip",
      overview: "A test clip.",
      runtimeSec: 30,
      artworkUrl: "",
      licenseLabel: "CC0 1.0",
      licenseUrl: "https://creativecommons.org/publicdomain/zero/1.0/",
      sourcePage: "https://example.com/one"
    };
  },
  "availability.list"() {
    return { items: [{
      id: "community-test:one",
      regions: ["US"],
      monetization: "free",
      provider: "Example"
    }] };
  },
  "stream.resolve"() {
    return {
      id: "community-test:one",
      url: "https://example.com/media.mp4",
      kind: "mp4",
      licenseLabel: "CC0 1.0",
      licenseUrl: "https://creativecommons.org/publicdomain/zero/1.0/",
      sourcePage: "https://example.com/one",
      sourceName: "Example"
    };
  }
};
"#;

    fn community_zip() -> Vec<u8> {
        package_zip(&community_manifest(), COMMUNITY_CODE, &[])
    }

    async fn install_current(service: &ExtensionService, file: &TempPackage) -> ExtensionInfo {
        let inspection = service.inspect(file.path_string()).await.expect("inspect");
        service
            .install(inspection.token, true)
            .await
            .expect("install")
    }

    #[tokio::test]
    async fn inspect_summarizes_a_valid_package_without_running_it() {
        let service = service();
        let file = TempPackage::new(&community_zip());
        let inspection = service.inspect(file.path_string()).await.expect("inspect");
        assert_eq!(inspection.id, "app.marquee.community-test");
        assert_eq!(inspection.trust, "community");
        assert_eq!(inspection.legal_kind, "public-domain");
        assert_eq!(inspection.capabilities.len(), 3);
        assert_eq!(inspection.network_hosts, vec!["example.com"]);
        assert_eq!(inspection.media_origins, vec!["https://example.com"]);
        assert_eq!(inspection.storage_kb, 128);
        assert_eq!(inspection.code_sha256.len(), 64);
        assert!(inspection.code_bytes > 0);
        assert!(inspection.archive_bytes > 0);
        assert!(!inspection.icon_present);
        assert!(inspection.existing_id.is_none());
        assert!(inspection.update.is_none());
        assert_eq!(inspection.token.len(), 64);

        assert_eq!(service.list().await.expect("list").len(), 1);
        assert_eq!(
            service
                .logs("app.marquee.community-test".to_string(), None)
                .await
                .expect_err("not installed")
                .code
                .as_str(),
            "NOT_FOUND"
        );
    }

    #[tokio::test]
    async fn inspect_rejects_bad_files_and_keeps_the_path_out_of_the_error() {
        let service = service();
        let not_zip = TempPackage::new(b"not a zip");
        let error = service
            .inspect(not_zip.path_string())
            .await
            .expect_err("bad zip");
        assert_eq!(error.code.as_str(), "EXT_PACKAGE_INVALID");
        assert!(!error.message.contains(&not_zip.path_string()));

        let wrong_extension = TempPackage::new(&community_zip());
        let renamed = wrong_extension.path.with_extension("zip");
        std::fs::write(&renamed, community_zip()).expect("rename copy");
        let error = service
            .inspect(renamed.to_string_lossy().into_owned())
            .await
            .expect_err("wrong extension");
        assert_eq!(error.code.as_str(), "EXT_PACKAGE_INVALID");
        let _ = std::fs::remove_file(renamed);

        let missing = std::env::temp_dir()
            .join("marquee-ext-tests")
            .join("does-not-exist.mqx");
        let error = service
            .inspect(missing.to_string_lossy().into_owned())
            .await
            .expect_err("missing");
        assert_eq!(error.code.as_str(), "EXT_PACKAGE_INVALID");
    }

    #[tokio::test]
    async fn install_needs_consent_and_a_live_token() {
        let service = service();
        let file = TempPackage::new(&community_zip());
        let inspection = service.inspect(file.path_string()).await.expect("inspect");
        let error = service
            .install(inspection.token.clone(), false)
            .await
            .expect_err("no consent");
        assert_eq!(error.code.as_str(), "EXT_CONSENT_REQUIRED");
        let installed = service
            .install(inspection.token, true)
            .await
            .expect("install after consent");
        assert!(installed.enabled);
        assert_eq!(installed.source, "sideload");

        let error = service
            .install("missing-token".to_string(), true)
            .await
            .expect_err("unknown token");
        assert_eq!(error.code.as_str(), "EXT_PENDING_EXPIRED");

        let expired_service = ExtensionService::with_pending_ttl(
            {
                let db = Db::open_in_memory().expect("db");
                db.with_conn(|conn| builtin::install(conn))
                    .expect("builtin");
                db
            },
            std::time::Duration::ZERO,
        );
        let expired = expired_service
            .inspect(file.path_string())
            .await
            .expect("inspect");
        let error = expired_service
            .install(expired.token, true)
            .await
            .expect_err("expired");
        assert_eq!(error.code.as_str(), "EXT_PENDING_EXPIRED");
    }

    #[tokio::test]
    async fn builtin_ids_cannot_be_replaced_and_are_flagged_on_inspect() {
        let service = service();
        let mut manifest = community_manifest();
        manifest.id = builtin::PUBLIC_DOMAIN_ID.to_string();
        manifest.name = "Fake Public Domain".to_string();
        let zip = package_zip(&manifest, COMMUNITY_CODE, &[]);
        let file = TempPackage::new(&zip);
        let inspection = service.inspect(file.path_string()).await.expect("inspect");
        assert_eq!(
            inspection.existing_id.as_deref(),
            Some(builtin::PUBLIC_DOMAIN_ID)
        );
        assert_eq!(inspection.existing_trust.as_deref(), Some("builtin"));
        let error = service
            .install(inspection.token, true)
            .await
            .expect_err("builtin");
        assert_eq!(error.code.as_str(), "EXT_ALREADY_BUILTIN");

        let error = service
            .remove(builtin::PUBLIC_DOMAIN_ID.to_string())
            .await
            .expect_err("builtin remove");
        assert_eq!(error.code.as_str(), "EXT_ALREADY_BUILTIN");

        let list = service.list().await.expect("list");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "Public Domain");
    }

    #[tokio::test]
    async fn update_keeps_storage_and_reports_added_hosts_and_capabilities() {
        let service = service();
        let first = TempPackage::new(&community_zip());
        let installed = install_current(&service, &first).await;
        service
            .db
            .with_conn(|conn| {
                db::extensions::storage_set(conn, &installed.id, "saved", "value", 128)
            })
            .expect("storage");
        service
            .toggle(installed.id.clone(), false)
            .await
            .expect("disable");

        let mut next_manifest = community_manifest();
        next_manifest.version = "1.1.0".to_string();
        next_manifest.metadata.description = "An updated community package.".to_string();
        next_manifest.capabilities.push(Capability::Availability);
        next_manifest.permissions.media_origins = vec![
            "https://example.com".to_string(),
            "https://media.example.org".to_string(),
        ];
        let next_zip = package_zip(&next_manifest, &format!("{COMMUNITY_CODE}\n// v1.1\n"), &[]);
        let next = TempPackage::new(&next_zip);
        let inspection = service.inspect(next.path_string()).await.expect("inspect");
        let update = inspection.update.expect("update diff");
        assert_eq!(update.previous_version, "1.0.0");
        assert_eq!(update.next_version, "1.1.0");
        assert_eq!(update.capabilities_added, vec!["availability"]);
        assert!(update.capabilities_removed.is_empty());
        assert_eq!(update.hosts_added, vec!["media.example.org"]);
        assert!(update
            .origins_added
            .contains(&"https://media.example.org".to_string()));
        assert!(update.permission_widened);
        assert!(update.description_changed);
        assert!(update.code_changed);

        let updated = service
            .install(inspection.token, true)
            .await
            .expect("update");
        assert_eq!(updated.version, "1.1.0");
        assert_eq!(updated.trust, "community");
        assert!(!updated.enabled, "an update keeps the user's enabled flag");
        let stored = service
            .db
            .with_conn(|conn| db::extensions::storage_get(conn, &updated.id, "saved"))
            .expect("storage get");
        assert_eq!(stored.as_deref(), Some("value"));
    }

    #[tokio::test]
    async fn toggle_and_remove_work_for_a_community_package() {
        let service = service();
        let file = TempPackage::new(&community_zip());
        let installed = install_current(&service, &file).await;
        service
            .db
            .with_conn(|conn| {
                db::extensions::storage_set(conn, &installed.id, "saved", "value", 128)
            })
            .expect("storage");

        let disabled = service
            .toggle(installed.id.clone(), false)
            .await
            .expect("disable");
        assert!(!disabled.enabled);
        let error = service
            .run(installed.id.clone(), "catalog.list".to_string(), None)
            .await
            .expect_err("disabled");
        assert_eq!(error.code.as_str(), "EXT_DISABLED");

        let enabled = service
            .toggle(installed.id.clone(), true)
            .await
            .expect("enable");
        assert!(enabled.enabled);

        service.remove(installed.id.clone()).await.expect("remove");
        assert_eq!(service.list().await.expect("list").len(), 1);
        let leftovers: i64 = service
            .db
            .with_conn(|conn| {
                Ok(conn.query_row(
                    "SELECT
                       (SELECT COUNT(*) FROM extension_storage WHERE extension_id = ?1) +
                       (SELECT COUNT(*) FROM extension_logs WHERE extension_id = ?1)",
                    [&installed.id],
                    |row| row.get(0),
                )?)
            })
            .expect("cascade counts");
        assert_eq!(leftovers, 0);
        let error = service
            .logs(installed.id.clone(), None)
            .await
            .expect_err("removed");
        assert_eq!(error.code.as_str(), "NOT_FOUND");
    }

    #[tokio::test]
    async fn a_different_id_installs_separately_instead_of_updating_another_row() {
        let service = service();
        let first_file = TempPackage::new(&community_zip());
        let first = install_current(&service, &first_file).await;

        let mut other_manifest = community_manifest();
        other_manifest.id = "app.marquee.community-other".to_string();
        other_manifest.name = "Other Community".to_string();
        let other_file = TempPackage::new(&package_zip(&other_manifest, COMMUNITY_CODE, &[]));
        let other = install_current(&service, &other_file).await;

        assert_ne!(first.id, other.id);
        let list = service.list().await.expect("list");
        assert_eq!(list.len(), 3);
        let original = list
            .iter()
            .find(|extension| extension.id == first.id)
            .expect("original row");
        assert_eq!(original.name, "Community Test");
        let added = list
            .iter()
            .find(|extension| extension.id == other.id)
            .expect("other row");
        assert_eq!(added.name, "Other Community");
    }

    #[tokio::test]
    async fn installed_community_code_runs_and_health_is_recorded() {
        let service = service();
        let file = TempPackage::new(&community_zip());
        let installed = install_current(&service, &file).await;

        let run = service
            .run(installed.id.clone(), "catalog.list".to_string(), None)
            .await
            .expect("run");
        assert_eq!(run.items.len(), 1);
        assert_eq!(run.items[0].id, "community-test:one");
        assert_eq!(run.dropped, 0);

        let stream = service
            .run(
                installed.id.clone(),
                "stream.resolve".to_string(),
                Some(serde_json::json!({ "id": "community-test:one" })),
            )
            .await
            .expect("stream");
        assert_eq!(stream.stream.expect("stream").kind.as_str(), "mp4");

        let health = service.health(installed.id.clone()).await.expect("health");
        assert!(health.ok);
        let list = service.list().await.expect("list");
        let row = list
            .iter()
            .find(|extension| extension.id == installed.id)
            .expect("row");
        assert_eq!(row.trust, "community");
        assert_eq!(row.last_health.as_ref().map(|health| health.ok), Some(true));
    }

    #[tokio::test]
    async fn community_sample_archive_is_valid_and_installs() {
        let bytes = include_bytes!("../../../extensions/community-sample.mqx");
        let package = parse_package(bytes).expect("sample archive");
        assert_eq!(package.manifest.id, "app.marquee.community-sample");
        assert_eq!(package.manifest.legal.kind.as_str(), "creative-commons");
        assert_eq!(
            package.manifest.capabilities(),
            vec!["catalog", "metadata", "stream"]
        );
        assert!(package.icon_present);

        let service = service();
        let file = TempPackage::new(bytes);
        let installed = install_current(&service, &file).await;
        assert_eq!(installed.name, "Community Sample");
        assert!(installed.enabled);
        let run = service
            .run(installed.id.clone(), "catalog.list".to_string(), None)
            .await
            .expect("catalog");
        assert_eq!(run.items.len(), 2);
        assert!(run
            .items
            .iter()
            .any(|item| item.id == "community-sample:sintel-trailer"));
        assert!(run
            .items
            .iter()
            .any(|item| item.id == "community-sample:flower"));
        let stream = service
            .run(
                installed.id.clone(),
                "stream.resolve".to_string(),
                Some(serde_json::json!({ "id": "community-sample:flower" })),
            )
            .await
            .expect("stream");
        assert!(stream
            .stream
            .expect("stream")
            .url
            .starts_with("https://interactive-examples.mdn.mozilla.net/"));
    }

    #[tokio::test]
    async fn list_includes_the_builtin_extension() {
        let service = service();
        let list = service.list().await.expect("list");
        assert_eq!(list.len(), 1);
        let item = &list[0];
        assert_eq!(item.id, builtin::PUBLIC_DOMAIN_ID);
        assert_eq!(item.trust, "builtin");
        assert!(item.enabled);
        assert_eq!(item.legal_kind, "public-domain");
        assert_eq!(item.capabilities.len(), 4);
    }

    #[tokio::test]
    async fn health_is_recorded_and_catalog_is_validated() {
        let service = service();
        let health = service
            .health(builtin::PUBLIC_DOMAIN_ID.to_string())
            .await
            .expect("health");
        assert!(health.ok);
        assert!(health.message.contains("All declared operations"));

        let run = service
            .run(
                builtin::PUBLIC_DOMAIN_ID.to_string(),
                "catalog.list".to_string(),
                None,
            )
            .await
            .expect("catalog");
        assert_eq!(run.items.len(), 3);
        assert_eq!(run.dropped, 0);
        assert!(run.stream.is_none());

        let list = service.list().await.expect("list");
        let last = list[0].last_health.as_ref().expect("last health");
        assert!(last.ok);

        let logs = service
            .logs(builtin::PUBLIC_DOMAIN_ID.to_string(), Some(50))
            .await
            .expect("logs");
        assert!(logs
            .iter()
            .any(|entry| entry.message.contains("catalogue ready")));
    }

    #[tokio::test]
    async fn stream_and_metadata_come_from_the_sample() {
        let service = service();
        let stream = service
            .run(
                builtin::PUBLIC_DOMAIN_ID.to_string(),
                "stream.resolve".to_string(),
                Some(serde_json::json!({ "id": "public-domain:flower" })),
            )
            .await
            .expect("stream");
        let stream = stream.stream.expect("stream result");
        assert_eq!(stream.kind.as_str(), "mp4");
        assert!(stream
            .url
            .starts_with("https://interactive-examples.mdn.mozilla.net/"));

        let metadata = service
            .run(
                builtin::PUBLIC_DOMAIN_ID.to_string(),
                "metadata.get".to_string(),
                Some(serde_json::json!({ "id": "public-domain:sintel-trailer" })),
            )
            .await
            .expect("metadata");
        assert_eq!(metadata.metadata.expect("item").year, Some(2010));
    }

    #[tokio::test]
    async fn disabled_and_unknown_packages_are_typed_errors() {
        let service = service();
        service
            .db
            .with_conn(|conn| db::extensions::set_enabled(conn, builtin::PUBLIC_DOMAIN_ID, false))
            .expect("disable");
        let error = service
            .run(
                builtin::PUBLIC_DOMAIN_ID.to_string(),
                "catalog.list".to_string(),
                None,
            )
            .await
            .expect_err("disabled");
        assert_eq!(error.code.as_str(), "EXT_DISABLED");

        let error = service
            .run("missing".to_string(), "catalog.list".to_string(), None)
            .await
            .expect_err("missing");
        assert_eq!(error.code.as_str(), "NOT_FOUND");
    }

    #[tokio::test]
    async fn capability_and_operation_denials_are_typed() {
        let service = service();
        let error = service
            .run(
                builtin::PUBLIC_DOMAIN_ID.to_string(),
                "shell.exec".to_string(),
                None,
            )
            .await
            .expect_err("unknown op");
        assert_eq!(error.code.as_str(), "VALIDATION");

        let error = service
            .run(
                builtin::PUBLIC_DOMAIN_ID.to_string(),
                "stream.resolve".to_string(),
                Some(serde_json::json!({ "id": "" })),
            )
            .await
            .expect_err("no id");
        assert_eq!(error.code.as_str(), "VALIDATION");
    }

    fn pstream_manifest() -> Manifest {
        let mut manifest = community_manifest();
        manifest.id = "app.marquee.pstream-test".to_string();
        manifest.name = "Pstream Test".to_string();
        manifest.api_version = "1.1".to_string();
        manifest.capabilities = vec![crate::ext::manifest::Capability::Pstream];
        manifest.legal.kind = crate::ext::manifest::LegalKind::ThirdPartyExplicit;
        manifest.permissions.media_origins = vec!["https://example.com".to_string()];
        manifest.permissions.network = true;
        manifest
    }

    const PSTREAM_CODE: &str = r#"
globalThis.marquee = {
  "pstream.resolve"(args) {
    return {
      streams: [
        {
          url: "https://example.com/video.mp4",
          kind: "mp4",
          headers: { referer: "https://example.com/" },
          captions: [
            { url: "https://example.com/captions.vtt", lang: "en", label: "English" }
          ]
        },
        { url: "https://other.example/video.mp4", kind: "mp4" }
      ],
      embeds: ["https://example.com/embed/1", "http://bad.example/"]
    };
  }
};
"#;

    const TITLE_AWARE_PSTREAM_CODE: &str = r#"
globalThis.marquee = {
  "pstream.resolve"(args) {
    if (args && args.title === "Local title" && args.year === 2024) {
      return { streams: [{ url: "https://example.com/video.mp4", kind: "mp4" }], embeds: [] };
    }
    return { streams: [], embeds: [] };
  }
};
"#;

    #[tokio::test]
    async fn pstream_search_gets_title_and_year_from_the_local_catalogue() {
        let service = service();
        service
            .db
            .with_conn(|conn| {
                let now = crate::db::now_secs();
                conn.execute(
                    "INSERT INTO titles
                       (kind, title, sort_title, year, fetched_at, updated_at)
                     VALUES ('movie', 'Local title', 'local title', 2024, ?1, ?1)",
                    [now],
                )?;
                let title_id = conn.last_insert_rowid();
                conn.execute(
                    "INSERT INTO external_ids
                       (title_id, source, external_id, kind, is_primary, confidence, season_offset,
                        episode_offset, updated_at)
                     VALUES (?1, 'tmdb', '550', 'movie', 1, 1.0, 0, 0, ?2)",
                    rusqlite::params![title_id, now],
                )?;
                Ok::<_, AppError>(())
            })
            .expect("seed title");
        let file = TempPackage::new(&package_zip(
            &pstream_manifest(),
            TITLE_AWARE_PSTREAM_CODE,
            &[],
        ));
        let installed = install_current(&service, &file).await;
        let run = service
            .run(
                installed.id,
                "pstream.resolve".to_string(),
                Some(serde_json::json!({
                    "tmdbId": 550,
                    "type": "movie",
                    "title": "Forged page title",
                    "year": 1900
                })),
            )
            .await
            .expect("run");
        assert_eq!(run.pstreams.len(), 1);
    }

    #[tokio::test]
    async fn pstream_plan_routes_a_source_link_to_its_stored_embed_package() {
        let service = service();
        service
            .db
            .with_conn(|conn| {
                let now = crate::db::now_secs();
                conn.execute(
                    "INSERT INTO titles
                       (kind, title, sort_title, year, fetched_at, updated_at)
                     VALUES ('movie', 'Local title', 'local title', 2024, ?1, ?1)",
                    [now],
                )?;
                let title_id = conn.last_insert_rowid();
                conn.execute(
                    "INSERT INTO external_ids
                       (title_id, source, external_id, kind, is_primary, confidence, season_offset,
                        episode_offset, updated_at)
                     VALUES (?1, 'tmdb', '550', 'movie', 1, 1.0, 0, 0, ?2)",
                    rusqlite::params![title_id, now],
                )?;
                Ok::<_, AppError>(())
            })
            .expect("seed title");

        let source_code = r#"
globalThis.marquee = {
  "pstream.resolve"(args) {
    if (!args || args.title !== "Local title") return { streams: [], embeds: [] };
    return {
      streams: [],
      embeds: ["https://example.com/embed/1"],
      embedResolvers: ["app.marquee.pstream-embed-target"]
    };
  }
};
"#;
        let target_code = r#"
globalThis.marquee = {
  "pstream.resolve"() { return { streams: [], embeds: [] }; },
  "pstream.embed"(args) {
    if (!args || args.url !== "https://example.com/embed/1" || args.title !== "Local title") {
      return { streams: [], embeds: [] };
    }
    return { streams: [{ url: "https://example.com/target.mp4", kind: "mp4" }], embeds: [] };
  }
};
"#;
        let source_manifest = pstream_manifest();
        let mut target_manifest = pstream_manifest();
        target_manifest.id = "app.marquee.pstream-embed-target".to_string();
        target_manifest.name = "Pstream Embed Target".to_string();
        let source = TempPackage::new(&package_zip(&source_manifest, source_code, &[]));
        let target = TempPackage::new(&package_zip(&target_manifest, target_code, &[]));
        let installed_source = install_current(&service, &source).await;
        install_current(&service, &target).await;

        let plan = service
            .plan(
                Arc::new(PstreamProxy::new()),
                PstreamPlanInput {
                    extension_id: installed_source.id,
                    tmdb_id: 550,
                    media_type: "movie".to_string(),
                    season: None,
                    episode: None,
                    stream_index: Some(0),
                    embed_index: Some(0),
                    start_position_sec: None,
                },
            )
            .await
            .expect("two-package plan");
        assert_eq!(plan.url, "https://example.com/target.mp4");
        assert_eq!(plan.source_page, "https://example.com/embed/1");
    }

    #[tokio::test]
    async fn extension_season_cache_makes_up_next_resolvable() {
        let db = Db::open_in_memory().expect("db");
        db.with_conn(|conn| {
            let now = crate::db::now_secs();
            conn.execute(
                "INSERT INTO titles
                   (kind, title, sort_title, year, runtime_min, status, metadata_json, fetched_at,
                    updated_at)
                 VALUES ('series', 'Test Show', 'test show', 2024, 45, 'Returning series',
                         '{\"episodeCount\":2}', ?1, ?1)",
                [now],
            )?;
            let title_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO external_ids
                   (title_id, source, external_id, kind, is_primary, confidence, season_offset,
                    episode_offset, updated_at)
                 VALUES (?1, 'tmdb', '900', 'tv', 1, 1.0, 0, 0, ?2)",
                rusqlite::params![title_id, now],
            )?;
            let body = serde_json::json!({
                "name": "Season 1",
                "season_number": 1,
                "episodes": [
                    { "episode_number": 1, "season_number": 1, "name": "Pilot", "runtime": 45 },
                    { "episode_number": 2, "season_number": 1, "name": "Second", "runtime": 45 }
                ]
            })
            .to_string();
            crate::db::cache::put(
                conn,
                &crate::db::cache::CacheRow {
                    key: "tmdb:tv/900/season/1?language=en-US".to_string(),
                    kind: "detail".to_string(),
                    body,
                    etag: None,
                    last_modified: None,
                    status: Some(200),
                    fetched_at: now,
                    expires_at: now + 86400,
                },
            )?;
            Ok::<_, AppError>(())
        })
        .expect("seed series with a cached TMDB season");

        let credential = Credential::from_key("testkey123456789").expect("credential");
        let service = ExtensionService::with_tmdb_credential(db.clone(), credential);
        // The cache row is the existing TMDB test double: no network is used.
        refresh_season_episodes(&db, service.tmdb_credential.clone(), 900, 1)
            .await
            .expect("season refresh");

        let episodes: i64 = db
            .with_conn(|conn| {
                conn.query_row(
                    "SELECT COUNT(*) FROM episodes WHERE season_number = 1",
                    [],
                    |row| row.get(0),
                )
                .map_err(AppError::from)
            })
            .expect("episode count");
        assert_eq!(episodes, 2);

        db.with_conn(|conn| {
            let now = crate::db::now_secs();
            let ids: Vec<i64> = conn
                .prepare("SELECT id FROM episodes ORDER BY episode_number")?
                .query_map([], |row| row.get::<_, i64>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            conn.execute(
                "INSERT INTO playback_state
                   (title_id, episode_id, position_sec, duration_sec, completed, origin, updated_at)
                 VALUES (?1, ?2, 100, 100, 1, 'player', ?3)",
                rusqlite::params![ids[0], ids[0], now],
            )?;
            conn.execute(
                "INSERT INTO playback_state
                   (title_id, episode_id, position_sec, duration_sec, completed, origin, updated_at)
                 VALUES (?1, ?2, 25, 100, 0, 'player', ?3)",
                rusqlite::params![ids[0], ids[1], now + 1],
            )?;
            Ok::<_, AppError>(())
        })
        .expect("seed playback");

        let entries = db
            .with_conn(|conn| {
                crate::db::library::continue_list(
                    conn,
                    &crate::db::settings::AppSettings::default(),
                    crate::domain::ContinueListInput::default(),
                )
            })
            .expect("continue list");
        assert_eq!(entries.len(), 1);
        assert_eq!(
            entries[0].next_episode.as_ref().map(|next| next.episode),
            Some(2)
        );
    }

    #[tokio::test]
    async fn pstream_args_are_validated_without_running_code() {
        let service = service();
        let file = TempPackage::new(&package_zip(&pstream_manifest(), PSTREAM_CODE, &[]));
        let installed = install_current(&service, &file).await;
        for args in [
            serde_json::json!({ "type": "movie" }),
            serde_json::json!({ "tmdbId": 0, "type": "movie" }),
            serde_json::json!({ "tmdbId": 550, "type": "clip" }),
            serde_json::json!({ "tmdbId": 550, "type": "series" }),
            serde_json::json!({ "tmdbId": 550, "type": "movie", "imdbId": "bad" }),
        ] {
            let error = service
                .run(
                    installed.id.clone(),
                    "pstream.resolve".to_string(),
                    Some(args),
                )
                .await
                .expect_err("invalid args");
            assert_eq!(error.code.as_str(), "VALIDATION");
        }
    }

    #[tokio::test]
    async fn pstream_run_drops_bad_rows_and_logs_warnings() {
        let service = service();
        let file = TempPackage::new(&package_zip(&pstream_manifest(), PSTREAM_CODE, &[]));
        let installed = install_current(&service, &file).await;
        let run = service
            .run(
                installed.id.clone(),
                "pstream.resolve".to_string(),
                Some(serde_json::json!({ "tmdbId": 550, "type": "movie", "imdbId": "tt0137523" })),
            )
            .await
            .expect("pstream run");
        assert_eq!(run.pstreams.len(), 1);
        assert_eq!(run.embeds.len(), 1);
        assert_eq!(run.dropped, 2);
        assert!(run.pstreams[0].needs_proxy);
        let logs = service
            .logs(installed.id.clone(), Some(50))
            .await
            .expect("logs");
        assert!(logs
            .iter()
            .any(|entry| entry.message.contains("dropped pstream")));
    }

    const PSTREAM_EMBED_CODE: &str = r#"
globalThis.marquee = {
  "pstream.resolve"(args) {
    return {
      streams: [{ url: "https://example.com/direct.mp4", kind: "mp4" }],
      embeds: ["https://example.com/embed/1", "http://bad.example/"]
    };
  },
  "pstream.embed"(args) {
    if (!args || typeof args.url !== "string") return { streams: [], embeds: [] };
    return {
      streams: [
        { url: "https://example.com/embedded.mp4", kind: "mp4" },
        { url: "http://192.168.1.20/leak.mp4", kind: "mp4" }
      ],
      embeds: []
    };
  }
};
"#;

    #[tokio::test]
    async fn pstream_embed_resolves_a_link_into_playable_streams() {
        let service = service();
        let file = TempPackage::new(&package_zip(&pstream_manifest(), PSTREAM_EMBED_CODE, &[]));
        let installed = install_current(&service, &file).await;
        assert!(
            installed.embed_resolver,
            "the stored code defines pstream.embed"
        );

        let run = service
            .run(
                installed.id.clone(),
                "pstream.embed".to_string(),
                Some(serde_json::json!({
                    "url": "https://example.com/embed/1",
                    "tmdbId": 550,
                    "type": "movie"
                })),
            )
            .await
            .expect("embed run");

        assert_eq!(run.pstreams.len(), 1, "the private row must be dropped");
        assert_eq!(run.pstreams[0].url, "https://example.com/embedded.mp4");
        assert_eq!(run.pstreams[0].kind, crate::ext::manifest::StreamKind::Mp4);
    }

    #[tokio::test]
    async fn pstream_embed_refuses_a_link_that_is_not_public_https() {
        let service = service();
        let file = TempPackage::new(&package_zip(&pstream_manifest(), PSTREAM_EMBED_CODE, &[]));
        let installed = install_current(&service, &file).await;
        for url in [
            "",
            "http://example.com/embed/1",
            "https://192.168.1.20/embed/1",
            "https://user:secret@example.com/embed/1",
        ] {
            let error = service
                .run(
                    installed.id.clone(),
                    "pstream.embed".to_string(),
                    Some(serde_json::json!({
                        "url": url,
                        "tmdbId": 550,
                        "type": "movie"
                    })),
                )
                .await
                .expect_err("bad link");
            assert_eq!(error.code.as_str(), "VALIDATION", "{url}");
        }
    }

    #[tokio::test]
    async fn a_package_without_an_embed_resolver_is_reported_honestly() {
        let service = service();
        let file = TempPackage::new(&package_zip(&pstream_manifest(), PSTREAM_CODE, &[]));
        let installed = install_current(&service, &file).await;
        assert!(
            !installed.embed_resolver,
            "resolve only is not an embed resolver"
        );
        assert!(
            defines_embed_resolver(b"globalThis.marquee = { \"pstream.embed\"() {} };"),
            "a literal pstream.embed key counts as a resolver"
        );
        assert!(
            !defines_embed_resolver(b"globalThis.marquee = {};"),
            "code without the key is not a resolver"
        );
    }

    #[tokio::test]
    async fn pstream_open_validates_a_handoff_url() {
        let service = service();
        let file = TempPackage::new(&package_zip(&pstream_manifest(), PSTREAM_CODE, &[]));
        let installed = install_current(&service, &file).await;
        let opened = service
            .open(
                installed.id.clone(),
                "https://example.com/embed/1".to_string(),
            )
            .await
            .expect("open");
        assert_eq!(opened.display_host, "example.com");
        let error = service
            .open(installed.id.clone(), "http://192.168.1.20/x".to_string())
            .await
            .expect_err("private");
        assert_eq!(error.code.as_str(), "EXT_DENIED");
    }

    #[tokio::test]
    async fn aether_pack_import_installs_disabled_and_drops_bad_entries() {
        let service = service();
        let dir = std::env::temp_dir().join("marquee-aether-tests");
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("pack.json");
        let pack = serde_json::json!({
            "version": "1.0.0",
            "sources": [
                {
                    "id": "app.marquee.aether-example",
                    "name": "Example Scraper",
                    "version": "1.0.0",
                    "hosts": ["https://media.example.com"],
                    "code": "globalThis.marquee = { \"pstream.resolve\"() { return { streams: [{ url: \"https://media.example.com/video.mp4\", kind: \"mp4\" }] }; } };",
                    "meta": { "fourK": true, "dualAudio": true, "subtitles": true, "ads": false }
                },
                {
                    "id": "app.marquee.aether-paid",
                    "name": "Paid Scraper",
                    "version": "1.0.0",
                    "hosts": ["https://netflix.com"],
                    "code": "globalThis.marquee = { \"pstream.resolve\"() { return { streams: [] }; } };"
                }
            ]
        });
        std::fs::write(&path, pack.to_string()).expect("write pack");
        let result = service
            .aether_import(path.to_string_lossy().into_owned(), "test".to_string())
            .await
            .expect("import");
        assert_eq!(
            result.installed,
            vec!["app.marquee.aether-example".to_string()]
        );
        assert_eq!(result.dropped, 1);
        assert_eq!(result.warnings.len(), 1);
        let list = service.list().await.expect("list");
        let row = list
            .iter()
            .find(|entry| entry.id == "app.marquee.aether-example")
            .expect("installed row");
        assert_eq!(row.trust, "community");
        assert!(!row.enabled);
        assert_eq!(row.api_version, "1.1");
        assert!(row.capabilities.contains(&"pstream".to_string()));
        let meta = row.aether.as_ref().expect("meta");
        assert!(meta.four_k);
        assert!(meta.subtitles);
        let run = service
            .run(
                "app.marquee.aether-example".to_string(),
                "pstream.resolve".to_string(),
                Some(serde_json::json!({ "tmdbId": 550, "type": "movie" })),
            )
            .await
            .expect_err("disabled");
        assert_eq!(run.code.as_str(), "EXT_DISABLED");
        service
            .toggle("app.marquee.aether-example".to_string(), true)
            .await
            .expect("enable");
        let run = service
            .run(
                "app.marquee.aether-example".to_string(),
                "pstream.resolve".to_string(),
                Some(serde_json::json!({ "tmdbId": 550, "type": "movie" })),
            )
            .await
            .expect("enabled run");
        assert_eq!(run.pstreams.len(), 1);
        let _ = std::fs::remove_file(&path);
    }

    #[tokio::test]
    async fn aether_pack_malformed_is_invalid() {
        let service = service();
        let dir = std::env::temp_dir().join("marquee-aether-tests");
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("bad-pack.json");
        std::fs::write(&path, r#"{"sources": "nope"}"#).expect("write pack");
        let error = service
            .aether_import(path.to_string_lossy().into_owned(), "test".to_string())
            .await
            .expect_err("malformed");
        assert_eq!(error.code.as_str(), "EXT_INVALID");
        let _ = std::fs::remove_file(&path);
    }

    fn verify_target(
        index: usize,
        url: Url,
        headers: Vec<(String, String)>,
        needs_proxy: bool,
        probe_kind: ProbeKind,
    ) -> ProbeTarget {
        ProbeTarget {
            index,
            kind: match probe_kind {
                ProbeKind::Hls => "hls".to_string(),
                ProbeKind::Mp4 => "mp4".to_string(),
            },
            url: Some(url),
            headers,
            needs_proxy,
            probe_kind,
        }
    }

    fn mock_url(mock: &crate::jellyfin::mock::MockJellyfin, suffix: &str) -> Url {
        Url::parse(&format!(
            "{}/{suffix}",
            mock.base_url().as_str().trim_end_matches('/')
        ))
        .expect("mock url")
    }

    /// A headered HLS row must travel through the loopback proxy. The mock
    /// insists on the stored referer and returns an HTML typed master with a
    /// relative variant, so a live result also proves the proxy's body sniff
    /// and playlist rewrite ran before the probe read the body.
    #[tokio::test]
    async fn verify_headered_hls_probes_through_the_loopback_proxy() {
        use crate::jellyfin::mock::{MockJellyfin, Reply};

        let mock = MockJellyfin::start(|request| {
            assert_eq!(
                request.headers.get("referer").map(String::as_str),
                Some("https://example.com/"),
                "the row header must reach the upstream fetch"
            );
            Reply::bytes_with_headers(
                200,
                "text/html; charset=UTF-8",
                b"#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-STREAM-INF:BANDWIDTH=800000\n./720.m3u8\n"
                    .to_vec(),
                vec![],
            )
        });
        let target = verify_target(
            0,
            mock_url(&mock, "master.m3u8"),
            vec![("referer".to_string(), "https://example.com/".to_string())],
            true,
            ProbeKind::Hls,
        );
        let result = verify_targets(
            &Mutex::new(HashMap::new()),
            (
                "app.marquee.verify".to_string(),
                550,
                "movie".to_string(),
                0,
                0,
            ),
            &Arc::new(PstreamProxy::new()),
            vec![target],
            Duration::from_secs(2),
            Duration::from_secs(5),
            4,
        )
        .await;
        assert_eq!(result.results.len(), 1);
        assert!(
            result.results[0].alive,
            "detail: {:?}",
            result.results[0].detail
        );
        assert_eq!(result.results[0].kind, "hls");
        assert!(
            !mock.requests().is_empty(),
            "the upstream was never fetched"
        );
    }

    #[tokio::test]
    async fn verify_reports_a_404_playlist_dead() {
        use crate::jellyfin::mock::{MockJellyfin, Reply};

        let mock = MockJellyfin::start(|_| Reply::status(404));
        let target = verify_target(
            0,
            mock_url(&mock, "missing.m3u8"),
            Vec::new(),
            false,
            ProbeKind::Hls,
        );
        let result = verify_targets(
            &Mutex::new(HashMap::new()),
            (
                "app.marquee.verify".to_string(),
                550,
                "movie".to_string(),
                0,
                0,
            ),
            &Arc::new(PstreamProxy::new()),
            vec![target],
            Duration::from_secs(2),
            Duration::from_secs(5),
            4,
        )
        .await;
        assert_eq!(verify_state(&result.results[0]), VerifyState::Dead);
        assert_eq!(result.results[0].detail.as_deref(), Some("status 404"));
    }

    #[tokio::test]
    async fn verify_reports_a_slow_probe_unknown_not_dead() {
        use crate::jellyfin::mock::{MockJellyfin, Reply};

        let mock = MockJellyfin::start(|_| {
            std::thread::sleep(Duration::from_millis(900));
            Reply::bytes(200, "application/vnd.apple.mpegurl", b"#EXTM3U\n".to_vec())
        });
        let target = verify_target(
            0,
            mock_url(&mock, "slow.m3u8"),
            Vec::new(),
            false,
            ProbeKind::Hls,
        );
        let result = verify_targets(
            &Mutex::new(HashMap::new()),
            (
                "app.marquee.verify".to_string(),
                550,
                "movie".to_string(),
                0,
                0,
            ),
            &Arc::new(PstreamProxy::new()),
            vec![target],
            Duration::from_millis(150),
            Duration::from_secs(3),
            4,
        )
        .await;
        assert_eq!(verify_state(&result.results[0]), VerifyState::Unknown);
        assert_eq!(result.results[0].detail.as_deref(), Some("unverified"));
    }

    /// A host that rejects a one byte Range with 403 serves the same file to a
    /// plain GET. The probe must fall back and keep the row alive.
    #[tokio::test]
    async fn verify_range_hostile_mp4_falls_back_to_a_plain_get() {
        use crate::jellyfin::mock::{MockJellyfin, Reply};

        let mock = MockJellyfin::start(|request| {
            if request.headers.contains_key("range") {
                Reply::status(403)
            } else {
                Reply::bytes(200, "video/mp4", vec![0, 1, 2, 3])
            }
        });
        let target = verify_target(
            0,
            mock_url(&mock, "film.mp4"),
            Vec::new(),
            false,
            ProbeKind::Mp4,
        );
        let result = verify_targets(
            &Mutex::new(HashMap::new()),
            (
                "app.marquee.verify".to_string(),
                550,
                "movie".to_string(),
                0,
                0,
            ),
            &Arc::new(PstreamProxy::new()),
            vec![target],
            Duration::from_secs(2),
            Duration::from_secs(5),
            4,
        )
        .await;
        assert_eq!(verify_state(&result.results[0]), VerifyState::Alive);
        let requests = mock.requests();
        assert!(requests.iter().any(|r| r.headers.contains_key("range")));
        assert!(requests.iter().any(|r| !r.headers.contains_key("range")));
    }

    /// Eight slow rows with four workers: the peak in-flight count must stay
    /// at four, and all rows still finish inside the total budget.
    #[tokio::test]
    async fn verify_caps_concurrency_at_four() {
        use crate::jellyfin::mock::{MockJellyfin, Reply};

        let active = Arc::new(AtomicUsize::new(0));
        let peak = Arc::new(AtomicUsize::new(0));
        let mock_active = Arc::clone(&active);
        let mock_peak = Arc::clone(&peak);
        let mock = MockJellyfin::start(move |_| {
            let now = mock_active.fetch_add(1, Ordering::SeqCst) + 1;
            mock_peak.fetch_max(now, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(180));
            mock_active.fetch_sub(1, Ordering::SeqCst);
            Reply::bytes(200, "video/mp4", vec![0, 1, 2, 3])
        });
        let targets = (0..8)
            .map(|index| {
                verify_target(
                    index,
                    mock_url(&mock, &format!("film-{index}.mp4")),
                    Vec::new(),
                    false,
                    ProbeKind::Mp4,
                )
            })
            .collect();
        let result = verify_targets(
            &Mutex::new(HashMap::new()),
            (
                "app.marquee.verify".to_string(),
                550,
                "movie".to_string(),
                0,
                0,
            ),
            &Arc::new(PstreamProxy::new()),
            targets,
            Duration::from_secs(2),
            Duration::from_secs(5),
            VERIFY_CONCURRENCY,
        )
        .await;
        assert!(result.results.iter().all(|row| row.alive));
        assert!(
            peak.load(Ordering::SeqCst) <= 4,
            "peak: {}",
            peak.load(Ordering::SeqCst)
        );
        assert!(peak.load(Ordering::SeqCst) > 1, "probes did not overlap");
    }

    /// The total budget stops new probes but keeps every answer it already
    /// has. The first wave finishes alive; the queued wave reports unknown.
    /// No row is flipped to dead by the budget boundary.
    #[tokio::test]
    async fn verify_budget_never_flips_rows_to_dead() {
        use crate::jellyfin::mock::{MockJellyfin, Reply};

        let mock = MockJellyfin::start(|_| {
            std::thread::sleep(Duration::from_millis(500));
            Reply::bytes(200, "video/mp4", vec![0, 1])
        });
        let targets = (0..8)
            .map(|index| {
                verify_target(
                    index,
                    mock_url(&mock, &format!("film-{index}.mp4")),
                    Vec::new(),
                    false,
                    ProbeKind::Mp4,
                )
            })
            .collect();
        let result = verify_targets(
            &Mutex::new(HashMap::new()),
            (
                "app.marquee.verify".to_string(),
                550,
                "movie".to_string(),
                0,
                0,
            ),
            &Arc::new(PstreamProxy::new()),
            targets,
            Duration::from_secs(3),
            Duration::from_millis(300),
            VERIFY_CONCURRENCY,
        )
        .await;
        assert_eq!(result.results.len(), 8);
        let alive = result
            .results
            .iter()
            .filter(|row| verify_state(row) == VerifyState::Alive)
            .count();
        let unknown = result
            .results
            .iter()
            .filter(|row| verify_state(row) == VerifyState::Unknown)
            .count();
        let dead = result
            .results
            .iter()
            .filter(|row| verify_state(row) == VerifyState::Dead)
            .count();
        assert_eq!(alive, 4, "the finished wave must stay alive");
        assert_eq!(unknown, 4, "the queued wave must end unknown");
        assert_eq!(dead, 0, "the budget must never prove a row dead");
    }

    /// Autoplay picks the first alive row, then the first unknown row. A dead
    /// row is never chosen while either of the others exists.
    #[cfg(test)]
    fn first_playable(states: &[VerifyState]) -> Option<usize> {
        states
            .iter()
            .position(|state| *state == VerifyState::Alive)
            .or_else(|| {
                states
                    .iter()
                    .position(|state| *state == VerifyState::Unknown)
            })
    }

    #[test]
    fn autoplay_pick_prefers_alive_then_unknown() {
        assert_eq!(first_playable(&[]), None);
        assert_eq!(first_playable(&[VerifyState::Dead]), None);
        assert_eq!(
            first_playable(&[VerifyState::Dead, VerifyState::Unknown, VerifyState::Alive,]),
            Some(2)
        );
        assert_eq!(
            first_playable(&[VerifyState::Dead, VerifyState::Unknown]),
            Some(1)
        );
    }

    #[tokio::test]
    async fn verify_caches_results_for_the_ttl() {
        use crate::jellyfin::mock::{MockJellyfin, Reply};

        let requests = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&requests);
        let mock = MockJellyfin::start(move |_| {
            counted.fetch_add(1, Ordering::SeqCst);
            Reply::bytes(200, "video/mp4", vec![0, 1])
        });
        let target = || {
            verify_target(
                0,
                mock_url(&mock, "film.mp4"),
                Vec::new(),
                false,
                ProbeKind::Mp4,
            )
        };
        let cache = Mutex::new(HashMap::new());
        let key = (
            "app.marquee.verify".to_string(),
            550,
            "movie".to_string(),
            0,
            0,
        );
        let first = verify_targets(
            &cache,
            key.clone(),
            &Arc::new(PstreamProxy::new()),
            vec![target()],
            Duration::from_secs(2),
            Duration::from_secs(5),
            4,
        )
        .await;
        let second = verify_targets(
            &cache,
            key,
            &Arc::new(PstreamProxy::new()),
            vec![target()],
            Duration::from_secs(2),
            Duration::from_secs(5),
            4,
        )
        .await;
        assert!(first.results[0].alive && second.results[0].alive);
        assert_eq!(requests.load(Ordering::SeqCst), 1, "the cache was not used");
        assert_eq!(first.verified_at, second.verified_at);
    }

    #[tokio::test]
    async fn verify_refuses_unknown_and_disabled_packages() {
        let service = service();
        let input = || ExtVerifyInput {
            extension_id: "app.marquee.not-installed".to_string(),
            tmdb_id: 550,
            media_type: "movie".to_string(),
            season: None,
            episode: None,
            imdb_id: None,
        };
        let error = service
            .verify(Arc::new(PstreamProxy::new()), input())
            .await
            .expect_err("unknown");
        assert_eq!(error.code.as_str(), "NOT_FOUND");

        let file = TempPackage::new(&package_zip(&pstream_manifest(), PSTREAM_CODE, &[]));
        let installed = install_current(&service, &file).await;
        service
            .toggle(installed.id.clone(), false)
            .await
            .expect("disable");
        let error = service
            .verify(
                Arc::new(PstreamProxy::new()),
                ExtVerifyInput {
                    extension_id: installed.id,
                    tmdb_id: 550,
                    media_type: "movie".to_string(),
                    season: None,
                    episode: None,
                    imdb_id: None,
                },
            )
            .await
            .expect_err("disabled");
        assert_eq!(error.code.as_str(), "EXT_DISABLED");
    }
}
