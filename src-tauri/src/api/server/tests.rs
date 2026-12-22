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
            let base = format!("http://{}", listener.local_addr().unwrap());
            let app = build_router(AppState { accounts, settings });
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
