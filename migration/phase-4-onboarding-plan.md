# Phase 4 Onboarding Implementation Plan

This plan covers the implementation of the first-run onboarding experience in the `handy-egui` prototype, replacing the old React-based logic while addressing all requested functionality, including the returning user path and platform-specific behaviors.

## Proposed Changes

---

### 1. Core Onboarding Logic (`handy-egui/src/onboarding.rs`)

#### State & Step Management
- **`OnboardingStep` Enum**: `Checking` (transient), `Permissions`, `ModelSelect` (mandatory), `Done`.
- **`check_onboarding_status(model_mgr: &dyn ModelManagerTrait, start_hidden: bool) -> OnboardingStep`**:
  - Implements the returning user bifurcation:
    - No models + permissions needed → `Permissions` (then `ModelSelect` → `Done`).
    - No models + permissions OK → `ModelSelect` → `Done`.
    - Models exist + permissions needed → `Permissions` → `Done`.
    - Models exist + permissions OK → `Done`.
  - **Hidden Window Scenario**: If `start_hidden` is true but the resulting step is NOT `Done`, the function returns a flag or we explicitly set `window_visible = true` and show the viewport.

#### Permission Polling
- Implement continuous polling in `render_permissions()` when waiting for user to grant access.
- Use `ctx.request_repaint_after(std::time::Duration::from_secs(1))` to automatically re-evaluate permission state after the user clicks "Grant" (which opens system settings). This removes the need for manual restarts.

#### Platform-Specific Permission APIs
*Note: We gracefully fall back to `true` (granted) if native APIs error out, to prevent permanently blocking the user.*
- **macOS**:
  - **Accessibility**: Use `extern "C"` to bind `AXIsProcessTrusted()` from the `ApplicationServices` framework (since it's a C-API, not an Objective-C object). Link the framework in a build script or via `#[link]`.
  - **Microphone**: Use `objc2` and `msg_send!` to call `[AVCaptureDevice authorizationStatusForMediaType:]` from the `AVFoundation` framework.
- **Windows**: Use the `windows` crate with `Windows_Devices_Enumeration` to access `DeviceAccessInformation::CreateFromDeviceClass`.
- **Linux**: Permissions step is a no-op that immediately evaluates to `true` (granted) and is skipped.

#### Model Selection
- Read models via `model_mgr.get_available_models()`.
- Filter out already downloaded models.
- Identify "recommended" models (can rely on a model ID like "medium" or add an `is_recommended` flag to the stub) and render them prominently.
- **Mandatory Download**: The user cannot skip this step. They must initiate a download to reach `Done`.
- Re-use `HandyApp::download_state` instead of creating new state fields. The UI will check `download_state.downloading_id` and poll its `promise` progress.

#### Post-Onboarding Initialization
When transitioning to `OnboardingStep::Done`, execute:
- `tray.update_state(self.tray_state, self.tray_theme)`
- `audio_mgr.refresh_devices()`
- Hook point for Phase 5 shortcut/Enigo initialization.

---

### 2. Application Integration (`handy-egui/src/app.rs`)

- Integrate the `onboarding.rs` UI rendering inside `eframe::App::update()`.
- If `self.onboarding_step != OnboardingStep::Done`:
  - Show the onboarding flow in `egui::CentralPanel::default()`.
  - Check `check_onboarding_status()` during the transient `Checking` phase.
  - Automatically reveal the window if `start_hidden` was `true` but onboarding is required.
- Maintain existing `poll_events` execution so background tasks (like IPC or tray interactions) continue running.

---

### 3. Build & Dependencies (`handy-egui/Cargo.toml`)

- **Windows**: Add `Windows_Devices_Enumeration` and `Windows_Media_Capture` features to the `windows` crate.
- **macOS**: Add `AVFoundation` and `ApplicationServices` to the build configuration (via `.cargo/config.toml` rustflags or a `build.rs` if needed for linking).

## Verification Plan

### Automated Tests
- Unit tests for `check_onboarding_status()` covering:
  - New user (no models, no permissions).
  - Returning user (has models, no permissions).
  - Returning user (has models, has permissions).

### Manual Verification
1. **Returning User Path**: Launch with models already marked as downloaded. Verify it skips `ModelSelect`.
2. **Hidden Window Scenario**: Run with `--start-hidden` (via Makefile or CLI). If onboarding is needed, verify the window forces itself visible.
3. **Permission Polling**: On the permissions screen, click "Grant". Switch to system settings, toggle the permission, switch back. Verify the UI updates automatically within 1-2 seconds without a restart.
4. **Graceful Degradation**: Introduce an artificial error in the native permission check and verify it allows the user to proceed.
5. **Download Integration**: Select a model, verify the progress bar uses the existing `DownloadState`, and ensure the app transitions to the main UI once queued. Verify you cannot skip without starting a download.
