use serde::{Deserialize, Serialize};

use super::{AppError, Db, meta_delete, meta_get_optional, meta_set};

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
            && theme != "light"
            && theme != "dark"
        {
            return Err(AppError::validation("主题只能是 light 或 dark"));
        }

        let conn = self.lock()?;
        match &settings.theme {
            Some(theme) => meta_set(&conn, "theme", theme)?,
            None => meta_delete(&conn, "theme")?,
        }
        Ok(settings)
    }
}

#[cfg(test)]
mod tests {
    use super::Settings;
    use crate::db::Db;

    #[test]
    fn settings_start_empty_and_round_trip() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(db.get_settings().unwrap().theme, None);

        db.set_settings(Settings {
            theme: Some("dark".to_string()),
        })
        .unwrap();
        assert_eq!(db.get_settings().unwrap().theme.as_deref(), Some("dark"));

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
}
