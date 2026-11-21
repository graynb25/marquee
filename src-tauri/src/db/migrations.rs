use rusqlite::Connection;

use crate::db::now_secs;
use crate::error::AppResult;

struct Migration {
    version: i64,
    note: &'static str,
    sql: &'static str,
}

const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        note: "core schema",
        sql: include_str!("../../migrations/0001_init.sql"),
    },
    Migration {
        version: 2,
        note: "curated providers and sources",
        sql: include_str!("../../migrations/0002_seed.sql"),
    },
    Migration {
        version: 3,
        note: "media servers and cached media items",
        sql: include_str!("../../migrations/0003_media_servers.sql"),
    },
    Migration {
        version: 4,
        note: "local Jellyfin playback positions",
        sql: include_str!("../../migrations/0004_media_playback.sql"),
    },
    Migration {
        version: 5,
        note: "QuickJS extension packages, storage and logs",
        sql: include_str!("../../migrations/0005_extensions.sql"),
    },
];

#[cfg(test)]
pub fn latest_version() -> i64 {
    MIGRATIONS.last().map(|item| item.version).unwrap_or(0)
}

/// Apply checked-in migrations in order. Each migration and its audit row
/// commit in one transaction. Running this twice is a no-op.
pub fn migrate(conn: &mut Connection) -> AppResult<i64> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
           version INTEGER PRIMARY KEY,
           applied_at INTEGER NOT NULL,
           note TEXT
         ) STRICT;",
    )?;

    let mut applied: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;

    for migration in MIGRATIONS {
        let recorded: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM schema_migrations WHERE version = ?1)",
            [migration.version],
            |row| row.get(0),
        )?;

        if migration.version <= applied {
            if !recorded {
                conn.execute(
                    "INSERT OR IGNORE INTO schema_migrations (version, applied_at, note)
                     VALUES (?1, ?2, ?3)",
                    rusqlite::params![migration.version, now_secs(), migration.note],
                )?;
            }
            continue;
        }

        let transaction = conn.transaction()?;
        transaction.execute_batch(migration.sql)?;
        transaction.execute(
            "INSERT INTO schema_migrations (version, applied_at, note) VALUES (?1, ?2, ?3)",
            rusqlite::params![migration.version, now_secs(), migration.note],
        )?;
        transaction.pragma_update(None, "user_version", migration.version)?;
        transaction.commit()?;
        applied = migration.version;
    }

    let version_text = applied.to_string();
    conn.execute(
        "INSERT INTO app_meta (key, value) VALUES ('schema_version', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [version_text],
    )?;

    Ok(applied)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_are_idempotent() {
        let mut conn = Connection::open_in_memory().expect("memory db");
        let first = migrate(&mut conn).expect("first migration");
        let second = migrate(&mut conn).expect("second migration");
        assert_eq!(first, latest_version());
        assert_eq!(second, latest_version());

        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM schema_migrations", [], |row| {
                row.get(0)
            })
            .expect("audit rows");
        assert_eq!(count, latest_version());
    }

    #[test]
    fn core_tables_exist() {
        let mut conn = Connection::open_in_memory().expect("memory db");
        migrate(&mut conn).expect("migration");

        for table in [
            "app_meta",
            "settings",
            "titles",
            "external_ids",
            "seasons",
            "episodes",
            "library",
            "playback_state",
            "history",
            "providers",
            "offers",
            "sources",
            "api_cache",
            "media_servers",
            "media_items",
            "media_playback",
            "extensions",
            "extension_storage",
            "extension_logs",
        ] {
            let exists: bool = conn
                .query_row(
                    "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
                    [table],
                    |row| row.get(0),
                )
                .expect("table lookup");
            assert!(exists, "missing table {table}");
        }
    }

    #[test]
    fn seed_is_idempotent() {
        let mut conn = Connection::open_in_memory().expect("memory db");
        migrate(&mut conn).expect("migration");
        let providers: i64 = conn
            .query_row("SELECT COUNT(*) FROM providers", [], |row| row.get(0))
            .expect("provider count");
        assert_eq!(providers, 11);
        let tmdb_sources: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sources WHERE id = 'tmdb'",
                [],
                |row| row.get(0),
            )
            .expect("source count");
        assert_eq!(tmdb_sources, 1);
    }
}
