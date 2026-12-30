fn has_trusted_source(headers: &axum::http::HeaderMap) -> bool {
    let machine_name = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok();
    let all = |name: &str, accept: &dyn Fn(&str) -> bool| {
        headers
            .get_all(name)
            .iter()
            .all(|value| value.to_str().is_ok_and(accept))
    };
    all("host", &|host| {
        crate::request_origin::is_known_host(host, machine_name.as_deref())
    }) && all("origin", &crate::request_origin::is_local_origin)
}

fn password_accepted(password: &str, always_required: bool, provided: Option<&str>) -> bool {
    if password.is_empty() {
        return !always_required;
    }
    password.len() >= 6 && provided == Some(password)
}

fn password_from_query(query: &str) -> Option<String> {
    query.split('&').find_map(|entry| {
        let (key, value) = entry.split_once('=').unwrap_or((entry, ""));
        if !key.eq_ignore_ascii_case("password") {
            return None;
        }
        let raw = value.replace('+', " ");
        Some(
            urlencoding::decode(&raw)
                .map(|v| v.into_owned())
                .unwrap_or(raw),
        )
    })
}

async fn external_check(
    Extension(state): Extension<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let path = req.uri().path().to_string();
    let is_v2 = path.starts_with("/v2/");
    let is_public = path.eq_ignore_ascii_case("/Running")
        || path.eq_ignore_ascii_case("/v2/Running")
        || path.eq_ignore_ascii_case("/Port")
        || path.eq_ignore_ascii_case("/v2/Port");

    let allow_external = state.settings.get_bool("WebServer", "AllowExternalConnections");

    if !allow_external {
        if let Some(addr) = req.extensions().get::<axum::extract::ConnectInfo<SocketAddr>>() {
            let ip = addr.ip();
            if !ip.is_loopback() {
                return reply(403, "External connections are not allowed", is_v2);
            }
        }
    }

    if !has_trusted_source(req.headers()) {
        return reply(403, "Requests from this host or origin are not allowed", is_v2);
    }

    let password = state.settings.get_string("WebServer", "Password");
    let always_required = state
        .settings
        .get_bool("WebServer", "EveryRequestRequiresPassword");
    let provided = password_from_query(req.uri().query().unwrap_or_default());
    if !is_public && !password_accepted(&password, always_required, provided.as_deref()) {
        return reply(
            401,
            "Invalid Password, make sure your password contains 6 or more characters",
            is_v2,
        );
    }

    next.run(req).await
}

