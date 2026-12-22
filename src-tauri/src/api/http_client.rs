use std::sync::LazyLock;
use std::time::Duration;

fn api_client_builder() -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
        .pool_idle_timeout(Duration::from_secs(30))
}

static API_CLIENT: LazyLock<reqwest::Client> =
    LazyLock::new(|| api_client_builder().build().unwrap());

static GAME_JOIN_CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    api_client_builder()
        .user_agent("Roblox/WinInet")
        .build()
        .unwrap()
});

pub(crate) fn api_client() -> reqwest::Client {
    API_CLIENT.clone()
}

pub(crate) fn game_join_client() -> reqwest::Client {
    GAME_JOIN_CLIENT.clone()
}
