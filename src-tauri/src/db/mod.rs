use std::error::Error;
use std::fmt;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use chrono::{SecondsFormat, Utc};
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

use crate::domain::logical_date::DEFAULT_BOUNDARY_HOUR;

pub mod entries;
pub mod plan;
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

pub struct Db {
    pub(crate) conn: Mutex<Connection>,
}

impl Db {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, AppError> {
        let mut conn = Connection::open(path)?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        migrate(&mut conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, AppError> {
        let mut conn = Connection::open_in_memory()?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        migrate(&mut conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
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
