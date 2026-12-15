use serde::{Deserialize, Serialize};

use super::{AppError, Db, meta_delete, meta_get_optional, meta_set};
use crate::domain::sticky_layout::{DEFAULT_LEFT_OFFSET, DEFAULT_TOP_OFFSET, Edge};

/// 2b 只落地主题；其余设置字段随设置页轮次扩展。
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub theme: Option<String>,
}

impl Db {
    pub fn get_settings(&self) -> Result<Settings, AppError> {
        let conn = self.lock()?;
        Ok(Settings {
            theme: meta_get_optional(&conn, "theme")?,
        })
    }

    pub fn set_settings(&self, settings: Settings) -> Result<Settings, AppError> {
        if let Some(theme) = &settings.theme
            && theme != "system"
            && theme != "light"
            && theme != "dark"
        {
            return Err(AppError::validation("主题只能是 system、light 或 dark"));
        }

        let conn = self.lock()?;
        match &settings.theme {
            Some(theme) => meta_set(&conn, "theme", theme)?,
            None => meta_delete(&conn, "theme")?,
        }
        Ok(settings)
    }

    pub fn sticky_note_enabled(&self) -> Result<bool, AppError> {
        let conn = self.lock()?;
        Ok(meta_get_optional(&conn, "stickyNote")?.as_deref() == Some("1"))
    }

    pub fn set_sticky_note_enabled(&self, enabled: bool) -> Result<(), AppError> {
        let conn = self.lock()?;
        meta_set(&conn, "stickyNote", if enabled { "1" } else { "0" })
    }

    pub fn sticky_note_top(&self) -> Result<f64, AppError> {
        let conn = self.lock()?;
        let raw = meta_get_optional(&conn, "stickyTop")?;
        Ok(raw
            .and_then(|value| value.parse::<f64>().ok())
            .filter(|value| value.is_finite())
            .unwrap_or(DEFAULT_TOP_OFFSET))
    }

    pub fn set_sticky_note_top(&self, top: f64) -> Result<(), AppError> {
        let conn = self.lock()?;
        meta_set(&conn, "stickyTop", &format!("{top:.0}"))
    }

    pub fn sticky_note_edge(&self) -> Result<Edge, AppError> {
        let conn = self.lock()?;
        Ok(meta_get_optional(&conn, "stickyEdge")?
            .and_then(|value| Edge::from_str(&value))
            .unwrap_or(Edge::Right))
    }

    pub fn set_sticky_note_edge(&self, edge: Edge) -> Result<(), AppError> {
        let conn = self.lock()?;
        meta_set(&conn, "stickyEdge", edge.as_str())
    }

    pub fn sticky_note_left(&self) -> Result<f64, AppError> {
        let conn = self.lock()?;
        let raw = meta_get_optional(&conn, "stickyLeft")?;
        Ok(raw
            .and_then(|value| value.parse::<f64>().ok())
            .filter(|value| value.is_finite())
            .unwrap_or(DEFAULT_LEFT_OFFSET))
    }

    pub fn set_sticky_note_left(&self, left: f64) -> Result<(), AppError> {
        let conn = self.lock()?;
        meta_set(&conn, "stickyLeft", &format!("{left:.0}"))
    }

    pub fn close_action(&self) -> Result<String, AppError> {
        let conn = self.lock()?;
        Ok(meta_get_optional(&conn, "closeAction")?
            .filter(|value| value == "tray" || value == "exit")
            .unwrap_or_else(|| "tray".to_string()))
    }

    pub fn set_close_action(&self, action: &str) -> Result<String, AppError> {
        if action != "tray" && action != "exit" {
            return Err(AppError::validation("关闭行为只能是 tray 或 exit"));
        }
        let conn = self.lock()?;
        meta_set(&conn, "closeAction", action)?;
        Ok(action.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::Settings;
    use crate::db::Db;
    use crate::domain::sticky_layout::Edge;

    #[test]
    fn settings_start_empty_and_round_trip() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(db.get_settings().unwrap().theme, None);

        db.set_settings(Settings {
            theme: Some("dark".to_string()),
        })
        .unwrap();
        assert_eq!(db.get_settings().unwrap().theme.as_deref(), Some("dark"));

        db.set_settings(Settings {
            theme: Some("system".to_string()),
        })
        .unwrap();
        assert_eq!(db.get_settings().unwrap().theme.as_deref(), Some("system"));

        db.set_settings(Settings { theme: None }).unwrap();
        assert_eq!(db.get_settings().unwrap().theme, None);
    }

    #[test]
    fn invalid_theme_is_rejected() {
        let db = Db::open_in_memory().unwrap();
        let error = db
            .set_settings(Settings {
                theme: Some("sepia".to_string()),
            })
            .unwrap_err();
        assert_eq!(error.code, "VALIDATION_FAILED");
    }

    #[test]
    fn close_action_defaults_to_tray_and_validates() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(db.close_action().unwrap(), "tray");
        assert_eq!(db.set_close_action("exit").unwrap(), "exit");
        assert_eq!(db.close_action().unwrap(), "exit");
        let error = db.set_close_action("minimize").unwrap_err();
        assert_eq!(error.code, "VALIDATION_FAILED");
    }

    #[test]
    fn sticky_note_settings_round_trip() {
        let db = Db::open_in_memory().unwrap();
        assert!(!db.sticky_note_enabled().unwrap());
        assert_eq!(db.sticky_note_top().unwrap(), 96.0);
        assert_eq!(db.sticky_note_left().unwrap(), 96.0);
        assert_eq!(db.sticky_note_edge().unwrap(), Edge::Right);

        db.set_sticky_note_enabled(true).unwrap();
        db.set_sticky_note_top(240.0).unwrap();
        db.set_sticky_note_left(320.0).unwrap();
        db.set_sticky_note_edge(Edge::Top).unwrap();
        assert!(db.sticky_note_enabled().unwrap());
        assert_eq!(db.sticky_note_top().unwrap(), 240.0);
        assert_eq!(db.sticky_note_left().unwrap(), 320.0);
        assert_eq!(db.sticky_note_edge().unwrap(), Edge::Top);

        db.set_sticky_note_enabled(false).unwrap();
        assert!(!db.sticky_note_enabled().unwrap());
    }
}
