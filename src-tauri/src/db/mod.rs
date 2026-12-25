use std::error::Error;
use std::fmt;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use chrono::{SecondsFormat, Utc};
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

use crate::domain::logical_date::DEFAULT_BOUNDARY_HOUR;

pub mod entries;
pub mod plan;
mod schema_v4;
pub mod settings;
pub mod summaries;
pub mod tasks;
pub mod threads;
pub mod week;

pub const DB_FILE_NAME: &str = "tidelog.sqlite3";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppError {
    pub code: String,
    pub message: String,
}

impl AppError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_string(),
            message: message.into(),
        }
    }

    pub fn validation(message: impl Into<String>) -> Self {
        Self::new("VALIDATION_FAILED", message)
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl Error for AppError {}

impl From<rusqlite::Error> for AppError {
    fn from(error: rusqlite::Error) -> Self {
        Self::new("IO_ERROR", error.to_string())
    }
}

#[derive(Clone)]
pub struct Db {
    pub(crate) conn: Arc<Mutex<Connection>>,
}

impl Db {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, AppError> {
        let mut conn = Connection::open(path)?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        migrate(&mut conn)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, AppError> {
        let mut conn = Connection::open_in_memory()?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        migrate(&mut conn)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    pub(crate) fn lock(&self) -> Result<MutexGuard<'_, Connection>, AppError> {
        self.conn
            .lock()
            .map_err(|_| AppError::new("IO_ERROR", "数据库连接锁已损坏"))
    }

    pub fn boundary_hour(&self) -> Result<u32, AppError> {
        let conn = self.lock()?;
        let raw = meta_get(&conn, "boundaryHour")?;
        let hour = raw
            .parse::<u32>()
            .map_err(|_| AppError::new("IO_ERROR", "boundaryHour 不是数字"))?;
        if hour >= 24 {
            return Err(AppError::new("IO_ERROR", "boundaryHour 必须在 0..=23"));
        }
        Ok(hour)
    }
}

fn migrate(conn: &mut Connection) -> Result<(), AppError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS meta (
           key   TEXT PRIMARY KEY,
           value TEXT NOT NULL
         );",
    )?;

    let version: i64 = conn
        .query_row(
            "SELECT CAST(value AS INTEGER) FROM meta WHERE key = 'schemaVersion'",
            [],
            |row| row.get(0),
        )
        .optional()?
        .unwrap_or(0);

    conn.execute(
        "INSERT OR IGNORE INTO meta (key, value) VALUES ('seq', '0')",
        [],
    )?;
    conn.execute(
        "INSERT OR IGNORE INTO meta (key, value) VALUES ('boundaryHour', ?1)",
        [DEFAULT_BOUNDARY_HOUR.to_string()],
    )?;
    let has_device: i64 = conn.query_row(
        "SELECT COUNT(*) FROM meta WHERE key = 'deviceId'",
        [],
        |row| row.get(0),
    )?;
    if has_device == 0 {
        let device = new_uuid(conn)?;
        conn.execute(
            "INSERT INTO meta (key, value) VALUES ('deviceId', ?1)",
            [device],
        )?;
    }

    if version < 1 {
        let tx = conn.transaction()?;
        tx.execute_batch(include_str!("../../migrations/0001_init.sql"))?;
        tx.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES ('schemaVersion', '1')",
            [],
        )?;
        tx.commit()?;
    }

    if version < 2 {
        let tx = conn.transaction()?;
        tx.execute_batch(include_str!("../../migrations/0002_plan_items.sql"))?;
        tx.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES ('schemaVersion', '2')",
            [],
        )?;
        tx.commit()?;
    }

    if version < 3 {
        let tx = conn.transaction()?;
        tx.execute_batch(include_str!("../../migrations/0003_merge_logs.sql"))?;
        tx.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES ('schemaVersion', '3')",
            [],
        )?;
        tx.commit()?;
    }

    if version < 4 {
        schema_v4::migrate_to_v4(conn)?;
    }

    Ok(())
}

pub(crate) fn new_uuid(conn: &Connection) -> Result<String, AppError> {
    let uuid = conn.query_row(
        "SELECT lower(
           substr(h, 1, 8) || '-' ||
           substr(h, 9, 4) || '-4' ||
           substr(h, 14, 3) || '-' ||
           substr('89ab', 1 + (random() & 3), 1) || substr(h, 18, 3) || '-' ||
           substr(h, 21, 12)
         )
         FROM (SELECT hex(randomblob(16)) AS h)",
        [],
        |row| row.get(0),
    )?;
    Ok(uuid)
}

pub(crate) fn meta_get(conn: &Connection, key: &str) -> Result<String, AppError> {
    meta_get_optional(conn, key)?
        .ok_or_else(|| AppError::new("IO_ERROR", format!("缺少 meta 键 {key}")))
}

pub(crate) fn meta_get_optional(conn: &Connection, key: &str) -> Result<Option<String>, AppError> {
    Ok(conn
        .query_row("SELECT value FROM meta WHERE key = ?1", [key], |row| {
            row.get(0)
        })
        .optional()?)
}

pub(crate) fn meta_set(conn: &Connection, key: &str, value: &str) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO meta (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [key, value],
    )?;
    Ok(())
}

pub(crate) fn meta_delete(conn: &Connection, key: &str) -> Result<(), AppError> {
    conn.execute("DELETE FROM meta WHERE key = ?1", [key])?;
    Ok(())
}

pub(crate) fn next_seq(conn: &Connection) -> Result<i64, AppError> {
    let current = meta_get(conn, "seq")?
        .parse::<i64>()
        .map_err(|_| AppError::new("IO_ERROR", "seq 不是整数"))?;
    let next = current + 1;
    conn.execute(
        "UPDATE meta SET value = ?1 WHERE key = 'seq'",
        [next.to_string()],
    )?;
    Ok(next)
}

pub(crate) fn now_iso() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
}

pub(crate) fn entry_row_id(date: &str) -> String {
    format!("e-{date}")
}

pub(crate) fn summary_row_id(kind: &str, period_start: &str, version: i64) -> String {
    format!("s-{kind}-{period_start}-v{version}")
}

pub(crate) fn alias_row_id(thread_id: &str, alias: &str) -> String {
    format!("ta:{thread_id}:{alias}")
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::migrate;

    fn v3_connection() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", "ON").unwrap();
        conn.execute_batch("CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);")
            .unwrap();
        conn.execute_batch(include_str!("../../migrations/0001_init.sql"))
            .unwrap();
        conn.execute_batch(include_str!("../../migrations/0002_plan_items.sql"))
            .unwrap();
        conn.execute_batch(include_str!("../../migrations/0003_merge_logs.sql"))
            .unwrap();
        conn.execute_batch(
            "INSERT INTO meta (key, value) VALUES ('schemaVersion', '3');
             INSERT INTO meta (key, value) VALUES ('deviceId', 'dev-old');
             INSERT INTO meta (key, value) VALUES ('seq', '5');",
        )
        .unwrap();
        conn.execute_batch(
            "INSERT INTO threads (id, name, kind, status, first_seen_date, last_seen_date, created_at, version_id, base_version_id, updated_at, origin_device, seq)
             VALUES ('t1', '毕设', 'event', 'active', '', '', '2026-12-01T00:00:00.000Z', 'v1', NULL, '2026-12-01T00:00:00.000Z', 'dev-old', 1);
             INSERT INTO entries (id, log_date, body, mood, plan, version_id, base_version_id, updated_at, origin_device, seq)
             VALUES ('old-entry', '2026-12-08', '正文', 3, '', 'ev1', NULL, '2026-12-08T00:00:00.000Z', 'dev-old', 2);
             INSERT INTO tasks (id, entry_id, text, source, created_at, version_id, base_version_id, updated_at, origin_device, seq)
             VALUES ('task1', 'old-entry', '任务', 'manual', '2026-12-08T00:00:00.000Z', 'tv1', NULL, '2026-12-08T00:00:00.000Z', 'dev-old', 3);
             INSERT INTO thread_mentions (id, thread_id, entry_id, log_date, quote, source, created_at, version_id, base_version_id, updated_at, origin_device, seq)
             VALUES ('m1', 't1', 'old-entry', '2026-12-08', '正文', 'manual', '2026-12-08T00:00:00.000Z', 'mv1', NULL, '2026-12-08T00:00:00.000Z', 'dev-old', 4);
             INSERT INTO summaries (id, kind, period_start, period_end, version, body, edited, created_at, version_id, base_version_id, updated_at, origin_device, seq)
             VALUES ('old-sum', 'week', '2026-12-07', '2026-12-13', 1, '{}', 0, '2026-12-08T00:00:00.000Z', 'sv1', NULL, '2026-12-08T00:00:00.000Z', 'dev-old', 5);
             INSERT INTO thread_aliases (thread_id, alias, created_at)
             VALUES ('t1', '旧名', '2026-12-02T00:00:00.000Z');
             INSERT INTO merge_logs (id, target_thread_id, payload, created_at, undone_at)
             VALUES ('ml1', 't1', '{}', '2026-12-03T00:00:00.000Z', NULL);",
        )
        .unwrap();
        conn
    }

    #[test]
    fn migration_v4_rekeys_rows_and_backfills_sync_columns() {
        let mut conn = v3_connection();
        migrate(&mut conn).unwrap();

        let version: String = conn
            .query_row(
                "SELECT value FROM meta WHERE key = 'schemaVersion'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(version, "4");

        let entry_id: String = conn
            .query_row(
                "SELECT id FROM entries WHERE log_date = '2026-12-08'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(entry_id, "e-2026-12-08");
        let task_entry: String = conn
            .query_row("SELECT entry_id FROM tasks WHERE id = 'task1'", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(task_entry, "e-2026-12-08");
        let mention_entry: String = conn
            .query_row(
                "SELECT entry_id FROM thread_mentions WHERE id = 'm1'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(mention_entry, "e-2026-12-08");

        let summary_id: String = conn
            .query_row("SELECT id FROM summaries", [], |row| row.get(0))
            .unwrap();
        assert_eq!(summary_id, "s-week-2026-12-07-v1");

        let (alias_id, alias_version, alias_device, alias_seq): (String, String, String, i64) =
            conn.query_row(
                "SELECT id, version_id, origin_device, seq FROM thread_aliases",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .unwrap();
        assert_eq!(alias_id, "ta:t1:旧名");
        assert!(!alias_version.is_empty());
        assert_eq!(alias_device, "dev-old");
        assert!(alias_seq > 0);

        let (log_version, log_updated, log_device): (String, String, String) = conn
            .query_row(
                "SELECT version_id, updated_at, origin_device FROM merge_logs WHERE id = 'ml1'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert!(!log_version.is_empty());
        assert_eq!(log_updated, "2026-12-03T00:00:00.000Z");
        assert_eq!(log_device, "dev-old");

        let violations: i64 = conn
            .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(violations, 0);
        let integrity: String = conn
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))
            .unwrap();
        assert_eq!(integrity, "ok");
    }
}
