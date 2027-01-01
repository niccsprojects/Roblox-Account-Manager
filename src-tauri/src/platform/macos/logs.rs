pub fn log_file_for_pid(pid: u32) -> Option<PathBuf> {
    let output = Command::new("/usr/sbin/lsof")
        .args(["-nP", "-p", &pid.to_string(), "-Fn"])
        .env("LC_ALL", "en_US.UTF-8")
        .output()
        .ok()?;
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.strip_prefix('n'))
        .find(|name| name.ends_with(".log"))
        .map(PathBuf::from)
}

pub fn read_log_delta(path: &Path, cursor: &mut u64) -> Result<String, String> {
    let mut file = std::fs::File::open(path).map_err(|e| format!("Open log failed: {}", e))?;
    let len = file
        .metadata()
        .map_err(|e| format!("Stat log failed: {}", e))?
        .len();
    if *cursor > len {
        *cursor = 0;
    }
    file.seek(SeekFrom::Start(*cursor))
        .map_err(|e| format!("Seek log failed: {}", e))?;
    let mut buf = String::new();
    file.read_to_string(&mut buf)
        .map_err(|e| format!("Read log failed: {}", e))?;
    *cursor = len;
    Ok(buf)
}

#[cfg(test)]
mod log_tests {
    use super::*;
    use std::process::Child;

    struct FakeClient {
        process: Child,
        file: PathBuf,
    }

    impl FakeClient {
        fn holding_open(name: &str) -> Self {
            let file = std::env::temp_dir().join(format!("ram-{}-{name}", std::process::id()));
            let process = Command::new("/bin/cat")
                .stdin(Stdio::piped())
                .stdout(std::fs::File::create(&file).unwrap())
                .spawn()
                .unwrap();
            let file = file.canonicalize().unwrap();
            Self { process, file }
        }

        fn log_file(&self) -> Option<PathBuf> {
            log_file_for_pid(self.process.id())
        }
    }

    impl Drop for FakeClient {
        fn drop(&mut self) {
            let _ = self.process.kill();
            let _ = self.process.wait();
            let _ = std::fs::remove_file(&self.file);
        }
    }

    #[test]
    fn each_client_gets_its_own_log() {
        let first = FakeClient::holding_open("first.log");
        let second = FakeClient::holding_open("second.log");
        assert_eq!(first.log_file(), Some(first.file.clone()));
        assert_eq!(second.log_file(), Some(second.file.clone()));
    }

    #[test]
    fn client_without_an_open_log_gets_none() {
        let other = FakeClient::holding_open("other.log");
        let client = FakeClient::holding_open("not-a-log.txt");
        assert_eq!(other.log_file(), Some(other.file.clone()));
        assert_eq!(client.log_file(), None);
    }
}
