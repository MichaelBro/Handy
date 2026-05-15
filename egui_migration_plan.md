# План миграции Handy: замена JS/WebView UI на egui (eframe)

## Сравнение с GPUI

| | egui | GPUI |
|---|---|---|
| Стабильность | ✅ v0.31 на crates.io, стабильный API | ❌ pre-1.0, только git |
| Документация | ✅ docs.rs + примеры | ❌ только исходники Zed |
| Windows Tray | ✅ `tray-icon` (официальный пример есть) | 🟡 тоже `tray-icon`, но нет примера |
| Transparent overlay | ✅ `ViewportBuilder::with_transparent(true)` | 🟡 нестабильный API |
| i18n | ✅ `rust-i18n` / `egui-i18n` | 🟡 `rust-i18n` |
| Async | ✅ `poll-promise` / каналы — известный паттерн | 🟡 `gpui::Task` |
| Объём работы | **~10–14 недель** | ~16–22 недели |
| Риск | 🟢 Низкий | 🔴 Высокий |

---

## Целевая архитектура

```
┌─────────────────────────────────────┐
│  Rust Binary (eframe)               │
│  ├── eframe::App (HandyApp)         │
│  │   ├── SettingsWindow             │  ← egui panels + widgets
│  │   ├── OnboardingView             │
│  │   └── ModelSelectorView          │
│  ├── Overlay (второй Viewport)      │  ← ViewportBuilder::with_transparent
│  ├── Tray (tray-icon + muda)        │
│  ├── Managers (без изменений)       │
│  └── Settings (serde_json + dirs)   │
└─────────────────────────────────────┘
```

**Что убирается:** Tauri, WebView2, React, TypeScript, Vite, bun, node_modules, `bindings.ts`  
**Что остаётся:** весь `src-tauri/src/managers/`, `audio_toolkit/`, `shortcut/`, `clipboard.rs`, `cli.rs`

---

## Новые зависимости

```toml
[dependencies]
eframe        = { version = "0.31", features = ["wgpu"] }
egui_extras   = "0.31"   # ImageButton, TableBuilder
tray-icon     = "0.17"
muda          = "0.15"   # контекстное меню трея
rust-i18n     = "3"
dirs          = "5"
poll-promise  = "0.6"    # async в egui без блокировки UI
serde_json    = "1"
single-instance = "0.3"
auto-launch   = "0.5"
self-update   = "0.41"   # замена tauri-plugin-updater
```

---

## Фазы миграции

### Фаза 0 — Прототип (1 неделя)

Создать `src-egui/main.rs` как второй `[[bin]]` в workspace:

```rust
fn main() -> eframe::Result {
    eframe::run_native(
        "Handy",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([680.0, 570.0])
                .with_min_inner_size([680.0, 570.0]),
            ..Default::default()
        },
        Box::new(|_cc| Ok(Box::new(HandyApp::default()))),
    )
}
```

- [ ] Убедиться что компилируется на Windows / macOS / Linux
- [ ] Проверить кастомные шрифты (`egui::FontDefinitions`)
- [ ] Проверить тёмную тему (`egui::Visuals::dark()`)
- [ ] **Go/No-Go**

---

### Фаза 1 — Инфраструктура (2 недели)

**1.1 Settings без Tauri**

```rust
// handy-core/src/settings_store.rs
pub struct SettingsStore { path: PathBuf }

impl SettingsStore {
    pub fn new() -> Self {
        let path = dirs::data_local_dir()
            .unwrap()
            .join("Handy")
            .join("settings.json");
        Self { path }
    }
    pub fn load(&self) -> AppSettings {
        std::fs::read_to_string(&self.path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }
    pub fn save(&self, s: &AppSettings) {
        let _ = std::fs::write(&self.path, serde_json::to_vec_pretty(s).unwrap());
    }
}
```

**1.2 System Tray**

```rust
use tray_icon::{TrayIconBuilder, menu::{Menu, MenuItem}};

let menu = Menu::new();
let show_item  = MenuItem::new("Settings", true, None);
let quit_item  = MenuItem::new("Quit", true, None);
menu.append_items(&[&show_item, &quit_item]);

let tray = TrayIconBuilder::new()
    .with_menu(Box::new(menu))
    .with_tooltip("Handy")
    .with_icon(load_icon()) // загрузить PNG из resources/
    .build()?;

// В event loop eframe опрашиваем канал:
if let Ok(event) = tray_channel.try_recv() { /* show/hide */ }
```

**1.3 i18n**

```rust
// Инициализация
i18n!("src-egui/locales");  // rust-i18n macro

// Использование в UI
ui.label(t!("general.push_to_talk"));
```

Перенести `src/i18n/locales/en/translation.json` → `src-egui/locales/en.json`.

---

### Фаза 2 — Overlay окно (1 неделя)

egui поддерживает несколько `Viewport` в одном приложении — идеально для overlay:

```rust
// В HandyApp::update():
if self.overlay_visible {
    let overlay_id = egui::ViewportId::from_hash_of("recording_overlay");
    ctx.show_viewport_immediate(
        overlay_id,
        egui::ViewportBuilder::default()
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_inner_size([172.0, 36.0])
            .with_position(self.overlay_pos),
        |ctx, _| {
            egui::CentralPanel::default()
                .frame(egui::Frame::none())
                .show(ctx, |ui| {
                    self.render_overlay(ui);
                });
        },
    );
}
```

> [!WARNING]
> На Windows `always_on_top` через eframe может не иметь Z-order приоритета как `HWND_TOPMOST`. Если возникнет проблема — добавить `windows-rs` вызов `SetWindowPos` аналогично текущему `overlay.rs`.

---

### Фаза 3 — UI компоненты (5–6 недель)

**Структура приложения:**

```rust
struct HandyApp {
    settings: AppSettings,
    settings_store: SettingsStore,
    active_section: Section,
    model_manager: Arc<ModelManager>,
    // ...каналы для async операций
    download_rx: Receiver<DownloadProgress>,
}

impl eframe::App for HandyApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        // 1. Обработать входящие события (из managers)
        self.poll_channels();
        // 2. Нарисовать UI
        self.render_sidebar(ctx);
        self.render_main_panel(ctx);
        self.render_overlay(ctx);
    }
}
```

**Паттерн для sidebar + content:**

```rust
fn render_sidebar(&mut self, ctx: &egui::Context) {
    egui::SidePanel::left("sidebar")
        .exact_width(160.0)
        .show(ctx, |ui| {
            for section in Section::all() {
                let selected = self.active_section == section;
                if ui.selectable_label(selected, section.label()).clicked() {
                    self.active_section = section;
                }
            }
        });
}

fn render_main_panel(&mut self, ctx: &egui::Context) {
    egui::CentralPanel::default().show(ctx, |ui| {
        match self.active_section {
            Section::General   => self.render_general(ui),
            Section::Audio     => self.render_audio(ui),
            Section::Model     => self.render_model(ui),
            Section::Shortcuts => self.render_shortcuts(ui),
            Section::History   => self.render_history(ui),
            Section::PostProcess => self.render_post_process(ui),
            Section::Advanced  => self.render_advanced(ui),
        }
    });
}
```

**Пример одной секции (General):**

```rust
fn render_general(&mut self, ui: &mut egui::Ui) {
    ui.heading(t!("general.title"));
    ui.separator();

    // Toggle
    let mut ptt = self.settings.push_to_talk;
    if ui.checkbox(&mut ptt, t!("general.push_to_talk")).changed() {
        self.settings.push_to_talk = ptt;
        self.save_settings();
    }

    // Select (Combobox)
    egui::ComboBox::from_label(t!("general.language"))
        .selected_text(&self.settings.app_language)
        .show_ui(ui, |ui| {
            for lang in LANGUAGES {
                ui.selectable_value(
                    &mut self.settings.app_language,
                    lang.code.to_string(),
                    lang.name,
                );
            }
        });

    // Slider
    ui.add(
        egui::Slider::new(&mut self.settings.audio_feedback_volume, 0.0..=1.0)
            .text(t!("general.volume"))
    );
}
```

**Async загрузка модели через `poll-promise`:**

```rust
fn render_model(&mut self, ui: &mut egui::Ui) {
    if let Some(promise) = &self.download_promise {
        match promise.ready() {
            None => {
                ui.spinner();
                ui.label(format!("{:.0}%", self.download_progress * 100.0));
                ctx.request_repaint(); // продолжать рендерить пока загружаем
            }
            Some(Ok(_)) => { self.download_promise = None; }
            Some(Err(e)) => { ui.label(format!("Error: {e}")); }
        }
    } else if ui.button(t!("model.download")).clicked() {
        let mgr = self.model_manager.clone();
        self.download_promise = Some(poll_promise::Promise::spawn_thread(
            "download", move || mgr.download_selected()
        ));
    }
}
```

**Порядок реализации секций:**

| Порядок | Секция | Сложность |
|---------|--------|-----------|
| 1 | General (toggles, language) | 🟢 Низкая |
| 2 | Audio (device picker, slider) | 🟡 Средняя |
| 3 | Shortcuts (key recorder) | 🟠 Высокая |
| 4 | Model (download, progress) | 🟠 Высокая |
| 5 | History (таблица, аудио playback) | 🟡 Средняя |
| 6 | Post-Process (LLM, prompts) | 🟡 Средняя |
| 7 | Advanced (accelerator, GPU device) | 🟢 Низкая |

**Shortcut recorder** — нет готового виджета, нужно написать:

```rust
fn shortcut_recorder(ui: &mut egui::Ui, binding: &mut String) {
    let response = ui.add(
        egui::Button::new(if recording { "Press keys..." } else { binding.as_str() })
    );
    if response.clicked() { *recording = true; }
    if *recording {
        ui.input(|i| {
            for key in &i.keys_down {
                // собрать модификаторы + key → строку
                *binding = format_binding(i.modifiers, *key);
                *recording = false;
            }
        });
    }
}
```

---

### Фаза 4 — Onboarding (0.5 недели)

```rust
enum OnboardingStep { Permissions, ModelSelect, Done }

fn render_onboarding(&mut self, ctx: &egui::Context) {
    egui::CentralPanel::default().show(ctx, |ui| {
        match self.onboarding_step {
            OnboardingStep::Permissions => self.render_permissions(ui),
            OnboardingStep::ModelSelect => self.render_model_select(ui),
            OnboardingStep::Done => {}
        }
    });
}
```

---

### Фаза 5 — Удаление Tauri (1 неделя)

- [ ] Удалить `src/` (React), `node_modules/`, `package.json`, `bun.lock`, `vite.config.ts`
- [ ] Удалить `src-tauri/` или переименовать в `src-legacy/`
- [ ] Обновить `Cargo.toml` — убрать `tauri`, `tauri-specta`, все `tauri-plugin-*`
- [ ] Обновить CI/CD — убрать `bun install`, `bun run tauri build`
- [ ] Новая сборка: `cargo build --release`
- [ ] Обновить `BUILD.md`, `README.md`

**Single instance без Tauri:**
```rust
// main.rs
let instance = single_instance::SingleInstance::new("handy-app")?;
if !instance.is_single() {
    // отправить сигнал первому процессу через named pipe / socket
    send_show_signal();
    return Ok(());
}
```

---

### Фаза 6 — Тест и деплой (1–2 недели)

- [ ] Проверить на Windows 10/11, macOS 13+, Ubuntu 22.04, Arch (Wayland)
- [ ] Тёмная/светлая тема по системной
- [ ] HiDPI / 200% масштаб
- [ ] Все CLI флаги (`--toggle-transcription`, `--start-hidden`, etc.)
- [ ] Code signing (macOS `codesign`, Windows `signtool`)
- [ ] Установщик через `cargo-bundle` или `tauri-bundler` CLI (standalone)

---

## Оценка трудозатрат

| Фаза | Недель |
|------|--------|
| 0 — Прототип | 1 |
| 1 — Инфраструктура (settings, tray, i18n) | 2 |
| 2 — Overlay | 1 |
| 3 — UI компоненты (7 секций) | 5–6 |
| 4 — Onboarding | 0.5 |
| 5 — Удаление Tauri | 1 |
| 6 — Тест и деплой | 1–2 |
| **Итого** | **11.5–13.5** |

---

## Ключевые риски egui

| Риск | Серьёзность | Обходной путь |
|------|-------------|---------------|
| Нет "нативного" look & feel | 🟡 Средний | Кастомный стиль через `ctx.set_style()` |
| Overlay z-order на Windows | 🟡 Средний | `windows-rs` → `SetWindowPos(HWND_TOPMOST)` |
| Shortcut recorder — нет готового виджета | 🟡 Средний | Написать самостоятельно (~100 строк) |
| `always_on_top` на Wayland | 🟡 Средний | Убрать overlay на Wayland или использовать `gtk4-layer-shell` |
| macOS: нет NSPanel (overlay за dock) | 🟠 Высокий | Вынести overlay в отдельный `eframe::run_native` процесс |

> [!TIP]
> **macOS overlay**: текущий код использует `tauri-nspanel` чтобы overlay не скрывался за dock. В egui такого нет. Самый простой workaround — показывать overlay только в режиме `OverlayPosition::Top`, где он находится выше menubar, либо запускать overlay как отдельный дочерний процесс.
