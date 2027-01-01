const DEFAULT_WEB_SERVER_PORT: u16 = 7963;
const FALLBACK_PORT_SCAN_RANGE: u16 = 20;

fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/Running", get(v1_running))
        .route("/v2/Running", get(v2_running))
        .route("/Port", get(v1_port))
        .route("/v2/Port", get(v2_port))
        .route("/GetAccounts", get(v1_get_accounts))
        .route("/v2/GetAccounts", get(v2_get_accounts))
        .route("/GetAccountsJson", get(v1_get_accounts_json))
        .route("/v2/GetAccountsJson", get(v2_get_accounts_json))
        .route("/ImportCookie", get(v1_import_cookie))
        .route("/v2/ImportCookie", get(v2_import_cookie))
        .route("/GetCookie", get(v1_get_cookie))
        .route("/v2/GetCookie", get(v2_get_cookie))
        .route("/GetCSRFToken", get(v1_get_csrf_token))
        .route("/v2/GetCSRFToken", get(v2_get_csrf_token))
        .route("/LaunchAccount", get(v1_launch_account))
        .route("/v2/LaunchAccount", get(v2_launch_account))
        .route("/FollowUser", get(v1_follow_user))
        .route("/v2/FollowUser", get(v2_follow_user))
        .route("/SetServer", get(v1_set_server))
        .route("/v2/SetServer", get(v2_set_server))
        .route("/SetRecommendedServer", get(v1_set_recommended_server))
        .route("/v2/SetRecommendedServer", get(v2_set_recommended_server))
        .route("/GetAlias", get(v1_get_alias))
        .route("/v2/GetAlias", get(v2_get_alias))
        .route("/GetDescription", get(v1_get_description))
        .route("/v2/GetDescription", get(v2_get_description))
        .route("/GetField", get(v1_get_field))
        .route("/v2/GetField", get(v2_get_field))
        .route("/SetField", post(v1_set_field))
        .route("/v2/SetField", post(v2_set_field))
        .route("/RemoveField", post(v1_remove_field))
        .route("/v2/RemoveField", post(v2_remove_field))
        .route("/SetAlias", post(v1_set_alias))
        .route("/v2/SetAlias", post(v2_set_alias))
        .route("/SetDescription", post(v1_set_description))
        .route("/v2/SetDescription", post(v2_set_description))
        .route("/AppendDescription", post(v1_append_description))
        .route("/v2/AppendDescription", post(v2_append_description))
        .route("/SetAvatar", post(v1_set_avatar))
        .route("/v2/SetAvatar", post(v2_set_avatar))
        .route("/BlockUser", post(v1_block_user))
        .route("/v2/BlockUser", post(v2_block_user))
        .route("/UnblockUser", post(v1_unblock_user))
        .route("/v2/UnblockUser", post(v2_unblock_user))
        .route("/GetBlockedList", get(v1_get_blocked_list))
        .route("/v2/GetBlockedList", get(v2_get_blocked_list))
        .route("/UnblockEveryone", post(v1_unblock_everyone))
        .route("/v2/UnblockEveryone", post(v2_unblock_everyone))
        .layer(middleware::from_fn_with_state((), external_check))
        .layer(Extension(state))
}

fn is_port_busy_error(err: &std::io::Error) -> bool {
    match err.kind() {
        std::io::ErrorKind::AddrInUse => true,
        #[cfg(target_os = "windows")]
        std::io::ErrorKind::PermissionDenied => true,
        _ => false,
    }
}

fn configured_port(settings: &SettingsStore) -> u16 {
    match settings.get_int("WebServer", "WebServerPort") {
        Some(p) if (1..=u16::MAX as i64).contains(&p) => p as u16,
        _ => DEFAULT_WEB_SERVER_PORT,
    }
}

fn auto_assign_port_enabled(settings: &SettingsStore) -> bool {
    settings
        .get("WebServer", "AutoAssignPortIfBusy")
        .ok()
        .flatten()
        .map(|v| !v.eq_ignore_ascii_case("false"))
        .unwrap_or(true)
}

async fn bind_with_fallback(
    bind_ip: [u8; 4],
    preferred_port: u16,
    auto_assign: bool,
) -> Result<(tokio::net::TcpListener, u16), String> {
    let primary_addr: SocketAddr = (bind_ip, preferred_port).into();
    match tokio::net::TcpListener::bind(primary_addr).await {
        Ok(listener) => {
            let actual_port = listener
                .local_addr()
                .map_err(|e| format!("Failed to determine bound port: {}", e))?
                .port();
            return Ok((listener, actual_port));
        }
        Err(e) if !auto_assign || !is_port_busy_error(&e) => {
            return Err(format!("Failed to bind to {}: {}", primary_addr, e));
        }
        Err(e) => {
            eprintln!(
                "Web server: preferred port {} unavailable ({}), scanning fallback ports",
                preferred_port, e
            );
        }
    }

    for offset in 1..=FALLBACK_PORT_SCAN_RANGE {
        let Some(candidate) = preferred_port.checked_add(offset) else {
            break;
        };
        let addr: SocketAddr = (bind_ip, candidate).into();
        match tokio::net::TcpListener::bind(addr).await {
            Ok(listener) => {
                let actual_port = listener
                    .local_addr()
                    .map_err(|e| format!("Failed to determine bound port: {}", e))?
                    .port();
                return Ok((listener, actual_port));
            }
            Err(e) if is_port_busy_error(&e) => continue,
            Err(e) => return Err(format!("Failed to bind to {}: {}", addr, e)),
        }
    }

    let ephemeral_addr: SocketAddr = (bind_ip, 0).into();
    let listener = tokio::net::TcpListener::bind(ephemeral_addr)
        .await
        .map_err(|e| {
            format!(
                "Failed to bind to ephemeral port {} after preferred port {} was busy: {}",
                ephemeral_addr, preferred_port, e
            )
        })?;
    let actual_port = listener
        .local_addr()
        .map_err(|e| format!("Failed to determine bound port: {}", e))?
        .port();
    Ok((listener, actual_port))
}

fn write_port_file(path: &std::path::Path, port: u16) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let content = port.to_string();
    if let Err(e) = crate::data::atomic_file::write_without_backup(path, content.as_bytes()) {
        eprintln!(
            "Web server: failed to write port file {}: {}",
            path.display(),
            e
        );
    }
}

fn remove_port_file(path: &std::path::Path) {
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => {
            eprintln!(
                "Web server: failed to remove port file {}: {}",
                path.display(),
                e
            );
        }
    }
}

pub async fn start(
    accounts: &'static AccountStore,
    settings: &'static SettingsStore,
) -> Result<u16, String> {
    start_with_port_file(
        accounts,
        settings,
        crate::data::settings::get_webserver_port_path(),
    )
    .await
}

async fn start_with_port_file(
    accounts: &'static AccountStore,
    settings: &'static SettingsStore,
    port_file: std::path::PathBuf,
) -> Result<u16, String> {
    {
        let guard = SERVER_STATE.lock().map_err(|e| e.to_string())?;
        if guard.is_some() {
            return Err("Web server is already running".into());
        }
    }

    let preferred_port = configured_port(settings);
    let auto_assign = auto_assign_port_enabled(settings);
    let allow_external = settings.get_bool("WebServer", "AllowExternalConnections");

    let bind_ip: [u8; 4] = if allow_external {
        [0, 0, 0, 0]
    } else {
        [127, 0, 0, 1]
    };

    let (listener, actual_port) = bind_with_fallback(bind_ip, preferred_port, auto_assign).await?;
    let bound_addr = listener
        .local_addr()
        .map_err(|e| format!("Failed to determine bound address: {}", e))?;

    let state = AppState {
        accounts,
        settings,
        port: actual_port,
    };

    let app = build_router(state);
    let (shutdown_tx, mut shutdown_rx) = watch::channel(false);

    {
        let mut guard = SERVER_STATE.lock().map_err(|e| e.to_string())?;
        if guard.is_some() {
            return Err("Web server is already running".into());
        }
        *guard = Some(ServerHandle {
            shutdown_tx,
            port: actual_port,
            port_file: port_file.clone(),
        });
    }

    tokio::spawn(async move {
        axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(async move {
            while !*shutdown_rx.borrow_and_update() {
                if shutdown_rx.changed().await.is_err() {
                    break;
                }
            }
        })
        .await
        .ok();
    });

    write_port_file(&port_file, actual_port);

    if actual_port != preferred_port {
        eprintln!(
            "Web server: preferred port {} was busy; bound to port {} instead",
            preferred_port, actual_port
        );
    }
    eprintln!(
        "Web server listening on {} (port file: {})",
        bound_addr,
        port_file.display()
    );

    Ok(actual_port)
}

pub fn stop() -> Result<(), String> {
    let mut guard = SERVER_STATE.lock().map_err(|e| e.to_string())?;
    match guard.take() {
        Some(handle) => {
            let _ = handle.shutdown_tx.send(true);
            remove_port_file(&handle.port_file);
            eprintln!("Web server stopped (was on port {})", handle.port);
            Ok(())
        }
        None => Err("Web server is not running".into()),
    }
}

pub fn is_running() -> bool {
    SERVER_STATE
        .lock()
        .map(|g| g.is_some())
        .unwrap_or(false)
}

pub fn get_port() -> u16 {
    SERVER_STATE
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|h| h.port))
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize)]
pub struct WebServerStatus {
    pub running: bool,
    pub port: u16,
}
