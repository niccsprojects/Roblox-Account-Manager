fn host_of(url: &str) -> Option<String> {
    reqwest::Url::parse(url)
        .ok()?
        .host_str()
        .map(|host| host.to_ascii_lowercase())
}

pub(crate) fn is_local_origin(origin: &str) -> bool {
    let origin = origin.trim().to_ascii_lowercase();
    (origin.starts_with("http://") || origin.starts_with("https://"))
        && matches!(host_of(&origin).as_deref(), Some("localhost" | "127.0.0.1"))
}

#[cfg(feature = "webserver")]
pub(crate) fn is_known_host(host: &str, machine_name: Option<&str>) -> bool {
    let Some(name) = host_of(&format!("http://{}", host.trim())) else {
        return false;
    };
    let is_ip = name
        .trim_matches(['[', ']'])
        .parse::<std::net::IpAddr>()
        .is_ok();
    let is_machine = machine_name
        .map(|machine| machine.trim().to_ascii_lowercase())
        .filter(|machine| !machine.is_empty())
        .is_some_and(|machine| name == machine || name == format!("{}.local", machine));
    name == "localhost" || is_ip || is_machine
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_loopback_pages_are_local() {
        for origin in ["http://localhost", "http://localhost:3000", "https://127.0.0.1:8443"] {
            assert!(is_local_origin(origin), "{origin}");
        }
        for origin in [
            "https://example.com",
            "http://localhost.example.com",
            "http://localhost@example.com",
            "http://192.168.1.5",
            "chrome-extension://abc",
            "null",
            "",
        ] {
            assert!(!is_local_origin(origin), "{origin}");
        }
    }

    #[cfg(feature = "webserver")]
    #[test]
    fn hosts_that_need_public_dns_are_unknown() {
        for host in ["localhost:7963", "127.0.0.1:7963", "[::1]:7963", "192.168.1.5:7963", "MY-PC:7963", "my-pc.local"] {
            assert!(is_known_host(host, Some("My-PC")), "{host}");
        }
        for host in ["example.com:7963", "localhost.example.com", "my-pc.example.com", "127.0.0.1.example.com", ""] {
            assert!(!is_known_host(host, Some("My-PC")), "{host}");
        }
        assert!(!is_known_host("my-pc", None));
    }
}
