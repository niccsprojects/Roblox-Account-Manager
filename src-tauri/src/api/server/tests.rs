#[cfg(test)]
mod tests {
    use super::*;

    const PASSWORD: &str = "secret+1";
    const GET_ROUTES: &[&str] = &[
        "GetAccounts",
        "GetAccountsJson",
        "ImportCookie",
        "GetCookie",
        "GetCSRFToken",
        "LaunchAccount",
        "FollowUser",
        "SetServer",
        "SetRecommendedServer",
        "GetAlias",
        "GetDescription",
        "GetField",
        "GetBlockedList",
    ];
    const POST_ROUTES: &[&str] = &[
        "SetField",
        "RemoveField",
        "SetAlias",
        "SetDescription",
        "AppendDescription",
        "SetAvatar",
        "BlockUser",
        "UnblockUser",
        "UnblockEveryone",
    ];

    struct TestServer {
        base: String,
        port: u16,
        client: reqwest::Client,
        settings: &'static SettingsStore,
    }

    impl TestServer {
        async fn start(name: &str, password: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("ram-web-api-{}-{}", name, std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let settings: &'static SettingsStore =
                Box::leak(Box::new(SettingsStore::new(dir.join("settings.ini"))));
            let accounts: &'static AccountStore =
                Box::leak(Box::new(AccountStore::new(dir.join("accounts.json"))));
            settings.set("WebServer", "Password", password).unwrap();

            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let local_addr = listener.local_addr().unwrap();
            let port = local_addr.port();
            let base = format!("http://{}", local_addr);
            let app = build_router(AppState {
                accounts,
                settings,
                port,
            });
            tokio::spawn(async move {
                axum::serve(
                    listener,
                    app.into_make_service_with_connect_info::<SocketAddr>(),
                )
                .await
                .unwrap();
            });
            let client = reqwest::Client::builder().no_proxy().build().unwrap();
            Self {
                base,
                port,
                client,
                settings,
            }
        }

        async fn send(
            &self,
            method: reqwest::Method,
            path: &str,
            header: Option<(&str, &str)>,
        ) -> (u16, String) {
            let mut request = self.client.request(method, format!("{}{}", self.base, path));
            if let Some((name, value)) = header {
                request = request.header(name, value);
            }
            let response = request.send().await.unwrap();
            (response.status().as_u16(), response.text().await.unwrap())
        }
    }

    fn all_routes() -> impl Iterator<Item = (reqwest::Method, String)> {
        let get = GET_ROUTES.iter().map(|r| (reqwest::Method::GET, *r));
        let post = POST_ROUTES.iter().map(|r| (reqwest::Method::POST, *r));
        get.chain(post)
            .flat_map(|(m, r)| [(m.clone(), format!("/{r}")), (m, format!("/v2/{r}"))])
    }

    #[tokio::test]
    async fn every_route_needs_the_password_and_a_permission() {
        let server = TestServer::start("password", PASSWORD).await;
        for (method, path) in all_routes() {
            for query in ["", "?Password=", "?Password=wrong-password"] {
                let (status, body) = server.send(method.clone(), &format!("{path}{query}"), None).await;
                assert_eq!(status, 401, "{path}{query}");
                assert!(body.contains("Invalid Password"), "{path}{query}: {body}");
            }
            let (status, body) = server
                .send(method, &format!("{path}?password=secret%2B1"), None)
                .await;
            assert_eq!(status, 401, "{path}");
            assert!(body.contains("is disabled"), "{path}: {body}");
        }
    }

    #[tokio::test]
    async fn liveness_and_allowed_requests_keep_their_format() {
        let server = TestServer::start("format", PASSWORD).await;
        let get = reqwest::Method::GET;
        assert_eq!(
            server.send(get.clone(), "/Running", None).await,
            (200, "true".to_string())
        );
        let (status, body) = server.send(get.clone(), "/v2/Running", None).await;
        assert_eq!(status, 200);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&body).unwrap(),
            serde_json::json!({ "Success": true, "Message": "Roblox Account Manager is running" })
        );
        server
            .settings
            .set("WebServer", "AllowGetAccounts", "true")
            .unwrap();
        assert_eq!(
            server.send(get, "/GetAccountsJson?Password=secret%2B1", None).await,
            (200, "[]".to_string())
        );
    }

    #[tokio::test]
    async fn foreign_pages_and_hosts_are_refused_everywhere() {
        let server = TestServer::start("origin", PASSWORD).await;
        let routes = all_routes().chain([(reqwest::Method::GET, "/Running".to_string())]);
        for (method, path) in routes {
            let path = format!("{path}?Password=secret%2B1");
            for header in [
                ("origin", "https://example.com"),
                ("origin", "null"),
                ("host", "example.com:7963"),
            ] {
                let (status, _) = server.send(method.clone(), &path, Some(header)).await;
                assert_eq!(status, 403, "{path} {header:?}");
            }
        }
        let local = Some(("origin", "http://localhost:3000"));
        let (status, _) = server.send(reqwest::Method::GET, "/Running", local).await;
        assert_eq!(status, 200);
        let (status, _) = server.send(reqwest::Method::GET, "/Port", local).await;
        assert_eq!(status, 200);
    }

    #[tokio::test]
    async fn port_endpoint_returns_bound_port_without_password_and_checks_origin() {
        let server = TestServer::start("port-endpoint", PASSWORD).await;
        let get = reqwest::Method::GET;
        assert_eq!(
            server.send(get.clone(), "/Port", None).await,
            (200, server.port.to_string())
        );
        let (status, body) = server.send(get.clone(), "/v2/Port", None).await;
        assert_eq!(status, 200);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&body).unwrap(),
            serde_json::json!({ "Success": true, "Message": server.port.to_string() })
        );
        let (status, _) = server
            .send(get, "/Port", Some(("origin", "https://example.com")))
            .await;
        assert_eq!(status, 403);
    }

    #[tokio::test]
    async fn bind_with_fallback_uses_preferred_when_free() {
        let probe = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let free_port = probe.local_addr().unwrap().port();
        drop(probe);

        let (listener, bound_port) = bind_with_fallback([127, 0, 0, 1], free_port, true)
            .await
            .unwrap();
        assert_eq!(bound_port, free_port);
        assert_eq!(listener.local_addr().unwrap().port(), free_port);
    }

    #[tokio::test]
    async fn bind_with_fallback_fails_when_busy_and_disabled() {
        let blocker = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let busy_port = blocker.local_addr().unwrap().port();

        let err = bind_with_fallback([127, 0, 0, 1], busy_port, false)
            .await
            .unwrap_err();
        assert!(err.contains("Failed to bind"), "unexpected error: {err}");
        drop(blocker);
    }

    #[tokio::test]
    async fn bind_with_fallback_scans_next_port_and_ephemeral_when_range_exhausted() {
        // Pick a contiguous block of 21 free ports by probing from a random high port.
        let mut base_port = None;
        let mut holders = Vec::new();
        for start_candidate in (32000u16..55000).step_by(31) {
            holders.clear();
            let mut all_ok = true;
            for offset in 0..=FALLBACK_PORT_SCAN_RANGE {
                match tokio::net::TcpListener::bind(SocketAddr::from((
                    [127, 0, 0, 1],
                    start_candidate + offset,
                )))
                .await
                {
                    Ok(l) => holders.push(l),
                    Err(_) => {
                        all_ok = false;
                        break;
                    }
                }
            }
            if all_ok {
                base_port = Some(start_candidate);
                break;
            }
        }
        let base = base_port.expect("could not find 21 contiguous free ports for test");

        // All 21 ports (base..=base+20) are occupied -> must fall back to an OS ephemeral port.
        let (ephemeral_listener, ephemeral_port) = bind_with_fallback([127, 0, 0, 1], base, true)
            .await
            .unwrap();
        assert!(ephemeral_port > 0);
        assert!(
            ephemeral_port < base || ephemeral_port > base + FALLBACK_PORT_SCAN_RANGE,
            "expected ephemeral port outside occupied range {base}..={}, got {ephemeral_port}",
            base + FALLBACK_PORT_SCAN_RANGE
        );
        drop(ephemeral_listener);

        // Free base+1 while keeping base occupied -> must pick base+1.
        holders.remove(1);
        let (next_listener, next_port) = bind_with_fallback([127, 0, 0, 1], base, true)
            .await
            .unwrap();
        assert_eq!(next_port, base + 1);
        drop(next_listener);
        drop(holders);
    }

    #[tokio::test]
    async fn start_writes_port_file_and_stop_removes_it() {
        static RUNTIME_TEST_LOCK: std::sync::LazyLock<tokio::sync::Mutex<()>> =
            std::sync::LazyLock::new(|| tokio::sync::Mutex::new(()));
        let _guard = RUNTIME_TEST_LOCK.lock().await;

        let dir = std::env::temp_dir().join(format!("ram-web-portfile-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let settings: &'static SettingsStore =
            Box::leak(Box::new(SettingsStore::new(dir.join("settings.ini"))));
        let accounts: &'static AccountStore =
            Box::leak(Box::new(AccountStore::new(dir.join("accounts.json"))));
        let port_file = dir.join("webserver_port.txt");

        // Verify default AutoAssignPortIfBusy is ON.
        assert!(auto_assign_port_enabled(settings));
        assert!(settings.get_bool("WebServer", "AutoAssignPortIfBusy"));

        // Hold a preferred port busy so start_with_port_file exercises fallback + port file write.
        let blocker = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let busy_port = blocker.local_addr().unwrap().port();
        settings
            .set("WebServer", "WebServerPort", &busy_port.to_string())
            .unwrap();

        let bound_port = start_with_port_file(accounts, settings, port_file.clone())
            .await
            .unwrap();
        assert_ne!(bound_port, busy_port);
        assert_eq!(get_port(), bound_port);
        assert!(is_running());
        assert_eq!(
            std::fs::read_to_string(&port_file).unwrap(),
            bound_port.to_string()
        );

        // Verify live /Port endpoint matches bound_port.
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let resp = client
            .get(format!("http://127.0.0.1:{}/Port", bound_port))
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status().as_u16(), 200);
        assert_eq!(resp.text().await.unwrap(), bound_port.to_string());

        stop().unwrap();
        assert!(!is_running());
        assert!(!port_file.exists());
        drop(blocker);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn password_rules() {
        assert!(password_accepted("", false, None));
        assert!(!password_accepted("", true, None));
        assert!(!password_accepted("", true, Some("")));
        assert!(!password_accepted("short", false, Some("short")));
        assert!(!password_accepted("long-enough", false, None));
        assert!(!password_accepted("long-enough", false, Some("other")));
        assert!(password_accepted("long-enough", false, Some("long-enough")));
        assert_eq!(password_from_query("a=1&PASSWORD=a+b%21").as_deref(), Some("a b!"));
        assert_eq!(password_from_query("account=password"), None);
    }
}
