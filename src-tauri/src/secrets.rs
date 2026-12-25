use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};

use crate::db::AppError;

const KEY_FILE: &str = "ai_key.key";
const DATA_FILE: &str = "ai_key.dat";
const MAGIC: &[u8; 4] = b"TLK1";
const NONCE_LEN: usize = 12;
const TAG_LEN: usize = 16;
const ENTROPY: &[u8] = b"Tidelog::ai_key::v1";

static STORE_DIR: OnceLock<PathBuf> = OnceLock::new();

/// 应用数据目录在 setup 里确定后注入；密钥文件与数据库同目录。
pub fn init(dir: PathBuf) {
    let _ = STORE_DIR.set(dir);
}

fn store_dir() -> Result<&'static Path, AppError> {
    STORE_DIR
        .get()
        .map(PathBuf::as_path)
        .ok_or_else(|| AppError::new("IO_ERROR", "密钥存储目录尚未初始化"))
}

fn io_err(action: &str, error: impl std::fmt::Display) -> AppError {
    AppError::new("IO_ERROR", format!("{action}: {error}"))
}

fn entropy_blob() -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB {
        cbData: ENTROPY.len() as u32,
        pbData: ENTROPY.as_ptr() as *mut u8,
    }
}

pub(crate) unsafe fn dpapi_protect(plain: &[u8]) -> Result<Vec<u8>, AppError> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: plain.len() as u32,
        pbData: plain.as_ptr() as *mut u8,
    };
    let entropy = entropy_blob();
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    let ok = unsafe {
        CryptProtectData(
            &input,
            std::ptr::null(),
            &entropy,
            std::ptr::null(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok == 0 {
        return Err(AppError::new("IO_ERROR", "DPAPI 加密失败"));
    }
    let result =
        unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec() };
    unsafe {
        LocalFree(output.pbData as _);
    }
    Ok(result)
}

pub(crate) unsafe fn dpapi_unprotect(wrapped: &[u8]) -> Result<Vec<u8>, AppError> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: wrapped.len() as u32,
        pbData: wrapped.as_ptr() as *mut u8,
    };
    let entropy = entropy_blob();
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    let ok = unsafe {
        CryptUnprotectData(
            &input,
            std::ptr::null_mut(),
            &entropy,
            std::ptr::null(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok == 0 {
        return Err(AppError::new(
            "IO_ERROR",
            "主密钥解密失败（文件损坏或不属于当前 Windows 用户）",
        ));
    }
    let result =
        unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec() };
    unsafe {
        LocalFree(output.pbData as _);
    }
    Ok(result)
}

fn random_bytes(len: usize) -> Result<Vec<u8>, AppError> {
    let mut buf = vec![0u8; len];
    getrandom::getrandom(&mut buf).map_err(|error| io_err("随机数生成失败", error))?;
    Ok(buf)
}

fn encrypt_key(master: &[u8], plain: &str) -> Result<Vec<u8>, AppError> {
    let cipher = Aes256Gcm::new_from_slice(master)
        .map_err(|_| AppError::new("IO_ERROR", "主密钥长度错误"))?;
    let nonce_bytes = random_bytes(NONCE_LEN)?;
    let ciphertext = cipher
        .encrypt(Nonce::from_slice(&nonce_bytes), plain.as_bytes())
        .map_err(|_| AppError::new("IO_ERROR", "密钥加密失败"))?;
    let mut out = Vec::with_capacity(MAGIC.len() + NONCE_LEN + ciphertext.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

fn decrypt_key(master: &[u8], data: &[u8]) -> Result<String, AppError> {
    if data.len() < MAGIC.len() + NONCE_LEN + TAG_LEN || &data[..MAGIC.len()] != MAGIC {
        return Err(AppError::new("IO_ERROR", "密钥文件格式错误"));
    }
    let cipher = Aes256Gcm::new_from_slice(master)
        .map_err(|_| AppError::new("IO_ERROR", "主密钥长度错误"))?;
    let nonce = Nonce::from_slice(&data[MAGIC.len()..MAGIC.len() + NONCE_LEN]);
    let plain = cipher
        .decrypt(nonce, &data[MAGIC.len() + NONCE_LEN..])
        .map_err(|_| AppError::new("IO_ERROR", "密钥解密失败（文件损坏或已变更）"))?;
    String::from_utf8(plain).map_err(|_| AppError::new("IO_ERROR", "密钥内容不是合法文本"))
}

fn remove_if_exists(path: &Path) -> Result<(), AppError> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(io_err("删除密钥文件失败", error)),
    }
}

fn set_key_in(dir: &Path, key: &str) -> Result<(), AppError> {
    let key_path = dir.join(KEY_FILE);
    let data_path = dir.join(DATA_FILE);
    if key.is_empty() {
        remove_if_exists(&key_path)?;
        remove_if_exists(&data_path)?;
        return Ok(());
    }
    fs::create_dir_all(dir).map_err(|error| io_err("创建数据目录失败", error))?;
    let master = random_bytes(32)?;
    let wrapped = unsafe { dpapi_protect(&master)? };
    let encrypted = encrypt_key(&master, key)?;
    fs::write(&key_path, &wrapped).map_err(|error| io_err("写入主密钥失败", error))?;
    if let Err(error) = fs::write(&data_path, &encrypted) {
        let _ = fs::remove_file(&key_path);
        return Err(io_err("写入密钥文件失败", error));
    }
    Ok(())
}

fn read_key_in(dir: &Path) -> Result<Option<String>, AppError> {
    let key_path = dir.join(KEY_FILE);
    let data_path = dir.join(DATA_FILE);
    if !key_path.exists() || !data_path.exists() {
        return Ok(None);
    }
    let wrapped = fs::read(&key_path).map_err(|error| io_err("读取主密钥失败", error))?;
    let master = unsafe { dpapi_unprotect(&wrapped)? };
    if master.len() != 32 {
        return Err(AppError::new("IO_ERROR", "主密钥长度错误"));
    }
    let data = fs::read(&data_path).map_err(|error| io_err("读取密钥文件失败", error))?;
    Ok(Some(decrypt_key(&master, &data)?))
}

pub fn set_key(key: &str) -> Result<(), AppError> {
    set_key_in(store_dir()?, key)
}

pub fn read_key() -> Result<Option<String>, AppError> {
    read_key_in(store_dir()?)
}

pub fn configured() -> Result<bool, AppError> {
    Ok(read_key()?.is_some())
}

#[cfg(test)]
mod tests {
    use super::{DATA_FILE, KEY_FILE, read_key_in, set_key_in};
    use std::path::PathBuf;

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "tidelog-secret-{tag}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn round_trip_does_not_write_plaintext_and_clears() {
        let dir = temp_dir("roundtrip");
        set_key_in(&dir, "sk-test-secret-value").unwrap();
        assert_eq!(
            read_key_in(&dir).unwrap().as_deref(),
            Some("sk-test-secret-value")
        );
        for file in [KEY_FILE, DATA_FILE] {
            let bytes = std::fs::read(dir.join(file)).unwrap();
            assert!(
                !bytes
                    .windows(b"sk-test-secret-value".len())
                    .any(|window| window == b"sk-test-secret-value"),
                "{file} 不得包含明文密钥"
            );
        }
        set_key_in(&dir, "").unwrap();
        assert_eq!(read_key_in(&dir).unwrap(), None);
        assert!(!dir.join(KEY_FILE).exists());
        assert!(!dir.join(DATA_FILE).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn overwrite_rotates_ciphertext() {
        let dir = temp_dir("rotate");
        set_key_in(&dir, "sk-one").unwrap();
        let first = std::fs::read(dir.join(DATA_FILE)).unwrap();
        set_key_in(&dir, "sk-two").unwrap();
        let second = std::fs::read(dir.join(DATA_FILE)).unwrap();
        assert_ne!(first, second);
        assert_eq!(read_key_in(&dir).unwrap().as_deref(), Some("sk-two"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_or_corrupted_files_are_reported() {
        let dir = temp_dir("corrupt");
        assert_eq!(read_key_in(&dir).unwrap(), None);
        set_key_in(&dir, "sk-test").unwrap();
        let data_path = dir.join(DATA_FILE);
        let mut bytes = std::fs::read(&data_path).unwrap();
        let last = bytes.len() - 1;
        bytes[last] ^= 0xff;
        std::fs::write(&data_path, bytes).unwrap();
        assert_eq!(read_key_in(&dir).unwrap_err().code, "IO_ERROR");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
