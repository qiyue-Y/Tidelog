#![cfg_attr(not(mobile), allow(dead_code))]

use serde::{Deserialize, Serialize};

use crate::db::AppError;

const GITHUB_RELEASE_PREFIX: &str = "https://github.com/qiyue-Y/Tidelog/releases/";
pub const MAX_UPDATE_MANIFEST_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AndroidUpdateManifest {
    pub version_name: String,
    pub version_code: u64,
    pub notes: String,
    pub pub_date: String,
    pub apk_url: String,
    pub sha256: String,
    pub size: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawAndroidUpdateManifest {
    version_name: String,
    version_code: u64,
    notes: String,
    pub_date: String,
    apk_url: String,
    sha256: String,
    size: u64,
}

fn invalid(message: &str) -> AppError {
    AppError::new("UPDATE_FAILED", message)
}

fn valid_version_name(value: &str) -> bool {
    let parts: Vec<&str> = value.split('.').collect();
    if parts.len() != 3 {
        return false;
    }
    parts.iter().all(|part| {
        !part.is_empty()
            && part.bytes().all(|byte| byte.is_ascii_digit())
            && (*part == "0" || !part.starts_with('0'))
            && part.parse::<u64>().is_ok()
    })
}

pub fn parse_android_manifest(bytes: &[u8]) -> Result<AndroidUpdateManifest, AppError> {
    if bytes.is_empty() || bytes.len() > MAX_UPDATE_MANIFEST_BYTES {
        return Err(invalid("更新清单格式无效"));
    }
    let raw: RawAndroidUpdateManifest =
        serde_json::from_slice(bytes).map_err(|_| invalid("更新清单格式无效"))?;
    let version_name = raw.version_name.trim().to_string();
    if !valid_version_name(&version_name) {
        return Err(invalid("更新清单版本号无效"));
    }
    if raw.version_code == 0 {
        return Err(invalid("更新清单版本代码无效"));
    }
    let apk_url = raw.apk_url.trim().to_string();
    if !apk_url.starts_with(GITHUB_RELEASE_PREFIX)
        || !apk_url.ends_with(".apk")
        || apk_url
            .chars()
            .any(|ch| ch.is_whitespace() || ch.is_control())
    {
        return Err(invalid("更新清单下载地址无效"));
    }
    let sha256 = raw.sha256.trim().to_ascii_lowercase();
    if sha256.len() != 64 || !sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(invalid("更新清单校验值无效"));
    }
    if raw.size == 0 {
        return Err(invalid("更新清单文件大小无效"));
    }
    Ok(AndroidUpdateManifest {
        version_name,
        version_code: raw.version_code,
        notes: raw.notes,
        pub_date: raw.pub_date,
        apk_url,
        sha256,
        size: raw.size,
    })
}

pub fn is_update_available(remote_version_code: u64, current_version_code: u64) -> bool {
    remote_version_code > current_version_code
}

pub fn apk_file_name(version_name: &str) -> String {
    format!("tidelog-{version_name}-arm64.apk")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_manifest() -> serde_json::Value {
        serde_json::json!({
            "versionName": "0.2.0",
            "versionCode": 2000,
            "notes": "修复问题",
            "pubDate": "2026-12-29T12:00:00Z",
            "apkUrl": "https://github.com/qiyue-Y/Tidelog/releases/download/v0.2.0/Tidelog_0.2.0_arm64.apk",
            "sha256": "A".repeat(64),
            "size": 123456789_u64
        })
    }

    fn parse(value: &serde_json::Value) -> Result<AndroidUpdateManifest, AppError> {
        parse_android_manifest(&serde_json::to_vec(value).unwrap())
    }

    #[test]
    fn parses_valid_manifest_and_normalizes_sha() {
        let manifest = parse(&valid_manifest()).unwrap();
        assert_eq!(manifest.version_name, "0.2.0");
        assert_eq!(manifest.version_code, 2000);
        assert_eq!(manifest.sha256, "a".repeat(64));
        assert_eq!(manifest.size, 123456789);
        assert_eq!(
            apk_file_name(&manifest.version_name),
            "tidelog-0.2.0-arm64.apk"
        );
    }

    #[test]
    fn rejects_invalid_manifest_fields() {
        assert!(parse_android_manifest(b"").is_err());
        assert!(parse_android_manifest(&vec![b' '; MAX_UPDATE_MANIFEST_BYTES + 1]).is_err());
        assert!(parse(&serde_json::json!({})).is_err());
        for (key, value) in [
            ("versionName", serde_json::json!("0.2")),
            ("versionName", serde_json::json!("v0.2.0")),
            ("versionName", serde_json::json!("0.02.0")),
            ("versionCode", serde_json::json!(0)),
            ("apkUrl", serde_json::json!("https://example.com/x.apk")),
            (
                "apkUrl",
                serde_json::json!("http://github.com/qiyue-Y/Tidelog/releases/x.apk"),
            ),
            (
                "apkUrl",
                serde_json::json!(
                    "https://github.com/qiyue-Y/Tidelog/releases/download/v0.2.0/x.zip"
                ),
            ),
            ("sha256", serde_json::json!("abc")),
            ("sha256", serde_json::json!("z".repeat(64))),
            ("size", serde_json::json!(0)),
        ] {
            let mut manifest = valid_manifest();
            manifest[key] = value;
            assert!(parse(&manifest).is_err(), "{key} 应被拒绝: {manifest}");
        }
    }

    #[test]
    fn compares_version_codes() {
        assert!(is_update_available(2000, 1000));
        assert!(!is_update_available(1000, 1000));
        assert!(!is_update_available(999, 1000));
    }
}
