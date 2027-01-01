use super::accounts::AccountStore;
use super::location::{self, data_dir, holds_accounts, request_data_from, OldData};
use std::collections::HashSet;
use std::path::PathBuf;

#[cfg(target_os = "windows")]
fn started_programs() -> Vec<PathBuf> {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegEnumValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
    };

    let key: Vec<u16> = "Software\\Classes\\Local Settings\\Software\\Microsoft\\Windows\\Shell\\MuiCache\0"
        .encode_utf16()
        .collect();
    let mut programs = Vec::new();
    unsafe {
        let mut cache: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, key.as_ptr(), 0, KEY_READ, &mut cache) != 0 {
            return programs;
        }
        let mut name = vec![0u16; 16_384];
        for index in 0.. {
            let mut length = name.len() as u32;
            let status = RegEnumValueW(
                cache,
                index,
                name.as_mut_ptr(),
                &mut length,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            );
            if status != 0 {
                break;
            }
            let name = String::from_utf16_lossy(&name[..length as usize]);
            if let Some(program) = name.strip_suffix(".FriendlyAppName") {
                programs.push(PathBuf::from(program));
            }
        }
        RegCloseKey(cache);
    }
    programs
}

#[cfg(not(target_os = "windows"))]
fn started_programs() -> Vec<PathBuf> {
    Vec::new()
}

fn is_account_manager(program: &std::path::Path) -> bool {
    let name = program
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    name.contains("account") && name.contains("manager")
}

fn known_folders() -> HashSet<PathBuf> {
    let kept = std::fs::read_dir(data_dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("Before move"))
        .map(|entry| entry.path());
    let installs = ["LOCALAPPDATA", "ProgramFiles"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(|base| PathBuf::from(base).join("Roblox Account Manager"));
    started_programs()
        .into_iter()
        .filter(|program| is_account_manager(program))
        .filter(|program| !program.to_string_lossy().starts_with("\\\\"))
        .filter_map(|program| program.parent().map(PathBuf::from))
        .chain(installs)
        .chain(kept)
        .filter(|folder| folder != data_dir())
        .collect()
}

#[tauri::command]
pub async fn find_old_data() -> Option<OldData> {
    tauri::async_runtime::spawn_blocking(|| {
        known_folders()
            .into_iter()
            .filter(|folder| holds_accounts(folder))
            .filter_map(OldData::of)
            .max_by_key(|old| old.saved_at_ms)
    })
    .await
    .ok()
    .flatten()
}

#[tauri::command]
pub fn old_data_error() -> Option<String> {
    location::bring_back_error()
}

#[tauri::command]
pub fn use_old_data(
    app: tauri::AppHandle,
    state: tauri::State<'_, AccountStore>,
    folder: PathBuf,
) -> Result<(), String> {
    use tauri::Manager;

    if !state.get_all()?.is_empty() {
        return Err("RAM already has accounts. Remove them first or import the old account file instead".into());
    }
    request_data_from(data_dir(), &folder)?;
    tauri::process::restart(&app.env());
}

#[cfg(test)]
mod tests {
    use super::is_account_manager;
    use std::path::Path;

    #[test]
    fn an_encrypted_list_without_accounts_is_recognised() {
        use crate::data::crypto::{encrypt, is_empty_account_list};

        let hash = [7u8; 64];
        assert!(is_empty_account_list(&encrypt("[]", &hash).unwrap()));
        assert!(!is_empty_account_list(&encrypt(r#"[{"UserID":1}]"#, &hash).unwrap()));
        assert!(is_empty_account_list(b"[]\n"));
    }

    #[test]
    fn only_account_manager_programs_are_looked_at() {
        for name in ["roblox-account-manager.exe", "Roblox.Account.Manager_4.7.16_x64_portable.exe"] {
            assert!(is_account_manager(&Path::new("folder").join(name)));
        }
        assert!(!is_account_manager(Path::new("RobloxPlayerBeta.exe")));
    }
}
