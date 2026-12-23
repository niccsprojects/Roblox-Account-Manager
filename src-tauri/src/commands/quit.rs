const QUIT_REPEAT_AFTER: std::time::Duration = std::time::Duration::from_secs(3);

static QUIT_ASKED_AT: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

fn quit_was_repeated(since_question: Option<std::time::Duration>) -> bool {
    since_question.is_some_and(|age| age >= QUIT_REPEAT_AFTER)
}

fn clients_closed_on_quit(app: &AppHandle<Wry>) -> usize {
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    {
        let settings = app.state::<SettingsStore>();
        if settings.get_bool("General", "EnableMultiRbx") {
            let open = client_platform::get_roblox_pids().len();
            return if open > 1 { open } else { 0 };
        }
    }
    let _ = app;
    0
}

fn show_main_window(app: &AppHandle<Wry>) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn may_quit(app: &AppHandle<Wry>) -> bool {
    let clients = clients_closed_on_quit(app);
    if clients == 0 {
        return true;
    }
    let Ok(mut asked_at) = QUIT_ASKED_AT.lock() else {
        return true;
    };
    if quit_was_repeated(asked_at.map(|at| at.elapsed())) {
        return true;
    }
    if asked_at.is_none() {
        *asked_at = Some(std::time::Instant::now());
        show_main_window(app);
        return app.emit("confirm-quit", clients).is_err();
    }
    false
}

#[tauri::command]
fn answer_quit(app: AppHandle<Wry>, quit: bool) {
    if quit {
        app.exit(0);
    } else if let Ok(mut asked_at) = QUIT_ASKED_AT.lock() {
        *asked_at = None;
    }
}

#[cfg(test)]
mod quit_tests {
    use super::*;

    #[test]
    fn only_a_deliberate_second_attempt_skips_the_question() {
        let secs = |s| Some(std::time::Duration::from_secs(s));
        assert!(!quit_was_repeated(None));
        assert!(!quit_was_repeated(secs(0)));
        assert!(quit_was_repeated(secs(5)));
    }
}
