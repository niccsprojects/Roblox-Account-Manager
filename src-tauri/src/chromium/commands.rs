use std::path::{Path, PathBuf};
use std::process::Child;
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
use super::installed::{find_installed_browsers, resolve_engine, Engine};
use super::manager::{profile_in_use, ChromiumManager, LOGIN_KEY};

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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedEngine {
    engine: &'static str,
    browser_name: Option<&'static str>,
}

#[derive(Serialize)]
pub struct InstalledBrowserInfo {
    id: &'static str,
    name: &'static str,
}

#[tauri::command]
pub fn browser_list_installed() -> Vec<InstalledBrowserInfo> {
    find_installed_browsers()
        .into_iter()
        .map(|b| InstalledBrowserInfo { id: b.id, name: b.name })
        .collect()
}

#[tauri::command]
pub fn browser_resolve_engine(settings: State<'_, SettingsStore>) -> ResolvedEngine {
    match resolve_engine(&settings) {
        Engine::Installed(browser) => ResolvedEngine {
            engine: "installed",
            browser_name: Some(browser.name),
        },
        Engine::Bundled => ResolvedEngine {
            engine: "bundled",
            browser_name: None,
        },
    }
}

#[tauri::command]
pub async fn open_account_browser(
    app: AppHandle,
    state: State<'_, AccountStore>,
    chromium: State<'_, ChromiumManager>,
    settings: State<'_, SettingsStore>,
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

    let (binary, profile, temp) = match resolve_engine(&settings) {
        Engine::Installed(browser) => (browser.path, ChromiumManager::session_profile(&app, user_id)?, true),
        Engine::Bundled => {
            let (binary, _) = ensure_chromium_or_fallback(&app).await?;
            (binary, ChromiumManager::account_profile(&app, user_id)?, false)
        }
    };

    let (child, port) = match spawn_chrome(&binary, &profile, "about:blank", true).await {
        Ok(spawned) => spawned,
        Err(e) => {
            if temp {
                let _ = wipe_profile_dir(&profile);
            }
            return Err(e);
        }
    };
    let result = attach_account_browser(&chromium, user_id, child, port, &token, &profile, temp).await;
    if temp {
        remove_profile_when_closed(app.clone(), user_id, profile);
    }
    result
}

async fn attach_account_browser(
    chromium: &ChromiumManager,
    user_id: i64,
    mut child: Child,
    port: Option<u16>,
    token: &str,
    profile: &Path,
    temp: bool,
) -> Result<(), String> {
    let Some(port) = port else {
        if temp {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Could not attach to the installed browser. Set the browser to Bundled browser in Settings > General".into());
        }
        if !matches!(child.try_wait(), Ok(Some(_))) {
            chromium.track(user_id, child, profile);
        }
        return Ok(());
    };

    match CdpClient::connect(port).await {
        Ok(mut cdp) => {
            let _ = cdp.set_roblosecurity(token, ".roblox.com").await;
            let _ = cdp.set_roblosecurity(token, "www.roblox.com").await;
            let _ = cdp.navigate(ROBLOX_HOME_URL).await;
            chromium.track(user_id, child, profile);
            Ok(())
        }
        Err(e) => {
            chromium.track(user_id, child, profile);
            Err(e)
        }
    }
}

fn remove_profile_when_closed(app: AppHandle, user_id: i64, profile: PathBuf) {
    tauri::async_runtime::spawn(async move {
        while app.state::<ChromiumManager>().is_tracked(user_id, &profile) {
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
        for _ in 0..15 {
            if wipe_profile_dir(&profile).is_ok() {
                return;
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    });
}

fn wipe_profile_dir(profile: &Path) -> Result<(), String> {
    if profile_in_use(profile) {
        return Err("The browser window from last time is still open. Close it and try again".into());
    }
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

fn login_profile_for(app: &AppHandle, engine: &Engine) -> Result<PathBuf, String> {
    match engine {
        Engine::Installed(browser) => ChromiumManager::installed_login_profile(app, browser.id),
        Engine::Bundled => ChromiumManager::login_profile(app),
    }
}

async fn login_browser(app: &AppHandle, settings: &SettingsStore) -> Result<(PathBuf, PathBuf), String> {
    let engine = resolve_engine(settings);
    let profile = login_profile_for(app, &engine)?;
    let binary = match engine {
        Engine::Installed(browser) => browser.path,
        Engine::Bundled => ensure_chromium_or_fallback(app).await?.0,
    };
    Ok((binary, profile))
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
    let (binary, profile) = login_browser(&app, &settings).await?;
    chromium.close_login_session();

    let persistent = settings.get_bool("Login", "PersistentProfile");

    if !persistent {
        wipe_profile_dir(&profile)?;
    }

    let start_url = if persistent {
        "about:blank"
    } else {
        ROBLOX_LOGIN_URL
    };
    let (child, port) = spawn_chrome(&binary, &profile, start_url, true).await?;
    chromium.track(LOGIN_KEY, child, &profile);

    let Some(port) = port else {
        chromium.close_login_session();
        return Err("Could not start the login browser".into());
    };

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
        if let Ok(profile) = login_profile_for(&app, &resolve_engine(&settings)) {
            let _ = wipe_profile_dir(&profile);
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

    let (binary, profile) = login_browser(&app, &settings).await?;
    chromium.close_login_session();

    let persistent = settings.get_bool("Login", "PersistentProfile");

    if !persistent {
        wipe_profile_dir(&profile)?;
    }

    let start_url = if persistent {
        "about:blank"
    } else {
        ROBLOX_LOGIN_URL
    };
    let (child, port) = spawn_chrome(&binary, &profile, start_url, true).await?;
    chromium.track(LOGIN_KEY, child, &profile);

    let Some(port) = port else {
        chromium.close_login_session();
        return Err("Could not start the login browser".into());
    };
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
        let _ = wipe_profile_dir(&profile);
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
