//! Quitting the app the platform's own way when its window closes.
//!
//! On macOS an eframe app must not leave by closing its window: eframe drops the window while
//! AppKit's run loop still runs, and on the next display cycle AppKit's Touch Bar code touches the
//! view that is gone, raising an Objective-C exception that crashes the app. `-[NSApplication
//! terminate:]`, what Cmd-Q does, ends the process first and still runs eframe's `on_exit`.
//! (The cause and the fix are described in craft-libs' `craft-quit`.)

/// Schedules `-[NSApplication terminate:]` and returns true; the caller keeps its window open and
/// the process ends once the current event has been handled. The call is queued on the main
/// dispatch queue because terminating inside winit's event handler would re-enter it, which panics.
/// Returns false on other platforms, where the caller closes its window as usual.
#[cfg(target_os = "macos")]
pub fn quit() -> bool {
    dispatch2::DispatchQueue::main().exec_async(|| {
        // The main queue's work runs on the main thread, so the marker is always there.
        if let Some(mtm) = objc2::MainThreadMarker::new() {
            objc2_app_kit::NSApplication::sharedApplication(mtm).terminate(None);
        }
    });
    true
}

/// Other platforms close the window as usual.
#[cfg(not(target_os = "macos"))]
pub fn quit() -> bool {
    false
}
