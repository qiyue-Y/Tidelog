use rusqlite::types::ValueRef;
use rusqlite::{Connection, OptionalExtension, params_from_iter};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::{ApplyReport, ConflictCopyView, LARGE_SYNC_BYTES, MAX_BATCH_BYTES, SYNC_TABLES};
use crate::db::{AppError, Db, meta_get, new_uuid, next_seq, now_iso};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncRow {
    pub table: String,
    pub row: Value,
}

pub fn schema_for(table: &str) -> Option<&'static crate::sync::TableSchema> {
    SYNC_TABLES.iter().find(|schema| schema.name == table)
}

pub fn table_rank(table: &str) -> Option<usize> {
    schema_for(table).map(|schema| schema.rank)
}

fn sql_from_json(value: &Value) -> rusqlite::types::Value {
    use rusqlite::types::Value as Sql;
    match value {
        Value::Null => Sql::Null,
        Value::Bool(flag) => Sql::Integer(i64::from(*flag)),
        Value::Number(number) => {
            if let Some(int) = number.as_i64() {
                Sql::Integer(int)
            } else if let Some(float) = number.as_f64() {
                Sql::Real(float)
            } else {
                Sql::Null
            }
        }
        Value::String(text) => Sql::Text(text.clone()),
        other => Sql::Text(other.to_string()),
    }
}

fn json_from_ref(value: ValueRef<'_>) -> Value {
    match value {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(int) => Value::Number(int.into()),
        ValueRef::Real(float) => serde_json::Number::from_f64(float)
            .map(Value::Number)
            .unwrap_or(Value::Null),
        ValueRef::Text(bytes) => Value::String(String::from_utf8_lossy(bytes).into_owned()),
        ValueRef::Blob(bytes) => Value::String(String::from_utf8_lossy(bytes).into_owned()),
    }
}

fn row_from_columns(row: &rusqlite::Row<'_>, columns: &[&str]) -> rusqlite::Result<Value> {
    let mut map = Map::new();
    for (index, column) in columns.iter().enumerate() {
        map.insert((*column).to_string(), json_from_ref(row.get_ref(index)?));
    }
    Ok(Value::Object(map))
}

fn select_columns(schema: &crate::sync::TableSchema) -> String {
    schema.columns.join(", ")
}

pub fn current_row(conn: &Connection, table: &str, id: &str) -> Result<Option<Value>, AppError> {
    let schema = schema_for(table)
        .ok_or_else(|| AppError::new("SYNC_FAILED", format!("未知同步表：{table}")))?;
    let sql = format!(
        "SELECT {} FROM {} WHERE id = ?1",
        select_columns(schema),
        schema.name
    );
    Ok(conn
        .query_row(&sql, [id], |row| row_from_columns(row, schema.columns))
        .optional()?)
}

fn rows_for_owner(
    conn: &Connection,
    device_id: &str,
    after_seq: i64,
) -> Result<Vec<SyncRow>, AppError> {
    let mut all = Vec::new();
    for schema in SYNC_TABLES {
        let sql = format!(
            "SELECT {} FROM {} WHERE origin_device = ?1 AND seq > ?2 ORDER BY seq ASC",
            select_columns(schema),
            schema.name
        );
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params![device_id, after_seq], |row| {
            row_from_columns(row, schema.columns)
        })?;
        for row in rows {
            all.push(SyncRow {
                table: schema.name.to_string(),
                row: row?,
            });
        }
    }
    all.sort_by_key(|row| row_seq(row).unwrap_or(0));
    Ok(all)
}

pub fn row_seq(row: &SyncRow) -> Result<i64, AppError> {
    row.row
        .get("seq")
        .and_then(Value::as_i64)
        .ok_or_else(|| AppError::new("SYNC_FAILED", "同步行缺少 seq"))
}

fn row_string(row: &SyncRow, key: &str) -> Result<String, AppError> {
    row.row
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| AppError::new("SYNC_FAILED", format!("同步行缺少字段 {key}")))
}

fn validate_row(row: &SyncRow) -> Result<(), AppError> {
    let schema = schema_for(&row.table)
        .ok_or_else(|| AppError::new("SYNC_FAILED", format!("未知同步表：{}", row.table)))?;
    let object = row
        .row
        .as_object()
        .ok_or_else(|| AppError::new("SYNC_FAILED", "同步行不是对象"))?;
    for column in schema.columns {
        if !object.contains_key(*column) {
            return Err(AppError::new(
                "SYNC_FAILED",
                format!("同步行缺少字段 {}", column),
            ));
        }
    }
    if row_string(row, "id")?.is_empty() {
        return Err(AppError::new("SYNC_FAILED", "同步行 id 为空"));
    }
    if row_string(row, "version_id")?.is_empty() {
        return Err(AppError::new("SYNC_FAILED", "同步行 version_id 为空"));
    }
    if row_string(row, "origin_device")?.is_empty() {
        return Err(AppError::new("SYNC_FAILED", "同步行 origin_device 为空"));
    }
    row_string(row, "updated_at")?;
    row_seq(row)?;
    Ok(())
}

fn business_columns(schema: &crate::sync::TableSchema) -> Vec<&'static str> {
    schema
        .columns
        .iter()
        .copied()
        .filter(|column| {
            !matches!(
                *column,
                "version_id" | "base_version_id" | "updated_at" | "origin_device" | "seq"
            )
        })
        .collect()
}

fn same_business_content(schema: &crate::sync::TableSchema, left: &Value, right: &Value) -> bool {
    business_columns(schema)
        .into_iter()
        .all(|column| left.get(column) == right.get(column))
}

fn insert_row(
    conn: &Connection,
    schema: &crate::sync::TableSchema,
    row: &Value,
) -> Result<(), AppError> {
    let placeholders = (1..=schema.columns.len())
        .map(|index| format!("?{index}"))
        .collect::<Vec<_>>()
        .join(", ");
    let sql = format!(
        "INSERT INTO {} ({}) VALUES ({placeholders})",
        schema.name,
        schema.columns.join(", ")
    );
    let values: Vec<rusqlite::types::Value> = schema
        .columns
        .iter()
        .map(|column| sql_from_json(row.get(*column).unwrap_or(&Value::Null)))
        .collect();
    conn.execute(&sql, params_from_iter(values.iter()))?;
    Ok(())
}

fn replace_row(
    conn: &Connection,
    schema: &crate::sync::TableSchema,
    row: &Value,
) -> Result<(), AppError> {
    let assignments = schema
        .columns
        .iter()
        .skip(1)
        .enumerate()
        .map(|(index, column)| format!("{column} = ?{}", index + 1))
        .collect::<Vec<_>>()
        .join(", ");
    let sql = format!(
        "UPDATE {} SET {assignments} WHERE id = ?{}",
        schema.name,
        schema.columns.len()
    );
    let mut values: Vec<rusqlite::types::Value> = schema
        .columns
        .iter()
        .skip(1)
        .map(|column| sql_from_json(row.get(*column).unwrap_or(&Value::Null)))
        .collect();
    values.push(sql_from_json(row.get("id").unwrap_or(&Value::Null)));
    conn.execute(&sql, params_from_iter(values.iter()))?;
    Ok(())
}

fn store_conflict_copy(
    conn: &Connection,
    table: &str,
    row_id: &str,
    payload: &Value,
) -> Result<(), AppError> {
    let payload_text = serde_json::to_string(payload)
        .map_err(|error| AppError::new("SYNC_FAILED", format!("冲突副本序列化失败：{error}")))?;
    let exists: i64 = conn.query_row(
        "SELECT COUNT(*) FROM conflict_copies
         WHERE table_name = ?1 AND row_id = ?2 AND payload = ?3 AND resolved_at IS NULL",
        rusqlite::params![table, row_id, &payload_text],
        |row| row.get(0),
    )?;
    if exists > 0 {
        return Ok(());
    }
    let id = new_uuid(conn)?;
    conn.execute(
        "INSERT INTO conflict_copies (id, table_name, row_id, payload, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![&id, table, row_id, &payload_text, now_iso()],
    )?;
    Ok(())
}

/// 按 SPEC-008 §3.1 合并一批入站行；调用方负责事务提交与游标推进。
pub fn apply_rows(conn: &Connection, rows: &[SyncRow]) -> Result<ApplyReport, AppError> {
    let mut ordered: Vec<&SyncRow> = rows.iter().collect();
    for row in &ordered {
        validate_row(row)?;
    }
    ordered.sort_by_key(|row| {
        (
            table_rank(&row.table).unwrap_or(usize::MAX),
            row_seq(row).unwrap_or(0),
        )
    });

    let mut applied = 0u32;
    let mut conflicts = 0u32;

    for remote in ordered {
        let schema = schema_for(&remote.table).expect("validated table");
        let id = row_string(remote, "id")?;
        let Some(local) = current_row(conn, &remote.table, &id)? else {
            insert_row(conn, schema, &remote.row)?;
            applied += 1;
            continue;
        };

        if same_business_content(schema, &local, &remote.row) {
            continue;
        }
        let local_version = local
            .get("version_id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let remote_version = row_string(remote, "version_id")?;
        if remote_version == local_version {
            continue;
        }
        let remote_base = remote
            .row
            .get("base_version_id")
            .and_then(Value::as_str)
            .map(str::to_string);
        let local_base = local
            .get("base_version_id")
            .and_then(Value::as_str)
            .map(str::to_string);

        if remote_base.as_deref() == Some(local_version.as_str()) {
            replace_row(conn, schema, &remote.row)?;
            applied += 1;
            continue;
        }
        if local_base.as_deref() == Some(remote_version.as_str()) {
            continue;
        }

        let local_updated = local
            .get("updated_at")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let remote_updated = remote
            .row
            .get("updated_at")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let local_origin = local
            .get("origin_device")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let remote_origin = row_string(remote, "origin_device")?;
        let remote_wins = (remote_updated, remote_origin.as_str()) > (local_updated, local_origin);

        if remote_wins {
            store_conflict_copy(conn, &remote.table, &id, &local)?;
            replace_row(conn, schema, &remote.row)?;
            applied += 1;
        } else {
            store_conflict_copy(conn, &remote.table, &id, &remote.row)?;
        }
        conflicts += 1;
    }

    Ok(ApplyReport { applied, conflicts })
}

pub fn collect_batch(
    conn: &Connection,
    device_id: &str,
    after_seq: i64,
) -> Result<Vec<SyncRow>, AppError> {
    let rows = rows_for_owner(conn, device_id, after_seq)?;
    let mut batch = Vec::new();
    let mut bytes = 0usize;
    for row in rows {
        let size = serde_json::to_vec(&row).map(|raw| raw.len()).unwrap_or(0);
        if !batch.is_empty() && (batch.len() >= super::BATCH_ROWS || bytes + size > MAX_BATCH_BYTES)
        {
            break;
        }
        bytes += size;
        batch.push(row);
        if batch.len() >= super::BATCH_ROWS {
            break;
        }
    }
    Ok(batch)
}

pub fn delta_stats(
    conn: &Connection,
    device_id: &str,
    after_seq: i64,
) -> Result<(u32, u64, i64), AppError> {
    let rows = rows_for_owner(conn, device_id, after_seq)?;
    let mut bytes = 0u64;
    for row in &rows {
        let size = serde_json::to_vec(row).map(|raw| raw.len()).unwrap_or(0) as u64;
        bytes += size;
    }
    let last_seq = rows
        .iter()
        .filter_map(|row| row.row.get("seq")?.as_i64())
        .max()
        .unwrap_or(0);
    Ok((rows.len() as u32, bytes, last_seq))
}

pub fn needs_confirm(outgoing_bytes: u64, incoming_bytes: u64) -> bool {
    outgoing_bytes.saturating_add(incoming_bytes) > LARGE_SYNC_BYTES
}

fn string_field(payload: &Value, key: &str) -> String {
    payload
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn conflict_view(
    table: &str,
    row_id: String,
    payload: &Value,
    created_at: String,
) -> ConflictCopyView {
    let (label, content, detail) = match table {
        "entries" => (
            format!("日记 {}", string_field(payload, "log_date")),
            string_field(payload, "body"),
            format!(
                "心情 {} · {}",
                payload
                    .get("mood")
                    .and_then(Value::as_i64)
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "未选".to_string()),
                if payload
                    .get("deleted_at")
                    .map(Value::is_null)
                    .unwrap_or(true)
                {
                    "有效"
                } else {
                    "已删除"
                }
            ),
        ),
        "tasks" => (
            "任务".to_string(),
            string_field(payload, "text"),
            format!(
                "{} · {}",
                string_field(payload, "source"),
                if payload.get("stale").and_then(Value::as_i64).unwrap_or(0) != 0 {
                    "原文已修改"
                } else {
                    "有效"
                }
            ),
        ),
        "threads" => (
            "主题".to_string(),
            string_field(payload, "name"),
            format!(
                "{} · {}",
                string_field(payload, "kind"),
                string_field(payload, "status")
            ),
        ),
        "thread_mentions" => (
            format!("主题提及 {}", string_field(payload, "log_date")),
            string_field(payload, "quote"),
            string_field(payload, "source"),
        ),
        "summaries" => {
            let raw_body = string_field(payload, "body");
            let content = serde_json::from_str::<crate::db::summaries::SummaryBody>(&raw_body)
                .map(|body| body.did.join("\n"))
                .unwrap_or(raw_body);
            (
                format!(
                    "摘要 {} · 第 {} 版",
                    string_field(payload, "period_start"),
                    payload.get("version").and_then(Value::as_i64).unwrap_or(0)
                ),
                content,
                string_field(payload, "kind"),
            )
        }
        "plan_items" => (
            format!("计划 {}", string_field(payload, "log_date")),
            string_field(payload, "text"),
            if payload.get("done").and_then(Value::as_i64).unwrap_or(0) != 0 {
                "已完成".to_string()
            } else {
                "未完成".to_string()
            },
        ),
        "thread_aliases" => (
            "主题别名".to_string(),
            string_field(payload, "alias"),
            String::new(),
        ),
        "merge_logs" => (
            "主题合并记录".to_string(),
            string_field(payload, "payload"),
            string_field(payload, "created_at"),
        ),
        _ => (table.to_string(), payload.to_string(), String::new()),
    };
    ConflictCopyView {
        id: String::new(),
        table: table.to_string(),
        row_id,
        created_at,
        label,
        content,
        detail,
    }
}

pub fn list_conflict_copies(db: &Db) -> Result<Vec<ConflictCopyView>, AppError> {
    let conn = db.lock()?;
    let mut stmt = conn.prepare(
        "SELECT id, table_name, row_id, payload, created_at
         FROM conflict_copies
         WHERE resolved_at IS NULL
         ORDER BY created_at DESC, rowid DESC",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, String>(4)?,
        ))
    })?;
    let mut list = Vec::new();
    for row in rows {
        let (id, table, row_id, payload_text, created_at) = row?;
        let payload: Value = serde_json::from_str(&payload_text).unwrap_or(Value::Null);
        let mut view = conflict_view(&table, row_id, &payload, created_at);
        view.id = id;
        list.push(view);
    }
    Ok(list)
}

pub fn resolve_conflict_copy(db: &Db, id: &str, action: &str) -> Result<(), AppError> {
    if action != "apply" && action != "dismiss" {
        return Err(AppError::validation("处理方式只能是 apply 或 dismiss"));
    }
    let mut conn = db.lock()?;
    let tx = conn.transaction()?;
    let copy: Option<(String, String, String, Option<String>)> = tx
        .query_row(
            "SELECT table_name, row_id, payload, resolved_at
             FROM conflict_copies WHERE id = ?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()?;
    let Some((table, row_id, payload_text, resolved_at)) = copy else {
        return Err(AppError::new("NOT_FOUND", "冲突副本不存在"));
    };
    if resolved_at.is_some() {
        return Err(AppError::validation("冲突副本已处理"));
    }
    let now = now_iso();
    if action == "apply" {
        let schema = schema_for(&table)
            .ok_or_else(|| AppError::new("SYNC_FAILED", format!("未知同步表：{table}")))?;
        let mut payload: Value = serde_json::from_str(&payload_text)
            .map_err(|error| AppError::new("SYNC_FAILED", format!("冲突副本损坏：{error}")))?;
        let object = payload
            .as_object_mut()
            .ok_or_else(|| AppError::new("SYNC_FAILED", "冲突副本不是对象"))?;
        object.insert("id".to_string(), Value::String(row_id.clone()));
        let current = current_row(&tx, &table, &row_id)?;
        let base_version = current
            .as_ref()
            .and_then(|row| row.get("version_id"))
            .and_then(Value::as_str)
            .map(str::to_string);
        let version = new_uuid(&tx)?;
        let seq = next_seq(&tx)?;
        let device = meta_get(&tx, "deviceId")?;
        object.insert("version_id".to_string(), Value::String(version));
        object.insert(
            "base_version_id".to_string(),
            base_version.map(Value::String).unwrap_or(Value::Null),
        );
        object.insert("updated_at".to_string(), Value::String(now.clone()));
        object.insert("origin_device".to_string(), Value::String(device));
        object.insert("seq".to_string(), Value::Number(seq.into()));
        for column in schema.columns {
            object.entry((*column).to_string()).or_insert(Value::Null);
        }
        if current.is_some() {
            replace_row(&tx, schema, &payload)?;
        } else {
            insert_row(&tx, schema, &payload)?;
        }
    }
    tx.execute(
        "UPDATE conflict_copies SET resolved_at = ?1 WHERE id = ?2",
        rusqlite::params![&now, id],
    )?;
    tx.commit()?;
    Ok(())
}

pub fn unresolved_conflict_count(conn: &Connection) -> Result<i64, AppError> {
    Ok(conn.query_row(
        "SELECT COUNT(*) FROM conflict_copies WHERE resolved_at IS NULL",
        [],
        |row| row.get(0),
    )?)
}

#[cfg(test)]
mod tests {
    use chrono::{Duration, NaiveDate};
    use serde_json::{Value, json};

    use super::{
        SyncRow, apply_rows, collect_batch, current_row, delta_stats, list_conflict_copies,
        needs_confirm, resolve_conflict_copy, row_seq,
    };
    use crate::db::Db;
    use crate::sync::ApplyReport;

    fn device_id(db: &Db) -> String {
        let conn = db.lock().unwrap();
        conn.query_row("SELECT value FROM meta WHERE key = 'deviceId'", [], |row| {
            row.get(0)
        })
        .unwrap()
    }

    fn apply(db: &Db, rows: &[SyncRow]) -> ApplyReport {
        let mut conn = db.lock().unwrap();
        let tx = conn.transaction().unwrap();
        let report = apply_rows(&tx, rows).unwrap();
        tx.commit().unwrap();
        report
    }

    fn collect_all(db: &Db, device: &str) -> Vec<SyncRow> {
        let conn = db.lock().unwrap();
        collect_batch(&conn, device, 0).unwrap()
    }

    fn entry_row(db: &Db, date: &str) -> Value {
        let conn = db.lock().unwrap();
        current_row(&conn, "entries", &format!("e-{date}"))
            .unwrap()
            .unwrap()
    }

    fn entry_body(db: &Db, date: &str) -> String {
        db.get_entry(date).unwrap().unwrap().body
    }

    #[test]
    fn delta_only_contains_owner_rows_and_is_incremental() {
        let a = Db::open_in_memory().unwrap();
        let b = Db::open_in_memory().unwrap();
        let dev_a = device_id(&a);
        let dev_b = device_id(&b);
        let entry = a.save_entry("2026-12-25", "第一版", Some(4), "").unwrap();
        assert_eq!(entry.id, "e-2026-12-25");
        a.create_manual_task(&entry.id, "手动任务").unwrap();

        let first = collect_all(&a, &dev_a);
        assert!(
            first
                .iter()
                .all(|row| row.row["origin_device"] == json!(dev_a))
        );
        assert!(first.iter().any(|row| row.table == "entries"));
        assert!(first.iter().any(|row| row.table == "tasks"));
        let seqs: Vec<i64> = first.iter().map(|row| row_seq(row).unwrap()).collect();
        assert!(seqs.windows(2).all(|pair| pair[0] <= pair[1]));

        let report = apply(&b, &first);
        assert!(report.applied >= 2);
        assert_eq!(report.conflicts, 0);
        assert_eq!(entry_body(&b, "2026-12-25"), "第一版");

        // 收到的对端行保持 origin_device，不会出现在本机待发差量里。
        let b_out = collect_all(&b, &dev_b);
        assert!(b_out.is_empty());

        // 重复收到同一批：幂等。
        let again = apply(&b, &first);
        assert_eq!(again.applied, 0);
        assert_eq!(again.conflicts, 0);

        // 游标之后的增量只含新改动的行。
        let cursor = *seqs.last().unwrap();
        a.save_entry("2026-12-25", "第二版", Some(4), "").unwrap();
        let delta = {
            let conn = a.lock().unwrap();
            collect_batch(&conn, &dev_a, cursor).unwrap()
        };
        assert!(!delta.is_empty());
        assert!(delta.iter().all(|row| row_seq(row).unwrap() > cursor));
        assert!(delta.iter().any(|row| row.table == "entries"));
        apply(&b, &delta);
        assert_eq!(entry_body(&b, "2026-12-25"), "第二版");
    }

    #[test]
    fn merge_direct_successor_ancestor_and_conflicts() {
        let a = Db::open_in_memory().unwrap();
        let b = Db::open_in_memory().unwrap();
        let dev_a = device_id(&a);

        a.save_entry("2026-12-25", "v1", None, "").unwrap();
        let v1 = entry_row(&a, "2026-12-25");
        apply(
            &b,
            &[SyncRow {
                table: "entries".to_string(),
                row: v1.clone(),
            }],
        );
        assert_eq!(entry_body(&b, "2026-12-25"), "v1");

        a.save_entry("2026-12-25", "v2", None, "").unwrap();
        let v2 = entry_row(&a, "2026-12-25");
        let report = apply(
            &b,
            &[SyncRow {
                table: "entries".to_string(),
                row: v2.clone(),
            }],
        );
        assert_eq!(report.applied, 1);
        assert_eq!(report.conflicts, 0);
        assert_eq!(entry_body(&b, "2026-12-25"), "v2");

        // 旧版是祖先：忽略。
        let report = apply(
            &b,
            &[SyncRow {
                table: "entries".to_string(),
                row: v1,
            }],
        );
        assert_eq!(report.applied, 0);
        assert_eq!(report.conflicts, 0);
        assert_eq!(entry_body(&b, "2026-12-25"), "v2");

        // B 本地编辑后，与 A 的并发版本碰撞：较晚者胜，落败者进冲突副本。
        b.save_entry("2026-12-25", "B并发", Some(2), "").unwrap();
        let local_b = entry_row(&b, "2026-12-25");
        let mut remote_a = v2;
        remote_a["version_id"] = json!("remote-version-1");
        remote_a["base_version_id"] = local_b["base_version_id"].clone();
        remote_a["body"] = json!("A并发");
        remote_a["updated_at"] = json!("2099-01-01T00:00:00.000Z");
        remote_a["origin_device"] = json!(dev_a);
        remote_a["seq"] = json!(9999);
        let remote = SyncRow {
            table: "entries".to_string(),
            row: remote_a.clone(),
        };
        let report = apply(&b, std::slice::from_ref(&remote));
        assert_eq!(report.applied, 1);
        assert_eq!(report.conflicts, 1);
        assert_eq!(entry_body(&b, "2026-12-25"), "A并发");
        let copies = list_conflict_copies(&b).unwrap();
        assert_eq!(copies.len(), 1);
        assert!(copies[0].content.contains("B并发"));
        assert_eq!(copies[0].table, "entries");

        // 重复收到同一并发行：不产生重复副本。
        let report = apply(&b, &[remote]);
        assert_eq!(report.applied, 0);
        assert_eq!(report.conflicts, 0);
        assert_eq!(list_conflict_copies(&b).unwrap().len(), 1);

        // 时间戳相同按 origin_device 字典序大者胜。
        let current = entry_row(&b, "2026-12-25");
        let mut tie = current.clone();
        tie["version_id"] = json!("tie-version");
        tie["base_version_id"] = current["base_version_id"].clone();
        tie["body"] = json!("平局胜");
        tie["origin_device"] = json!("zzzz-origin");
        tie["updated_at"] = current["updated_at"].clone();
        tie["seq"] = json!(10000);
        let report = apply(
            &b,
            &[SyncRow {
                table: "entries".to_string(),
                row: tie.clone(),
            }],
        );
        assert_eq!(report.applied, 1);
        assert_eq!(report.conflicts, 1);
        assert_eq!(entry_body(&b, "2026-12-25"), "平局胜");
        assert_eq!(list_conflict_copies(&b).unwrap().len(), 2);

        // 切回最早的冲突副本：写回内容并生成新的本地版本（base = 当前版本）。
        let copies = list_conflict_copies(&b).unwrap();
        let restore = copies
            .iter()
            .find(|copy| copy.content.contains("B并发"))
            .unwrap();
        let restore_id = restore.id.clone();
        resolve_conflict_copy(&b, &restore_id, "apply").unwrap();
        assert_eq!(entry_body(&b, "2026-12-25"), "B并发");
        {
            let conn = b.lock().unwrap();
            let (version, base): (String, Option<String>) = conn
                .query_row(
                    "SELECT version_id, base_version_id FROM entries WHERE id = 'e-2026-12-25'",
                    [],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .unwrap();
            assert_ne!(version, "tie-version");
            assert_eq!(base.as_deref(), Some("tie-version"));
        }
        let remaining = list_conflict_copies(&b).unwrap();
        assert_eq!(remaining.len(), 1);
        resolve_conflict_copy(&b, &remaining[0].id, "dismiss").unwrap();
        assert!(list_conflict_copies(&b).unwrap().is_empty());
        assert_eq!(
            resolve_conflict_copy(&b, &restore_id, "apply")
                .unwrap_err()
                .code,
            "VALIDATION_FAILED"
        );
    }

    #[test]
    fn threads_mentions_aliases_and_merge_logs_sync_in_order() {
        let a = Db::open_in_memory().unwrap();
        let b = Db::open_in_memory().unwrap();
        let dev_a = device_id(&a);
        let target = a.create_thread("毕设", "event").unwrap();
        let source = a.create_thread("论文", "event").unwrap();
        let entry = a
            .save_entry("2026-12-08", "写论文和毕设", None, "")
            .unwrap();
        a.add_mention(&target.id, &entry.id, "毕设").unwrap();
        a.add_mention(&source.id, &entry.id, "论文").unwrap();
        let task = a.create_manual_task(&entry.id, "改论文").unwrap();
        a.assign_task_thread(&task.id, Some(&source.id)).unwrap();
        a.merge_threads(&target.id, std::slice::from_ref(&source.id))
            .unwrap();

        let rows = collect_all(&a, &dev_a);
        let report = apply(&b, &rows);
        assert_eq!(report.conflicts, 0);
        let detail = b.get_thread(&target.id).unwrap();
        assert_eq!(detail.mention_count, 3);
        assert_eq!(
            detail.merge.as_ref().unwrap().source_names,
            vec!["论文".to_string()]
        );
        assert!(
            b.list_threads("active")
                .unwrap()
                .iter()
                .all(|thread| thread.id != source.id)
        );
        {
            let conn = b.lock().unwrap();
            let aliases: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM thread_aliases
                     WHERE thread_id = ?1 AND alias = '论文' AND deleted_at IS NULL",
                    [&target.id],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(aliases, 1);
        }

        let merge_id = detail.merge.unwrap().merge_log_id;
        a.undo_merge(&merge_id).unwrap();
        let rows = collect_all(&a, &dev_a);
        let report = apply(&b, &rows);
        assert_eq!(report.conflicts, 0);
        let detail = b.get_thread(&target.id).unwrap();
        assert!(detail.merge.is_none());
        assert_eq!(detail.mention_count, 1);
        assert_eq!(b.list_threads("active").unwrap().len(), 2);
        let conn = b.lock().unwrap();
        let aliases: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM thread_aliases
                 WHERE thread_id = ?1 AND alias = '论文' AND deleted_at IS NULL",
                [&target.id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(aliases, 0);
    }

    #[test]
    fn batch_boundary_and_delta_stats() {
        let db = Db::open_in_memory().unwrap();
        let device = device_id(&db);
        let start = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        for offset in 0..205 {
            let date = (start + Duration::days(offset))
                .format("%Y-%m-%d")
                .to_string();
            db.save_entry(&date, "一天一句", None, "").unwrap();
        }
        let first = {
            let conn = db.lock().unwrap();
            collect_batch(&conn, &device, 0).unwrap()
        };
        assert_eq!(first.len(), 200);
        let cursor = row_seq(first.last().unwrap()).unwrap();
        let second = {
            let conn = db.lock().unwrap();
            collect_batch(&conn, &device, cursor).unwrap()
        };
        assert_eq!(second.len(), 5);
        let (rows, bytes, last_seq) = {
            let conn = db.lock().unwrap();
            delta_stats(&conn, &device, 0).unwrap()
        };
        assert_eq!(rows, 205);
        assert_eq!(last_seq, row_seq(second.last().unwrap()).unwrap());
        assert!(bytes > 0);
        assert!(!needs_confirm(500_000, 500_000));
        assert!(needs_confirm(600_000, 500_000));
    }
}
