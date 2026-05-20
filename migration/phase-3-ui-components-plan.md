# Phase 3 — UI Components (Implementation Plan v2)

**Goal:** Implement all 7 settings sections + Sidebar + Footer in `handy-egui`, replacing the current prototype scaffolding in `main.rs` with the real application UI.

**Depends on:** Phase 1 ✅, Phase 2 ✅

**Estimated effort:** 7–8 weeks (plan phase only — no changes made yet)

---

## Context: Current State

After Phase 2 the prototype (`handy-egui/src/main.rs`) is a single 754-line file containing:
- Infrastructure verification panels (Sections 1–5) — **will be removed**
- Overlay simulation panel (Section 2.5) — **kept as debug-only, behind `debug_mode` flag**
- Real overlay rendering and IPC/tray plumbing — **kept unchanged**

**What changes in Phase 3:**
- Replace verification panels with real settings UI
- Split monolithic `main.rs` into a proper module tree
- Integrate **stub managers** with trait interfaces (real wiring in Phase 5)
- Add Phase 3 Cargo dependencies

> [!IMPORTANT]
> **Onboarding is NOT part of Phase 3.** `HandyApp` always starts in the "Done" state (main UI). The `OnboardingStep` enum and onboarding rendering are Phase 4. Without this explicit statement there is a risk of losing the onboarding flow during the Phase 3 restructure.

---

## Decisions Made (from review)

| # | Question | Decision |
|---|----------|----------|
| 1 | Stub managers or real? | **Stubs with trait interfaces** — real wiring in Phase 5 |
| 2 | Shortcut live re-registration | **Deferred to Phase 5** — Phase 3 only saves to `AppSettings` |
| 3 | History audio playback | **Deferred to Phase 5** — no `rodio` dependency added now |
| 4 | Post-process live model fetch | **Manual text entry** in Phase 3 |
| 5 | Open App Data Dir | **`handy-egui` data dir** (`get_settings_path().parent()`) — not Tauri |
| 6 | `self_update` update checker | **Phase 5** — not in Phase 3 |
| 7 | `ureq` for HTTP | **Not added in Phase 3** — model download is stub simulation |

---

## Cargo Dependencies

#### [MODIFY] [Cargo.toml](file:///D:/Git/Handy/handy-egui/Cargo.toml)

**Add:**
```toml
# Async model download progress (spawn_thread only — no smol needed)
poll-promise = "0.6"

# Clipboard for history copy-to-clipboard
arboard = "3"

# Open URLs / folders / system settings pages
open = "5"
```

**Not added in Phase 3:** `ureq`, `rodio`, `self_update` — all deferred to Phase 4/5.

> [!NOTE]
> `poll_promise::Promise::spawn_thread` does **not** require the `smol` feature — that feature is only needed for async closures via `Promise::spawn`. `spawn_thread` uses OS threads directly.

---

## Module Tree

Split `main.rs` into focused modules:

```
handy-egui/src/
├── main.rs              # Entry point + eframe::run_native (≈100 lines)
├── app.rs               # [NEW] HandyApp struct + eframe::App impl + poll_events
├── autostart.rs         # (unchanged)
├── dock.rs              # (unchanged)
├── i18n.rs              # (unchanged)
├── ipc.rs               # (unchanged)
├── logging.rs           # (unchanged)
├── overlay.rs           # (unchanged)
├── settings_store.rs    # (unchanged)
├── tray.rs              # (unchanged)
├── managers/
│   ├── mod.rs           # [NEW] Trait definitions + re-exports
│   ├── stub_audio.rs    # [NEW] StubAudioManager
│   ├── stub_model.rs    # [NEW] StubModelManager
│   └── stub_history.rs  # [NEW] StubHistoryManager
└── ui/
    ├── mod.rs            # [NEW]
    ├── sidebar.rs        # [NEW] Section enum + sidebar render
    ├── footer.rs         # [NEW] Footer panel
    ├── widgets/
    │   ├── mod.rs        # [NEW]
    │   ├── row_toggle.rs # [NEW]
    │   └── shortcut_recorder.rs  # [NEW]
    └── sections/
        ├── mod.rs        # [NEW]
        ├── general.rs    # [NEW]
        ├── audio.rs      # [NEW]
        ├── model.rs      # [NEW]
        ├── shortcuts.rs  # [NEW]
        ├── history.rs    # [NEW]
        ├── post_process.rs # [NEW]
        └── advanced.rs   # [NEW]
```

---

## Component 1 — app.rs / HandyApp struct

```rust
pub struct HandyApp {
    settings:       AppSettings,
    active_section: Section,

    // Managers (stubs in Phase 3, real in Phase 5)
    audio_mgr:   Box<dyn AudioManagerTrait>,
    model_mgr:   Box<dyn ModelManagerTrait>,
    history_mgr: Box<dyn HistoryManagerTrait>,

    // Overlay (Phase 2)
    overlay:    RecordingOverlay,
    overlay_tx: Sender<OverlayCommand>,
    overlay_rx: Receiver<OverlayCommand>,

    // Tray (Phase 1)
    tray:       AppTray,
    tray_state: TrayState,
    tray_theme: TrayTheme,

    // Async model download
    download_state: DownloadState,

    // UI-only state
    window_visible:     bool,
    ipc_log:            Arc<Mutex<Vec<String>>>,
    shortcut_recording: HashMap<String, bool>,
    available_update:   Option<String>,
    // Note: onboarding_step is NOT in Phase 3 — always Done
}

// Extract download-related fields into a sub-struct to keep HandyApp manageable
struct DownloadState {
    promise:          Option<poll_promise::Promise<Result<(), String>>>,
    progress:         f32,
    rx:               Option<Receiver<f32>>,
    downloading_id:   Option<String>,
}
```

> [!NOTE]
> Extracting `DownloadState` into its own struct keeps `HandyApp` at ~15 fields rather than ~20. Similar grouping can be applied to `TrayContext { tray, tray_state, tray_theme }` in a future cleanup pass.

---

## Component 2 — Manager Traits

#### [NEW] managers/mod.rs

Define traits **now** so Phase 5 can swap in real implementations without touching call sites:

```rust
pub trait AudioManagerTrait: Send + Sync {
    fn get_microphones(&self) -> Vec<MicDevice>;
    fn get_output_devices(&self) -> Vec<String>;
    fn play_test_sound(&self);
    // Returns 16 mock levels for waveform display
    fn current_levels(&self) -> Vec<f32>;
}

pub trait ModelManagerTrait: Send + Sync {
    fn get_models(&self) -> Vec<ModelInfo>;
    fn is_model_loaded(&self) -> bool;
    fn select_model(&mut self, id: &str);
    fn delete_model(&mut self, id: &str);
    // Blocking call, called from spawn_thread
    fn download_model(&self, id: &str, progress: impl Fn(f32) + Send) -> Result<(), String>;
    fn unload_model(&self);
}

pub trait HistoryManagerTrait: Send + Sync {
    fn get_entries(&self) -> Vec<HistoryEntry>;
    fn delete_entry(&mut self, id: u64);
}

pub struct MicDevice    { pub name: String }
pub struct ModelInfo    { pub id: String, pub name: String, pub size_gb: f32,
                          pub description: String, pub is_downloaded: bool }
pub struct HistoryEntry { pub id: u64, pub transcription: String,
                          pub timestamp: std::time::SystemTime }
```

Stub implementations (e.g., `StubAudioManager`) implement these traits. In Phase 5, real managers implement the same traits, and the only change is:

```rust
// Phase 3:
audio_mgr: Box::new(StubAudioManager::new())
// Phase 5:
audio_mgr: Box::new(RealAudioManager::new(&settings))
```

---

## Component 3 — row_toggle Widget

#### [NEW] ui/widgets/row_toggle.rs

> [!IMPORTANT]
> `save_settings` must be called **only when this returns `true`** — i.e., only on actual change. Calling `save_settings` (which does `fs::write`) every frame is a performance bug.

```rust
/// Returns true ONLY when the value changed this frame.
pub fn row_toggle(
    ui: &mut egui::Ui,
    label: impl Into<egui::WidgetText>,
    description: &str,
    value: &mut bool,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(label);
            if !description.is_empty() {
                ui.small(description);
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.checkbox(value, "").changed() {
                changed = true;
            }
        });
    });
    ui.add_space(4.0);
    changed
}
```

**Call pattern in every section:**

```rust
if row_toggle(ui, t!("general.pushToTalk"), t!("general.pushToTalkDesc"),
              &mut self.settings.push_to_talk) {
    let _ = settings_store::save_settings(&self.settings);
}
```

---

## Component 4 — ShortcutRecorder Widget

#### [NEW] ui/widgets/shortcut_recorder.rs

Recording state is stored in `HandyApp::shortcut_recording: HashMap<String, bool>` because egui re-creates closures every frame. The widget is a free function (not a struct stored in `HandyApp`):

```rust
/// Returns true if the binding string changed.
pub fn show_shortcut_recorder(
    ui: &mut egui::Ui,
    binding_id: &str,
    current: &mut String,
    recording: &mut bool,  // mutable ref into HandyApp::shortcut_recording[binding_id]
) -> bool {
    let label = if *recording { "Press keys…" } else { current.as_str() };
    if ui.button(label).clicked() {
        *recording = true;
    }

    if *recording {
        let mut changed = false;
        ui.input(|i| {
            for event in &i.events {
                if let egui::Event::Key { key, pressed: true, modifiers, .. } = event {
                    *current = format_shortcut(*modifiers, *key);
                    *recording = false;
                    changed = true;
                    break;
                }
            }
        });

        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            *recording = false;
        }

        ui.ctx().request_repaint();
        return changed;
    }
    false
}

fn format_shortcut(m: egui::Modifiers, key: egui::Key) -> String {
    let mut parts = Vec::new();
    if m.ctrl  { parts.push("Ctrl");  }
    if m.alt   { parts.push("Alt");   }
    if m.shift { parts.push("Shift"); }
    if m.mac_cmd || m.command { parts.push("Cmd"); }
    parts.push(key.name());
    parts.join("+")
}
```

**Call pattern in `render_shortcuts()`:**

```rust
for (id, binding) in self.settings.bindings.iter_mut() {
    let recording = self.shortcut_recording.entry(id.clone()).or_insert(false);
    ui.horizontal(|ui| {
        ui.label(&binding.name);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if show_shortcut_recorder(ui, id, &mut binding.current_binding, recording) {
                let _ = settings_store::save_settings(&self.settings);
                // Phase 5: re-register shortcut via shortcut manager
            }
        });
    });
}
```

> [!WARNING]
> `self.settings.bindings.iter_mut()` and `self.shortcut_recording.entry(...)` cannot both borrow `self` mutably at the same time in Rust. **Solution:** collect the binding IDs into a local `Vec<String>` first, then index into both maps separately:
>
> ```rust
> let ids: Vec<String> = self.settings.bindings.keys().cloned().collect();
> for id in &ids {
>     let recording = self.shortcut_recording.entry(id.clone()).or_insert(false);
>     let binding = self.settings.bindings.get_mut(id).unwrap();
>     // ... render row
> }
> ```

---

## Component 5 — Sidebar + Layout

#### [NEW] ui/sidebar.rs

```rust
#[derive(Clone, Copy, PartialEq)]
pub enum Section {
    General, Audio, Model, Shortcuts, History, PostProcess, Advanced,
}

impl Section {
    pub fn all() -> &'static [Section] { &[...] }
    pub fn label_key(self) -> &'static str { /* "sidebar.general" etc */ }
    pub fn icon(self) -> &'static str { /* "⚙", "🎙", … */ }
}
```

Panel layout (order matters in egui — bottom panels must be added before CentralPanel):

```rust
fn render_main(&mut self, ctx: &egui::Context) {
    egui::SidePanel::left("sidebar").exact_width(160.0).resizable(false).show(...);
    egui::TopBottomPanel::bottom("footer").exact_height(32.0).show(...);
    egui::CentralPanel::default().show(ctx, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            match self.active_section { ... }
        });
    });
}
```

> [!NOTE]
> DPI note: `160.0` and `32.0` are in **logical pixels** (egui automatically scales by `ctx.pixels_per_point()`). At 200% DPI these become 320px and 64px physical pixels — which may look oversized. Consider using `ctx.style().spacing` values as a baseline, or test on 150%/200% before finalising. If proportions look off, switch sidebar width to `ui.available_width() * 0.22` or similar.

---

## Component 6 — Section Implementations

### General

| Setting | Widget | Save trigger |
|---|---|---|
| Push to Talk | `row_toggle` | on change |
| Audio Feedback | `row_toggle` | on change |
| Volume | `Slider` (0.0–1.0, only if audio_feedback=true) | `response.changed()` |
| Sound Theme | `ComboBox` | `response.changed()` |
| App Language | `ComboBox` | on change + `i18n::init_i18n()` |
| Start Hidden | `row_toggle` | on change |
| Autostart | `row_toggle` | on change + `autostart::set_autostart()` |
| Show Tray Icon | `row_toggle` | on change |
| Update Checks | `row_toggle` | on change |
| Overlay Position | `ComboBox` | on change |

### Audio

| Feature | Notes |
|---|---|
| Mic selector | `ComboBox` from `audio_mgr.get_microphones()` |
| Live waveform | `allocate_painter` 16-bar from `audio_mgr.current_levels()` — called every frame only when Audio section is active |
| Output device | `ComboBox` |
| Always On Mic | `row_toggle` |
| Mute While Recording | `row_toggle` |
| Play Test Sound | button → `audio_mgr.play_test_sound()` |
| Windows mic settings | `#[cfg(windows)]` button → `open::that("ms-settings:privacy-microphone")` |

### Model

Async download pattern:

```rust
fn start_download(&mut self, model_id: &str) {
    let mgr = self.model_mgr.clone_arc(); // Arc<dyn ModelManagerTrait>
    let id = model_id.to_string();
    let (tx, rx) = std::sync::mpsc::channel::<f32>();
    self.download_state.rx = Some(rx);
    self.download_state.downloading_id = Some(id.clone());
    self.download_state.progress = 0.0;
    self.download_state.promise = Some(poll_promise::Promise::spawn_thread(
        "model_download",
        move || mgr.download_model(&id, move |p| { let _ = tx.send(p); })
    ));
}
```

Progress polling in `poll_events()`:

```rust
if let Some(rx) = &self.download_state.rx {
    while let Ok(p) = rx.try_recv() {
        self.download_state.progress = p;
    }
}
if let Some(promise) = &self.download_state.promise {
    if promise.ready().is_some() {
        self.download_state.promise = None;
        self.download_state.rx = None;
        self.download_state.downloading_id = None;
    }
}
```

Model delete: **no confirmation dialog in Phase 3** (deferred to Phase 5 via `rfd`).

### Shortcuts

See ShortcutRecorder section above. Borrow-checker fix: collect IDs into `Vec` first.

Live shortcut re-registration: **deferred to Phase 5**.

### History

Copy via `arboard`:

```rust
if ui.small_button("📋").clicked() {
    if let Ok(mut cb) = arboard::Clipboard::new() {
        let _ = cb.set_text(entry.transcription.clone());
    }
}
```

Audio playback: **deferred to Phase 5**.

### Post-Process

- Enable toggle → if false, early return (rest hidden)
- Provider `ComboBox`; when changed, save settings
- API key: `TextEdit::singleline(...).password(true)`, keyed by `post_process_provider_id`
- Base URL editor: shown only if `provider.allow_base_url_edit`
- Model: manual `TextEdit` (live API fetch deferred to Phase 5)
- Prompt CRUD: `Vec<LLMPrompt>` — add/edit name+text/delete/select active

### Advanced

All settings from Phase 3 spec: Whisper Accelerator, ORT Accelerator, GPU Device, Paste Method+Delay, Clipboard Handling, Auto Submit+Key, Word Correction Threshold, Extra Recording Buffer, Debug Mode, Log Level, Open Logs, Open App Data Dir, Custom Words, Custom Filler Words.

```rust
// Open App Data Dir — use handy-egui path, not legacy Tauri path
if ui.button(t!("advanced.openAppDataDir")).clicked() {
    if let Some(dir) = settings_store::get_settings_path().parent() {
        let _ = open::that(dir);
    }
}
```

---

## Component 7 — i18n Key Coverage

#### [MODIFY] locales/en.json (and all 19 other locale files)

Flatten from `src/i18n/locales/*/translation.json` (i18next nested → rust-i18n flat). Use **snake_case** to match existing project convention:

```json
"sidebar.general":              "General",
"sidebar.audio":                "Audio",
"general.push_to_talk":         "Push to Talk",
"general.push_to_talk_desc":    "Hold key to record",
...
```

> [!IMPORTANT]
> `rust-i18n 3` supports fallback at the macro call site. For non-EN locale files that don't yet have a translation, use inline fallback to avoid panics at startup:
>
> ```rust
> t!("general.push_to_talk", fallback = "Push to Talk")
> ```
>
> This means only `en.json` needs complete coverage on day 1. All other locales can add translations incrementally without breaking the build.

**Strategy:**
1. Add all new keys to `en.json` with correct English strings
2. For all other 19 locale files: add keys with empty strings `""` initially
3. The `fallback` parameter ensures English is shown instead of `""`

---

## Verification Plan

### Build & Lint
```bash
cd D:\Git\Handy\handy-egui
cargo build
cargo clippy -- -D warnings
```

### Unit Tests
Add to relevant modules:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn section_label_keys_are_unique() {
        let keys: Vec<_> = Section::all().iter().map(|s| s.label_key()).collect();
        let unique: std::collections::HashSet<_> = keys.iter().collect();
        assert_eq!(keys.len(), unique.len());
    }

    #[test]
    fn format_shortcut_ctrl_k() {
        let m = egui::Modifiers { ctrl: true, ..Default::default() };
        assert_eq!(format_shortcut(m, egui::Key::K), "Ctrl+K");
    }

    #[test]
    fn format_shortcut_ctrl_alt_shift() {
        let m = egui::Modifiers { ctrl: true, alt: true, shift: true, ..Default::default() };
        assert_eq!(format_shortcut(m, egui::Key::Space), "Ctrl+Alt+Shift+Space");
    }
}
```

### Manual Smoke Test
```bash
cargo run --bin handy-egui
# With debug mode for overlay simulation panel:
cargo run --bin handy-egui -- --debug
```

Checklist:
1. **Sidebar:** 7 sections render with icons; clicking each switches content panel
2. **General:** all toggles/dropdowns work; restart verifies persistence (settings.json)
3. **Audio:** stub mic devices in combo, waveform animates when Audio section active
4. **Model:** cards render; download simulation shows `ProgressBar`; cancel drops promise
5. **Shortcuts:** recorder enters "Press keys…", captures `Ctrl+K` → displays `Ctrl+K`
6. **History:** table renders with 10+ stub entries; 📋 copies to clipboard; 🗑 removes row
7. **Post-Process:** provider switch; masked API key; conditional Base URL; prompt CRUD
8. **Advanced:** all widgets render; "Open Logs" opens correct folder
9. **Overlay:** still shows/hides correctly (regression)
10. **IPC:** `--toggle-transcription` still shows overlay (regression)
11. **Tray:** right-click menu still works (regression)
12. **Persistence:** change a setting → restart → setting preserved

### HiDPI Test (Windows)
```
Display Settings → Scale: 125%, 150%, 200%
Verify: sidebar text readable, footer not clipped, section content not overflowing
```

### Performance Check
With `--debug` flag, verify FPS stays ≥ 30 when idle (no save_settings on every frame):
- Interact with a toggle → should see exactly 1 file write, not continuous writes

---

## Task Checklist

- [ ] **0. Cargo.toml** — add `poll-promise`, `arboard`, `open`
- [ ] **1. managers/mod.rs** — define `AudioManagerTrait`, `ModelManagerTrait`, `HistoryManagerTrait`, shared types
- [ ] **2. Stub managers** — `stub_audio.rs`, `stub_model.rs`, `stub_history.rs` implementing traits
- [ ] **3. app.rs** — `HandyApp` struct, `DownloadState` sub-struct, `eframe::App` impl, `poll_events()`
- [ ] **4. main.rs** — remove `ProtoApp`, wire `HandyApp`; keep font loading + tray/IPC init
- [ ] **5. ui/sidebar.rs** — `Section` enum, `label_key()`, `icon()`, `render_sidebar()`
- [ ] **6. ui/footer.rs** — version label panel
- [ ] **7. ui/widgets/row_toggle.rs** — returns `bool`, documented save pattern
- [ ] **8. ui/widgets/shortcut_recorder.rs** — `show_shortcut_recorder()` + `format_shortcut()` + unit tests
- [ ] **9. i18n** — add all Phase 3 keys to `en.json`; stub empty strings in all other locale files; use `fallback =` at call sites
- [ ] **10. Section: General** — all 10 settings, save only on `changed()`
- [ ] **11. Section: Audio** — stub devices, waveform, conditional Windows button
- [ ] **12. Section: Model** — cards, async download via `poll_promise::spawn_thread`, cancel, select, delete
- [ ] **13. Section: Shortcuts** — ID-collect borrow fix, `ShortcutRecorder`, save on change
- [ ] **14. Section: History** — `TableBuilder`, `arboard` copy, delete, limit/retention settings
- [ ] **15. Section: Post-Process** — enable, provider, API key, Base URL, manual model, prompt CRUD
- [ ] **16. Section: Advanced** — all settings, Open Logs/Data Dir via `open`
- [ ] **17. Regression** — overlay, IPC, tray, settings persistence
- [ ] **18. `cargo clippy -- -D warnings`** clean pass
- [ ] **19. HiDPI** — test 125%, 150%, 200% on Windows before finalising layout

---

## Definition of Done

- [ ] All 7 sections render real data from `AppSettings`
- [ ] `save_settings` called **only on `changed()`** — never on every frame
- [ ] `AudioManagerTrait`, `ModelManagerTrait`, `HistoryManagerTrait` traits defined and stub-implemented
- [ ] `ShortcutRecorder` captures combos correctly; unit tests for `format_shortcut` pass
- [ ] Model download shows animated `ProgressBar`; cancel works (drops promise)
- [ ] History table scrollable with 50+ stub entries; `arboard` copy works
- [ ] Post-process: provider switch updates API key field
- [ ] All strings via `t!()` macro with `fallback =` for non-EN locales
- [ ] HiDPI coherent at 125%, 150%, 200%
- [ ] `cargo build` + `cargo clippy -- -D warnings` pass clean
- [ ] Onboarding **not** present in Phase 3 (no `OnboardingStep` field in `HandyApp`)
