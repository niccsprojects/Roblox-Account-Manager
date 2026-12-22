static LAUNCH_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn pick_new_pid(before: &[u32], tracked: &[u32], running: &[u32]) -> Option<u32> {
    running
        .iter()
        .find(|pid| !before.contains(pid) && !tracked.contains(pid))
        .copied()
}

pub(crate) struct LaunchSlot {
    pids_before: Vec<u32>,
    _guard: tokio::sync::MutexGuard<'static, ()>,
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
impl LaunchSlot {
    pub(crate) async fn acquire() -> Self {
        let guard = LAUNCH_LOCK.lock().await;
        let _ = client_platform::tracker().cleanup_dead_processes();
        Self {
            pids_before: client_platform::get_roblox_pids(),
            _guard: guard,
        }
    }

    pub(crate) async fn wait_for_new_pid(&self, timeout: std::time::Duration) -> Option<u32> {
        let deadline = std::time::Instant::now() + timeout;
        loop {
            let running = client_platform::get_roblox_pids();
            let tracked = client_platform::tracker().get_tracked_pids();
            if let Some(pid) = pick_new_pid(&self.pids_before, &tracked, &running) {
                return Some(pid);
            }
            if std::time::Instant::now() >= deadline {
                return None;
            }
            tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        }
    }

    pub(crate) fn release(self) -> Vec<u32> {
        self.pids_before
    }
}

#[cfg(test)]
mod launch_slot_tests {
    use super::*;

    #[test]
    fn picks_only_processes_that_started_after_the_snapshot() {
        assert_eq!(pick_new_pid(&[1, 2], &[], &[1, 2]), None);
        assert_eq!(pick_new_pid(&[1, 2], &[], &[1, 2, 3]), Some(3));
        assert_eq!(pick_new_pid(&[], &[], &[]), None);
    }

    #[test]
    fn skips_a_client_that_already_belongs_to_an_account() {
        assert_eq!(pick_new_pid(&[1], &[1, 5], &[1, 5]), None);
        assert_eq!(pick_new_pid(&[1], &[1, 5], &[1, 5, 6]), Some(6));
    }

    #[cfg(any(target_os = "windows", target_os = "macos"))]
    #[tokio::test]
    async fn second_launch_waits_until_the_first_one_is_done() {
        let wait = std::time::Duration::from_millis(50);
        let first = LaunchSlot::acquire().await;
        assert!(tokio::time::timeout(wait, LaunchSlot::acquire()).await.is_err());
        first.release();
        let second = tokio::time::timeout(std::time::Duration::from_secs(5), LaunchSlot::acquire());
        assert!(second.await.is_ok());
    }
}
