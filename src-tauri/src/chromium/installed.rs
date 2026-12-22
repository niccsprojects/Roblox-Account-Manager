use std::path::PathBuf;

use crate::data::settings::SettingsStore;

#[derive(Debug, Clone, PartialEq)]
pub struct InstalledBrowser {
    pub id: &'static str,
    pub name: &'static str,
    pub path: PathBuf,
}

#[derive(Debug, PartialEq)]
pub enum Engine {
    Bundled,
    Installed(InstalledBrowser),
}

const BROWSERS: [(&str, &str, &str, &str); 3] = [
    ("chrome", "chrome.exe", "Google Chrome", "Google Chrome"),
    ("edge", "msedge.exe", "Microsoft Edge", "Microsoft Edge"),
    ("brave", "brave.exe", "Brave", "Brave Browser"),
];

pub fn pick_engine(setting: &str, mut found: Vec<InstalledBrowser>) -> Engine {
    if setting == "bundled" || found.is_empty() {
        return Engine::Bundled;
    }
    let index = found.iter().position(|b| b.id == setting).unwrap_or(0);
    Engine::Installed(found.swap_remove(index))
}

pub fn resolve_engine(settings: &SettingsStore) -> Engine {
    pick_engine(&settings.get_string("Browser", "Engine"), find_installed_browsers())
}

#[cfg(target_os = "windows")]
fn locate(exe: &str, _app: &str) -> Option<PathBuf> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

    let key = format!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{}", exe);
    [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER].into_iter().find_map(|hive| {
        let raw = crate::platform::windows::read_string_value(hive as isize, &key, "")?;
        let path = PathBuf::from(raw.trim().trim_matches('"'));
        path.is_file().then_some(path)
    })
}

#[cfg(target_os = "macos")]
fn locate(_exe: &str, app: &str) -> Option<PathBuf> {
    let path = PathBuf::from(format!("/Applications/{app}.app/Contents/MacOS/{app}"));
    path.is_file().then_some(path)
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn locate(_exe: &str, _app: &str) -> Option<PathBuf> {
    None
}

#[cfg(target_os = "windows")]
fn locate_helium() -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
        .join("imput")
        .join("Helium")
        .join("Application")
        .join("chrome.exe");
    path.is_file().then_some(path)
}

#[cfg(not(target_os = "windows"))]
fn locate_helium() -> Option<PathBuf> {
    locate("", "Helium")
}

pub fn find_installed_browsers() -> Vec<InstalledBrowser> {
    let helium = locate_helium();
    BROWSERS
        .iter()
        .filter_map(|&(id, exe, name, app)| {
            locate(exe, app).map(|path| InstalledBrowser { id, name, path })
        })
        .filter(|b| helium.as_ref() != Some(&b.path))
        .chain(helium.clone().map(|path| InstalledBrowser { id: "helium", name: "Helium", path }))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{pick_engine, Engine, InstalledBrowser};
    use std::path::PathBuf;

    fn browser(id: &'static str) -> InstalledBrowser {
        InstalledBrowser {
            id,
            name: id,
            path: PathBuf::from(format!("{id}.exe")),
        }
    }

    fn found() -> Vec<InstalledBrowser> {
        vec![browser("chrome"), browser("edge")]
    }

    #[test]
    fn auto_prefers_first_installed() {
        assert_eq!(pick_engine("auto", found()), Engine::Installed(browser("chrome")));
    }

    #[test]
    fn empty_setting_behaves_like_auto() {
        assert_eq!(pick_engine("", found()), Engine::Installed(browser("chrome")));
    }

    #[test]
    fn installed_uses_first_found_browser() {
        assert_eq!(pick_engine("installed", found()), Engine::Installed(browser("chrome")));
    }

    #[test]
    fn specific_browser_is_honored() {
        assert_eq!(pick_engine("edge", found()), Engine::Installed(browser("edge")));
    }

    #[test]
    fn missing_specific_browser_uses_first_found() {
        assert_eq!(pick_engine("brave", found()), Engine::Installed(browser("chrome")));
    }

    #[test]
    fn bundled_ignores_installed() {
        assert_eq!(pick_engine("bundled", found()), Engine::Bundled);
    }

    #[test]
    fn falls_back_when_nothing_installed() {
        assert_eq!(pick_engine("auto", Vec::new()), Engine::Bundled);
        assert_eq!(pick_engine("edge", Vec::new()), Engine::Bundled);
    }
}
