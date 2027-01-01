use std::sync::LazyLock;

use sodiumoxide::crypto::hash::sha512;
use sodiumoxide::crypto::pwhash::argon2i13;
use sodiumoxide::crypto::secretbox;

pub const RAM_HEADER: &[u8] = b"Roblox Account Manager created by ic3w0lf22 @ github.com .......";
const TRANSITION_RAM_HEADER: &[u8] =
    b"Roblox Account Manager created by ic3w0lf2 and continued by niccdevs @ github.com .......";

#[derive(Debug)]
pub enum CryptoError {
    MissingHeader,
    InvalidData,
    DecryptionFailed,
    InvalidPassword,
}

impl std::fmt::Display for CryptoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CryptoError::MissingHeader => write!(f, "Missing RAM header"),
            CryptoError::InvalidData => write!(f, "Invalid encrypted data"),
            CryptoError::DecryptionFailed => write!(f, "Decryption failed"),
            CryptoError::InvalidPassword => write!(f, "Invalid password"),
        }
    }
}

impl std::error::Error for CryptoError {}

pub fn hash_password(password: &str) -> Vec<u8> {
    let digest = sha512::hash(password.as_bytes());
    digest.as_ref().to_vec()
}

#[cfg(target_os = "windows")]
fn encode_wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;

    s.as_ref().encode_wide().chain(std::iter::once(0)).collect()
}

#[cfg(target_os = "windows")]
fn read_machine_guid(access: u32) -> Option<String> {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY_LOCAL_MACHINE, KEY_READ, REG_SZ,
    };

    let sub_key = encode_wide("SOFTWARE\\Microsoft\\Cryptography");
    let value_name = encode_wide("MachineGuid");

    unsafe {
        let mut hkey = std::ptr::null_mut();
        if RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            sub_key.as_ptr(),
            0,
            access | KEY_READ,
            &mut hkey,
        ) != 0
        {
            return None;
        }

        let mut buf = [0u16; 256];
        let mut buf_size = (buf.len() * 2) as u32;
        let mut value_type = 0u32;
        let result = RegQueryValueExW(
            hkey,
            value_name.as_ptr(),
            std::ptr::null_mut(),
            &mut value_type,
            buf.as_mut_ptr() as *mut u8,
            &mut buf_size,
        );

        RegCloseKey(hkey);

        if result != 0 || value_type != REG_SZ {
            return None;
        }

        let len = (buf_size as usize / 2).saturating_sub(1);
        let value = String::from_utf16_lossy(&buf[..len]).trim().to_string();
        (!value.is_empty()).then_some(value)
    }
}

#[cfg(target_os = "windows")]
fn machine_identifier_candidates() -> Vec<String> {
    use windows_sys::Win32::System::Registry::{KEY_READ, KEY_WOW64_64KEY};

    let mut candidates = Vec::new();
    if let Some(guid) =
        read_machine_guid(KEY_READ).or_else(|| read_machine_guid(KEY_READ | KEY_WOW64_64KEY))
    {
        candidates.push(guid);
    }
    if let Ok(name) = std::env::var("COMPUTERNAME") {
        if !name.trim().is_empty() {
            candidates.push(name);
        }
    }
    candidates.push("ram-device".to_string());
    candidates
}

#[cfg(target_os = "macos")]
fn machine_identifier_candidates() -> Vec<String> {
    let mut candidates = Vec::new();
    let uuid = std::process::Command::new("ioreg")
        .args(["-rd1", "-c", "IOPlatformExpertDevice"])
        .output()
        .ok()
        .and_then(|output| {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let marker = "\"IOPlatformUUID\" = \"";
            let start = stdout.find(marker)? + marker.len();
            let end = stdout[start..].find('"')?;
            Some(stdout[start..start + end].trim().to_string())
        })
        .filter(|value| !value.is_empty());
    if let Some(uuid) = uuid {
        candidates.push(uuid);
    }
    if let Ok(name) = std::env::var("HOSTNAME") {
        if !name.trim().is_empty() {
            candidates.push(name);
        }
    }
    candidates.push("ram-device".to_string());
    candidates
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn machine_identifier_candidates() -> Vec<String> {
    let mut candidates = Vec::new();
    if let Ok(name) = std::env::var("HOSTNAME") {
        if !name.trim().is_empty() {
            candidates.push(name);
        }
    }
    candidates.push("ram-device".to_string());
    candidates
}

fn device_user() -> String {
    #[cfg(target_os = "windows")]
    let user = std::env::var("USERNAME");
    #[cfg(not(target_os = "windows"))]
    let user = std::env::var("USER");
    user.ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "user".to_string())
}

pub fn device_hash_for_identifier(identifier: &str) -> Vec<u8> {
    hash_password(&format!("{}|{}|ram-default-v1", identifier, device_user()))
}

fn machine_device_hashes() -> Vec<Vec<u8>> {
    let mut hashes: Vec<Vec<u8>> = Vec::new();
    for identifier in machine_identifier_candidates() {
        let hash = device_hash_for_identifier(&identifier);
        if !hashes.contains(&hash) {
            hashes.push(hash);
        }
    }
    hashes
}

static DEVICE_HASH_CANDIDATES: LazyLock<Vec<Vec<u8>>> = LazyLock::new(machine_device_hashes);

pub fn device_password_hash() -> Vec<u8> {
    DEVICE_HASH_CANDIDATES[0].clone()
}

pub fn device_password_hash_fallbacks() -> Vec<Vec<u8>> {
    DEVICE_HASH_CANDIDATES[1..].to_vec()
}

pub fn fresh_device_hash_candidates() -> Vec<Vec<u8>> {
    let mut hashes = machine_device_hashes();
    if hashes.is_empty() {
        hashes.push(device_password_hash());
    }
    hashes
}

pub fn derive_key(password_hash: &[u8], salt: &[u8]) -> Result<secretbox::Key, CryptoError> {
    let salt = argon2i13::Salt::from_slice(salt).ok_or(CryptoError::InvalidData)?;

    let mut key_bytes = [0u8; secretbox::KEYBYTES];
    argon2i13::derive_key(
        &mut key_bytes,
        password_hash,
        &salt,
        argon2i13::OPSLIMIT_MODERATE,
        argon2i13::MEMLIMIT_MODERATE,
    )
    .map_err(|_| CryptoError::InvalidPassword)?;

    secretbox::Key::from_slice(&key_bytes).ok_or(CryptoError::InvalidData)
}

pub fn is_empty_account_list(data: &[u8]) -> bool {
    const SALT_NONCE_AND_MAC: usize = 16 + 24 + 16;
    if is_encrypted(data) {
        return data.len() <= RAM_HEADER.len() + SALT_NONCE_AND_MAC + b"[]".len();
    }
    matches!(data.trim_ascii(), b"" | b"[]")
}

pub fn is_encrypted(data: &[u8]) -> bool {
    data.starts_with(RAM_HEADER) || data.starts_with(TRANSITION_RAM_HEADER)
}

pub fn decrypt(encrypted: &[u8], password_hash: &[u8]) -> Result<Vec<u8>, CryptoError> {
    let header = if encrypted.starts_with(RAM_HEADER) {
        RAM_HEADER
    } else if encrypted.starts_with(TRANSITION_RAM_HEADER) {
        TRANSITION_RAM_HEADER
    } else {
        return Err(CryptoError::MissingHeader);
    };

    if encrypted.len() < header.len() + 16 + 24 + 16 {
        return Err(CryptoError::InvalidData);
    }

    let offset = header.len();
    let salt = &encrypted[offset..offset + 16];
    let nonce_bytes = &encrypted[offset + 16..offset + 16 + 24];
    let ciphertext = &encrypted[offset + 16 + 24..];

    let key = derive_key(password_hash, salt)?;

    let nonce = secretbox::Nonce::from_slice(nonce_bytes).ok_or(CryptoError::InvalidData)?;

    secretbox::open(ciphertext, &nonce, &key).map_err(|_| CryptoError::DecryptionFailed)
}

struct SessionKey {
    password_hash: Vec<u8>,
    salt: argon2i13::Salt,
    key: secretbox::Key,
}

static SESSION_KEY: std::sync::Mutex<Option<SessionKey>> = std::sync::Mutex::new(None);

fn session_key(password_hash: &[u8]) -> Result<(argon2i13::Salt, secretbox::Key), CryptoError> {
    let mut cached = SESSION_KEY.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(session) = cached.as_ref().filter(|s| s.password_hash == password_hash) {
        return Ok((session.salt, session.key.clone()));
    }
    let salt = argon2i13::gen_salt();
    let key = derive_key(password_hash, salt.as_ref())?;
    *cached = Some(SessionKey {
        password_hash: password_hash.to_vec(),
        salt,
        key: key.clone(),
    });
    Ok((salt, key))
}

pub fn encrypt(
    content: impl AsRef<[u8]>,
    password_hash: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    let content = content.as_ref();
    if content.is_empty() {
        return Err(CryptoError::InvalidData);
    }

    let (salt, key) = session_key(password_hash)?;
    let nonce = secretbox::gen_nonce();
    let ciphertext = secretbox::seal(content, &nonce, &key);

    let mut output = Vec::with_capacity(RAM_HEADER.len() + 16 + 24 + ciphertext.len());
    output.extend_from_slice(RAM_HEADER);
    output.extend_from_slice(salt.as_ref());
    output.extend_from_slice(nonce.as_ref());
    output.extend_from_slice(&ciphertext);

    Ok(output)
}

#[cfg(target_os = "windows")]
pub fn try_decrypt_legacy_dpapi(data: &[u8]) -> Option<Vec<u8>> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{CryptUnprotectData, CRYPT_INTEGER_BLOB};

    const LEGACY_ENTROPY: [u8; 56] = [
        0x52, 0x4f, 0x42, 0x4c, 0x4f, 0x58, 0x20, 0x41, 0x43, 0x43, 0x4f, 0x55, 0x4e, 0x54, 0x20,
        0x4d, 0x41, 0x4e, 0x41, 0x47, 0x45, 0x52, 0x20, 0x7c, 0x20, 0x3a, 0x29, 0x20, 0x7c, 0x20,
        0x42, 0x52, 0x4f, 0x55, 0x47, 0x48, 0x54, 0x20, 0x54, 0x4f, 0x20, 0x59, 0x4f, 0x55, 0x20,
        0x42, 0x55, 0x59, 0x20, 0x69, 0x63, 0x33, 0x77, 0x30, 0x6c, 0x66,
    ];

    unsafe {
        let in_blob = CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_ptr() as *mut u8,
        };
        let entropy_blob = CRYPT_INTEGER_BLOB {
            cbData: LEGACY_ENTROPY.len() as u32,
            pbData: LEGACY_ENTROPY.as_ptr() as *mut u8,
        };
        let mut out_blob = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: std::ptr::null_mut(),
        };

        let ok = CryptUnprotectData(
            &in_blob,
            std::ptr::null_mut(),
            &entropy_blob,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            0,
            &mut out_blob,
        );
        if ok == 0 || out_blob.pbData.is_null() {
            return None;
        }

        let decrypted =
            std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize).to_vec();
        LocalFree(out_blob.pbData as *mut core::ffi::c_void);
        Some(decrypted)
    }
}

#[cfg(not(target_os = "windows"))]
pub fn try_decrypt_legacy_dpapi(_data: &[u8]) -> Option<Vec<u8>> {
    None
}

pub fn init() -> bool {
    sodiumoxide::init().is_ok()
}
