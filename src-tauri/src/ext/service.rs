use std::collections::HashMap;
use std::sync::Arc;

use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::sync::{Mutex, Semaphore};

use crate::db;
use crate::db::extensions::{ExtensionLogRow, ExtensionRow};
use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::ext::host::{self, ExtLogger, ExtStorage, HostLimits};
use crate::ext::manifest::{ExtensionOp, Manifest};
use crate::ext::package::ExtPackage;
use crate::ext::result::{self, AvailabilityItem, CatalogItem, StreamItem};

const MAX_CONCURRENT_CALLS: usize = 4;
const MAX_QUERY_BYTES: usize = 200;
const MAX_ARG_ID_BYTES: usize = 2048;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub api_version: String,
    pub kind: String,
    pub trust: String,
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
    pub health: Option<ExtensionHealth>,
    pub dropped: u32,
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
}

impl ExtensionService {
    pub fn new(db: Db) -> Self {
        Self {
            db,
            calls: Arc::new(Semaphore::new(MAX_CONCURRENT_CALLS)),
            locks: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub async fn list(&self) -> AppResult<Vec<ExtensionInfo>> {
        self.db
            .run(|conn| {
                let rows = db::extensions::list(conn)?;
                Ok(rows.iter().map(info_from_row).collect())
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

    async fn extension_lock(&self, id: &str) -> Arc<Mutex<()>> {
        let mut locks = self.locks.lock().await;
        locks
            .entry(id.to_string())
            .or_insert_with(|| Arc::new(Mutex::new(())))
            .clone()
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
        _ => {}
    }
    Ok(args)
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
    }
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
    if row.trust != "builtin" {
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
    Ok(ExtPackage { manifest, code })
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
    use super::*;
    use crate::ext::builtin;

    fn service() -> ExtensionService {
        let db = Db::open_in_memory().expect("db");
        db.with_conn(|conn| builtin::install(conn))
            .expect("install");
        ExtensionService::new(db)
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
}
