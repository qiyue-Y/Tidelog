use serde::{Deserialize, Serialize};

use super::{AppError, Db, meta_delete, meta_get_optional, meta_set};
use crate::domain::sticky_layout::{DEFAULT_LEFT_OFFSET, DEFAULT_TOP_OFFSET, Edge};

fn normalize_base_url(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    if !(trimmed.starts_with("http://") || trimmed.starts_with("https://"))
        || trimmed.contains(char::is_whitespace)
    {
        return Err(AppError::validation("AI 地址必须是 http 或 https URL"));
    }
    Ok(trimmed.trim_end_matches('/').to_string())
}

fn normalize_model(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    if trimmed.chars().count() > 80 {
        return Err(AppError::validation("模型名不能超过 80 字符"));
    }
    Ok(trimmed.to_string())
}

fn normalize_device_name(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    let len = trimmed.chars().count();
    if !(1..=40).contains(&len) {
        return Err(AppError::validation("设备名需为 1..=40 个字符"));
    }
    Ok(trimmed.to_string())
}

const DEFAULT_DEVICE_NAME: &str = "我的电脑";

/// 主题 + AI 地址/模型 + 设备名；密钥不在其中（走本机加密文件，见 secrets.rs）。
/// AI 字段与设备名为 None 表示「本次不改动」，避免只保存主题时清掉已有配置。
#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub theme: Option<String>,
    #[serde(default)]
    pub ai_base_url: Option<String>,
    #[serde(default)]
    pub ai_model: Option<String>,
    #[serde(default)]
    pub device_name: Option<String>,
}

impl Db {
    pub fn get_settings(&self) -> Result<Settings, AppError> {
        let conn = self.lock()?;
        Ok(Settings {
            theme: meta_get_optional(&conn, "theme")?,
            ai_base_url: Some(meta_get_optional(&conn, "aiBaseUrl")?.unwrap_or_default()),
            ai_model: Some(meta_get_optional(&conn, "aiModel")?.unwrap_or_default()),
            device_name: Some(
                meta_get_optional(&conn, "deviceName")?
                    .unwrap_or_else(|| DEFAULT_DEVICE_NAME.to_string()),
            ),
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

        let base = settings
            .ai_base_url
            .as_deref()
            .map(normalize_base_url)
            .transpose()?;
        let model = settings
            .ai_model
            .as_deref()
            .map(normalize_model)
            .transpose()?;
        let device_name = settings
            .device_name
            .as_deref()
            .map(normalize_device_name)
            .transpose()?;

        let conn = self.lock()?;
        match &settings.theme {
            Some(theme) => meta_set(&conn, "theme", theme)?,
            None => meta_delete(&conn, "theme")?,
        }
        if let Some(base) = &base {
            meta_set(&conn, "aiBaseUrl", base)?;
        }
        if let Some(model) = &model {
            meta_set(&conn, "aiModel", model)?;
        }
        if let Some(device_name) = &device_name {
            meta_set(&conn, "deviceName", device_name)?;
        }
        Ok(Settings {
            theme: settings.theme,
            ai_base_url: base,
            ai_model: model,
            device_name: Some(device_name.unwrap_or_else(|| {
                meta_get_optional(&conn, "deviceName")
                    .ok()
                    .flatten()
                    .unwrap_or_else(|| DEFAULT_DEVICE_NAME.to_string())
            })),
        })
    }

    pub fn device_name(&self) -> Result<String, AppError> {
        let conn = self.lock()?;
        Ok(meta_get_optional(&conn, "deviceName")?
            .unwrap_or_else(|| DEFAULT_DEVICE_NAME.to_string()))
    }

    pub fn ai_config(&self) -> Result<(String, String), AppError> {
        let conn = self.lock()?;
        Ok((
            meta_get_optional(&conn, "aiBaseUrl")?.unwrap_or_default(),
            meta_get_optional(&conn, "aiModel")?.unwrap_or_default(),
        ))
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
        let initial = db.get_settings().unwrap();
        assert_eq!(initial.theme, None);
        assert_eq!(initial.ai_base_url.as_deref(), Some(""));
        assert_eq!(initial.ai_model.as_deref(), Some(""));

        db.set_settings(Settings {
            theme: Some("dark".to_string()),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(db.get_settings().unwrap().theme.as_deref(), Some("dark"));

        db.set_settings(Settings {
            theme: Some("system".to_string()),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(db.get_settings().unwrap().theme.as_deref(), Some("system"));

        db.set_settings(Settings {
            theme: None,
            ..Default::default()
        })
        .unwrap();
        assert_eq!(db.get_settings().unwrap().theme, None);
    }

    #[test]
    fn invalid_theme_is_rejected() {
        let db = Db::open_in_memory().unwrap();
        let error = db
            .set_settings(Settings {
                theme: Some("sepia".to_string()),
                ..Default::default()
            })
            .unwrap_err();
        assert_eq!(error.code, "VALIDATION_FAILED");
    }

    #[test]
    fn ai_config_round_trip_and_validation() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(db.ai_config().unwrap(), (String::new(), String::new()));

        let saved = db
            .set_settings(Settings {
                ai_base_url: Some(" https://api.example.com/v1/ ".to_string()),
                ai_model: Some(" deepseek-chat ".to_string()),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(
            saved.ai_base_url.as_deref(),
            Some("https://api.example.com/v1")
        );
        assert_eq!(saved.ai_model.as_deref(), Some("deepseek-chat"));
        assert_eq!(
            db.ai_config().unwrap(),
            (
                "https://api.example.com/v1".to_string(),
                "deepseek-chat".to_string()
            )
        );

        for bad in ["ftp://x", "not a url", "http://a b"] {
            let error = db
                .set_settings(Settings {
                    ai_base_url: Some(bad.to_string()),
                    ..Default::default()
                })
                .unwrap_err();
            assert_eq!(error.code, "VALIDATION_FAILED", "{bad}");
        }
        let error = db
            .set_settings(Settings {
                ai_model: Some("x".repeat(81)),
                ..Default::default()
            })
            .unwrap_err();
        assert_eq!(error.code, "VALIDATION_FAILED");

        // 只改主题不应清掉 AI 配置
        db.set_settings(Settings {
            theme: Some("light".to_string()),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(
            db.ai_config().unwrap(),
            (
                "https://api.example.com/v1".to_string(),
                "deepseek-chat".to_string()
            )
        );

        db.set_settings(Settings {
            ai_base_url: Some(String::new()),
            ai_model: Some(String::new()),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(db.ai_config().unwrap(), (String::new(), String::new()));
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
