#[derive(Debug, Clone)]
struct AfkConfig {
    interval_seconds: u64,
    key: String,
    inter_window_delay_ms: u64,
}

#[derive(Debug, Clone, Default)]
struct AfkRuntime {
    last_cycle_at_ms: Option<i64>,
    next_cycle_at_ms: Option<i64>,
    close_at_ms: Option<i64>,
    last_window_count: u32,
    total_cycles: u64,
    last_error: Option<String>,
}

#[cfg(target_os = "windows")]
fn initial_afk_runtime(started_at_ms: i64, interval_seconds: u64) -> AfkRuntime {
    AfkRuntime {
        next_cycle_at_ms: Some(started_at_ms + (interval_seconds as i64) * 1000),
        ..AfkRuntime::default()
    }
}

#[cfg(target_os = "windows")]
#[derive(Clone)]
struct AfkSession {
    id: u64,
    stop_flag: std::sync::Arc<std::sync::atomic::AtomicBool>,
    stopped_notify: std::sync::Arc<tokio::sync::Notify>,
    started_at_ms: i64,
    config: std::sync::Arc<std::sync::Mutex<AfkConfig>>,
    runtime: std::sync::Arc<std::sync::Mutex<AfkRuntime>>,
}

#[cfg(target_os = "windows")]
struct AfkManager {
    session: std::sync::Mutex<Option<AfkSession>>,
    task: std::sync::Mutex<Option<tokio::task::JoinHandle<()>>>,
    next_id: std::sync::atomic::AtomicU64,
}

#[cfg(target_os = "windows")]
impl AfkManager {
    fn new() -> Self {
        Self {
            session: std::sync::Mutex::new(None),
            task: std::sync::Mutex::new(None),
            next_id: std::sync::atomic::AtomicU64::new(1),
        }
    }

    fn next_session_id(&self) -> u64 {
        self.next_id
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    }

    fn get_session(&self) -> Option<AfkSession> {
        self.session.lock().ok().and_then(|s| s.as_ref().cloned())
    }

    fn replace_session(&self, session: Option<AfkSession>) {
        if let Ok(mut guard) = self.session.lock() {
            *guard = session;
        }
    }

    fn set_task(&self, handle: tokio::task::JoinHandle<()>) {
        if let Ok(mut guard) = self.task.lock() {
            if let Some(previous) = guard.replace(handle) {
                previous.abort();
            }
        }
    }

    fn abort_task(&self) {
        if let Ok(mut guard) = self.task.lock() {
            if let Some(previous) = guard.take() {
                previous.abort();
            }
        }
    }
}

#[cfg(target_os = "windows")]
static AFK_MANAGER: std::sync::LazyLock<AfkManager> = std::sync::LazyLock::new(AfkManager::new);

#[cfg(target_os = "windows")]
static AFK_CYCLE_LOCK: std::sync::LazyLock<tokio::sync::Mutex<()>> =
    std::sync::LazyLock::new(|| tokio::sync::Mutex::new(()));

#[derive(Debug, Clone, serde::Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct AfkStatusPayload {
    active: bool,
    started_at_ms: Option<i64>,
    interval_seconds: u64,
    key: String,
    inter_window_delay_ms: u64,
    last_cycle_at_ms: Option<i64>,
    next_cycle_at_ms: Option<i64>,
    close_at_ms: Option<i64>,
    last_window_count: u32,
    total_cycles: u64,
    last_error: Option<String>,
}

#[cfg(target_os = "windows")]
fn current_afk_status() -> AfkStatusPayload {
    match AFK_MANAGER.get_session() {
        Some(session) => {
            let config = session
                .config
                .lock()
                .map(|c| c.clone())
                .unwrap_or_else(|_| AfkConfig {
                    interval_seconds: 600,
                    key: "Space".into(),
                    inter_window_delay_ms: 250,
                });
            let runtime = session
                .runtime
                .lock()
                .map(|r| r.clone())
                .unwrap_or_default();
            AfkStatusPayload {
                active: true,
                started_at_ms: Some(session.started_at_ms),
                interval_seconds: config.interval_seconds,
                key: config.key,
                inter_window_delay_ms: config.inter_window_delay_ms,
                last_cycle_at_ms: runtime.last_cycle_at_ms,
                next_cycle_at_ms: runtime.next_cycle_at_ms,
                close_at_ms: runtime.close_at_ms,
                last_window_count: runtime.last_window_count,
                total_cycles: runtime.total_cycles,
                last_error: runtime.last_error,
            }
        }
        None => AfkStatusPayload::default(),
    }
}

#[cfg(target_os = "windows")]
fn emit_afk_status(app: &tauri::AppHandle) {
    let _ = app.emit("afk-status", current_afk_status());
}

#[cfg(any(target_os = "windows", test))]
fn afk_cycle_should_stop(stopped: bool, deadline_ms: Option<i64>, now: i64) -> bool {
    stopped || deadline_ms.is_some_and(|at| now >= at)
}

#[cfg(target_os = "windows")]
struct AfkCycle {
    hit: u32,
    missed: u32,
}

#[cfg(target_os = "windows")]
impl AfkCycle {
    fn warning(&self) -> Option<String> {
        (self.missed > 0).then(|| {
            format!(
                "{} of {} Roblox windows could not be reached because another window stayed in front",
                self.missed,
                self.hit + self.missed
            )
        })
    }
}

#[cfg(target_os = "windows")]
fn run_afk_cycle_blocking(
    config: &AfkConfig,
    stop_flag: Option<&std::sync::atomic::AtomicBool>,
    deadline_ms: Option<i64>,
) -> Result<AfkCycle, String> {
    use platform::windows;

    let (vk, scan) =
        windows::vk_and_scan(&config.key).ok_or_else(|| format!("Unsupported key: {}", config.key))?;
    let previous_foreground = windows::get_foreground_hwnd();
    let mut pids = windows::get_roblox_pids();
    pids.sort_unstable();

    let mut hit = 0u32;
    let mut missed = 0u32;
    for pid in pids {
        let stopped = stop_flag
            .map(|f| f.load(std::sync::atomic::Ordering::Relaxed))
            .unwrap_or(false);
        if afk_cycle_should_stop(stopped, deadline_ms, now_ms()) {
            break;
        }
        let hwnd = match windows::find_main_window(pid) {
            Some(hwnd) => hwnd,
            None => continue,
        };
        if !windows::window_exists(hwnd) || !windows::window_is_arrangeable(hwnd) {
            continue;
        }

        windows::focus_window(hwnd);
        std::thread::sleep(std::time::Duration::from_millis(150));
        if windows::get_foreground_hwnd() != hwnd {
            missed += 1;
            continue;
        }
        windows::send_key(vk, scan, false);
        std::thread::sleep(std::time::Duration::from_millis(40));
        windows::send_key(vk, scan, true);
        hit += 1;

        std::thread::sleep(std::time::Duration::from_millis(
            config.inter_window_delay_ms.min(5000),
        ));
    }

    let stopped = stop_flag
        .map(|f| f.load(std::sync::atomic::Ordering::Relaxed))
        .unwrap_or(false);
    if !stopped && !previous_foreground.is_null() && windows::window_exists(previous_foreground) {
        windows::focus_window(previous_foreground);
    }

    Ok(AfkCycle { hit, missed })
}

#[cfg(any(target_os = "windows", test))]
#[derive(Debug, PartialEq)]
enum AfkWait {
    Sleep(i64),
    Cycle,
    Close,
}

#[cfg(any(target_os = "windows", test))]
fn afk_wait_step(now: i64, next_cycle_at: i64, close_at: Option<i64>) -> AfkWait {
    if close_at.is_some_and(|at| at <= now) {
        return AfkWait::Close;
    }
    if next_cycle_at <= now {
        return AfkWait::Cycle;
    }
    let until = close_at.map_or(next_cycle_at, |at| at.min(next_cycle_at));
    AfkWait::Sleep((until - now).min(5000))
}

#[cfg(target_os = "windows")]
async fn run_afk_session(app: tauri::AppHandle, session: AfkSession) {
    let mut auto_closed = false;
    'session: loop {
        if session
            .stop_flag
            .load(std::sync::atomic::Ordering::Relaxed)
        {
            break;
        }

        let config = match session.config.lock() {
            Ok(c) => c.clone(),
            Err(_) => break,
        };
        let interval_ms = (config.interval_seconds as i64) * 1000;

        let (next_cycle_at, close_at) = match session.runtime.lock() {
            Ok(mut runtime) => {
                let next = *runtime
                    .next_cycle_at_ms
                    .get_or_insert_with(|| now_ms() + interval_ms);
                (next, runtime.close_at_ms)
            }
            Err(_) => break,
        };

        loop {
            if session
                .stop_flag
                .load(std::sync::atomic::Ordering::Relaxed)
            {
                break 'session;
            }
            match afk_wait_step(now_ms(), next_cycle_at, close_at) {
                AfkWait::Sleep(ms) => sleep_interruptible(&session.stop_flag, ms).await,
                AfkWait::Cycle => break,
                AfkWait::Close => {
                    auto_closed = true;
                    break 'session;
                }
            }
        }

        let cycle_config = config.clone();
        let cycle_stop = session.stop_flag.clone();
        let result = {
            let _guard = match close_at {
                Some(at) => {
                    let wait = std::time::Duration::from_millis((at - now_ms()).max(0) as u64);
                    match tokio::time::timeout(wait, AFK_CYCLE_LOCK.lock()).await {
                        Ok(guard) => guard,
                        Err(_) => {
                            auto_closed = !session
                                .stop_flag
                                .load(std::sync::atomic::Ordering::Relaxed);
                            break 'session;
                        }
                    }
                }
                None => AFK_CYCLE_LOCK.lock().await,
            };
            tokio::task::spawn_blocking(move || {
                run_afk_cycle_blocking(&cycle_config, Some(&cycle_stop), close_at)
            })
            .await
            .unwrap_or_else(|e| Err(format!("AFK cycle failed: {}", e)))
        };

        if let Ok(mut runtime) = session.runtime.lock() {
            runtime.last_cycle_at_ms = Some(now_ms());
            runtime.next_cycle_at_ms = Some(now_ms() + interval_ms);
            runtime.total_cycles += 1;
            match result {
                Ok(cycle) => {
                    runtime.last_window_count = cycle.hit;
                    runtime.last_error = cycle.warning();
                }
                Err(error) => {
                    runtime.last_error = Some(error);
                }
            }
        }
        emit_afk_status(&app);
    }

    let killed = if auto_closed {
        tokio::task::spawn_blocking(cmd_kill_all_roblox)
            .await
            .ok()
            .and_then(|r| r.ok())
            .unwrap_or(0)
    } else {
        0
    };

    let owns_session = AFK_MANAGER
        .get_session()
        .map(|s| s.id == session.id)
        .unwrap_or(false);
    if owns_session {
        AFK_MANAGER.replace_session(None);
    }
    session.stopped_notify.notify_waiters();
    let reason = if auto_closed { "auto-close" } else { "stopped" };
    let _ = app.emit(
        "afk-stopped",
        serde_json::json!({ "reason": reason, "count": killed }),
    );
    emit_afk_status(&app);
}

#[cfg(target_os = "windows")]
#[tauri::command]
async fn start_afk_mode(
    app: tauri::AppHandle,
    interval_seconds: u64,
    key: String,
    inter_window_delay_ms: u64,
) -> Result<AfkStatusPayload, String> {
    use platform::windows;

    if interval_seconds < 10 {
        return Err("Interval must be at least 10 seconds".into());
    }
    if windows::vk_and_scan(&key).is_none() {
        return Err(format!("Unsupported key: {}", key));
    }

    if let Some(existing) = AFK_MANAGER.get_session() {
        existing
            .stop_flag
            .store(true, std::sync::atomic::Ordering::Relaxed);
        let _ = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            existing.stopped_notify.notified(),
        )
        .await;
        AFK_MANAGER.replace_session(None);
    }

    let started_at_ms = now_ms();
    let auto_close_minutes = app
        .state::<SettingsStore>()
        .get_int("Afk", "AutoCloseMinutes")
        .unwrap_or(0)
        .clamp(0, 1440);
    let close_at_ms =
        (auto_close_minutes > 0).then(|| started_at_ms + auto_close_minutes * 60_000);
    let session = AfkSession {
        id: AFK_MANAGER.next_session_id(),
        stop_flag: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        stopped_notify: std::sync::Arc::new(tokio::sync::Notify::new()),
        started_at_ms,
        config: std::sync::Arc::new(std::sync::Mutex::new(AfkConfig {
            interval_seconds,
            key,
            inter_window_delay_ms: inter_window_delay_ms.clamp(50, 5000),
        })),
        runtime: std::sync::Arc::new(std::sync::Mutex::new(AfkRuntime {
            close_at_ms,
            ..initial_afk_runtime(started_at_ms, interval_seconds)
        })),
    };

    AFK_MANAGER.replace_session(Some(session.clone()));
    let handle = tokio::spawn(run_afk_session(app.clone(), session));
    AFK_MANAGER.set_task(handle);

    let status = current_afk_status();
    emit_afk_status(&app);
    Ok(status)
}

#[cfg(target_os = "windows")]
#[tauri::command]
async fn stop_afk_mode(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(session) = AFK_MANAGER.get_session() {
        session
            .stop_flag
            .store(true, std::sync::atomic::Ordering::Relaxed);
        let _ = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            session.stopped_notify.notified(),
        )
        .await;
        AFK_MANAGER.abort_task();
        AFK_MANAGER.replace_session(None);
    }
    emit_afk_status(&app);
    Ok(())
}

#[cfg(target_os = "windows")]
#[tauri::command]
fn get_afk_mode_status() -> Result<AfkStatusPayload, String> {
    Ok(current_afk_status())
}

#[cfg(target_os = "windows")]
#[tauri::command]
async fn afk_trigger_now(key: String, inter_window_delay_ms: u64) -> Result<u32, String> {
    let config = AfkConfig {
        interval_seconds: 0,
        key,
        inter_window_delay_ms: inter_window_delay_ms.clamp(50, 5000),
    };
    let _guard = AFK_CYCLE_LOCK.lock().await;
    tokio::task::spawn_blocking(move || run_afk_cycle_blocking(&config, None, None))
        .await
        .unwrap_or_else(|e| Err(format!("AFK cycle failed: {}", e)))
        .and_then(|cycle| match cycle.warning() {
            Some(warning) if cycle.hit == 0 => Err(warning),
            _ => Ok(cycle.hit),
        })
}

#[cfg(not(target_os = "windows"))]
#[tauri::command]
async fn start_afk_mode(
    _interval_seconds: u64,
    _key: String,
    _inter_window_delay_ms: u64,
) -> Result<AfkStatusPayload, String> {
    Err("Not supported on this platform".into())
}

#[cfg(not(target_os = "windows"))]
#[tauri::command]
async fn stop_afk_mode() -> Result<(), String> {
    Ok(())
}

#[cfg(not(target_os = "windows"))]
#[tauri::command]
fn get_afk_mode_status() -> Result<AfkStatusPayload, String> {
    Ok(AfkStatusPayload::default())
}

#[cfg(not(target_os = "windows"))]
#[tauri::command]
async fn afk_trigger_now(_key: String, _inter_window_delay_ms: u64) -> Result<u32, String> {
    Err("Not supported on this platform".into())
}

#[cfg(all(test, target_os = "windows"))]
mod afk_tests {
    use super::initial_afk_runtime;

    #[test]
    fn initial_runtime_carries_first_deadline() {
        let runtime = initial_afk_runtime(1_000, 600);
        assert_eq!(runtime.next_cycle_at_ms, Some(601_000));
        assert_eq!(runtime.last_cycle_at_ms, None);
        assert_eq!(runtime.total_cycles, 0);
    }
}

#[cfg(test)]
mod afk_wait_tests {
    use super::{afk_wait_step, AfkWait};

    #[test]
    fn sleeps_at_most_five_seconds() {
        assert_eq!(afk_wait_step(0, 600_000, None), AfkWait::Sleep(5000));
    }

    #[test]
    fn sleeps_until_nearer_deadline() {
        assert_eq!(afk_wait_step(0, 3000, None), AfkWait::Sleep(3000));
        assert_eq!(afk_wait_step(0, 600_000, Some(1200)), AfkWait::Sleep(1200));
    }

    #[test]
    fn cycles_when_due() {
        assert_eq!(afk_wait_step(10_000, 10_000, None), AfkWait::Cycle);
        assert_eq!(afk_wait_step(10_000, 10_000, Some(20_000)), AfkWait::Cycle);
    }

    #[test]
    fn closes_when_close_deadline_passed() {
        assert_eq!(afk_wait_step(5000, 600_000, Some(5000)), AfkWait::Close);
    }

    #[test]
    fn close_wins_over_due_cycle() {
        assert_eq!(afk_wait_step(10_000, 9000, Some(10_000)), AfkWait::Close);
    }

    #[test]
    fn cycle_stops_at_close_deadline() {
        use super::afk_cycle_should_stop;
        assert!(!afk_cycle_should_stop(false, None, 10_000));
        assert!(!afk_cycle_should_stop(false, Some(20_000), 10_000));
        assert!(afk_cycle_should_stop(false, Some(10_000), 10_000));
        assert!(afk_cycle_should_stop(true, None, 0));
    }
}
