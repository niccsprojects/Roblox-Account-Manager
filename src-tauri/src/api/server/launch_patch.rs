fn patch_client_settings_for_launch(settings: &SettingsStore) {
    crate::patch_client_settings_for_launch(settings, crate::LaunchClientProfile::Normal, None);
}

#[cfg(target_os = "windows")]
async fn track_launched_client(
    settings: &'static SettingsStore,
    slot: crate::LaunchSlot,
    user_id: i64,
    browser_tracker_id: String,
) {
    let _ = tokio::spawn(async move {
        let detected = slot
            .wait_for_new_pid(std::time::Duration::from_secs(12))
            .await;
        if let Some(pid) = detected {
            crate::platform::windows::tracker().track(user_id, pid, browser_tracker_id);
        }
        drop(slot);
        if let Some(pid) = detected {
            crate::apply_windows_post_launch_profile(
                None,
                settings,
                crate::LaunchClientProfile::Normal,
                pid,
            )
            .await;
        }
    })
    .await;
}
