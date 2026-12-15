use chrono::{Duration, Local, NaiveDate};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use super::{AppError, Db, meta_get, meta_get_optional, meta_set, new_uuid, next_seq, now_iso};
use crate::domain::logical_date::logical_date;

const MAX_TEXT_CHARS: usize = 140;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanItemView {
    pub id: String,
    pub date: String,
    pub text: String,
    pub done: bool,
    pub carried: bool,
    pub position: i64,
}

impl Db {
    pub fn get_plan(&self, date: &str) -> Result<Vec<PlanItemView>, AppError> {
        let today = self.logical_today()?;
        self.get_plan_with_today(date, &today)
    }

    pub(crate) fn get_plan_with_today(
        &self,
        date: &str,
        today: &str,
    ) -> Result<Vec<PlanItemView>, AppError> {
        let date = parse_date(date)?;
        let today = parse_date(today)?;
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        ensure_day(&tx, &date, &today)?;
        let items = items_for(&tx, &date)?;
        tx.commit()?;
        Ok(items)
    }

    pub fn add_plan_item(&self, date: &str, text: &str) -> Result<PlanItemView, AppError> {
        let today = self.logical_today()?;
        self.add_plan_item_with_today(date, text, &today)
    }

    pub(crate) fn add_plan_item_with_today(
        &self,
        date: &str,
        text: &str,
        today: &str,
    ) -> Result<PlanItemView, AppError> {
        let date = parse_date(date)?;
        let today = parse_date(today)?;
        let text = text.trim();
        let chars = text.chars().count();
        if chars == 0 {
            return Err(AppError::validation("计划内容不能为空"));
        }
        if chars > MAX_TEXT_CHARS {
            return Err(AppError::validation(format!(
                "计划内容最多 {MAX_TEXT_CHARS} 个字符"
            )));
        }

        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        ensure_day(&tx, &date, &today)?;

        let position: i64 = tx.query_row(
            "SELECT COALESCE(MAX(position) + 1, 0) FROM plan_items WHERE log_date = ?1",
            [&date],
            |row| row.get(0),
        )?;
        let id = new_uuid(&tx)?;
        let now = now_iso();
        let device = meta_get(&tx, "deviceId")?;
        let version = new_uuid(&tx)?;
        let seq = next_seq(&tx)?;
        tx.execute(
            "INSERT INTO plan_items (
               id, log_date, text, done, carried, position, done_at,
               created_at, version_id, base_version_id, updated_at, origin_device, seq
             ) VALUES (?1, ?2, ?3, 0, 0, ?4, NULL, ?5, ?6, NULL, ?5, ?7, ?8)",
            params![&id, &date, text, position, &now, &version, &device, seq],
        )?;
        let item = item_by_id(&tx, &id)?;
        tx.commit()?;
        Ok(item)
    }

    pub fn set_plan_item_done(&self, id: &str, done: bool) -> Result<PlanItemView, AppError> {
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        let base_version = active_version(&tx, id)?;
        let now = now_iso();
        let version = new_uuid(&tx)?;
        let seq = next_seq(&tx)?;
        let device = meta_get(&tx, "deviceId")?;
        let done_int: i64 = if done { 1 } else { 0 };
        tx.execute(
            "UPDATE plan_items
             SET done = ?1, done_at = ?2, version_id = ?3, base_version_id = ?4,
                 updated_at = ?5, origin_device = ?6, seq = ?7
             WHERE id = ?8 AND deleted_at IS NULL",
            params![
                done_int,
                if done { Some(&now) } else { None },
                &version,
                &base_version,
                &now,
                &device,
                seq,
                id
            ],
        )?;
        let item = item_by_id(&tx, id)?;
        tx.commit()?;
        Ok(item)
    }

    pub fn delete_plan_item(&self, id: &str) -> Result<(), AppError> {
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        let row: Option<(String, Option<String>)> = tx
            .query_row(
                "SELECT version_id, deleted_at FROM plan_items WHERE id = ?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let Some((base_version, deleted_at)) = row else {
            return Ok(());
        };
        if deleted_at.is_some() {
            return Ok(());
        }
        let now = now_iso();
        let version = new_uuid(&tx)?;
        let seq = next_seq(&tx)?;
        let device = meta_get(&tx, "deviceId")?;
        tx.execute(
            "UPDATE plan_items
             SET deleted_at = ?1, version_id = ?2, base_version_id = ?3,
                 updated_at = ?1, origin_device = ?4, seq = ?5
             WHERE id = ?6 AND deleted_at IS NULL",
            params![&now, &version, &base_version, &device, seq, id],
        )?;
        tx.commit()?;
        Ok(())
    }

    fn logical_today(&self) -> Result<String, AppError> {
        let boundary = self.boundary_hour()?;
        Ok(logical_date(Local::now().naive_local(), boundary)
            .format("%Y-%m-%d")
            .to_string())
    }
}

fn ensure_day(conn: &Connection, date: &str, today: &str) -> Result<(), AppError> {
    let seeded: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM plan_days WHERE log_date = ?1",
            [date],
            |row| row.get(0),
        )
        .optional()?;
    if seeded.is_some() {
        if date == today {
            meta_set(conn, "lastPlanDay", date)?;
        }
        return Ok(());
    }

    let mut migrated = false;
    let legacy: Option<String> = conn
        .query_row(
            "SELECT plan FROM entries WHERE log_date = ?1 AND deleted_at IS NULL",
            [date],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(plan) = legacy
        && !plan.trim().is_empty()
    {
        let device = meta_get(conn, "deviceId")?;
        let now = now_iso();
        let mut position = 0_i64;
        for line in plan.lines() {
            let text = line.trim();
            if text.is_empty() {
                continue;
            }
            insert_item(conn, date, text, true, position, &now, &device)?;
            position += 1;
            migrated = true;
        }
    }

    let mut source_date: Option<String> = None;
    if !migrated && date == today {
        let today_date = parse_date_to_naive(today)?;
        let previous = previous_date(date)?;
        let last_plan_day = meta_get_optional(conn, "lastPlanDay")?
            .and_then(|value| NaiveDate::parse_from_str(&value, "%Y-%m-%d").ok())
            .filter(|value| *value < today_date)
            .map(|value| value.format("%Y-%m-%d").to_string())
            .unwrap_or(previous);
        let texts: Vec<(String, i64)> = {
            let mut stmt = conn.prepare(
                "SELECT text, position FROM plan_items
                 WHERE log_date = ?1 AND done = 0 AND deleted_at IS NULL
                 ORDER BY position ASC",
            )?;
            let rows = stmt.query_map([&last_plan_day], |row| Ok((row.get(0)?, row.get(1)?)))?;
            let mut collected = Vec::new();
            for row in rows {
                collected.push(row?);
            }
            collected
        };
        if !texts.is_empty() {
            let device = meta_get(conn, "deviceId")?;
            let now = now_iso();
            for (text, position) in &texts {
                insert_item(conn, date, text, true, *position, &now, &device)?;
            }
            source_date = Some(last_plan_day);
        }
    }

    conn.execute(
        "INSERT OR IGNORE INTO plan_days (log_date, seeded_at, source_date) VALUES (?1, ?2, ?3)",
        params![date, now_iso(), source_date],
    )?;
    if date == today {
        meta_set(conn, "lastPlanDay", date)?;
    }
    Ok(())
}

fn insert_item(
    conn: &Connection,
    date: &str,
    text: &str,
    carried: bool,
    position: i64,
    now: &str,
    device: &str,
) -> Result<(), AppError> {
    let id = new_uuid(conn)?;
    let version = new_uuid(conn)?;
    let seq = next_seq(conn)?;
    let carried_int: i64 = if carried { 1 } else { 0 };
    conn.execute(
        "INSERT INTO plan_items (
           id, log_date, text, done, carried, position, done_at,
           created_at, version_id, base_version_id, updated_at, origin_device, seq
         ) VALUES (?1, ?2, ?3, 0, ?4, ?5, NULL, ?6, ?7, NULL, ?6, ?8, ?9)",
        params![
            &id,
            date,
            text,
            carried_int,
            position,
            now,
            &version,
            device,
            seq
        ],
    )?;
    Ok(())
}

fn active_version(conn: &Connection, id: &str) -> Result<String, AppError> {
    conn.query_row(
        "SELECT version_id FROM plan_items WHERE id = ?1 AND deleted_at IS NULL",
        [id],
        |row| row.get(0),
    )
    .optional()?
    .ok_or_else(|| AppError::validation("计划条目不存在"))
}

fn item_by_id(conn: &Connection, id: &str) -> Result<PlanItemView, AppError> {
    conn.query_row(
        "SELECT id, log_date, text, done, carried, position
         FROM plan_items WHERE id = ?1 AND deleted_at IS NULL",
        [id],
        plan_item_from_row,
    )
    .optional()?
    .ok_or_else(|| AppError::validation("计划条目不存在"))
}

fn items_for(conn: &Connection, date: &str) -> Result<Vec<PlanItemView>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, log_date, text, done, carried, position
         FROM plan_items
         WHERE log_date = ?1 AND deleted_at IS NULL
         ORDER BY position ASC, created_at ASC",
    )?;
    let rows = stmt.query_map([date], plan_item_from_row)?;
    let mut items = Vec::new();
    for row in rows {
        items.push(row?);
    }
    Ok(items)
}

fn plan_item_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<PlanItemView> {
    Ok(PlanItemView {
        id: row.get(0)?,
        date: row.get(1)?,
        text: row.get(2)?,
        done: row.get::<_, i64>(3)? != 0,
        carried: row.get::<_, i64>(4)? != 0,
        position: row.get(5)?,
    })
}

fn parse_date(raw: &str) -> Result<String, AppError> {
    parse_date_to_naive(raw).map(|date| date.format("%Y-%m-%d").to_string())
}

fn parse_date_to_naive(raw: &str) -> Result<NaiveDate, AppError> {
    NaiveDate::parse_from_str(raw, "%Y-%m-%d")
        .map_err(|_| AppError::validation("日期格式必须是 YYYY-MM-DD"))
}

fn previous_date(date: &str) -> Result<String, AppError> {
    let parsed = NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .map_err(|_| AppError::validation("日期格式必须是 YYYY-MM-DD"))?;
    Ok((parsed - Duration::days(1)).format("%Y-%m-%d").to_string())
}

#[cfg(test)]
mod tests {
    use super::Db;

    const YESTERDAY: &str = "2026-11-27";
    const TODAY: &str = "2026-11-28";

    fn db_with_yesterday_items() -> Db {
        let db = Db::open_in_memory().unwrap();
        db.add_plan_item_with_today(YESTERDAY, "写周报", YESTERDAY)
            .unwrap();
        db.add_plan_item_with_today(YESTERDAY, "读论文", YESTERDAY)
            .unwrap();
        db
    }

    #[test]
    fn add_toggle_delete_roundtrip() {
        let db = Db::open_in_memory().unwrap();
        let first = db
            .add_plan_item_with_today(TODAY, "  写周报  ", TODAY)
            .unwrap();
        assert_eq!(first.text, "写周报");
        assert!(!first.carried);
        assert!(!first.done);
        assert_eq!(first.position, 0);

        let second = db.add_plan_item_with_today(TODAY, "读论文", TODAY).unwrap();
        assert_eq!(second.position, 1);

        let toggled = db.set_plan_item_done(&first.id, true).unwrap();
        assert!(toggled.done);

        let items = db.get_plan_with_today(TODAY, TODAY).unwrap();
        assert_eq!(items.len(), 2);
        assert!(items[0].done);
        assert!(!items[1].done);

        db.delete_plan_item(&second.id).unwrap();
        let items = db.get_plan_with_today(TODAY, TODAY).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, first.id);
    }

    #[test]
    fn delete_is_idempotent() {
        let db = Db::open_in_memory().unwrap();
        let item = db
            .add_plan_item_with_today(TODAY, "一次性任务", TODAY)
            .unwrap();
        db.delete_plan_item(&item.id).unwrap();
        db.delete_plan_item(&item.id).unwrap();
        assert!(db.get_plan_with_today(TODAY, TODAY).unwrap().is_empty());
    }

    #[test]
    fn seeds_only_unfinished_from_yesterday_once() {
        let db = db_with_yesterday_items();
        let yesterday_items = db.get_plan_with_today(YESTERDAY, YESTERDAY).unwrap();
        db.set_plan_item_done(&yesterday_items[0].id, true).unwrap();

        let today_items = db.get_plan_with_today(TODAY, TODAY).unwrap();
        assert_eq!(today_items.len(), 1);
        assert_eq!(today_items[0].text, "读论文");
        assert!(today_items[0].carried);
        assert!(!today_items[0].done);

        let again = db.get_plan_with_today(TODAY, TODAY).unwrap();
        assert_eq!(again.len(), 1);
    }

    #[test]
    fn deleted_items_are_not_carried() {
        let db = db_with_yesterday_items();
        let yesterday_items = db.get_plan_with_today(YESTERDAY, YESTERDAY).unwrap();
        db.delete_plan_item(&yesterday_items[0].id).unwrap();
        db.delete_plan_item(&yesterday_items[1].id).unwrap();

        assert!(db.get_plan_with_today(TODAY, TODAY).unwrap().is_empty());
    }

    #[test]
    fn no_reseed_after_deleting_all_inherited() {
        let db = db_with_yesterday_items();
        let today_items = db.get_plan_with_today(TODAY, TODAY).unwrap();
        assert_eq!(today_items.len(), 2);
        for item in &today_items {
            db.delete_plan_item(&item.id).unwrap();
        }
        assert!(db.get_plan_with_today(TODAY, TODAY).unwrap().is_empty());
    }

    #[test]
    fn past_dates_do_not_inherit() {
        let db = db_with_yesterday_items();
        let two_days_ago = "2026-11-26";
        let items = db.get_plan_with_today(two_days_ago, TODAY).unwrap();
        assert!(items.is_empty());
    }

    #[test]
    fn skips_unrecorded_days_and_carries_last_plan() {
        let db = Db::open_in_memory().unwrap();
        let day1 = "2026-11-30";
        let day3 = "2026-12-02";
        db.add_plan_item_with_today(day1, "写周报", day1).unwrap();

        let items = db.get_plan_with_today(day3, day3).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].text, "写周报");
        assert!(items[0].carried);

        let source: Option<String> = {
            let conn = db.lock().unwrap();
            conn.query_row(
                "SELECT source_date FROM plan_days WHERE log_date = ?1",
                [day3],
                |row| row.get(0),
            )
            .unwrap()
        };
        assert_eq!(source.as_deref(), Some(day1));
    }

    #[test]
    fn opened_empty_day_stops_carry() {
        let db = Db::open_in_memory().unwrap();
        let day1 = "2026-11-30";
        let day2 = "2026-12-01";
        let day3 = "2026-12-02";
        db.add_plan_item_with_today(day1, "写周报", day1).unwrap();

        let day2_items = db.get_plan_with_today(day2, day2).unwrap();
        assert_eq!(day2_items.len(), 1);
        db.delete_plan_item(&day2_items[0].id).unwrap();

        let day3_items = db.get_plan_with_today(day3, day3).unwrap();
        assert!(day3_items.is_empty());
    }

    #[test]
    fn past_date_does_not_update_last_plan_day() {
        let db = Db::open_in_memory().unwrap();
        let day1 = "2026-11-30";
        db.add_plan_item_with_today(day1, "写周报", day1).unwrap();

        db.get_plan_with_today("2026-11-29", "2026-12-01").unwrap();
        let last: String = {
            let conn = db.lock().unwrap();
            conn.query_row(
                "SELECT value FROM meta WHERE key = 'lastPlanDay'",
                [],
                |row| row.get(0),
            )
            .unwrap()
        };
        assert_eq!(last, day1);
    }

    #[test]
    fn legacy_plan_text_is_migrated_once() {
        let db = Db::open_in_memory().unwrap();
        db.save_entry(TODAY, "正文", Some(3), "写报告\n\n  读论文  ", false)
            .unwrap();

        let items = db.get_plan_with_today(TODAY, TODAY).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].text, "写报告");
        assert_eq!(items[1].text, "读论文");
        assert!(items.iter().all(|item| item.carried));

        let again = db.get_plan_with_today(TODAY, TODAY).unwrap();
        assert_eq!(again.len(), 2);

        let plan_text: String = {
            let conn = db.lock().unwrap();
            conn.query_row(
                "SELECT plan FROM entries WHERE log_date = ?1",
                [TODAY],
                |row| row.get(0),
            )
            .unwrap()
        };
        assert_eq!(plan_text, "写报告\n\n  读论文  ");
    }

    #[test]
    fn legacy_text_disables_same_day_inheritance() {
        let db = db_with_yesterday_items();
        db.save_entry(TODAY, "", None, "本地安排", false).unwrap();

        let items = db.get_plan_with_today(TODAY, TODAY).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].text, "本地安排");
        assert!(items[0].carried);
    }

    #[test]
    fn validation_rejects_bad_input() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(
            db.add_plan_item_with_today(TODAY, "   ", TODAY)
                .unwrap_err()
                .code,
            "VALIDATION_FAILED"
        );
        let long = "字".repeat(141);
        assert_eq!(
            db.add_plan_item_with_today(TODAY, &long, TODAY)
                .unwrap_err()
                .code,
            "VALIDATION_FAILED"
        );
        assert_eq!(
            db.add_plan_item_with_today("2026-02-30", "x", TODAY)
                .unwrap_err()
                .code,
            "VALIDATION_FAILED"
        );
        assert_eq!(
            db.set_plan_item_done("missing", true).unwrap_err().code,
            "VALIDATION_FAILED"
        );
    }
}
