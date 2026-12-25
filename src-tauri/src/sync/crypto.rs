use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use chrono::{DateTime, Utc};

use crate::db::{AppError, now_iso};

use super::{PAIR_CODE_SPACE, TS_SKEW_SECS};

const NONCE_LEN: usize = 24;

pub fn random_bytes(len: usize) -> Result<Vec<u8>, AppError> {
    let mut buf = vec![0u8; len];
    getrandom::getrandom(&mut buf)
        .map_err(|error| AppError::new("SYNC_FAILED", format!("随机数生成失败：{error}")))?;
    Ok(buf)
}

pub fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// 6 位数字码（getrandom 均匀取样 + 拒绝采样，避免取模偏差）。
pub fn generate_code() -> Result<String, AppError> {
    let space = PAIR_CODE_SPACE as u64;
    let limit = u32::MAX as u64 - (u32::MAX as u64 % space);
    loop {
        let bytes = random_bytes(4)?;
        let value = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as u64;
        if value < limit {
            return Ok(format!("{:06}", value % space));
        }
    }
}

/// 由 6 位配对码与排序后的两个 deviceId 派生 32 字节配对密钥。
pub fn derive_key(code: &str, device_a: &str, device_b: &str) -> Result<[u8; 32], AppError> {
    let mut ids = [device_a, device_b];
    ids.sort();
    let mut salt = format!("{}{}", ids[0], ids[1]);
    // 真实 deviceId 为 UUID，长度足够；短 id 仅出现在测试中，Argon2 要求盐至少 8 字节。
    while salt.len() < 8 {
        salt.push(':');
    }
    let params = Params::new(64 * 1024, 3, 1, Some(32))
        .map_err(|error| AppError::new("SYNC_FAILED", format!("Argon2 参数错误：{error}")))?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = [0u8; 32];
    argon
        .hash_password_into(code.as_bytes(), salt.as_bytes(), &mut key)
        .map_err(|error| AppError::new("SYNC_FAILED", format!("密钥派生失败：{error}")))?;
    Ok(key)
}

pub fn encrypt_envelope(key: &[u8; 32], plaintext: &[u8]) -> Result<Vec<u8>, AppError> {
    let cipher = XChaCha20Poly1305::new_from_slice(key)
        .map_err(|_| AppError::new("SYNC_FAILED", "配对密钥长度错误"))?;
    let nonce_bytes = random_bytes(NONCE_LEN)?;
    let ciphertext = cipher
        .encrypt(XNonce::from_slice(&nonce_bytes), plaintext)
        .map_err(|_| AppError::new("SYNC_FAILED", "加密失败"))?;
    let mut out = Vec::with_capacity(NONCE_LEN + ciphertext.len());
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

pub fn decrypt_envelope(key: &[u8; 32], data: &[u8]) -> Result<Vec<u8>, AppError> {
    if data.len() <= NONCE_LEN {
        return Err(AppError::new("SYNC_BAD_ENVELOPE", "加密信封长度不足"));
    }
    let cipher = XChaCha20Poly1305::new_from_slice(key)
        .map_err(|_| AppError::new("SYNC_FAILED", "配对密钥长度错误"))?;
    let (nonce, ciphertext) = data.split_at(NONCE_LEN);
    cipher
        .decrypt(XNonce::from_slice(nonce), ciphertext)
        .map_err(|_| AppError::new("SYNC_BAD_ENVELOPE", "解密失败（密钥不匹配或数据损坏）"))
}

pub fn encrypt_json<T: serde::Serialize>(key: &[u8; 32], value: &T) -> Result<Vec<u8>, AppError> {
    let plain = serde_json::to_vec(value)
        .map_err(|error| AppError::new("SYNC_FAILED", format!("序列化失败：{error}")))?;
    encrypt_envelope(key, &plain)
}

pub fn decrypt_json<T: serde::de::DeserializeOwned>(
    key: &[u8; 32],
    data: &[u8],
) -> Result<T, AppError> {
    let plain = decrypt_envelope(key, data)?;
    serde_json::from_slice(&plain).map_err(|error| {
        AppError::new(
            "SYNC_BAD_ENVELOPE",
            format!("信封内容不是有效 JSON：{error}"),
        )
    })
}

pub fn now_ts() -> String {
    now_iso()
}

pub fn ts_valid(ts: &str) -> bool {
    let Ok(parsed) = DateTime::parse_from_rfc3339(ts) else {
        return false;
    };
    let delta = Utc::now().signed_duration_since(parsed.with_timezone(&Utc));
    delta.num_seconds().abs() <= TS_SKEW_SECS
}

pub fn require_ts(ts: &str) -> Result<(), AppError> {
    if ts_valid(ts) {
        Ok(())
    } else {
        Err(AppError::new("SYNC_STALE", "请求时间戳无效或偏差过大"))
    }
}

#[cfg(test)]
mod tests {
    use super::{decrypt_envelope, derive_key, encrypt_envelope, generate_code, now_ts, ts_valid};

    #[test]
    fn code_is_six_digits() {
        for _ in 0..20 {
            let code = generate_code().unwrap();
            assert_eq!(code.len(), 6);
            assert!(code.chars().all(|ch| ch.is_ascii_digit()));
        }
    }

    #[test]
    fn derived_key_is_deterministic_and_order_independent() {
        let first = derive_key("123456", "device-a", "device-b").unwrap();
        let second = derive_key("123456", "device-b", "device-a").unwrap();
        let other = derive_key("654321", "device-a", "device-b").unwrap();
        assert_eq!(first, second);
        assert_ne!(first, other);
        assert_eq!(first.len(), 32);
    }

    #[test]
    fn envelope_round_trip_rejects_tamper_and_wrong_key() {
        let key = derive_key("123456", "a", "b").unwrap();
        let wrong = derive_key("000000", "a", "b").unwrap();
        let first = encrypt_envelope(&key, b"hello").unwrap();
        let second = encrypt_envelope(&key, b"hello").unwrap();
        assert_ne!(first, second);
        assert_eq!(decrypt_envelope(&key, &first).unwrap(), b"hello");
        assert!(decrypt_envelope(&wrong, &first).is_err());
        let mut tampered = first.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 0xff;
        assert!(decrypt_envelope(&key, &tampered).is_err());
    }

    #[test]
    fn timestamp_skew_is_checked() {
        assert!(ts_valid(&now_ts()));
        assert!(!ts_valid("2000-01-01T00:00:00.000Z"));
        assert!(!ts_valid("not-a-time"));
    }
}
