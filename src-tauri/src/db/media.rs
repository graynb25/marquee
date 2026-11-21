use rusqlite::{Connection, OptionalExtension};

use crate::domain::MediaItemDto;
use crate::error::AppResult;

#[derive(Debug, Clone)]
pub struct MediaServerRecord {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub base_url: String,
    pub user_id: String,
    pub user_name: Option<String>,
    pub server_version: Option<String>,
    pub created_at: i64,
    pub last_seen_at: Option<i64>,
}

pub fn insert_server(conn: &Connection, server: &MediaServerRecord) -> AppResult<()> {
    conn.execute(
        "INSERT INTO media_servers
           (id, kind, name, base_url, user_id, user_name, server_version, created_at, last_seen_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        rusqlite::params![
            server.id,
            server.kind,
            server.name,
            server.base_url,
            server.user_id,
            server.user_name,
            server.server_version,
            server.created_at,
            server.last_seen_at
        ],
    )?;
    Ok(())
}

pub fn list_servers(conn: &Connection) -> AppResult<Vec<MediaServerRecord>> {
    let mut statement = conn.prepare(
        "SELECT id, kind, name, base_url, user_id, user_name, server_version,
                created_at, last_seen_at
         FROM media_servers
         ORDER BY created_at ASC, id ASC",
    )?;
    let rows = statement.query_map([], |row| {
        Ok(MediaServerRecord {
            id: row.get(0)?,
            kind: row.get(1)?,
            name: row.get(2)?,
            base_url: row.get(3)?,
            user_id: row.get(4)?,
            user_name: row.get(5)?,
            server_version: row.get(6)?,
            created_at: row.get(7)?,
            last_seen_at: row.get(8)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn get_server(conn: &Connection, id: &str) -> AppResult<Option<MediaServerRecord>> {
    let row = conn
        .query_row(
            "SELECT id, kind, name, base_url, user_id, user_name, server_version,
                    created_at, last_seen_at
             FROM media_servers WHERE id = ?1",
            [id],
            |row| {
                Ok(MediaServerRecord {
                    id: row.get(0)?,
                    kind: row.get(1)?,
                    name: row.get(2)?,
                    base_url: row.get(3)?,
                    user_id: row.get(4)?,
                    user_name: row.get(5)?,
                    server_version: row.get(6)?,
                    created_at: row.get(7)?,
                    last_seen_at: row.get(8)?,
                })
            },
        )
        .optional()?;
    Ok(row)
}

pub fn find_server(conn: &Connection, base_url: &str, user_id: &str) -> AppResult<Option<String>> {
    let id = conn
        .query_row(
            "SELECT id FROM media_servers WHERE base_url = ?1 AND user_id = ?2",
            rusqlite::params![base_url, user_id],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    Ok(id)
}

pub fn update_health(
    conn: &Connection,
    id: &str,
    name: Option<&str>,
    version: Option<&str>,
    last_seen_at: i64,
) -> AppResult<()> {
    conn.execute(
        "UPDATE media_servers
         SET name = COALESCE(?2, name),
             server_version = COALESCE(?3, server_version),
             last_seen_at = ?4
         WHERE id = ?1",
        rusqlite::params![id, name, version, last_seen_at],
    )?;
    Ok(())
}

pub fn delete_server(conn: &Connection, id: &str) -> AppResult<bool> {
    let removed = conn.execute("DELETE FROM media_servers WHERE id = ?1", [id])?;
    Ok(removed > 0)
}

/// Persist the page that was just read so a later slice can browse offline and
/// resolve an item without another request. `media_items` never holds a token.
pub fn upsert_items(
    conn: &mut Connection,
    server_id: &str,
    items: &[MediaItemDto],
    synced_at: i64,
) -> AppResult<()> {
    if items.is_empty() {
        return Ok(());
    }
    let transaction = conn.transaction()?;
    {
        let mut statement = transaction.prepare(
            "INSERT INTO media_items
               (server_id, item_id, kind, title, year, overview, poster_url, backdrop_url,
                runtime_sec, parent_id, series_id, season_number, episode_number,
                played_percent, last_synced_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
             ON CONFLICT(server_id, item_id) DO UPDATE SET
               kind = excluded.kind,
               title = excluded.title,
               year = excluded.year,
               overview = excluded.overview,
               poster_url = excluded.poster_url,
               backdrop_url = excluded.backdrop_url,
               runtime_sec = excluded.runtime_sec,
               parent_id = excluded.parent_id,
               series_id = excluded.series_id,
               season_number = excluded.season_number,
               episode_number = excluded.episode_number,
               played_percent = excluded.played_percent,
               last_synced_at = excluded.last_synced_at",
        )?;
        for item in items {
            statement.execute(rusqlite::params![
                server_id,
                item.item_id,
                item.kind,
                item.title,
                item.year,
                item.overview,
                item.poster_url,
                item.backdrop_url,
                item.runtime_sec,
                item.parent_id,
                item.series_id,
                item.season,
                item.episode,
                item.played_percent,
                synced_at
            ])?;
        }
    }
    transaction.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    fn server() -> MediaServerRecord {
        MediaServerRecord {
            id: "jf_test".to_string(),
            kind: "jellyfin".to_string(),
            name: "Living Room".to_string(),
            base_url: "http://192.168.1.20:8096".to_string(),
            user_id: "user-1".to_string(),
            user_name: Some("alex".to_string()),
            server_version: Some("10.10.7".to_string()),
            created_at: 100,
            last_seen_at: None,
        }
    }

    fn item(item_id: &str) -> MediaItemDto {
        MediaItemDto {
            id: format!("jellyfin:jf_test:{item_id}"),
            server_id: "jf_test".to_string(),
            item_id: item_id.to_string(),
            kind: "movie".to_string(),
            title: "A Film".to_string(),
            year: Some(2024),
            overview: Some("An overview.".to_string()),
            poster_url: Some("http://192.168.1.20:8096/Items/x/Images/Primary".to_string()),
            backdrop_url: None,
            runtime_sec: Some(7200),
            parent_id: Some("library-1".to_string()),
            series_id: None,
            season: None,
            episode: None,
            played_percent: Some(12.5),
            last_synced_at: 200,
        }
    }

    #[test]
    fn server_round_trip_and_cascade() {
        let db = Db::open_in_memory().expect("db");
        db.with_conn(|conn| {
            insert_server(conn, &server())?;
            assert_eq!(list_servers(conn)?.len(), 1);
            assert_eq!(
                find_server(conn, "http://192.168.1.20:8096", "user-1")?,
                Some("jf_test".to_string())
            );
            update_health(conn, "jf_test", Some("Living Room"), Some("10.10.8"), 300)?;
            let loaded = get_server(conn, "jf_test")?.expect("server");
            assert_eq!(loaded.server_version.as_deref(), Some("10.10.8"));
            assert_eq!(loaded.last_seen_at, Some(300));

            upsert_items(conn, "jf_test", &[item("movie-1")], 400)?;
            let count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM media_items WHERE server_id = 'jf_test'",
                [],
                |row| row.get(0),
            )?;
            assert_eq!(count, 1);

            assert!(delete_server(conn, "jf_test")?);
            let count: i64 =
                conn.query_row("SELECT COUNT(*) FROM media_items", [], |row| row.get(0))?;
            assert_eq!(count, 0);
            Ok(())
        })
        .expect("media server store");
    }

    #[test]
    fn upsert_keeps_item_ids_as_text() {
        let db = Db::open_in_memory().expect("db");
        db.with_conn(|conn| {
            insert_server(conn, &server())?;
            let mut film = item("00000000000000000000000000000001");
            upsert_items(conn, "jf_test", &[film.clone()], 400)?;
            film.title = "Renamed".to_string();
            upsert_items(conn, "jf_test", &[film], 401)?;
            let stored: (String, String) = conn.query_row(
                "SELECT item_id, title FROM media_items LIMIT 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )?;
            assert_eq!(stored.0, "00000000000000000000000000000001");
            assert_eq!(stored.1, "Renamed");
            Ok(())
        })
        .expect("media item upsert");
    }
}
