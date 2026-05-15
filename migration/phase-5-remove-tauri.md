# Фаза 5 — Удаление Tauri

**Срок:** 1.5–2 недели  
**Цель:** удалить весь Tauri/JS слой из проекта, оставив только Rust-бинарь на eframe.

**Зависит от:** Фазы 0–4 полностью завершены и протестированы.

> [!CAUTION]
> Эта фаза необратима (в рамках ветки). Создайте отдельную ветку и убедитесь что egui-версия полностью функциональна перед удалением.

---

## 5.1 Удалить frontend файлы

```powershell
# Удалить весь React/TS frontend
Remove-Item -Recurse -Force src/
Remove-Item -Recurse -Force node_modules/
Remove-Item -Force package.json
Remove-Item -Force bun.lock
Remove-Item -Force vite.config.ts
Remove-Item -Force tsconfig.json
Remove-Item -Force tsconfig.node.json
Remove-Item -Force tailwind.config.js
Remove-Item -Force eslint.config.js
Remove-Item -Force .prettierrc
Remove-Item -Force .prettierignore
Remove-Item -Force index.html
Remove-Item -Force playwright.config.ts
Remove-Item -Recurse -Force tests/   # Playwright E2E тесты
```

---

## 5.2 Обновить Cargo.toml

Удалить все Tauri зависимости:

```toml
# УДАЛИТЬ из [dependencies]:
# tauri = { ... }
# tauri-specta = { ... }
# specta = { ... }
# specta-typescript = { ... }
# tauri-plugin-store = { ... }
# tauri-plugin-log = { ... }
# tauri-plugin-dialog = { ... }
# tauri-plugin-fs = { ... }
# tauri-plugin-process = { ... }
# tauri-plugin-updater = { ... }
# tauri-plugin-os = { ... }
# tauri-plugin-clipboard-manager = { ... }
# tauri-plugin-macos-permissions = { ... }
# tauri-plugin-opener = { ... }
# tauri-plugin-single-instance = { ... }
# tauri-plugin-global-shortcut = { ... }
# tauri-plugin-autostart = { ... }
# tauri-nspanel = { ... }   # macOS only
# gtk-layer-shell = { ... } # Linux only

# ДОБАВИТЬ / ОСТАВИТЬ:
[dependencies]
eframe           = { version = "0.31", features = ["wgpu"] }
egui_extras      = "0.31"
tray-icon        = "0.17"
muda             = "0.15"
rust-i18n        = "3"
dirs             = "5"
poll-promise     = "0.6"
serde_json       = "1"
single-instance  = "0.3"
auto-launch      = "0.5"
self-update      = "0.41"
arboard          = "3"       # замена tauri-plugin-clipboard-manager
rfd              = "0.15"    # замена tauri-plugin-dialog
open             = "5"       # замена tauri-plugin-opener
env_logger       = "0.11"    # замена tauri-plugin-log
image            = "0.25"    # загрузка иконок для трея

# Оставить без изменений:
whisper-rs       = { ... }
cpal             = { ... }
vad-rs           = { ... }
rdev             = { ... }
rubato           = { ... }
rodio            = { ... }
serde            = { ... }
tokio            = { ... }
log              = { ... }

# УДАЛИТЬ секцию [patch.crates-io] (patched Tauri internals)
```

---

## 5.3 Удалить/переработать src-tauri/

Всё, что было специфично для Tauri IPC, нужно удалить или переписать:

```
src-tauri/src/
├── commands/          ← УДАЛИТЬ (весь Tauri IPC слой)
│   ├── audio.rs       ← логику перенести напрямую в egui App
│   ├── models.rs      ← логику перенести в egui App
│   ├── history.rs     ← логику перенести в egui App
│   └── transcription.rs
├── lib.rs             ← УДАЛИТЬ (Tauri builder)
├── tray.rs            ← ЗАМЕНИТЬ на src-egui/src/tray.rs
├── tray_i18n.rs       ← МИГРИРОВАТЬ локализованные меню в новый tray.rs
├── overlay.rs         ← ЗАМЕНИТЬ на src-egui/src/overlay.rs
├── settings.rs        ← ОСТАВИТЬ и убрать tauri/specta зависимости (32 KB!)
├── managers/          ← ОСТАВИТЬ полностью
├── audio_toolkit/     ← ОСТАВИТЬ полностью
├── shortcut/          ← РЕФАКТОРИНГ (удалить tauri_impl.rs, адаптировать handy_keys.rs 20KB)
├── clipboard.rs       ← РЕФАКТОРИНГ (23 KB, заменить tauri-plugin-clipboard на arboard)
├── actions.rs         ← РЕФАКТОРИНГ (28 KB! убрать AppHandle, интегрировать через каналы)
├── transcription_coordinator.rs ← РЕФАКТОРИНГ (7 KB, адаптировать под каналы)
├── input.rs           ← РЕФАКТОРИНГ (5 KB, убрать AppHandle)
├── llm_client.rs      ← ОСТАВИТЬ (нет Tauri-зависимостей, 8 KB)
├── audio_feedback.rs  ← ОСТАВИТЬ (5 KB)
├── apple_intelligence.rs ← ОСТАВИТЬ (macOS only)
├── portable.rs        ← РЕФАКТОРИНГ (6 KB, адаптировать пути)
├── cli.rs             ← ОСТАВИТЬ (убрать tauri::AppHandle)
├── signal_handle.rs   ← АДАПТИРОВАТЬ под каналы
└── utils.rs           ← ЧАСТИЧНО (убрать Tauri tray utils)
```

### Замена `AppHandle` на каналы

Текущий код передаёт `tauri::AppHandle` для эмита событий. Заменить на `std::sync::mpsc::Sender`:

```rust
// Было:
fn on_transcription_complete(app: &AppHandle, text: &str) {
    app.emit("transcription-complete", text).unwrap();
}

// Стало:
pub enum AppEvent {
    TranscriptionComplete(String),
    RecordingStarted,
    RecordingStopped,
    ModelStateChanged(ModelState),
    MicLevels(Vec<f32>),
    HistoryUpdated,
    DownloadProgress(String, f32),   // model_id, progress 0.0..1.0
    ShortcutTriggered(String),       // shortcut_id
    SettingsChanged,
    Error(AppError),
}

fn on_transcription_complete(tx: &Sender<AppEvent>, text: &str) {
    tx.send(AppEvent::TranscriptionComplete(text.to_string())).ok();
}
```

Инициализация в `main.rs`:

```rust
let (event_tx, event_rx) = std::sync::mpsc::channel::<AppEvent>();

// Передать tx в managers
let audio_manager = Arc::new(
    AudioRecordingManager::new(event_tx.clone())
        .expect("Failed to init audio manager")
);

// Передать rx в egui App
eframe::run_native(
    "Handy",
    options,
    Box::new(move |cc| Ok(Box::new(HandyApp::new(cc, event_rx, audio_manager, ...)))),
)
```

---

## 5.4 Обновить `shortcut/`

Текущий `shortcut.rs` использует `tauri-plugin-global-shortcut`. Заменить на `rdev` (уже есть в зависимостях):

```rust
// src-egui/src/shortcut_manager.rs
use rdev::{listen, Event, EventType, Key};

pub struct ShortcutManager {
    event_tx: Sender<AppEvent>,
    bindings: Arc<Mutex<HashMap<String, ShortcutBinding>>>,
}

impl ShortcutManager {
    pub fn start(&self) {
        let tx = self.event_tx.clone();
        let bindings = self.bindings.clone();

        std::thread::spawn(move || {
            listen(move |event: Event| {
                if let EventType::KeyPress(key) = event.event_type {
                    let bindings = bindings.lock().unwrap();
                    for (id, binding) in bindings.iter() {
                        if matches_binding(&binding.current_binding, &key) {
                            tx.send(AppEvent::ShortcutTriggered(id.clone())).ok();
                        }
                    }
                }
            }).expect("Failed to start shortcut listener");
        });
    }
}
```

---

## 5.5 Обновить `clipboard.rs`

Убрать зависимость от `tauri-plugin-clipboard-manager`:

```toml
# Добавить:
arboard = "3"
```

```rust
// Было:
use tauri_plugin_clipboard_manager::ClipboardExt;
app_handle.clipboard().write_text(text)?;

// Стало:
use arboard::Clipboard;
let mut cb = Clipboard::new()?;
cb.set_text(text)?;
```

---

## 5.6 Удалить `tauri.conf.json` и build-файлы

```
src-tauri/
├── tauri.conf.json    ← УДАЛИТЬ
├── icons/             ← ПЕРЕНЕСТИ иконки в resources/
├── capabilities/      ← УДАЛИТЬ
├── build.rs           ← УДАЛИТЬ (или упростить)
└── Cargo.toml         ← обновить (убрать tauri зависимости)
```

---

## 5.7 Обновить CI/CD

Текущий `.github/workflows/` использует `bun install` + `bun run tauri build`.

```yaml
# Было:
- name: Install bun
  uses: oven-sh/setup-bun@v2
- run: bun install
- run: bun run tauri build

# Стало:
- name: Install Rust
  uses: dtolnay/rust-toolchain@stable
- run: cargo build --release
```

---

## 5.8 Новая точка сборки

```bash
# Разработка
cargo run --bin handy

# Релиз
cargo build --release

# Установщик (через cargo-bundle)
cargo install cargo-bundle
cargo bundle --release
```

```toml
# Cargo.toml — секция для cargo-bundle
[package.metadata.bundle]
name            = "Handy"
identifier      = "com.handy.app"
icon            = ["resources/icons/128x128.png"]
category        = "Utility"
short_description = "Speech-to-text desktop app"
```

---

## 5.9 Обновить документацию

- [ ] `README.md` — убрать упоминания bun/Node.js, обновить Build instructions
- [ ] `BUILD.md` — новые инструкции: только Rust toolchain
- [ ] `AGENTS.md` — обновить Development Commands
- [ ] Удалить `CONTRIBUTING_TRANSLATIONS.md` или адаптировать под rust-i18n workflow

---

## Определение готовности (DoD)

- [ ] `bun`, `node_modules`, `src/` — полностью удалены
- [ ] `cargo build --release` собирается без ошибок на Windows, macOS, Linux
- [ ] Нет ни одного `use tauri::` в production коде
- [ ] Shortcut manager работает через `rdev` без `tauri-plugin-global-shortcut`
- [ ] Clipboard работает через `arboard`
- [ ] CI pipeline использует только `cargo`
- [ ] `README.md` содержит актуальные инструкции сборки
