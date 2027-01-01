const WEBSERVER_DISABLED_ERR: &str = "Web server is disabled in this build";

#[derive(Debug, Clone, serde::Serialize)]
struct WebServerStatusResponse {
    running: bool,
    port: u16,
}

#[cfg(feature = "webserver")]
#[tauri::command]
async fn start_web_server(app: tauri::AppHandle) -> Result<u16, String> {
    let accounts: &'static AccountStore =
        unsafe { &*(app.state::<AccountStore>().inner() as *const AccountStore) };
    let settings: &'static SettingsStore =
        unsafe { &*(app.state::<SettingsStore>().inner() as *const SettingsStore) };
    api::server::start(accounts, settings).await
}

#[cfg(not(feature = "webserver"))]
#[tauri::command]
async fn start_web_server(_app: tauri::AppHandle) -> Result<u16, String> {
    Err(WEBSERVER_DISABLED_ERR.into())
}

#[cfg(feature = "webserver")]
#[tauri::command]
fn stop_web_server() -> Result<(), String> {
    api::server::stop()
}

#[cfg(not(feature = "webserver"))]
#[tauri::command]
fn stop_web_server() -> Result<(), String> {
    Err(WEBSERVER_DISABLED_ERR.into())
}

#[cfg(feature = "webserver")]
#[tauri::command]
fn get_web_server_status() -> Result<WebServerStatusResponse, String> {
    Ok(WebServerStatusResponse {
        running: api::server::is_running(),
        port: api::server::get_port(),
    })
}

#[cfg(not(feature = "webserver"))]
#[tauri::command]
fn get_web_server_status() -> Result<WebServerStatusResponse, String> {
    Ok(WebServerStatusResponse {
        running: false,
        port: 0,
    })
}

#[tauri::command]
fn open_repo_url() -> Result<(), String> {
    open_external_url("https://github.com/niccsprojects/Roblox-Account-Manager")
}

fn open_external_url(url: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        return platform::windows::launch_url(url);
    }

    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(url)
            .spawn()
            .map_err(|e| format!("Failed to open URL: {}", e))?;
        return Ok(());
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map_err(|e| format!("Failed to open URL: {}", e))?;
        return Ok(());
    }

    #[allow(unreachable_code)]
    Err("Opening URL is not supported on this platform".into())
}

#[tauri::command]
fn sync_windows_navbar_theme(
    app: tauri::AppHandle,
    settings: tauri::State<'_, SettingsStore>,
    theme_store: tauri::State<'_, ThemeStore>,
) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let enable_theme_sync = settings.get_bool("General", "ThemeWindowsNavbar");
        let target_theme = if enable_theme_sync {
            let theme = theme_store.get()?;
            Some(if theme.dark_top_bar {
                tauri::Theme::Dark
            } else {
                tauri::Theme::Light
            })
        } else {
            None
        };

        for window in app.webview_windows().values() {
            let _ = window.set_theme(target_theme.clone());
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = app;
        let _ = settings;
        let _ = theme_store;
    }

    Ok(())
}

#[tauri::command]
fn move_window_to_pointer(window: tauri::WebviewWindow, grab_x: f64, grab_y: f64) {
    #[cfg(target_os = "macos")]
    platform::macos::move_window_to_pointer(&window, grab_x, grab_y);

    #[cfg(not(target_os = "macos"))]
    {
        let _ = window;
        let _ = grab_x;
        let _ = grab_y;
    }
}
