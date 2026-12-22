use std::path::Path;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::data::accounts::{Account, AccountStore};
use crate::data::settings::SettingsStore;

use super::cdp::{spawn_chrome, CdpClient};
use super::download::{
    ensure_chromium, ensure_chromium_or_fallback, is_installed, reinstall_chromium,
    with_download_hint,
};
use super::manager::{ChromiumManager, LOGIN_KEY};

const ROBLOX_LOGIN_URL: &str = "https://www.roblox.com/login";
const ROBLOX_HOME_URL: &str = "https://www.roblox.com/home";

fn normalize_security_token(raw: &str) -> String {
    let trimmed = raw.trim();
    let no_name = trimmed.strip_prefix(".ROBLOSECURITY=").unwrap_or(trimmed);
    let no_attrs = no_name.split(';').next().unwrap_or(no_name);
    no_attrs.trim_matches('"').trim().to_string()
}

#[derive(Serialize)]
pub struct ImportedAccount {
    pub user_id: i64,
    pub name: String,
}

#[tauri::command]
pub fn is_browser_ready(app: AppHandle) -> bool {
    is_installed(&app)
}

#[tauri::command]
pub async fn ensure_browser(app: AppHandle, force: Option<bool>) -> Result<(), String> {
    let result = if force.unwrap_or(false) {
        reinstall_chromium(&app).await
    } else {
        ensure_chromium(&app).await
    };
    match result {
        Ok(_) => Ok(()),
        Err(e) => {
            let _ = app.emit(
                "chromium-download-progress",
                serde_json::json!({ "stage": "error", "downloaded": 0, "total": 0 }),
            );
            Err(with_download_hint(e))
        }
    }
}

#[tauri::command]
pub async fn open_account_browser(
    app: AppHandle,
    state: State<'_, AccountStore>,
    chromium: State<'_, ChromiumManager>,
    user_id: i64,
) -> Result<(), String> {
    let token = {
        let accounts = state.get_all()?;
        let account = accounts
            .iter()
            .find(|a| a.user_id == user_id)
            .ok_or("Account not found")?;
        normalize_security_token(&account.security_token)
    };
    if token.is_empty() {
        return Err("Account has no .ROBLOSECURITY token".into());
    }

    let (binary, _) = ensure_chromium_or_fallback(&app).await?;
    let profile = ChromiumManager::account_profile(&app, user_id)?;

    let (child, port) = spawn_chrome(&binary, &profile, "about:blank", true).await?;

    let Some(port) = port else {
        let mut child = child;
        if !matches!(child.try_wait(), Ok(Some(_))) {
            chromium.track(user_id, child);
        }
        return Ok(());
    };

    match CdpClient::connect(port).await {
        Ok(mut cdp) => {
            let _ = cdp.set_roblosecurity(&token, ".roblox.com").await;
            let _ = cdp.set_roblosecurity(&token, "www.roblox.com").await;
            let _ = cdp.navigate(ROBLOX_HOME_URL).await;
            chromium.track(user_id, child);
            Ok(())
        }
        Err(e) => {
            chromium.track(user_id, child);
            Err(e)
        }
    }
}

fn wipe_profile_dir(profile: &Path) -> Result<(), String> {
    match std::fs::remove_dir_all(profile) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!(
            "Could not clear login profile at {}: {}",
            profile.display(),
            e
        )),
    }
}

async fn setup_login_session(
    cdp: &mut CdpClient,
    persistent: bool,
    start_url: &str,
) -> Result<(), String> {
    if persistent {
        cdp.delete_roblosecurity(".roblox.com").await?;
        cdp.delete_roblosecurity("www.roblox.com").await?;
    }
    if start_url != ROBLOX_LOGIN_URL {
        cdp.navigate(ROBLOX_LOGIN_URL).await?;
    }
    Ok(())
}

#[tauri::command]
pub async fn open_login_browser(
    app: AppHandle,
    chromium: State<'_, ChromiumManager>,
    settings: State<'_, SettingsStore>,
) -> Result<(), String> {
    let (binary, _) = ensure_chromium_or_fallback(&app).await?;
    chromium.close_login_session();

    let persistent = settings.get_bool("Login", "PersistentProfile");

    let profile = ChromiumManager::login_profile(&app)?;
    if !persistent {
        wipe_profile_dir(&profile)?;
    }

    let start_url = if persistent {
        "about:blank"
    } else {
        ROBLOX_LOGIN_URL
    };
    let (child, port) = spawn_chrome(&binary, &profile, start_url, true).await?;
    chromium.track(LOGIN_KEY, child);

    let port = port.ok_or("Could not start the login browser")?;

    let mut cdp = match CdpClient::connect(port).await {
        Ok(cdp) => cdp,
        Err(e) => {
            chromium.close_login_session();
            return Err(e);
        }
    };
    if let Err(e) = setup_login_session(&mut cdp, persistent, start_url).await {
        chromium.close_login_session();
        return Err(e);
    }

    let app_task = app.clone();
    tauri::async_runtime::spawn(async move {
        let chromium = app_task.state::<ChromiumManager>();
        for _ in 0..480 {
            if !chromium.is_alive(LOGIN_KEY) {
                return;
            }
            if let Ok(Some(cookie)) = cdp.get_roblosecurity().await {
                chromium.set_login_cookie(Some(cookie));
                let _ = app_task.emit("browser-login-detected", ());
                return;
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    });

    Ok(())
}

#[tauri::command]
pub async fn extract_browser_cookie(chromium: State<'_, ChromiumManager>) -> Result<String, String> {
    chromium
        .login_cookie()
        .filter(|c| !c.trim().is_empty())
        .ok_or_else(|| "No .ROBLOSECURITY cookie found. Make sure you completed the login.".into())
}

#[tauri::command]
pub async fn close_login_browser(
    app: AppHandle,
    chromium: State<'_, ChromiumManager>,
    settings: State<'_, SettingsStore>,
) -> Result<(), String> {
    chromium.close_login_session();
    if !settings.get_bool("Login", "PersistentProfile") {
        if let Ok(profile) = ChromiumManager::login_profile(&app) {
            let _ = std::fs::remove_dir_all(profile);
        }
    }
    Ok(())
}

async fn auto_submit_login(
    chromium: &ChromiumManager,
    cdp: &mut CdpClient,
    username: &str,
    password: &str,
) -> bool {
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut wrong_page = 0u32;
    let mut no_fields = 0u32;
    let mut submitted = false;
    while Instant::now() < deadline {
        if !chromium.is_alive(LOGIN_KEY) {
            return false;
        }
        if let Ok(Some(_)) = cdp.get_roblosecurity().await {
            return true;
        }
        if submitted {
            tokio::time::sleep(Duration::from_millis(500)).await;
            continue;
        }
        let status = cdp.fill_login(username, password).await;
        no_fields = if status == "no-fields" { no_fields + 1 } else { 0 };
        match status.as_str() {
            "clicked" | "submitted" => submitted = true,
            "retype-user" => {
                let _ = cdp.insert_text("#login-username", username).await;
            }
            "retype-pass" => {
                let _ = cdp.insert_text("#login-password", password).await;
            }
            "wrong-page" => {
                wrong_page += 1;
                if wrong_page % 10 == 0 {
                    let _ = cdp.navigate(ROBLOX_LOGIN_URL).await;
                }
            }
            "no-fields" if no_fields % 20 == 0 => {
                let _ = cdp.navigate(ROBLOX_LOGIN_URL).await;
            }
            _ => {}
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    false
}

#[tauri::command]
pub async fn import_userpass(
    app: AppHandle,
    state: State<'_, AccountStore>,
    chromium: State<'_, ChromiumManager>,
    settings: State<'_, SettingsStore>,
    username: String,
    password: String,
) -> Result<ImportedAccount, String> {
    if username.trim().is_empty() || password.is_empty() {
        return Err("Enter a username and password".into());
    }

    let (binary, _) = ensure_chromium_or_fallback(&app).await?;
    chromium.close_login_session();

    let persistent = settings.get_bool("Login", "PersistentProfile");

    let profile = ChromiumManager::login_profile(&app)?;
    if !persistent {
        wipe_profile_dir(&profile)?;
    }

    let start_url = if persistent {
        "about:blank"
    } else {
        ROBLOX_LOGIN_URL
    };
    let (child, port) = spawn_chrome(&binary, &profile, start_url, true).await?;
    chromium.track(LOGIN_KEY, child);

    let port = port.ok_or("Could not start the login browser")?;
    let mut cdp = match CdpClient::connect(port).await {
        Ok(cdp) => cdp,
        Err(e) => {
            chromium.close_login_session();
            if !persistent {
                if let Err(cleanup) = wipe_profile_dir(&profile) {
                    return Err(format!("{}; {}", e, cleanup));
                }
            }
            return Err(e);
        }
    };

    if let Err(e) = setup_login_session(&mut cdp, persistent, start_url).await {
        chromium.close_login_session();
        if !persistent {
            if let Err(cleanup) = wipe_profile_dir(&profile) {
                return Err(format!("{}; {}", e, cleanup));
            }
        }
        return Err(e);
    }

    if !auto_submit_login(&chromium, &mut cdp, &username, &password).await
        && chromium.is_alive(LOGIN_KEY)
    {
        let _ = app.emit("login-autofill-failed", ());
    }

    let mut captured = None;
    for _ in 0..480 {
        if !chromium.is_alive(LOGIN_KEY) {
            return Err("Login window was closed before sign-in completed".into());
        }
        if let Ok(Some(cookie)) = cdp.get_roblosecurity().await {
            captured = Some(cookie);
            break;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }

    chromium.close_login_session();
    if !persistent {
        let _ = std::fs::remove_dir_all(&profile);
    }

    let cookie = captured.ok_or("Timed out waiting for sign-in")?;
    let info = crate::api::auth::validate_cookie(&cookie).await?;

    let mut account = Account::new(cookie, info.name.clone(), info.user_id);
    account.password = password;
    state.add(account)?;

    Ok(ImportedAccount {
        user_id: info.user_id,
        name: info.name,
    })
}
