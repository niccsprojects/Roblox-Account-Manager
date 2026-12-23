use std::ffi::OsString;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = OsString::from(path.as_os_str());
    name.push(suffix);
    PathBuf::from(name)
}

pub fn backup_path(path: &Path) -> PathBuf {
    with_suffix(path, ".bak")
}

#[cfg(target_os = "windows")]
pub fn replace(src: &Path, dst: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
    };

    let wide = |path: &Path| -> Vec<u16> {
        path.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
    };
    let (from, to) = (wide(src), wide(dst));
    let mut last = std::io::Error::from_raw_os_error(0);
    for attempt in 0..5 {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        let ok = unsafe {
            MoveFileExW(
                from.as_ptr(),
                to.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        };
        if ok != 0 {
            return Ok(());
        }
        last = std::io::Error::last_os_error();
    }
    Err(format!("Failed to replace {}: {}", dst.display(), last))
}

#[cfg(not(target_os = "windows"))]
pub fn replace(src: &Path, dst: &Path) -> Result<(), String> {
    if let Ok(current) = fs::metadata(dst) {
        let _ = fs::set_permissions(src, current.permissions());
    }
    fs::rename(src, dst).map_err(|e| format!("Failed to replace {}: {}", dst.display(), e))?;
    if let Some(folder) = dst.parent() {
        let _ = File::open(folder).and_then(|dir| dir.sync_all());
    }
    Ok(())
}

pub fn create_private(path: &Path) -> std::io::Result<File> {
    let mut options = File::options();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}

pub fn write_without_backup(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = with_suffix(path, ".tmp");
    let written = create_private(&tmp).and_then(|mut file| {
        file.write_all(bytes)?;
        file.sync_all()
    });
    let result = written
        .map_err(|e| e.to_string())
        .and_then(|_| replace(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

pub fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Ok(previous) = fs::read(path) {
        if !previous.is_empty() && previous != bytes {
            if let Err(e) = write_without_backup(&backup_path(path), &previous) {
                eprintln!("Could not back up {}: {}", path.display(), e);
            }
        }
    }
    write_without_backup(path, bytes)
}

pub fn read_or_restore(path: &Path) -> std::io::Result<Vec<u8>> {
    let data = fs::read(path)?;
    if !data.is_empty() {
        return Ok(data);
    }
    let backup = fs::read(backup_path(path)).unwrap_or_default();
    if backup.is_empty() {
        return Ok(data);
    }
    eprintln!("Restored {} from its backup because it was empty", path.display());
    let _ = write_without_backup(path, &backup);
    Ok(backup)
}

pub fn remove_backup(path: &Path) -> Result<(), String> {
    match fs::remove_file(backup_path(path)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("Failed to remove the old backup: {}", e))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_path(name: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("ram-atomic-{name}-{nanos}.json"))
    }

    #[test]
    fn keeps_the_previous_version_as_backup() {
        let path = test_path("backup");
        write(&path, b"one").unwrap();
        assert!(!backup_path(&path).exists());
        write(&path, b"two").unwrap();
        write(&path, b"two").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"two");
        assert_eq!(fs::read(backup_path(&path)).unwrap(), b"one");
        assert!(!with_suffix(&path, ".tmp").exists());
        remove_backup(&path).unwrap();
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn restores_an_empty_file_from_its_backup() {
        let path = test_path("restore");
        write(&path, b"one").unwrap();
        write(&path, b"two").unwrap();
        fs::write(&path, b"").unwrap();
        assert_eq!(read_or_restore(&path).unwrap(), b"one");
        assert_eq!(fs::read(&path).unwrap(), b"one");
        remove_backup(&path).unwrap();
        let _ = fs::remove_file(&path);
    }
}
