use std::fs;
use std::path::{Path, PathBuf};

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};

use crate::db::AppError;

use super::crypto::random_bytes;

#[cfg(windows)]
use crate::secrets::{dpapi_protect, dpapi_unprotect};

#[cfg(windows)]
const MAGIC: &[u8; 4] = b"TSP1";
#[cfg(not(windows))]
const MAGIC: &[u8; 4] = b"TSP2";
const NONCE_LEN: usize = 12;

fn io_err(action: &str, error: impl std::fmt::Display) -> AppError {
    AppError::new("IO_ERROR", format!("{action}: {error}"))
}

fn keys_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("sync_keys")
}

pub fn key_path(data_dir: &Path, peer_device_id: &str) -> PathBuf {
    keys_dir(data_dir).join(format!("{peer_device_id}.key"))
}

#[cfg(windows)]
/// 桌面端：随机 master key 用 DPAPI 包裹 + AES-256-GCM 密文，沿用 secrets.rs 的 A2 思路。
pub fn save_peer_key(
    data_dir: &Path,
    peer_device_id: &str,
    key: &[u8; 32],
) -> Result<(), AppError> {
    let dir = keys_dir(data_dir);
    fs::create_dir_all(&dir).map_err(|error| io_err("创建配对密钥目录失败", error))?;
    let master = random_bytes(32)?;
    let wrapped = unsafe { dpapi_protect(&master)? };
    let cipher = Aes256Gcm::new_from_slice(&master)
        .map_err(|_| AppError::new("IO_ERROR", "配对密钥主密钥长度错误"))?;
    let nonce = random_bytes(NONCE_LEN)?;
    let encrypted = cipher
        .encrypt(Nonce::from_slice(&nonce), key.as_slice())
        .map_err(|_| AppError::new("IO_ERROR", "配对密钥加密失败"))?;
    let mut out = Vec::with_capacity(MAGIC.len() + 4 + wrapped.len() + NONCE_LEN + encrypted.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&(wrapped.len() as u32).to_le_bytes());
    out.extend_from_slice(&wrapped);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&encrypted);
    fs::write(key_path(data_dir, peer_device_id), out)
        .map_err(|error| io_err("写入配对密钥失败", error))?;
    Ok(())
}

#[cfg(windows)]
pub fn load_peer_key(data_dir: &Path, peer_device_id: &str) -> Result<Option<[u8; 32]>, AppError> {
    let path = key_path(data_dir, peer_device_id);
    if !path.exists() {
        return Ok(None);
    }
    let data = fs::read(&path).map_err(|error| io_err("读取配对密钥失败", error))?;
    let header = MAGIC.len() + 4;
    if data.len() < header + NONCE_LEN || &data[..MAGIC.len()] != MAGIC {
        return Err(AppError::new("IO_ERROR", "配对密钥文件格式错误"));
    }
    let wrapped_len = u32::from_le_bytes([
        data[MAGIC.len()],
        data[MAGIC.len() + 1],
        data[MAGIC.len() + 2],
        data[MAGIC.len() + 3],
    ]) as usize;
    let wrapped_start = header;
    let wrapped_end = wrapped_start + wrapped_len;
    if wrapped_end + NONCE_LEN > data.len() {
        return Err(AppError::new("IO_ERROR", "配对密钥文件损坏"));
    }
    let master = unsafe { dpapi_unprotect(&data[wrapped_start..wrapped_end])? };
    if master.len() != 32 {
        return Err(AppError::new("IO_ERROR", "配对密钥主密钥长度错误"));
    }
    let cipher = Aes256Gcm::new_from_slice(&master)
        .map_err(|_| AppError::new("IO_ERROR", "配对密钥主密钥长度错误"))?;
    let nonce = &data[wrapped_end..wrapped_end + NONCE_LEN];
    let plain = cipher
        .decrypt(Nonce::from_slice(nonce), &data[wrapped_end + NONCE_LEN..])
        .map_err(|_| AppError::new("IO_ERROR", "配对密钥解密失败（文件损坏或已更换用户）"))?;
    let key: [u8; 32] = plain
        .as_slice()
        .try_into()
        .map_err(|_| AppError::new("IO_ERROR", "配对密钥长度错误"))?;
    Ok(Some(key))
}

#[cfg(not(windows))]
fn load_or_create_master(data_dir: &Path) -> Result<[u8; 32], AppError> {
    let dir = keys_dir(data_dir);
    fs::create_dir_all(&dir).map_err(|error| io_err("创建配对密钥目录失败", error))?;
    let path = dir.join("master.key");
    if path.exists() {
        let bytes = fs::read(&path).map_err(|error| io_err("读取配对主密钥失败", error))?;
        return bytes
            .as_slice()
            .try_into()
            .map_err(|_| AppError::new("IO_ERROR", "配对主密钥长度错误"));
    }
    let master = random_bytes(32)?;
    fs::write(&path, &master).map_err(|error| io_err("写入配对主密钥失败", error))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    master
        .as_slice()
        .try_into()
        .map_err(|_| AppError::new("IO_ERROR", "配对主密钥长度错误"))
}

/// 移动端：系统沙箱保护的应用私有目录；master key 存同目录（0600）+ AES-256-GCM 密文。
#[cfg(not(windows))]
pub fn save_peer_key(
    data_dir: &Path,
    peer_device_id: &str,
    key: &[u8; 32],
) -> Result<(), AppError> {
    let master = load_or_create_master(data_dir)?;
    let cipher = Aes256Gcm::new_from_slice(&master)
        .map_err(|_| AppError::new("IO_ERROR", "配对密钥主密钥长度错误"))?;
    let nonce = random_bytes(NONCE_LEN)?;
    let encrypted = cipher
        .encrypt(Nonce::from_slice(&nonce), key.as_slice())
        .map_err(|_| AppError::new("IO_ERROR", "配对密钥加密失败"))?;
    let mut out = Vec::with_capacity(MAGIC.len() + NONCE_LEN + encrypted.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&encrypted);
    fs::write(key_path(data_dir, peer_device_id), out)
        .map_err(|error| io_err("写入配对密钥失败", error))?;
    Ok(())
}

#[cfg(not(windows))]
pub fn load_peer_key(data_dir: &Path, peer_device_id: &str) -> Result<Option<[u8; 32]>, AppError> {
    let path = key_path(data_dir, peer_device_id);
    if !path.exists() {
        return Ok(None);
    }
    let data = fs::read(&path).map_err(|error| io_err("读取配对密钥失败", error))?;
    if data.len() < MAGIC.len() + NONCE_LEN || &data[..MAGIC.len()] != MAGIC {
        return Err(AppError::new("IO_ERROR", "配对密钥文件格式错误"));
    }
    let master = load_or_create_master(data_dir)?;
    let cipher = Aes256Gcm::new_from_slice(&master)
        .map_err(|_| AppError::new("IO_ERROR", "配对密钥主密钥长度错误"))?;
    let nonce = &data[MAGIC.len()..MAGIC.len() + NONCE_LEN];
    let plain = cipher
        .decrypt(Nonce::from_slice(nonce), &data[MAGIC.len() + NONCE_LEN..])
        .map_err(|_| AppError::new("IO_ERROR", "配对密钥解密失败（文件损坏）"))?;
    let key: [u8; 32] = plain
        .as_slice()
        .try_into()
        .map_err(|_| AppError::new("IO_ERROR", "配对密钥长度错误"))?;
    Ok(Some(key))
}

#[cfg(test)]
mod tests {
    use super::{load_peer_key, save_peer_key};

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "tidelog-sync-key-{tag}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn round_trip_does_not_store_plaintext() {
        let dir = temp_dir("roundtrip");
        let mut key = [0u8; 32];
        for (index, byte) in key.iter_mut().enumerate() {
            *byte = index as u8;
        }
        save_peer_key(&dir, "peer-a", &key).unwrap();
        let raw = std::fs::read(super::key_path(&dir, "peer-a")).unwrap();
        assert!(!raw.windows(16).any(|window| window == &key[..16]));
        assert_eq!(load_peer_key(&dir, "peer-a").unwrap(), Some(key));
        assert_eq!(load_peer_key(&dir, "peer-b").unwrap(), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
