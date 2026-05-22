/// Set macOS Dock icon visibility using dynamic activation policies.
/// On non-macOS platforms, this is a no-op stub.
#[cfg(target_os = "macos")]
pub fn set_dock_icon_visible(visible: bool) {
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};

    unsafe {
        let app = NSApplication::sharedApplication();
        let policy = if visible {
            NSApplicationActivationPolicy::NSApplicationActivationPolicyRegular
        } else {
            NSApplicationActivationPolicy::NSApplicationActivationPolicyAccessory
        };
        let _: bool = app.setActivationPolicy(policy);
    }
}

#[cfg(not(target_os = "macos"))]
pub fn set_dock_icon_visible(_visible: bool) {
    // No-op stub for Windows/Linux
}
