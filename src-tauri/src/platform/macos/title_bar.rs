const DRAG_AREA_HEIGHT: f64 = 40.0;

pub fn accept_first_press_on_title_bar(window: &tauri::WebviewWindow) {
    use objc2::runtime::{AnyObject, Bool, Imp, Sel};
    use objc2::sel;
    use objc2_app_kit::{NSEvent, NSView};

    extern "C-unwind" fn accepts_first_mouse(
        view: &NSView,
        _: Sel,
        event: Option<&NSEvent>,
    ) -> Bool {
        Bool::new(event.is_some_and(|event| {
            view.convertPoint_fromView(event.locationInWindow(), None).y < DRAG_AREA_HEIGHT
        }))
    }

    let _ = window.with_webview(|webview| unsafe {
        let view = &*webview.inner().cast::<AnyObject>();
        if let Some(method) = view.class().instance_method(sel!(acceptsFirstMouse:)) {
            method.set_implementation(std::mem::transmute::<*const (), Imp>(
                accepts_first_mouse as *const (),
            ));
        }
    });
}

pub fn move_window_to_pointer(window: &tauri::WebviewWindow, grab_x: f64, grab_y: f64) {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSEvent, NSScreen, NSWindow};

    let (Some(main_thread), Ok(ns_window)) = (MainThreadMarker::new(), window.ns_window()) else {
        return;
    };

    let pointer = NSEvent::mouseLocation();
    let mut top_left = pointer;
    top_left.x -= grab_x;
    top_left.y += grab_y;

    let screen = NSScreen::screens(main_thread)
        .to_vec()
        .into_iter()
        .find(|screen| {
            let frame = screen.frame();
            pointer.x >= frame.origin.x
                && pointer.x < frame.origin.x + frame.size.width
                && pointer.y > frame.origin.y
                && pointer.y <= frame.origin.y + frame.size.height
        });
    if let Some(screen) = screen {
        let visible = screen.visibleFrame();
        top_left.y = top_left.y.min(visible.origin.y + visible.size.height);
    }

    let ns_window = unsafe { &*ns_window.cast::<NSWindow>() };
    ns_window.setFrameTopLeftPoint(top_left);
}
