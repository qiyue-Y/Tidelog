use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::week::WeekDay;
use super::{AppError, Db, meta_get, new_uuid, next_seq, now_iso, summary_row_id};
use crate::domain::word_freq::content_tokens;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreadNote {
    pub id: String,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SummaryBasis {
    pub claim: usize,
    pub entry_dates: Vec<String>,
    pub task_ids: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SummaryBody {
    pub did: Vec<String>,
    pub thread_notes: Vec<ThreadNote>,
    pub basis: Vec<SummaryBasis>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SummaryView {
    pub id: String,
    pub kind: String,
    pub period_start: String,
    pub period_end: String,
    pub version: i64,
    pub edited: bool,
    pub generated_at: Option<String>,
    pub body: SummaryBody,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SummaryBrief {
    pub id: String,
    pub period_start: String,
    pub period_end: String,
    pub version: i64,
    pub edited: bool,
    pub generated_at: Option<String>,
}

fn parse_body(raw: &str) -> SummaryBody {
    serde_json::from_str(raw).unwrap_or_default()
}

/// 摘要某句能否指回素材：与某天正文/任务共享 >=2 个内容词元即算有出处。
pub fn basis_for_claim(claim: &str, days: &[WeekDay]) -> Option<SummaryBasis> {
    let claim_tokens = content_tokens(claim);
    if claim_tokens.is_empty() {
        return None;
    }
    let mut entry_dates = Vec::new();
    let mut task_ids = Vec::new();
    for day in days.iter().filter(|day| day.state != "future") {
        let mut day_text = day.body.clone();
        for task in day.tasks.iter().filter(|task| !task.stale) {
            day_text.push('\n');
            day_text.push_str(&task.text);
        }
        let day_tokens = content_tokens(&day_text);
        let shared = claim_tokens.intersection(&day_tokens).count();
        if shared >= 2 {
            entry_dates.push(day.date.clone());
            for task in day.tasks.iter().filter(|task| !task.stale) {
                let task_tokens = content_tokens(&task.text);
                if claim_tokens.intersection(&task_tokens).count() >= 2 {
                    task_ids.push(task.id.clone());
                }
            }
        }
    }
    if entry_dates.is_empty() && task_ids.is_empty() {
        return None;
    }
    Some(SummaryBasis {
        claim: 0,
        entry_dates,
        task_ids,
    })
}

impl Db {
    pub fn current_summary(
        &self,
        kind: &str,
        period_start: &str,
    ) -> Result<Option<SummaryView>, AppError> {
        let conn = self.lock()?;
        conn.query_row(
            "SELECT id, kind, period_start, period_end, version, body, edited, generated_at
             FROM summaries
             WHERE deleted_at IS NULL AND kind = ?1 AND period_start = ?2
             ORDER BY version DESC LIMIT 1",
            [kind, period_start],
            |row| {
                Ok(SummaryView {
                    id: row.get(0)?,
                    kind: row.get(1)?,
                    period_start: row.get(2)?,
                    period_end: row.get(3)?,
                    version: row.get(4)?,
                    body: parse_body(&row.get::<_, String>(5)?),
                    edited: row.get::<_, i64>(6)? != 0,
                    generated_at: row.get(7)?,
                })
            },
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn get_summary(&self, id: &str) -> Result<Option<SummaryView>, AppError> {
        let conn = self.lock()?;
        conn.query_row(
            "SELECT id, kind, period_start, period_end, version, body, edited, generated_at
             FROM summaries WHERE id = ?1 AND deleted_at IS NULL",
            [id],
            |row| {
                Ok(SummaryView {
                    id: row.get(0)?,
                    kind: row.get(1)?,
                    period_start: row.get(2)?,
                    period_end: row.get(3)?,
                    version: row.get(4)?,
                    body: parse_body(&row.get::<_, String>(5)?),
                    edited: row.get::<_, i64>(6)? != 0,
                    generated_at: row.get(7)?,
                })
            },
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn list_summaries(&self, kind: &str, limit: i64) -> Result<Vec<SummaryBrief>, AppError> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, period_start, period_end, version, edited, generated_at
             FROM summaries
             WHERE deleted_at IS NULL AND kind = ?1
             ORDER BY period_start DESC, version DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![kind, limit], |row| {
            Ok(SummaryBrief {
                id: row.get(0)?,
                period_start: row.get(1)?,
                period_end: row.get(2)?,
                version: row.get(3)?,
                edited: row.get::<_, i64>(4)? != 0,
                generated_at: row.get(5)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn next_summary_version(&self, kind: &str, period_start: &str) -> Result<i64, AppError> {
        let conn = self.lock()?;
        let max: Option<i64> = conn
            .query_row(
                "SELECT MAX(version) FROM summaries
                 WHERE deleted_at IS NULL AND kind = ?1 AND period_start = ?2",
                [kind, period_start],
                |row| row.get(0),
            )
            .optional()?
            .flatten();
        Ok(max.unwrap_or(0) + 1)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_summary(
        &self,
        kind: &str,
        period_start: &str,
        period_end: &str,
        version: i64,
        body: &SummaryBody,
        edited: bool,
        generated_at: Option<&str>,
    ) -> Result<SummaryView, AppError> {
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        let id = summary_row_id(kind, period_start, version);
        let version_id = new_uuid(&tx)?;
        let seq = next_seq(&tx)?;
        let device = meta_get(&tx, "deviceId")?;
        let now = now_iso();
        let base: Option<String> = tx
            .query_row(
                "SELECT version_id FROM summaries
                 WHERE kind = ?1 AND period_start = ?2 AND version = ?3",
                params![kind, period_start, version - 1],
                |row| row.get(0),
            )
            .optional()?;
        let body_json =
            serde_json::to_string(body).map_err(|e| AppError::new("IO_ERROR", e.to_string()))?;
        tx.execute(
            "INSERT INTO summaries (
               id, kind, period_start, period_end, version, body, edited, generated_at,
               created_at, version_id, base_version_id, updated_at, origin_device, seq
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?9, ?12, ?13)",
            params![
                &id,
                kind,
                period_start,
                period_end,
                version,
                &body_json,
                edited as i64,
                generated_at,
                &now,
                &version_id,
                base,
                &device,
                seq
            ],
        )?;
        tx.commit()?;
        Ok(SummaryView {
            id,
            kind: kind.to_string(),
            period_start: period_start.to_string(),
            period_end: period_end.to_string(),
            version,
            edited,
            generated_at: generated_at.map(str::to_string),
            body: body.clone(),
        })
    }

    /// 未编辑版重新生成：更新同版 body 与 generated_at，不新建版本。
    pub fn regenerate_summary(
        &self,
        id: &str,
        body: &SummaryBody,
        generated_at: &str,
    ) -> Result<SummaryView, AppError> {
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        let existing: Option<(String, String, String, i64, String)> = tx
            .query_row(
                "SELECT kind, period_start, period_end, version, version_id
                 FROM summaries WHERE id = ?1 AND deleted_at IS NULL",
                [id],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                    ))
                },
            )
            .optional()?;
        let (kind, period_start, period_end, version, old_version) =
            existing.ok_or_else(|| AppError::validation("摘要不存在"))?;
        let version_id = new_uuid(&tx)?;
        let seq = next_seq(&tx)?;
        let device = meta_get(&tx, "deviceId")?;
        let now = now_iso();
        let body_json =
            serde_json::to_string(body).map_err(|e| AppError::new("IO_ERROR", e.to_string()))?;
        tx.execute(
            "UPDATE summaries
             SET body = ?1, edited = 0, generated_at = ?2,
                 version_id = ?3, base_version_id = ?4, updated_at = ?5,
                 origin_device = ?6, seq = ?7
             WHERE id = ?8",
            params![
                &body_json,
                generated_at,
                &version_id,
                &old_version,
                &now,
                &device,
                seq,
                id
            ],
        )?;
        tx.commit()?;
        Ok(SummaryView {
            id: id.to_string(),
            kind,
            period_start,
            period_end,
            version,
            edited: false,
            generated_at: Some(generated_at.to_string()),
            body: body.clone(),
        })
    }

    /// 手动编辑：置 edited=1，basis 置空（编辑后的句子不再保证 AI 出处）。
    pub fn update_summary(&self, id: &str, body: &SummaryBody) -> Result<SummaryView, AppError> {
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        let existing: Option<(String, String, String, i64, String, Option<String>)> = tx
            .query_row(
                "SELECT kind, period_start, period_end, version, version_id, generated_at
                 FROM summaries WHERE id = ?1 AND deleted_at IS NULL",
                [id],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                    ))
                },
            )
            .optional()?;
        let (kind, period_start, period_end, version, old_version, generated_at) =
            existing.ok_or_else(|| AppError::validation("摘要不存在"))?;
        let version_id = new_uuid(&tx)?;
        let seq = next_seq(&tx)?;
        let device = meta_get(&tx, "deviceId")?;
        let now = now_iso();
        let body_json =
            serde_json::to_string(body).map_err(|e| AppError::new("IO_ERROR", e.to_string()))?;
        tx.execute(
            "UPDATE summaries
             SET body = ?1, edited = 1,
                 version_id = ?2, base_version_id = ?3, updated_at = ?4,
                 origin_device = ?5, seq = ?6
             WHERE id = ?7",
            params![
                &body_json,
                &version_id,
                &old_version,
                &now,
                &device,
                seq,
                id
            ],
        )?;
        tx.commit()?;
        Ok(SummaryView {
            id: id.to_string(),
            kind,
            period_start,
            period_end,
            version,
            edited: true,
            generated_at,
            body: body.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{SummaryBody, ThreadNote};
    use crate::db::Db;

    fn body(did: &[&str]) -> SummaryBody {
        SummaryBody {
            did: did.iter().map(|s| s.to_string()).collect(),
            thread_notes: vec![ThreadNote {
                id: "th_1".to_string(),
                note: "推进 3 次".to_string(),
            }],
            basis: vec![],
        }
    }

    #[test]
    fn generate_updates_unedited_but_appends_after_edit() {
        let db = Db::open_in_memory().unwrap();
        let first = db
            .insert_summary(
                "week",
                "2026-12-07",
                "2026-12-13",
                1,
                &body(&["一"]),
                false,
                Some("t1"),
            )
            .unwrap();
        assert_eq!(first.version, 1);
        assert!(!first.edited);

        let regen = db
            .regenerate_summary(&first.id, &body(&["二"]), "t2")
            .unwrap();
        assert_eq!(regen.version, 1);
        assert_eq!(regen.body.did, vec!["二"]);
        assert_eq!(
            db.current_summary("week", "2026-12-07")
                .unwrap()
                .unwrap()
                .version,
            1
        );

        let edited = db.update_summary(&first.id, &body(&["手改"])).unwrap();
        assert!(edited.edited);
        assert!(edited.body.basis.is_empty());

        let appended = db
            .insert_summary(
                "week",
                "2026-12-07",
                "2026-12-13",
                2,
                &body(&["三"]),
                false,
                Some("t3"),
            )
            .unwrap();
        assert_eq!(appended.version, 2);
        let current = db.current_summary("week", "2026-12-07").unwrap().unwrap();
        assert_eq!(current.version, 2);
        assert_eq!(db.next_summary_version("week", "2026-12-07").unwrap(), 3);

        let list = db.list_summaries("week", 10).unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].version, 2);
    }

    #[test]
    fn manual_summary_is_edited_without_generated_at() {
        let db = Db::open_in_memory().unwrap();
        let version = db.next_summary_version("week", "2026-12-07").unwrap();
        let manual = db
            .insert_summary(
                "week",
                "2026-12-07",
                "2026-12-13",
                version,
                &body(&["手动"]),
                true,
                None,
            )
            .unwrap();
        assert!(manual.edited);
        assert_eq!(manual.generated_at, None);
        assert_eq!(manual.version, 1);
    }

    #[test]
    fn update_and_regenerate_reject_missing_id() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(
            db.update_summary("nope", &body(&["x"])).unwrap_err().code,
            "VALIDATION_FAILED"
        );
        assert_eq!(
            db.regenerate_summary("nope", &body(&["x"]), "t")
                .unwrap_err()
                .code,
            "VALIDATION_FAILED"
        );
    }
}
