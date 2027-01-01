use crate::data::{atomic_file, crypto};
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, OnceLock};
use std::time::SystemTime;

const FOLDER_NAME: &str = "Roblox Account Manager";
const ACCOUNT_FILE: &str = "AccountData.json";
const BACKUP_FILE: &str = "AccountData.json.bak";
const MOVED_FROM_FILE: &str = "RAMDataMovedFrom.txt";
const DATA_PREFIXES: [&str; 5] = [
    "AccountData.",
    "RAMSettings.",
    "RAMTheme",
    "RAMScripts.",
    "webview.",
];
const VAULT_FILES: [&str; 4] = [
    ACCOUNT_FILE,
    BACKUP_FILE,
    "AccountData.key",
    "AccountData.key.bak",
];

const REQUEST_FILE: &str = "RAMUseDataFrom.txt";
const STAGING: &str = "moving";
const SETTING_ASIDE: &str = "moving-old";

const RETRY_MARK: &str = "RAM_DATA_MOVE_RETRY";

static MOVE_POSTPONED: AtomicBool = AtomicBool::new(false);
static INSTANCE_LOCK: OnceLock<File> = OnceLock::new();
static BRING_BACK_ERROR: OnceLock<String> = OnceLock::new();

static DATA_DIR: LazyLock<PathBuf> = LazyLock::new(|| {
    let program = program_dir();
    if is_portable() {
        take_requested_data(&program);
        return program;
    }
    let Some(user) = user_data_dir() else {
        return program;
    };
    owns_data(&user);
    take_requested_data(&user);
    let moved = move_data_when_free(&program, &user, || stays_in_use(&user));
    if !owns_data(&user) {
        MOVE_POSTPONED.store(true, Ordering::SeqCst);
    }
    match moved {
        Ok(()) => user,
        Err(e) if e.kind() == std::io::ErrorKind::ResourceBusy => {
            MOVE_POSTPONED.store(true, Ordering::SeqCst);
            user
        }
        Err(e) => {
            eprintln!("Could not move the data to {}: {}", user.display(), e);
            take_requested_data(&program);
            program
        }
    }
});

pub fn data_dir() -> &'static Path {
    &DATA_DIR
}

pub fn restart_for_postponed_move(env: &tauri::Env) {
    if MOVE_POSTPONED.load(Ordering::SeqCst) && std::env::var_os(RETRY_MARK).is_none() {
        std::env::set_var(RETRY_MARK, "1");
        tauri::process::restart(env);
    }
}

fn lock_instance(user: &Path) -> std::io::Result<File> {
    fs::create_dir_all(user)?;
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(user.join("RAMInstance.lock"))?;
    file.try_lock()?;
    Ok(file)
}

fn owns_data(user: &Path) -> bool {
    if INSTANCE_LOCK.get().is_some() {
        return true;
    }
    match lock_instance(user) {
        Ok(file) => INSTANCE_LOCK.set(file).is_ok(),
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => false,
        Err(e) => {
            eprintln!("Could not lock {}: {}", user.display(), e);
            true
        }
    }
}

fn stays_in_use(user: &Path) -> bool {
    for _ in 0..30 {
        if owns_data(user) && !older_instance_runs() {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    true
}

#[cfg(target_os = "windows")]
fn older_instance_runs() -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_FILE_NOT_FOUND};
    use windows_sys::Win32::System::Threading::OpenMutexW;

    const SYNCHRONIZE: u32 = 0x0010_0000;
    let name: Vec<u16> = "com.niccdevs.roblox-account-manager-sim\0".encode_utf16().collect();
    unsafe {
        let handle = OpenMutexW(SYNCHRONIZE, 0, name.as_ptr());
        if handle.is_null() {
            return GetLastError() != ERROR_FILE_NOT_FOUND;
        }
        CloseHandle(handle);
        true
    }
}

#[cfg(not(target_os = "windows"))]
fn older_instance_runs() -> bool {
    false
}

pub fn is_portable() -> bool {
    tauri::utils::platform::bundle_type().is_none()
}

pub fn program_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_default())
}

fn user_data_dir() -> Option<PathBuf> {
    let base = if cfg!(target_os = "windows") {
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
    } else if cfg!(target_os = "macos") {
        PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support")
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")))?
    };
    Some(base.join(FOLDER_NAME))
}

fn is_data(name: &OsStr) -> bool {
    let name = name.to_string_lossy();
    DATA_PREFIXES.iter().any(|prefix| name.starts_with(prefix)) && !name.ends_with(".tmp")
}

fn data_entries(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)?
        .map(|entry| entry.map(|e| e.path()))
        .collect::<Result<_, _>>()?;
    entries.retain(|path| path.file_name().is_some_and(is_data));
    entries.sort_by_key(|path| path.file_name() == Some(OsStr::new(ACCOUNT_FILE)));
    Ok(entries)
}

fn account_list(dir: &Path) -> Option<PathBuf> {
    [ACCOUNT_FILE, BACKUP_FILE]
        .iter()
        .map(|name| dir.join(name))
        .find(|path| fs::metadata(path).is_ok_and(|m| m.len() > 0))
}

fn accounts_saved_at(dir: &Path) -> Option<SystemTime> {
    fs::metadata(account_list(dir)?).ok()?.modified().ok()
}

pub fn holds_accounts(dir: &Path) -> bool {
    account_list(dir)
        .and_then(|path| fs::read(path).ok())
        .is_some_and(|content| !crypto::is_empty_account_list(&content))
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OldData {
    pub folder: PathBuf,
    pub saved_at_ms: u64,
}

impl OldData {
    pub fn of(folder: PathBuf) -> Option<Self> {
        let saved_at = accounts_saved_at(&folder)?
            .duration_since(SystemTime::UNIX_EPOCH)
            .ok()?;
        Some(Self {
            folder,
            saved_at_ms: saved_at.as_millis() as u64,
        })
    }
}

pub fn request_data_from(dir: &Path, folder: &Path) -> Result<(), String> {
    if !folder.is_absolute() || accounts_saved_at(folder).is_none() {
        return Err("There is no RAM account list in this folder. Choose the folder that contains AccountData.json".into());
    }
    let source = fs::canonicalize(folder).map_err(|e| e.to_string())?;
    let current = fs::canonicalize(dir).map_err(|e| e.to_string())?;
    if source == current {
        return Err("RAM already uses this folder".into());
    }
    if [STAGING, SETTING_ASIDE]
        .iter()
        .any(|name| source.starts_with(current.join(name)))
    {
        return Err("RAM needs this folder while it moves data. Copy it somewhere else first".into());
    }
    let folder = folder.to_str().ok_or("The path of this folder cannot be read")?;
    atomic_file::write_without_backup(&dir.join(REQUEST_FILE), folder.as_bytes())
}

fn take_requested_data(dir: &Path) {
    let request = dir.join(REQUEST_FILE);
    let folder = fs::read_to_string(&request).ok();
    if folder.is_none() && !dir.join(SETTING_ASIDE).exists() {
        return;
    }
    for _ in 0..30 {
        if !older_instance_runs() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    if older_instance_runs() || !owns_data(dir) {
        return;
    }
    let restored = finish_interrupted_exchange(dir);
    let Some(folder) = folder else {
        if let Err(e) = restored {
            eprintln!("Could not finish the last move in {}: {}", dir.display(), e);
        }
        return;
    };
    let result = restored
        .and_then(|()| fs::remove_file(&request))
        .and_then(|()| use_data_from(Path::new(folder.trim()), dir));
    if let Err(e) = result {
        eprintln!("Could not use the data in {}: {}", folder.trim(), e);
        let _ = BRING_BACK_ERROR.set(format!("{}: {}", folder.trim(), e));
    }
}

pub fn bring_back_error() -> Option<String> {
    BRING_BACK_ERROR.get().cloned()
}

fn finish_interrupted_exchange(dir: &Path) -> std::io::Result<()> {
    let setting_aside = dir.join(SETTING_ASIDE);
    if !setting_aside.exists() {
        return Ok(());
    }
    move_into(&data_entries(&setting_aside)?, dir)?;
    fs::remove_dir(&setting_aside)
}

fn use_data_from(folder: &Path, dir: &Path) -> std::io::Result<()> {
    let found = data_entries(folder)?;
    let fingerprint = vault_fingerprint(folder)?;
    replace_data(&found, dir)?;
    if folder.starts_with(dir) {
        return Ok(());
    }
    remember_folder(dir, folder, fingerprint)
}

fn vault_fingerprint(dir: &Path) -> std::io::Result<String> {
    use sha2::{Digest, Sha256};

    let mut hash = Sha256::new();
    for name in VAULT_FILES {
        let content = match fs::read(dir.join(name)) {
            Ok(content) => content,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(e),
        };
        hash.update(content.len().to_le_bytes());
        hash.update(content);
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn seen_folders(user: &Path) -> Vec<(String, PathBuf)> {
    fs::read_to_string(user.join(MOVED_FROM_FILE))
        .unwrap_or_default()
        .lines()
        .filter_map(|line| line.split_once(' '))
        .filter(|(_, path)| Path::new(path).is_absolute())
        .map(|(fingerprint, path)| (fingerprint.to_string(), PathBuf::from(path)))
        .collect()
}

fn replace_data(found: &[PathBuf], user: &Path) -> std::io::Result<()> {
    let existing = data_entries(user)?;
    let staging = copy_to_staging(found, user)?;
    let backup = staging.join(BACKUP_FILE);
    if !staging.join(ACCOUNT_FILE).exists() && backup.exists() {
        copy_checked(&backup, &staging.join(ACCOUNT_FILE))?;
    }
    if !existing.is_empty() {
        let setting_aside = user.join(SETTING_ASIDE);
        fs::create_dir(&setting_aside)?;
        move_into(&existing, &setting_aside)?;
        fs::rename(&setting_aside, kept_dir(user))?;
    }
    move_into(&data_entries(&staging)?, user)?;
    let _ = fs::remove_dir(&staging);
    Ok(())
}

fn remember_folder(user: &Path, program: &Path, fingerprint: String) -> std::io::Result<()> {
    let mut folders = seen_folders(user);
    folders.retain(|(_, path)| path != program);
    folders.push((fingerprint, program.to_path_buf()));
    let content: String = folders
        .iter()
        .map(|(fingerprint, path)| format!("{fingerprint} {}\n", path.display()))
        .collect();
    atomic_file::write_without_backup(&user.join(MOVED_FROM_FILE), content.as_bytes())
        .map_err(std::io::Error::other)
}

fn copy_checked(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.is_dir() {
        fs::create_dir_all(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            copy_checked(&entry.path(), &to.join(entry.file_name()))?;
        }
        return Ok(());
    }
    let content = fs::read(from)?;
    let mut copy = atomic_file::create_private(to)?;
    copy.write_all(&content)?;
    copy.set_modified(fs::metadata(from)?.modified()?)?;
    copy.sync_all()?;
    drop(copy);
    if fs::read(to)? != content {
        return Err(std::io::Error::other(format!(
            "{} was not copied correctly",
            from.display()
        )));
    }
    Ok(())
}

fn move_into(entries: &[PathBuf], dir: &Path) -> std::io::Result<()> {
    for path in entries {
        if let Some(name) = path.file_name() {
            fs::rename(path, dir.join(name))?;
        }
    }
    Ok(())
}

fn kept_dir(user: &Path) -> PathBuf {
    let stamp = chrono::Utc::now().format("%Y%m%d-%H%M%S%3f");
    user.join(format!("Before move {stamp}"))
}

fn copy_to_staging(entries: &[PathBuf], user: &Path) -> std::io::Result<PathBuf> {
    let staging = user.join(STAGING);
    if staging.exists() {
        fs::remove_dir_all(&staging)?;
    }
    fs::create_dir(&staging)?;
    for path in entries {
        if let Some(name) = path.file_name() {
            copy_checked(path, &staging.join(name))?;
        }
    }
    Ok(staging)
}

#[cfg(test)]
fn move_data(program: &Path, user: &Path) -> std::io::Result<()> {
    move_data_when_free(program, user, || false)
}

fn move_data_when_free(
    program: &Path,
    user: &Path,
    in_use: impl Fn() -> bool,
) -> std::io::Result<()> {
    fs::create_dir_all(user)?;
    let setting_aside = user.join(SETTING_ASIDE);
    let same_folder = fs::canonicalize(program)? == fs::canonicalize(user)?;
    if same_folder && !setting_aside.exists() {
        return Ok(());
    }
    let lock = File::create(user.join("RAMDataMove.lock"))?;
    lock.lock()?;
    if setting_aside.exists() {
        if in_use() {
            return Err(std::io::ErrorKind::ResourceBusy.into());
        }
        finish_interrupted_exchange(user)?;
    }
    if same_folder {
        return Ok(());
    }

    let found = data_entries(program)?;
    if found.is_empty() {
        return Ok(());
    }
    let fingerprint = vault_fingerprint(program)?;
    let seen = seen_folders(user);
    if seen.iter().any(|(old, path)| path == program && *old == fingerprint) {
        return Ok(());
    }
    if in_use() {
        return Err(std::io::ErrorKind::ResourceBusy.into());
    }

    let existing = data_entries(user)?;
    let user_saved_at = accounts_saved_at(user).filter(|_| user.join(ACCOUNT_FILE).exists());
    let same_accounts = user_saved_at.is_some() && fingerprint == vault_fingerprint(user)?;
    let program_is_newer = match (accounts_saved_at(program), user_saved_at) {
        (Some(_), Some(_)) if same_accounts => false,
        (Some(_), Some(_)) if holds_accounts(program) != holds_accounts(user) => {
            holds_accounts(program)
        }
        (Some(program), Some(user)) => program > user,
        (Some(_), None) => true,
        (None, Some(_)) => false,
        (None, None) => existing.is_empty(),
    };
    if program_is_newer {
        replace_data(&found, user)?;
    } else if !same_accounts && accounts_saved_at(program).is_some() {
        fs::rename(copy_to_staging(&found, user)?, kept_dir(user))?;
    }
    remember_folder(user, program, fingerprint)
}

fn remove_seen_vaults(user: &Path) -> Vec<PathBuf> {
    let mut left = Vec::new();
    for (fingerprint, program) in seen_folders(user) {
        match vault_fingerprint(&program) {
            Ok(current) if current == fingerprint => {}
            Ok(_) => continue,
            Err(_) => {
                left.push(program);
                continue;
            }
        }
        let mut failed = false;
        for path in VAULT_FILES.map(|name| program.join(name)) {
            failed |= path.exists() && fs::remove_file(path).is_err();
        }
        if let Ok(remaining) = vault_fingerprint(&program) {
            if let Err(e) = remember_folder(user, &program, remaining) {
                eprintln!("Could not remember {}: {}", program.display(), e);
            }
        }
        if failed {
            left.push(program);
        }
    }
    left
}

pub fn remove_old_vaults() -> Vec<PathBuf> {
    if is_portable() {
        return Vec::new();
    }
    remove_seen_vaults(data_dir())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    struct Dirs(PathBuf);

    impl Dirs {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("ram-move-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(root.join("program")).unwrap();
            Self(root)
        }
        fn program(&self) -> PathBuf {
            self.0.join("program")
        }
        fn user(&self) -> PathBuf {
            self.0.join("user")
        }
        fn read(&self, name: &str) -> String {
            fs::read_to_string(self.user().join(name)).unwrap_or_default()
        }
        fn kept(&self) -> Vec<PathBuf> {
            fs::read_dir(self.user())
                .unwrap()
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir() && p.to_string_lossy().contains("Before move"))
                .collect()
        }
    }

    impl Drop for Dirs {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn save_accounts(dir: &Path, content: &str, age_secs: u64) {
        fs::create_dir_all(dir).unwrap();
        let path = dir.join(ACCOUNT_FILE);
        fs::write(&path, content).unwrap();
        File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(age_secs))
            .unwrap();
    }

    #[test]
    fn everything_ram_saved_is_copied_once_and_the_original_stays() {
        let dirs = Dirs::new("all");
        save_accounts(&dirs.program(), "accounts", 10);
        for name in ["AccountData.key", "AccountData.json.bak", "RAMSettings.ini", "RAMThemePresets.json", "RAMScripts.json", "app.exe", "RAMSettings.ini.tmp"] {
            fs::write(dirs.program().join(name), name).unwrap();
        }
        fs::create_dir_all(dirs.program().join("RAMThemeFonts")).unwrap();
        fs::write(dirs.program().join("RAMThemeFonts/a.ttf"), "font").unwrap();

        move_data(&dirs.program(), &dirs.user()).unwrap();
        for name in ["AccountData.key", "AccountData.json.bak", "RAMSettings.ini", "RAMThemePresets.json", "RAMScripts.json"] {
            assert_eq!(dirs.read(name), name);
        }
        assert_eq!(dirs.read(ACCOUNT_FILE), "accounts");
        assert_eq!(dirs.read("RAMThemeFonts/a.ttf"), "font");
        assert!(!dirs.user().join("app.exe").exists());
        assert!(!dirs.user().join("RAMSettings.ini.tmp").exists());
        assert!(!dirs.user().join("moving").exists());
        assert!(dirs.program().join(ACCOUNT_FILE).exists());

        fs::write(dirs.user().join(ACCOUNT_FILE), "changed later").unwrap();
        move_data(&dirs.program(), &dirs.user()).unwrap();
        assert_eq!(dirs.read(ACCOUNT_FILE), "changed later");
        assert!(dirs.kept().is_empty());
    }

    #[test]
    fn the_newer_account_list_wins_and_the_other_one_is_kept() {
        let dirs = Dirs::new("newer");
        save_accounts(&dirs.program(), "in use", 10);
        save_accounts(&dirs.user(), "old install", 9000);
        fs::write(dirs.user().join("AccountData.key"), "old key").unwrap();
        move_data(&dirs.program(), &dirs.user()).unwrap();
        assert_eq!(dirs.read(ACCOUNT_FILE), "in use");
        assert!(!dirs.user().join("AccountData.key").exists());
        let kept = dirs.kept();
        assert_eq!(kept.len(), 1);
        assert_eq!(fs::read_to_string(kept[0].join(ACCOUNT_FILE)).unwrap(), "old install");
        assert_eq!(fs::read_to_string(kept[0].join("AccountData.key")).unwrap(), "old key");

        let dirs = Dirs::new("older");
        save_accounts(&dirs.program(), "old install", 9000);
        save_accounts(&dirs.user(), "in use", 10);
        move_data(&dirs.program(), &dirs.user()).unwrap();
        assert_eq!(dirs.read(ACCOUNT_FILE), "in use");
        let kept = dirs.kept();
        assert_eq!(kept.len(), 1);
        assert_eq!(fs::read_to_string(kept[0].join(ACCOUNT_FILE)).unwrap(), "old install");
        move_data(&dirs.program(), &dirs.user()).unwrap();
        assert_eq!(dirs.kept().len(), 1);
    }

    #[test]
    fn an_empty_list_never_replaces_one_with_accounts() {
        let full = "x".repeat(2000);
        let dirs = Dirs::new("empty-new");
        save_accounts(&dirs.program(), &full, 9000);
        save_accounts(&dirs.user(), "[]", 10);
        move_data(&dirs.program(), &dirs.user()).unwrap();
        assert_eq!(dirs.read(ACCOUNT_FILE), full);

        let dirs = Dirs::new("empty-old");
        save_accounts(&dirs.program(), "[]", 10);
        save_accounts(&dirs.user(), &full, 9000);
        move_data(&dirs.program(), &dirs.user()).unwrap();
        assert_eq!(dirs.read(ACCOUNT_FILE), full);
    }

    #[test]
    fn a_short_list_with_an_account_is_not_empty() {
        let short = r#"[{"UserID":1,"Username":"alice"}]"#;
        let dirs = Dirs::new("short");
        save_accounts(&dirs.program(), &"x".repeat(2000), 9000);
        save_accounts(&dirs.user(), short, 10);
        move_data(&dirs.program(), &dirs.user()).unwrap();
        assert_eq!(dirs.read(ACCOUNT_FILE), short);

        fs::write(dirs.program().join(ACCOUNT_FILE), "[]").unwrap();
        fs::write(dirs.program().join(BACKUP_FILE), short).unwrap();
        assert!(!holds_accounts(&dirs.program()));
    }

    #[test]
    fn a_folder_with_only_a_backup_brings_its_accounts_back() {
        let dirs = Dirs::new("only-backup");
        fs::write(dirs.program().join(BACKUP_FILE), "accounts").unwrap();
        fs::create_dir_all(dirs.user()).unwrap();
        request_data_from(&dirs.user(), &dirs.program()).unwrap();
        use_data_from(&dirs.program(), &dirs.user()).unwrap();
        assert_eq!(dirs.read(ACCOUNT_FILE), "accounts");
    }

    #[test]
    fn folders_ram_needs_for_moving_cannot_be_chosen() {
        let dirs = Dirs::new("own-folders");
        for name in [STAGING, SETTING_ASIDE] {
            let folder = dirs.user().join(name);
            save_accounts(&folder, "accounts", 10);
            assert!(request_data_from(&dirs.user(), &folder).is_err());
        }
        let kept = dirs.user().join("Before move 1");
        save_accounts(&kept, "accounts", 10);
        assert!(request_data_from(&dirs.user(), &kept).is_ok());
    }

    #[test]
    fn an_interrupted_exchange_is_undone_before_the_next_one() {
        let dirs = Dirs::new("undone");
        save_accounts(&dirs.user(), "in use", 10);
        fs::create_dir_all(dirs.user().join(SETTING_ASIDE)).unwrap();
        fs::write(dirs.user().join(SETTING_ASIDE).join("RAMSettings.ini"), "settings").unwrap();
        finish_interrupted_exchange(&dirs.user()).unwrap();
        assert_eq!(dirs.read("RAMSettings.ini"), "settings");
        assert!(!dirs.user().join(SETTING_ASIDE).exists());
        assert_eq!(dirs.read(ACCOUNT_FILE), "in use");
    }

    #[test]
    fn data_of_an_older_version_is_brought_back_from_another_folder() {
        let dirs = Dirs::new("bring-back");
        let portable = dirs.0.join("portable");
        save_accounts(&portable, &"x".repeat(2000), 9000);
        for name in ["AccountData.key", "RAMScripts.json", "RAMSettings.ini"] {
            fs::write(portable.join(name), "old").unwrap();
        }
        save_accounts(&dirs.user(), "[]", 10);
        fs::write(dirs.user().join("RAMSettings.ini"), "new").unwrap();
        assert!(holds_accounts(&portable) && !holds_accounts(&dirs.user()));

        assert!(request_data_from(&dirs.user(), &dirs.program()).is_err());
        assert!(request_data_from(&dirs.user(), &dirs.user()).is_err());
        request_data_from(&dirs.user(), &portable).unwrap();
        let request = fs::read_to_string(dirs.user().join(REQUEST_FILE)).unwrap();
        use_data_from(Path::new(&request), &dirs.user()).unwrap();

        assert_eq!(dirs.read(ACCOUNT_FILE).len(), 2000);
        assert_eq!(dirs.read("AccountData.key"), "old");
        assert_eq!(dirs.read("RAMScripts.json"), "old");
        assert_eq!(dirs.read("RAMSettings.ini"), "old");
        assert!(portable.join(ACCOUNT_FILE).exists());
        let kept = dirs.kept();
        assert_eq!(kept.len(), 1);
        assert_eq!(fs::read_to_string(kept[0].join("RAMSettings.ini")).unwrap(), "new");
    }

    #[test]
    fn only_one_of_many_instances_started_at_once_owns_the_data() {
        let dirs = Dirs::new("owner");
        let owners: Vec<File> = std::thread::scope(|scope| {
            let starts: Vec<_> = (0..8)
                .map(|_| scope.spawn(|| lock_instance(&dirs.user())))
                .collect();
            starts
                .into_iter()
                .filter_map(|start| start.join().unwrap().ok())
                .collect()
        });
        assert_eq!(owners.len(), 1);
        drop(owners);
        assert!(lock_instance(&dirs.user()).is_ok());
    }

    #[test]
    fn nothing_is_touched_while_another_instance_runs() {
        let dirs = Dirs::new("busy");
        save_accounts(&dirs.user(), "in use", 100);
        save_accounts(&dirs.program(), "newer", 10);
        let busy = move_data_when_free(&dirs.program(), &dirs.user(), || true).unwrap_err();
        assert_eq!(busy.kind(), std::io::ErrorKind::ResourceBusy);
        assert_eq!(dirs.read(ACCOUNT_FILE), "in use");
        assert!(dirs.kept().is_empty());
        move_data(&dirs.program(), &dirs.user()).unwrap();
        assert_eq!(dirs.read(ACCOUNT_FILE), "newer");
    }

    #[test]
    fn a_list_changed_by_an_older_version_is_noticed() {
        let dirs = Dirs::new("downgrade");
        save_accounts(&dirs.program(), "first", 9000);
        move_data(&dirs.program(), &dirs.user()).unwrap();
        save_accounts(&dirs.program(), "added after going back", 10);
        assert!(remove_seen_vaults(&dirs.user()).is_empty());
        assert!(dirs.program().join(ACCOUNT_FILE).exists());
        move_data(&dirs.program(), &dirs.user()).unwrap();
        assert_eq!(dirs.read(ACCOUNT_FILE), "added after going back");
        assert_eq!(dirs.kept().len(), 1);
    }

    #[test]
    fn a_second_install_folder_is_compared_too() {
        let dirs = Dirs::new("second");
        let second = dirs.0.join("second install");
        save_accounts(&dirs.program(), "first install", 9000);
        move_data(&dirs.program(), &dirs.user()).unwrap();
        save_accounts(&second, "second install", 10);
        move_data(&second, &dirs.user()).unwrap();
        assert_eq!(dirs.read(ACCOUNT_FILE), "second install");
        assert_eq!(seen_folders(&dirs.user()).len(), 2);
        assert!(remove_seen_vaults(&dirs.user()).is_empty());
        assert!(!dirs.program().join(ACCOUNT_FILE).exists());
        assert!(!second.join(ACCOUNT_FILE).exists());
    }

    #[test]
    fn an_empty_list_moves_together_with_its_backup() {
        let dirs = Dirs::new("backup");
        save_accounts(&dirs.program(), "", 10);
        fs::write(dirs.program().join(BACKUP_FILE), "good").unwrap();
        fs::create_dir_all(dirs.user()).unwrap();
        fs::write(dirs.user().join("RAMSettings.ini"), "old").unwrap();
        move_data(&dirs.program(), &dirs.user()).unwrap();
        assert_eq!(dirs.read(BACKUP_FILE), "good");
    }

    #[test]
    fn a_move_that_stopped_before_the_list_is_repeated() {
        for list in ["accounts", ""] {
            let dirs = Dirs::new(&format!("stopped-{}", list.len()));
            save_accounts(&dirs.program(), list, 10);
            fs::write(dirs.program().join(BACKUP_FILE), "backup").unwrap();
            fs::create_dir_all(dirs.user()).unwrap();
            fs::write(dirs.user().join(BACKUP_FILE), "backup").unwrap();
            move_data(&dirs.program(), &dirs.user()).unwrap();
            assert!(dirs.user().join(ACCOUNT_FILE).exists());
            assert_eq!((dirs.read(ACCOUNT_FILE), dirs.read(BACKUP_FILE)), (list.into(), "backup".into()));
        }
    }

    #[test]
    fn a_list_copied_today_does_not_beat_one_used_yesterday() {
        let dirs = Dirs::new("dates");
        let second = dirs.0.join("second install");
        save_accounts(&dirs.program(), "last used in may", 90_000_000);
        save_accounts(&second, "used yesterday", 86_400);
        move_data(&dirs.program(), &dirs.user()).unwrap();
        move_data(&second, &dirs.user()).unwrap();
        assert_eq!(dirs.read(ACCOUNT_FILE), "used yesterday");
        move_data(&dirs.program(), &dirs.user()).unwrap();
        assert_eq!(dirs.read(ACCOUNT_FILE), "used yesterday");
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn a_copy_that_could_not_be_removed_is_reported_until_it_is_gone() {
        use std::os::windows::fs::OpenOptionsExt;

        let dirs = Dirs::new("locked");
        save_accounts(&dirs.program(), "accounts", 10);
        let backup = dirs.program().join(BACKUP_FILE);
        fs::write(&backup, "backup").unwrap();
        move_data(&dirs.program(), &dirs.user()).unwrap();
        let in_use = File::options().read(true).share_mode(1).open(&backup).unwrap();
        assert_eq!(remove_seen_vaults(&dirs.user()), [dirs.program()]);
        assert_eq!(remove_seen_vaults(&dirs.user()), [dirs.program()]);
        drop(in_use);
        assert!(remove_seen_vaults(&dirs.user()).is_empty());
        assert!(!backup.exists());
    }

    #[test]
    fn starting_twice_at_once_moves_the_list_once() {
        for round in 0..20 {
            let dirs = Dirs::new(&format!("twice-{round}"));
            save_accounts(&dirs.program(), "accounts", 10);
            fs::write(dirs.program().join("AccountData.key"), "key").unwrap();
            std::thread::scope(|scope| {
                let starts: Vec<_> = (0..4)
                    .map(|_| scope.spawn(|| move_data(&dirs.program(), &dirs.user())))
                    .collect();
                for start in starts {
                    start.join().unwrap().unwrap();
                }
            });
            assert_eq!(dirs.read(ACCOUNT_FILE), "accounts");
            assert_eq!(dirs.read("AccountData.key"), "key");
            assert!(dirs.kept().is_empty());
        }
    }

    #[test]
    fn an_interrupted_exchange_keeps_the_other_list_and_its_key_together() {
        let dirs = Dirs::new("exchange");
        save_accounts(&dirs.program(), "in use", 10);
        fs::write(dirs.program().join("AccountData.key"), "key").unwrap();
        save_accounts(&dirs.user(), "other", 9000);
        fs::create_dir_all(dirs.user().join("moving-old")).unwrap();
        fs::write(dirs.user().join("moving-old/AccountData.key"), "other key").unwrap();
        move_data(&dirs.program(), &dirs.user()).unwrap();
        assert_eq!((dirs.read(ACCOUNT_FILE), dirs.read("AccountData.key")), ("in use".into(), "key".into()));
        let kept = dirs.kept();
        assert_eq!(kept.len(), 1);
        assert_eq!(fs::read_to_string(kept[0].join(ACCOUNT_FILE)).unwrap(), "other");
        assert_eq!(fs::read_to_string(kept[0].join("AccountData.key")).unwrap(), "other key");
    }

    #[test]
    fn an_interrupted_move_is_finished_on_the_next_start() {
        let dirs = Dirs::new("interrupted");
        save_accounts(&dirs.program(), "accounts", 10);
        fs::write(dirs.program().join("AccountData.key"), "key").unwrap();
        fs::create_dir_all(dirs.user().join("moving")).unwrap();
        fs::write(dirs.user().join("moving").join(ACCOUNT_FILE), "acc").unwrap();
        fs::write(dirs.user().join("AccountData.key"), "key").unwrap();
        move_data(&dirs.program(), &dirs.user()).unwrap();
        assert_eq!(dirs.read(ACCOUNT_FILE), "accounts");
        assert_eq!(dirs.read("AccountData.key"), "key");
    }

    #[test]
    fn the_normal_install_folder_is_left_alone() {
        let dirs = Dirs::new("same");
        save_accounts(&dirs.program(), "accounts", 10);
        move_data(&dirs.program(), &dirs.program()).unwrap();
        assert_eq!(data_entries(&dirs.program()).unwrap().len(), 1);
        assert!(!dirs.program().join(MOVED_FROM_FILE).exists());

        let empty = Dirs::new("fresh");
        move_data(&empty.program(), &empty.user()).unwrap();
        assert!(!empty.user().join(MOVED_FROM_FILE).exists());
    }

    #[test]
    fn a_new_password_removes_the_copy_left_in_the_program_folder() {
        let dirs = Dirs::new("password");
        save_accounts(&dirs.program(), "accounts", 10);
        fs::write(dirs.program().join("AccountData.key"), "key").unwrap();
        fs::write(dirs.program().join("RAMSettings.ini"), "ini").unwrap();
        move_data(&dirs.program(), &dirs.user()).unwrap();
        assert!(remove_seen_vaults(&dirs.user()).is_empty());
        assert!(!dirs.program().join(ACCOUNT_FILE).exists());
        assert!(!dirs.program().join("AccountData.key").exists());
        assert!(dirs.program().join("RAMSettings.ini").exists());
        assert_eq!(dirs.read(ACCOUNT_FILE), "accounts");
    }
}
