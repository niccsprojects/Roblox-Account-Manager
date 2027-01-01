const MIN_WINDOW_HEIGHT: f64 = 200.0;

pub fn has_open_window(pid: u32) -> bool {
    use core_foundation::base::{CFType, TCFType};
    use core_foundation::dictionary::CFDictionary;
    use core_foundation::number::CFNumber;
    use core_foundation::string::CFString;
    use core_graphics::window::{
        copy_window_info, kCGNullWindowID, kCGWindowBounds, kCGWindowListOptionAll,
        kCGWindowOwnerPID,
    };

    let Some(windows) = copy_window_info(kCGWindowListOptionAll, kCGNullWindowID) else {
        return true;
    };
    let (owner_key, bounds_key) = unsafe {
        (
            CFString::wrap_under_get_rule(kCGWindowOwnerPID),
            CFString::wrap_under_get_rule(kCGWindowBounds),
        )
    };
    windows.iter().any(|window| {
        let window: CFDictionary<CFString, CFType> =
            unsafe { CFDictionary::wrap_under_get_rule(*window as _) };
        let owner = window
            .find(&owner_key)
            .and_then(|value| value.downcast::<CFNumber>())
            .and_then(|value| value.to_i64());
        if owner != Some(i64::from(pid)) {
            return false;
        }
        window
            .find(&bounds_key)
            .and_then(|value| value.downcast::<CFDictionary>())
            .and_then(|bounds| {
                let bounds: CFDictionary<CFString, CFType> =
                    unsafe { CFDictionary::wrap_under_get_rule(bounds.as_concrete_TypeRef()) };
                let height = bounds.find(CFString::from_static_string("Height"))?;
                height.downcast::<CFNumber>()?.to_f64()
            })
            .is_some_and(|height| height >= MIN_WINDOW_HEIGHT)
    })
}

pub fn ask_process_to_quit(pid: u32) {
    let _ = Command::new("kill").args(["-TERM", &pid.to_string()]).status();
}
