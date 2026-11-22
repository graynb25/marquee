use rusqlite::{Connection, OptionalExtension};

use crate::db::now_secs;
use crate::error::{AppError, AppResult};

pub const MAX_LOG_ROWS: i64 = 500;
const MAX_MESSAGE_BYTES: usize = 2000;

/// One installed Stremio addon. The id is the manifest id. Stream URLs are
/// never stored; they are fetched live and validated on every streams call.
#[derive(Debug, Clone)]
pub struct StremioAddonRecord {
    pub id: String,
    pub manifest_url: String,
    pub name: String,
    pub version: String,
    pub manifest_json: String,
    pub resources_json: String,
    pub types_json: String,
    pub prefixes_json: String,
    pub enabled: bool,
    pub installed_at: i64,
    pub updated_at: i64,
}

pub fn upsert_addon(conn: &Connection, addon: &StremioAddonRecord) -> AppResult<()> {
    conn.execute(
        "INSERT INTO stremio_addons
           (id, manifest_url, name, version, manifest_json, resources_json,
            types_json, prefixes_json, enabled, installed_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
         ON CONFLICT(id) DO UPDATE SET
           manifest_url = excluded.manifest_url,
           name = excluded.name,
           version = excluded.version,
           manifest_json = excluded.manifest_json,
           resources_json = excluded.resources_json,
           types_json = excluded.types_json,
           prefixes_json = excluded.prefixes_json,
           updated_at = excluded.updated_at",
        rusqlite::params![
            addon.id,
            addon.manifest_url,
            addon.name,
            addon.version,
            addon.manifest_json,
            addon.resources_json,
            addon.types_json,
            addon.prefixes_json,
            i64::from(addon.enabled),
            addon.installed_at,
            addon.updated_at
        ],
    )?;
    Ok(())
}

pub fn list_addons(conn: &Connection) -> AppResult<Vec<StremioAddonRecord>> {
    let mut statement = conn.prepare(
        "SELECT id, manifest_url, name, version, manifest_json, resources_json,
                types_json, prefixes_json, enabled, installed_at, updated_at
         FROM stremio_addons
         ORDER BY installed_at ASC, id ASC",
    )?;
    let rows = statement.query_map([], map_row)?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn get_addon(conn: &Connection, id: &str) -> AppResult<Option<StremioAddonRecord>> {
    let row = conn
        .query_row(
            "SELECT id, manifest_url, name, version, manifest_json, resources_json,
                    types_json, prefixes_json, enabled, installed_at, updated_at
             FROM stremio_addons WHERE id = ?1",
            [id],
            map_row,
        )
        .optional()?;
    Ok(row)
}

fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<StremioAddonRecord> {
    Ok(StremioAddonRecord {
        id: row.get(0)?,
        manifest_url: row.get(1)?,
        name: row.get(2)?,
        version: row.get(3)?,
        manifest_json: row.get(4)?,
        resources_json: row.get(5)?,
        types_json: row.get(6)?,
        prefixes_json: row.get(7)?,
        enabled: row.get::<_, i64>(8)? != 0,
        installed_at: row.get(9)?,
        updated_at: row.get(10)?,
    })
}

pub fn set_enabled(conn: &Connection, id: &str, enabled: bool) -> AppResult<()> {
    let changed = conn.execute(
        "UPDATE stremio_addons SET enabled = ?2, updated_at = ?3 WHERE id = ?1",
        rusqlite::params![id, i64::from(enabled), now_secs()],
    )?;
    if changed == 0 {
        return Err(AppError::not_found("That Stremio addon is not installed."));
    }
    Ok(())
}

pub fn remove_addon(conn: &Connection, id: &str) -> AppResult<()> {
    let changed = conn.execute("DELETE FROM stremio_addons WHERE id = ?1", [id])?;
    if changed == 0 {
        return Err(AppError::not_found("That Stremio addon is not installed."));
    }
    Ok(())
}

/// The IMDb id stored for a local title, used to build the Stremio video id.
pub fn imdb_id_for_title(conn: &Connection, title_id: i64) -> AppResult<Option<String>> {
    conn.query_row(
        "SELECT external_id FROM external_ids
         WHERE title_id = ?1 AND source = 'imdb' LIMIT 1",
        [title_id],
        |row| row.get(0),
    )
    .optional()
    .map_err(Into::into)
}

/// The local title kind: movie, series or anime. Anime maps to the Stremio
/// series type.
pub fn title_kind(conn: &Connection, title_id: i64) -> AppResult<String> {
    conn.query_row("SELECT kind FROM titles WHERE id = ?1", [title_id], |row| {
        row.get(0)
    })
    .optional()?
    .ok_or_else(|| AppError::not_found("That title is not in the local catalogue yet."))
}

pub fn insert_log(conn: &Connection, addon_id: &str, level: &str, message: &str) -> AppResult<()> {
    let level = match level {
        "warn" | "error" => level,
        _ => "info",
    };
    conn.execute(
        "INSERT INTO stremio_addon_logs (addon_id, level, message, created_at)
         VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![addon_id, level, sanitize_message(message), now_secs()],
    )?;
    conn.execute(
        "DELETE FROM stremio_addon_logs
         WHERE addon_id = ?1
           AND id NOT IN (
             SELECT id FROM stremio_addon_logs
             WHERE addon_id = ?1
             ORDER BY id DESC
             LIMIT ?2
           )",
        rusqlite::params![addon_id, MAX_LOG_ROWS],
    )?;
    Ok(())
}

fn sanitize_message(message: &str) -> String {
    let mut cleaned: String = message
        .chars()
        .map(|c| {
            if c.is_control() && c != '\n' && c != '\t' {
                ' '
            } else {
                c
            }
        })
        .collect();
    if cleaned.len() > MAX_MESSAGE_BYTES {
        let mut end = MAX_MESSAGE_BYTES;
        while end > 0 && !cleaned.is_char_boundary(end) {
            end -= 1;
        }
        cleaned.truncate(end);
    }
    cleaned
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    fn record(id: &str) -> StremioAddonRecord {
        StremioAddonRecord {
            id: id.to_string(),
            manifest_url: "https://addons.example.com/manifest.json".to_string(),
            name: "Example".to_string(),
            version: "1.0.0".to_string(),
            manifest_json: "{\"id\":\"x\"}".to_string(),
            resources_json: "[\"stream\"]".to_string(),
            types_json: "[\"movie\"]".to_string(),
            prefixes_json: "[\"tt\"]".to_string(),
            enabled: true,
            installed_at: 100,
            updated_at: 100,
        }
    }

    #[test]
    fn addon_round_trip_toggle_and_remove() {
        let db = Db::open_in_memory().expect("db opens");
        db.with_conn(|conn| upsert_addon(conn, &record("com.example.one")))
            .expect("insert");
        let rows = db
            .with_conn(|conn| list_addons(conn))
            .expect("list returns installed rows");
        assert_eq!(rows.len(), 1);
        assert!(rows[0].enabled);

        db.with_conn(|conn| set_enabled(conn, "com.example.one", false))
            .expect("toggle off");
        let row = db
            .with_conn(|conn| get_addon(conn, "com.example.one"))
            .expect("lookup")
            .expect("row present");
        assert!(!row.enabled);

        db.with_conn(|conn| remove_addon(conn, "com.example.one"))
            .expect("remove");
        let missing = db
            .with_conn(|conn| get_addon(conn, "com.example.one"))
            .expect("lookup");
        assert!(missing.is_none());
    }

    #[test]
    fn same_id_upsert_keeps_enabled_and_logs_cascade() {
        let db = Db::open_in_memory().expect("db opens");
        db.with_conn(|conn| upsert_addon(conn, &record("com.example.two")))
            .expect("insert");
        db.with_conn(|conn| set_enabled(conn, "com.example.two", false))
            .expect("toggle off");
        db.with_conn(|conn| insert_log(conn, "com.example.two", "info", "added"))
            .expect("log");
        let mut next = record("com.example.two");
        next.version = "1.1.0".to_string();
        db.with_conn(|conn| upsert_addon(conn, &next))
            .expect("upsert");
        let row = db
            .with_conn(|conn| get_addon(conn, "com.example.two"))
            .expect("lookup")
            .expect("row present");
        assert_eq!(row.version, "1.1.0");
        assert!(!row.enabled);

        db.with_conn(|conn| remove_addon(conn, "com.example.two"))
            .expect("remove");
        let logs: i64 = db
            .with_conn(|conn| {
                Ok(conn.query_row(
                    "SELECT COUNT(*) FROM stremio_addon_logs WHERE addon_id = 'com.example.two'",
                    [],
                    |row| row.get(0),
                )?)
            })
            .expect("count logs");
        assert_eq!(logs, 0);
    }
}
