# Implementation Plan — Phase 1: Infrastructure Migration (Final)

This implementation plan details the technical steps to build the infrastructure of the egui-based **Handy** desktop application. We will migrate core systems (Settings, System Tray, i18n, Single-instance IPC, Autostart, and Logging) away from Tauri to a standalone Rust stack.

---

## User Review Required

> [!IMPORTANT]
> **New Crate `handy-core`**: We will create a new package `handy-core` at the workspace level for platform-independent code. `AppSettings`, all ~40 helper functions (`default_*()`, `get_default_settings()`, `ensure_post_process_defaults()`), custom types (`SecretMap`), and default configurations will live in `handy-core/src/settings.rs`. `serde` will be included with `features = ["derive"]`.
>
> **i18n Flattening Test-Helper**: We will implement the recursive nested JSON flattener and placeholder replacer as a test helper (`#[cfg(test)]` or a dedicated test block `#[test] fn convert_all()`) inside `handy-egui`. This ensures it runs on-demand or during tests and is **never** compiled into the production binary.
>
> **Tray Menu & Eframe Event Integration**: To avoid event loop conflicts, `AppTray` will hook into the global event receivers: `muda::MenuEvent::receiver()` and `tray_icon::TrayIconEvent::receiver()`. We will query these non-blockingly via `try_recv()` inside `eframe`'s main application loop, ensuring robust and smooth rendering across Windows, macOS, and Linux.
>
> **Target Dependency Configurations**:
> * We will retain the existing `windows = "0.58"` dependency in `handy-egui` for named pipes and Windows-specific API bindings.
> * We will add target-dependent Objective-C packages on macOS (`objc2` and `objc2-app-kit`). Their exact versions will be marked **TBD — verify during implementation** to prevent transitive version conflicts with `eframe`/`winit`.
> * We will use `auto-launch = "^0.4"` (matching actual crates.io releases) and verify standard semver behaviors.
>
> **Single-Instance file-lock limits**: We note as a known limitation that the file-based lock of the `single-instance` crate may experience issues on some Linux DEs (Wayland) and macOS during system sleep/hibernation.

## Open Questions

> [!NOTE]
> None. All technical details are clarified and ready for implementation.

---

## Proposed Changes

### Component: handy-core [NEW]

A platform-independent library crate for shared structures.

#### [NEW] [Cargo.toml](file:///D:/Git/Handy/handy-core/Cargo.toml)
* Configure a new library package named `handy-core`.
* Dependencies:
  * `serde = { version = "1", features = ["derive"] }`
  * `serde_json = "1"`
  * `sys-locale = "0.3"`
  * `log = "0.4"`

#### [NEW] [lib.rs](file:///D:/Git/Handy/handy-core/src/lib.rs)
* Expose the `settings` module.

#### [NEW] [settings.rs](file:///D:/Git/Handy/handy-core/src/settings.rs)
* Contains `AppSettings`, `SecretMap`, and all other helper types and default enums.
* Port all 40+ helper functions (`default_*()`, `get_default_settings()`, `ensure_post_process_defaults()`) from `src-tauri/src/settings.rs`.
* Replace `tauri_plugin_os::locale()` with `sys_locale::get_locale().unwrap_or_else(|| "en".to_string())`.

---

### Component: handy-egui (Package Configuration & Assets)

We will modularize dependencies and copy assets for standalone Egui execution.

#### [MODIFY] [Cargo.toml](file:///D:/Git/Handy/handy-egui/Cargo.toml)
* Retain current `windows = "0.58"` target dependency for pipes.
* Add local dependency: `handy-core = { path = "../handy-core" }`
* Add packages:
  * `serde = { version = "1", features = ["derive"] }` & `serde_json = "1"`.
  * `tray-icon = "^0.17"` (exact version TBD verified during implementation) and `muda = "^0.15"`.
  * `rust-i18n = "3"` for compile-time locale embedding.
  * `single-instance = "^0.3"` for primary locks.
  * `auto-launch = "^0.4"` for launch-on-startup.
  * `tracing = "0.1"`, `tracing-subscriber = { version = "0.3", features = ["env-filter"] }`, and `tracing-appender = "0.2"` for günlük/daily log rotation.
  * `image = { version = "0.25", features = ["png"] }` for state icon loading.
  * `sys-locale = "0.3"`.
* For macOS targets:
  * Add `objc2` and `objc2-app-kit` (versions **TBD — verify during implementation**).

#### [NEW] [resources](file:///D:/Git/Handy/handy-egui/resources) (directory assets)
* Copy PNG files from `src-tauri/resources/` to make Egui self-contained:
  * `tray_idle.png`, `tray_idle_dark.png`
  * `tray_recording.png`, `tray_recording_dark.png`
  * `tray_transcribing.png`, `tray_transcribing_dark.png`
  * `handy.png` (colored idle), `recording.png` (colored recording), `transcribing.png` (colored transcribing).

---

### Component: SettingsStore & Legacy Migration

We will implement settings loading/saving and unwrap Tauri's root object wrapper.

#### [NEW] [settings_store.rs](file:///D:/Git/Handy/handy-egui/src/settings_store.rs)
* Save configurations to `%LOCALAPPDATA%/Handy/settings.json`.
* Read and migrate legacy store data from `%APPDATA%/com.handy.app/settings_store.json`.
* Unwrap Tauri store wrapper:
  ```rust
  #[derive(serde::Deserialize)]
  struct LegacyTauriStore {
      settings: AppSettings,
  }
  ```

---

### Component: Stateful System Tray

We will build a dynamic tray manager driven by the eframe draw loop.

#### [NEW] [tray.rs](file:///D:/Git/Handy/handy-egui/src/tray.rs)
* Implement stateful `AppTray` supporting `Idle`, `Recording`, and `Transcribing` states.
* Load correct PNG icons based on state and current visual theme (Dark/Light/Colored).
* Update `muda` menus dynamically depending on state.
* Localize tray strings via `rust-i18n` macro (`t!("tray.settings")`, etc.).
* Poll globally via `muda::MenuEvent::receiver()` inside the main application loop, handling callbacks gracefully.

---

### Component: Translation Test-Helper & i18n Setup

We will flatten the JSON assets and embed them.

#### [NEW] [i18n.rs](file:///D:/Git/Handy/handy-egui/src/i18n.rs)
* Initialize `rust_i18n::i18n!("handy-egui/locales");`.
* Document RTL support limits in Egui.

#### [MODIFY] [main.rs](file:///D:/Git/Handy/handy-egui/src/main.rs) (Test module)
* Add a test helper `#[test] fn convert_all_translations()`:
  * Reads `src/i18n/locales/*/translation.json`.
  * Flatten keys recursively: `{"onboarding": {"models": {"small": {"name": "..."}}}}` -> `{"onboarding.models.small.name": "..."}`.
  * Replaces all `{{var}}` with `%{var}`.
  * Writes to `handy-egui/locales/[locale].json`.

---

### Component: Single-Instance, IPC & macOS Dock Policy

We will refactor existing IPC and apply platform-specific dock hiding.

#### [NEW] [ipc.rs](file:///D:/Git/Handy/handy-egui/src/ipc.rs)
* Refactor existing named pipe/Unix socket logic out of `main.rs`.
* Support forwarding all 6 CLI arguments: `--toggle-transcription`, `--toggle-post-process`, `--cancel`, `--debug`, `--start-hidden`, `--no-tray`.

#### [NEW] [dock.rs](file:///D:/Git/Handy/handy-egui/src/dock.rs)
* On macOS, implement `set_dock_icon_visible(visible: bool)` using `objc2`:
  * Hidden: `NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory`.
  * Visible: `NSApp setActivationPolicy:NSApplicationActivationPolicyRegular`.
* Other platforms receive a stub function.

---

### Component: Autostart & Rolling Logging Stack

We will configure start hidden options and logs.

#### [NEW] [logging.rs](file:///D:/Git/Handy/handy-egui/src/logging.rs)
* Configure `tracing` with daily rolling log files in `%LOCALAPPDATA%/Handy/logs/` using `tracing-appender::rolling::daily`.
* Parse CLI `--debug` to upgrade filtering to Trace/Debug.

#### [NEW] [autostart.rs](file:///D:/Git/Handy/handy-egui/src/autostart.rs)
* Implement `set_autostart(enabled: bool)` using `auto-launch = "^0.4"`, passing `--start-hidden`.

---

### Component: Coordinate Main Program Loop

We will bind modules and manage window visibility.

#### [MODIFY] [main.rs](file:///D:/Git/Handy/handy-egui/src/main.rs)
* Keep `main.rs` clean by importing modular files.
* Initialize tracing logs, perform single instance checking, and start loop IPC listener.
* Migrate and load `AppSettings`.
* Hook up `AppTray` and poll its events inside eframe's event loop.
* Manage window minimizes, hide policies, and macOS Dock adjustments.

---

## Verification Plan

### Automated Tests
* Run `cargo test` to execute:
  * `convert_all_translations` (generates the Egui locales folder).
  * `SettingsStore` load, defaults merge, and migration tests.
  * IPC payload parsing.
  * `rust-i18n` dynamic language switching tests.

### Manual Verification
* Start Egui app and confirm correct settings storage/migration.
* Validate stateful tray icons change in Dark/Light modes.
* Verify Dock icon toggling behavior on macOS window hides.
* Forward CLI triggers from duplicate process to verify Named Pipe/Unix socket messaging.
* Confirm rolling daily log file creations.
