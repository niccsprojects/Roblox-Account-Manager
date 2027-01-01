use std::path::{Path, PathBuf};
use std::process::Child;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::data::accounts::{Account, AccountStore};
use crate::data::settings::SettingsStore;

use super::cdp::{spawn_chrome, BrowserMode, CdpClient};
use super::download::{
    ensure_chromium, ensure_chromium_or_fallback, is_installed, reinstall_chromium,
    with_download_hint,
};
use super::installed::{find_installed_browsers, resolve_engine, Engine};
use super::manager::{profile_in_use, ChromiumManager, LOGIN_KEY};

const ROBLOX_LOGIN_URL: &str = "https://www.roblox.com/login";
const ROBLOX_HOME_URL: &str = "https://www.roblox.com/home";
const WINDOW_STILL_OPEN: &str =
    "The browser window from last time is still open. Close it and try again";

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

    let (child, port) = match spawn_chrome(&binary, &profile, "about:blank", BrowserMode::Controlled).await {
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
        return Err(WINDOW_STILL_OPEN.into());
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

async fn wait_until_closed(profile: &Path, child: &mut Child) -> bool {
    for _ in 0..100 {
        if matches!(child.try_wait(), Ok(Some(_))) && !profile_in_use(profile) {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    false
}

async fn take_login(binary: &Path, profile: &Path) -> Result<Option<String>, String> {
    let (mut child, port) =
        spawn_chrome(binary, profile, "about:blank", BrowserMode::Hidden).await?;
    let taken = async {
        let port = port.ok_or("Could not start the login browser")?;
        let mut cdp = CdpClient::connect(port).await?;
        let cookie = cdp.get_roblosecurity().await?;
        cdp.delete_roblosecurity(".roblox.com").await?;
        cdp.delete_roblosecurity("www.roblox.com").await?;
        cdp.close_browser().await;
        Ok(cookie)
    }
    .await;
    if taken.is_err() || !wait_until_closed(profile, &mut child).await {
        let _ = child.kill();
        let _ = child.wait();
    }
    taken
}

fn is_signed_in_title(title: &str) -> bool {
    title.starts_with("Home - Roblox")
}

#[cfg(target_os = "windows")]
fn signed_in_window(pid: Option<u32>) -> Option<windows_sys::Win32::Foundation::HWND> {
    crate::platform::windows::find_window_by_title(pid?, is_signed_in_title)
}

async fn wait_for_login_window(chromium: &ChromiumManager, attempt: u64) -> bool {
    #[cfg(target_os = "windows")]
    let mut asked_to_close = false;
    #[cfg(target_os = "macos")]
    let mut had_window = false;
    while chromium.login_attempt() == attempt {
        if !chromium.is_alive(LOGIN_KEY) {
            return true;
        }
        #[cfg(target_os = "windows")]
        if !asked_to_close && signed_in_window(chromium.login_pid()).is_some() {
            tokio::time::sleep(Duration::from_secs(2)).await;
            if let Some(hwnd) = signed_in_window(chromium.login_pid()) {
                crate::platform::windows::ask_window_to_close(hwnd);
                asked_to_close = true;
            }
        }
        #[cfg(target_os = "macos")]
        if let Some(pid) = chromium.login_pid() {
            let has_window = crate::platform::macos::has_open_window(pid);
            if had_window && !has_window {
                crate::platform::macos::ask_process_to_quit(pid);
            }
            had_window = has_window;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    false
}

#[tauri::command]
pub async fn open_login_browser(
    app: AppHandle,
    chromium: State<'_, ChromiumManager>,
    settings: State<'_, SettingsStore>,
) -> Result<(), String> {
    let (binary, profile) = login_browser(&app, &settings).await?;
    chromium.close_login_session();
    let attempt = chromium.login_attempt();

    for _ in 0..50 {
        if !profile_in_use(&profile) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    if profile_in_use(&profile) {
        return Err(WINDOW_STILL_OPEN.into());
    }

    let persistent = settings.get_bool("Login", "PersistentProfile");
    if !persistent {
        wipe_profile_dir(&profile)?;
    } else if profile.exists() {
        take_login(&binary, &profile).await?;
    }
    if chromium.login_attempt() != attempt {
        return Ok(());
    }

    let (child, _) = spawn_chrome(&binary, &profile, ROBLOX_LOGIN_URL, BrowserMode::Plain).await?;
    chromium.track(LOGIN_KEY, child, &profile);

    let app_task = app.clone();
    tauri::async_runtime::spawn(async move {
        let chromium = app_task.state::<ChromiumManager>();
        if !wait_for_login_window(&chromium, attempt).await {
            return;
        }
        let taken = take_login(&binary, &profile).await;
        if !persistent {
            let _ = wipe_profile_dir(&profile);
        }
        if chromium.login_attempt() != attempt {
            return;
        }
        match taken {
            Ok(Some(cookie)) => {
                chromium.set_login_cookie(Some(cookie));
                let _ = app_task.emit("browser-login-detected", ());
            }
            Ok(None) => {
                let _ = app_task.emit("browser-login-empty", None::<String>);
            }
            Err(error) => {
                let _ = app_task.emit("browser-login-empty", Some(error));
            }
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
    let (child, port) = spawn_chrome(&binary, &profile, start_url, BrowserMode::Controlled).await?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_page_after_signing_in_closes_the_window() {
        assert!(is_signed_in_title("Home - Roblox - Google Chrome"));
        for title in ["Log in to Roblox - Google Chrome", "Roblox - Google Chrome", ""] {
            assert!(!is_signed_in_title(title));
        }
    }

    #[tokio::test]
    #[ignore = "starts an installed browser"]
    async fn a_login_is_read_once_after_the_browser_was_closed() {
        let browser = super::super::installed::find_installed_browsers().remove(0);
        let profile = std::env::temp_dir().join(format!("ram-login-{}", std::process::id()));
        let (mut child, port) =
            spawn_chrome(&browser.path, &profile, "about:blank", BrowserMode::Hidden).await.unwrap();
        let mut cdp = CdpClient::connect(port.unwrap()).await.unwrap();
        let cookie = serde_json::json!({
            "name": ".ROBLOSECURITY", "value": "test-value", "domain": ".roblox.com", "path": "/",
            "secure": true, "httpOnly": true, "expires": 4_000_000_000_u64,
        });
        cdp.send("Network.setCookie", cookie).await.unwrap();
        cdp.close_browser().await;
        assert!(wait_until_closed(&profile, &mut child).await);
        assert_eq!(take_login(&browser.path, &profile).await.unwrap().as_deref(), Some("test-value"));
        assert_eq!(take_login(&browser.path, &profile).await.unwrap(), None);
        wipe_profile_dir(&profile).unwrap();
    }

    #[cfg(target_os = "macos")]
    #[tokio::test]
    #[ignore = "starts an installed browser"]
    async fn closing_the_window_is_enough_to_read_the_login() {
        let browser = super::super::installed::find_installed_browsers().remove(0);
        let profile = std::env::temp_dir().join(format!("ram-login-window-{}", std::process::id()));
        let (child, port) =
            spawn_chrome(&browser.path, &profile, "about:blank", BrowserMode::Controlled).await.unwrap();
        let mut cdp = CdpClient::connect(port.unwrap()).await.unwrap();
        let cookie = serde_json::json!({
            "name": ".ROBLOSECURITY", "value": "test-value", "domain": ".roblox.com", "path": "/",
            "secure": true, "httpOnly": true, "expires": 4_000_000_000_u64,
        });
        cdp.send("Network.setCookie", cookie).await.unwrap();

        let chromium = ChromiumManager::new();
        chromium.track(LOGIN_KEY, child, &profile);
        let attempt = chromium.login_attempt();
        let close_window = async {
            tokio::time::sleep(Duration::from_secs(3)).await;
            assert!(chromium.is_alive(LOGIN_KEY));
            let _ = cdp.send("Page.close", serde_json::json!({})).await;
        };
        let wait = tokio::time::timeout(
            Duration::from_secs(20),
            wait_for_login_window(&chromium, attempt),
        );
        let (closed, ()) = tokio::join!(wait, close_window);
        chromium.close_login_session();
        assert_eq!(closed, Ok(true));
        assert_eq!(take_login(&browser.path, &profile).await.unwrap().as_deref(), Some("test-value"));
        wipe_profile_dir(&profile).unwrap();
    }
}
