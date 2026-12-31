use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use tauri::AppHandle;

use super::download;

pub const LOGIN_KEY: i64 = i64::MIN;

#[cfg(target_os = "windows")]
pub fn profile_in_use(profile: &Path) -> bool {
    let lock = profile.join("lockfile");
    lock.exists() && std::fs::remove_file(lock).is_err()
}

#[cfg(not(target_os = "windows"))]
pub fn profile_in_use(profile: &Path) -> bool {
    std::fs::read_link(profile.join("SingletonLock"))
        .ok()
        .and_then(|target| target.to_str()?.rsplit('-').next()?.parse::<u32>().ok())
        .is_some_and(|pid| {
            std::process::Command::new("kill")
                .args(["-0", &pid.to_string()])
                .status()
                .is_ok_and(|status| status.success())
        })
}

struct Session {
    child: Child,
    profile: PathBuf,
}

impl Session {
    fn is_open(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None)) || profile_in_use(&self.profile)
    }

    fn close(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[derive(Default)]
pub struct ChromiumManager {
    children: Mutex<HashMap<i64, Session>>,
    login_cookie: Mutex<Option<String>>,
    login_attempt: AtomicU64,
}

impl ChromiumManager {
    pub fn new() -> Self {
        Self::default()
    }

    fn profiles_root(app: &AppHandle) -> Result<PathBuf, String> {
        Ok(download::chromium_dir(app)?
            .parent()
            .ok_or("Could not resolve data directory")?
            .join("chromium-profiles"))
    }

    pub fn account_profile(app: &AppHandle, user_id: i64) -> Result<PathBuf, String> {
        Ok(Self::profiles_root(app)?.join(user_id.to_string()))
    }

    pub fn login_profile(app: &AppHandle) -> Result<PathBuf, String> {
        Ok(Self::profiles_root(app)?.join("_login"))
    }

    pub fn installed_login_profile(app: &AppHandle, browser_id: &str) -> Result<PathBuf, String> {
        Ok(Self::profiles_root(app)?.join(format!("_login-{}", browser_id)))
    }

    pub fn sessions_root(app: &AppHandle) -> Result<PathBuf, String> {
        Ok(Self::profiles_root(app)?.with_file_name("browser-sessions"))
    }

    pub fn session_profile(app: &AppHandle, user_id: i64) -> Result<PathBuf, String> {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        Ok(Self::sessions_root(app)?.join(format!("{}-{}", user_id, stamp)))
    }

    pub fn remove_closed_sessions(app: &AppHandle) {
        let Ok(entries) = Self::sessions_root(app).and_then(|root| {
            std::fs::read_dir(root).map_err(|e| e.to_string())
        }) else {
            return;
        };
        for profile in entries.flatten().map(|entry| entry.path()) {
            if !profile_in_use(&profile) {
                let _ = std::fs::remove_dir_all(profile);
            }
        }
    }

    pub fn is_alive(&self, user_id: i64) -> bool {
        let mut children = self.children.lock().unwrap();
        children.get_mut(&user_id).is_some_and(Session::is_open)
    }

    pub fn track(&self, user_id: i64, child: Child, profile: &Path) {
        let session = Session {
            child,
            profile: profile.to_path_buf(),
        };
        let mut children = self.children.lock().unwrap();
        if let Some(mut old) = children.insert(user_id, session) {
            old.close();
        }
    }

    pub fn is_tracked(&self, user_id: i64, profile: &Path) -> bool {
        let mut children = self.children.lock().unwrap();
        match children.get_mut(&user_id) {
            Some(session) if session.profile == profile => session.is_open(),
            _ => profile_in_use(profile),
        }
    }

    pub fn kill(&self, user_id: i64) {
        let session = self.children.lock().unwrap().remove(&user_id);
        if let Some(mut session) = session {
            session.close();
        }
    }

    pub fn login_attempt(&self) -> u64 {
        self.login_attempt.load(Ordering::SeqCst)
    }

    #[cfg(any(target_os = "windows", target_os = "macos"))]
    pub fn login_pid(&self) -> Option<u32> {
        let children = self.children.lock().unwrap();
        children.get(&LOGIN_KEY).map(|session| session.child.id())
    }

    pub fn close_login_session(&self) {
        self.login_attempt.fetch_add(1, Ordering::SeqCst);
        self.kill(LOGIN_KEY);
        *self.login_cookie.lock().unwrap() = None;
    }

    pub fn set_login_cookie(&self, cookie: Option<String>) {
        *self.login_cookie.lock().unwrap() = cookie;
    }

    pub fn login_cookie(&self) -> Option<String> {
        self.login_cookie.lock().unwrap().clone()
    }
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    use super::profile_in_use;
    use std::os::windows::fs::OpenOptionsExt;

    #[test]
    fn a_held_lockfile_means_the_browser_is_open() {
        let dir = std::env::temp_dir().join(format!("ram-profile-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!profile_in_use(&dir));
        let held = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .share_mode(0)
            .open(dir.join("lockfile"))
            .unwrap();
        assert!(profile_in_use(&dir));
        drop(held);
        assert!(!profile_in_use(&dir));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
