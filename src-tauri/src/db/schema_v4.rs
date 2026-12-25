use rusqlite::{Connection, params};

use super::{AppError, meta_get, new_uuid, next_seq};

pub(super) fn migrate_to_v4(conn: &mut Connection) -> Result<(), AppError> {
    conn.pragma_update(None, "foreign_keys", "OFF")?;
    let result = migrate_inner(conn);
    conn.pragma_update(None, "foreign_keys", "ON")?;
    result
}

fn migrate_inner(conn: &mut Connection) -> Result<(), AppError> {
    let tx = conn.transaction()?;

    // entries 改为确定性 id：先把子表引用指到新 id（此时 entries 仍是旧 id），再改 entries。
    tx.execute(
        "UPDATE tasks
         SET entry_id = 'e-' || (SELECT log_date FROM entries WHERE entries.id = tasks.entry_id)
         WHERE entry_id <> 'e-' || (SELECT log_date FROM entries WHERE entries.id = tasks.entry_id)",
        [],
    )?;
    tx.execute(
        "UPDATE thread_mentions
         SET entry_id = 'e-' || (SELECT log_date FROM entries WHERE entries.id = thread_mentions.entry_id)
         WHERE entry_id <> 'e-' || (SELECT log_date FROM entries WHERE entries.id = thread_mentions.entry_id)",
        [],
    )?;
    tx.execute("UPDATE entries SET id = 'e-' || log_date", [])?;
    tx.execute(
        "UPDATE summaries SET id = 's-' || kind || '-' || period_start || '-v' || version",
        [],
    )?;

    tx.execute_batch(include_str!("../../migrations/0004_sync.sql"))?;

    let device = meta_get(&tx, "deviceId")?;

    let aliases: Vec<(String, String, String)> = {
        let mut stmt = tx.prepare("SELECT thread_id, alias, created_at FROM thread_aliases")?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
        rows.collect::<Result<Vec<_>, _>>()?
    };
    for (thread_id, alias, created_at) in aliases {
        let id = format!("ta:{thread_id}:{alias}");
        let version = new_uuid(&tx)?;
        let seq = next_seq(&tx)?;
        tx.execute(
            "INSERT INTO thread_aliases_v4 (
               id, thread_id, alias, created_at,
               version_id, base_version_id, updated_at, origin_device, seq, deleted_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?4, ?6, ?7, NULL)",
            params![&id, &thread_id, &alias, &created_at, &version, &device, seq],
        )?;
    }

    let logs: Vec<(String, String, String, String, Option<String>)> = {
        let mut stmt = tx.prepare(
            "SELECT id, target_thread_id, payload, created_at, undone_at FROM merge_logs",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
            ))
        })?;
        rows.collect::<Result<Vec<_>, _>>()?
    };
    for (id, target_id, payload, created_at, undone_at) in logs {
        let version = new_uuid(&tx)?;
        let seq = next_seq(&tx)?;
        tx.execute(
            "INSERT INTO merge_logs_v4 (
               id, target_thread_id, payload, created_at, undone_at,
               version_id, base_version_id, updated_at, origin_device, seq, deleted_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, ?4, ?7, ?8, NULL)",
            params![
                &id,
                &target_id,
                &payload,
                &created_at,
                &undone_at,
                &version,
                &device,
                seq
            ],
        )?;
    }

    tx.execute_batch(
        "DROP TABLE thread_aliases;
         ALTER TABLE thread_aliases_v4 RENAME TO thread_aliases;
         DROP TABLE merge_logs;
         ALTER TABLE merge_logs_v4 RENAME TO merge_logs;
         CREATE INDEX IF NOT EXISTS idx_merge_target
           ON merge_logs(target_thread_id) WHERE undone_at IS NULL;",
    )?;

    let violations: i64 =
        tx.query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |row| {
            row.get(0)
        })?;
    if violations > 0 {
        return Err(AppError::new(
            "IO_ERROR",
            format!("迁移 0004 外键校验失败：{violations} 行"),
        ));
    }

    tx.execute(
        "INSERT OR REPLACE INTO meta (key, value) VALUES ('schemaVersion', '4')",
        [],
    )?;
    tx.commit()?;
    Ok(())
}
