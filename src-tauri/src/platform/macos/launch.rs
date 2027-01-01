pub fn build_launch_url(
    ticket: &str,
    place_id: i64,
    job_id: &str,
    browser_tracker_id: &str,
    launch_data: &str,
    follow_user: bool,
    join_vip: bool,
    access_code: &str,
    link_code: &str,
    is_teleport: bool,
) -> String {
    let launch_time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();

    let ld_param = if launch_data.is_empty() {
        String::new()
    } else {
        format!("&launchData={}", urlencoding::encode(launch_data))
    };

    let place_launcher_url = if join_vip {
        let access_param = if access_code.is_empty() {
            String::new()
        } else {
            format!("&accessCode={}", urlencoding::encode(access_code))
        };
        let link_param = if link_code.is_empty() {
            String::new()
        } else {
            format!("&linkCode={}", urlencoding::encode(link_code))
        };
        format!(
            "https://assetgame.roblox.com/game/PlaceLauncher.ashx?request=RequestPrivateGame&placeId={}{}{}{}",
            place_id, access_param, link_param, ld_param
        )
    } else if follow_user {
        format!(
            "https://assetgame.roblox.com/game/PlaceLauncher.ashx?request=RequestFollowUser&userId={}{}",
            place_id, ld_param
        )
    } else {
        let req = if job_id.is_empty() {
            "RequestGame"
        } else {
            "RequestGameJob"
        };
        let gid = if job_id.is_empty() {
            String::new()
        } else {
            format!("&gameId={}", job_id)
        };
        let tp = if is_teleport { "&isTeleport=true" } else { "" };
        format!(
            "https://assetgame.roblox.com/game/PlaceLauncher.ashx?request={}&browserTrackerId={}&placeId={}{}&isPlayTogetherGame=false{}{}",
            req, browser_tracker_id, place_id, gid, tp, ld_param
        )
    };

    format!(
        "roblox-player:1+launchmode:play+gameinfo:{}+launchtime:{}+placelauncherurl:{}+browsertrackerid:{}+robloxLocale:en_us+gameLocale:en_us+channel:+LaunchExp:InApp",
        ticket,
        launch_time,
        urlencoding::encode(&place_launcher_url),
        browser_tracker_id
    )
}

pub fn launch_url(url: &str) -> Result<(), String> {
    pre_launch_multi_step();

    if get_roblox_pids().is_empty() {
        if let Some(home) = home_dir() {
            let _ = std::fs::remove_dir_all(client_homes(&home));
        }
    } else if MULTI_ROBLOX_ENABLED.load(Ordering::Relaxed) {
        return launch_another_client(url);
    }

    Command::new("open")
        .arg(url)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Failed to launch Roblox URL: {}", e))
}

fn launch_another_client(url: &str) -> Result<(), String> {
    let executable = Path::new(&get_roblox_path()?).join("Contents/MacOS/RobloxPlayer");
    let home = home_dir().ok_or("Home folder not found")?;
    start_client(&executable, &home, url)
}

fn client_homes(home: &Path) -> PathBuf {
    home.join("Library/Caches/Roblox Account Manager/clients")
}

fn link_entries(from: &Path, to: &Path, except: &str) -> std::io::Result<()> {
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        if entry.file_name() != except {
            symlink(entry.path(), to.join(entry.file_name()))?;
        }
    }
    Ok(())
}

fn create_client_home(home: &Path) -> std::io::Result<PathBuf> {
    let clients = client_homes(home);
    std::fs::create_dir_all(&clients)?;
    let launch_time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let client_home = clients.join(launch_time.to_string());
    DirBuilder::new().mode(0o700).create(&client_home)?;
    let library = client_home.join("Library");
    std::fs::create_dir_all(library.join("HTTPStorages"))?;
    link_entries(home, &client_home, "Library")?;
    link_entries(&home.join("Library"), &library, "HTTPStorages")?;
    Ok(client_home)
}

fn start_client(executable: &Path, home: &Path, url: &str) -> Result<(), String> {
    let client_home = create_client_home(home)
        .map_err(|e| format!("Failed to create a home for another Roblox client: {}", e))?;
    let mut client = Command::new(executable)
        .args(["-protocolString", url])
        .env("CFFIXED_USER_HOME", &client_home)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed to start another Roblox client: {}", e))?;
    std::thread::spawn(move || {
        let _ = client.wait();
        let _ = std::fs::remove_dir_all(client_home);
    });
    Ok(())
}

pub fn launch_old_join(
    ticket: &str,
    place_id: i64,
    job_id: &str,
    launch_data: &str,
    follow_user: bool,
    join_vip: bool,
    access_code: &str,
    link_code: &str,
    is_teleport: bool,
) -> Result<(), String> {
    let browser_tracker_id = generate_browser_tracker_id();
    let url = build_launch_url(
        ticket,
        place_id,
        job_id,
        &browser_tracker_id,
        launch_data,
        follow_user,
        join_vip,
        access_code,
        link_code,
        is_teleport,
    );
    launch_url(&url)
}

#[cfg(test)]
mod launch_tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::time::{Duration, Instant};

    const FAKE_CLIENT: &str = r#"#!/bin/sh
real_home="$(dirname "$0")"
home="${CFFIXED_USER_HOME:-$real_home}"
printf %s "$2" > "$home/Library/HTTPStorages/login"
printf %s "$home" > "$home/Library/Logs/$2"
until [ -e "$real_home/rejoin" ] || [ ! -d "$real_home" ]; do sleep 0.05; done
cat "$home/Library/HTTPStorages/login" > "$real_home/$2-rejoined-as"
"#;

    fn wait_until(what: &str, done: impl Fn() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !done() {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn read_when_written(path: &Path) -> String {
        wait_until(&path.to_string_lossy(), || {
            std::fs::metadata(path).is_ok_and(|file| file.len() > 0)
        });
        std::fs::read_to_string(path).unwrap()
    }

    struct FakeHome(PathBuf);

    impl FakeHome {
        fn new(name: &str) -> Self {
            let home =
                std::env::temp_dir().join(format!("ram-launch-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&home);
            std::fs::create_dir_all(home.join("Library/HTTPStorages")).unwrap();
            std::fs::create_dir_all(home.join("Library/Logs")).unwrap();
            let client = home.join("client");
            std::fs::write(&client, FAKE_CLIENT).unwrap();
            std::fs::set_permissions(&client, std::fs::Permissions::from_mode(0o700)).unwrap();
            Self(home)
        }

        fn start_client(&self, login: &str) -> PathBuf {
            start_client(&self.0.join("client"), &self.0, login).unwrap();
            read_when_written(&self.0.join("Library/Logs").join(login)).into()
        }

        fn let_clients_rejoin(&self) {
            std::fs::write(self.0.join("rejoin"), "").unwrap();
        }

        fn rejoined_as(&self, login: &str) -> String {
            read_when_written(&self.0.join(format!("{login}-rejoined-as")))
        }
    }

    impl Drop for FakeHome {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn each_client_rejoins_with_its_own_login() {
        let home = FakeHome::new("rejoin");
        home.start_client("first-login");
        home.start_client("second-login");
        home.let_clients_rejoin();
        assert_eq!(home.rejoined_as("first-login"), "first-login");
        assert_eq!(home.rejoined_as("second-login"), "second-login");
    }

    #[test]
    fn client_logs_land_in_the_real_logs_folder() {
        let home = FakeHome::new("logs");
        let client_home = home.start_client("login");
        assert_ne!(client_home, home.0);
        assert!(home.0.join("Library/Logs/login").is_file());
    }

    #[test]
    fn client_home_is_deleted_without_the_files_it_links_to() {
        let home = FakeHome::new("exit");
        let real_files = [
            "Documents/note",
            "Library/Preferences/settings",
            "Library/HTTPStorages/login",
        ]
        .map(|file| home.0.join(file));
        for file in &real_files {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, "original").unwrap();
        }

        let client_home = home.start_client("login");
        let mode = std::fs::metadata(&client_home).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
        for file in ["Documents/note", "Library/Preferences/settings"] {
            assert_eq!(read_when_written(&client_home.join(file)), "original");
        }

        home.let_clients_rejoin();
        wait_until("the client home to be deleted", || !client_home.exists());
        for file in &real_files {
            assert_eq!(read_when_written(file), "original");
        }
        assert!(home.0.join("Library/Logs/login").is_file());
    }
}
