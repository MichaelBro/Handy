# Фаза 1 — Инфраструктура

**Срок:** 2 недели  
**Цель:** создать фундамент — хранение настроек без Tauri, system tray, i18n, single-instance — который будет использоваться всеми последующими фазами.

**Зависит от:** Фаза 0 завершена (Go решение принято)

---

## 1.1 Вынести `AppSettings` в независимый crate

Текущий `settings.rs` тянет `tauri`, `tauri-plugin-store`, `specta`. Нужно сделать его платформенно-независимым.

### Структура

```
src-tauri/src/settings.rs  →  handy-core/src/settings.rs  (без Tauri)
```

Либо, если не хочется переносить в отдельный crate, сделать `features`:

```toml
# src-tauri/Cargo.toml
[features]
tauri-backend  = ["tauri", "tauri-plugin-store", "specta"]
egui-backend   = []
```

### SettingsStore без Tauri

```rust
// src-egui/src/settings_store.rs
use std::path::PathBuf;
use crate::settings::AppSettings;

pub struct SettingsStore {
    path: PathBuf,
}

impl SettingsStore {
    pub fn new() -> Self {
        let path = dirs::data_local_dir()
            .expect("Cannot find data dir")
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

    pub fn save(&self, settings: &AppSettings) {
        if let Some(parent) = self.path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_vec_pretty(settings) {
            let _ = std::fs::write(&self.path, json);
        }
    }
}
```

### Миграция существующих настроек

Текущие настройки лежат в `tauri-plugin-store` (обёртка над JSON). Путь на Windows:  
`%APPDATA%\com.handy.app\settings_store.json`

```rust
// При первом запуске egui-версии — импортировать старые настройки
fn migrate_from_tauri_store() -> Option<AppSettings> {
    let legacy_path = dirs::config_dir()?
        .join("com.handy.app")
        .join("settings_store.json");
    let content = std::fs::read_to_string(legacy_path).ok()?;
    serde_json::from_str(&content).ok()
}

impl SettingsStore {
    pub fn load_or_migrate(&self) -> AppSettings {
        // Сначала пробуем новый путь
        if let Ok(content) = std::fs::read_to_string(&self.path) {
            if let Ok(s) = serde_json::from_str(&content) {
                return s;
            }
        }
        // Пробуем мигрировать из Tauri store
        if let Some(migrated) = migrate_from_tauri_store() {
            self.save(&migrated); // сохраняем в новый путь
            return migrated;
        }
        AppSettings::default()
    }
}
```

**Задачи:**
- [ ] Убрать `tauri`/`specta` импорты из `settings.rs`
- [ ] Реализовать `SettingsStore::new()`, `load()`, `save()`
- [ ] Реализовать миграцию из `tauri-plugin-store` формата
- [ ] Написать тесты: load пустого файла, save + load, дефолты

---

## 1.2 System Tray

Используем `tray-icon` + `muda` — те же crate, которые использует Tauri под капотом.

### Зависимости

```toml
tray-icon = "0.17"
muda      = "0.15"
```

### Реализация

```rust
// src-egui/src/tray.rs
use muda::{Menu, MenuItem, PredefinedMenuItem};
use tray_icon::{TrayIcon, TrayIconBuilder, TrayIconEvent};
use std::sync::mpsc::{self, Receiver};

pub enum TrayAction {
    ShowSettings,
    CopyLastTranscript,
    Quit,
}

pub struct AppTray {
    _icon: TrayIcon,           // держим живым
    pub rx: Receiver<TrayAction>,
}

impl AppTray {
    pub fn new(icon_rgba: Vec<u8>, icon_w: u32, icon_h: u32) -> Self {
        let (tx, rx) = mpsc::channel();

        let settings_item     = MenuItem::new("Settings", true, None);
        let copy_item         = MenuItem::new("Copy Last Transcript", true, None);
        let separator         = PredefinedMenuItem::separator();
        let quit_item         = MenuItem::new("Quit", true, None);

        let menu = Menu::new();
        menu.append_items(&[
            &settings_item,
            &copy_item,
            &separator,
            &quit_item,
        ]).unwrap();

        let icon = tray_icon::Icon::from_rgba(icon_rgba, icon_w, icon_h).unwrap();
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Handy")
            .with_icon(icon)
            .build()
            .unwrap();

        // Слушаем события меню (не TrayIconEvent!) в отдельном потоке
        let tx_clone = tx.clone();
        let settings_id = settings_item.id().clone();
        let copy_id     = copy_item.id().clone();
        let quit_id     = quit_item.id().clone();

        std::thread::spawn(move || {
            let receiver = muda::MenuEvent::receiver();
            loop {
                if let Ok(event) = receiver.recv() {
                    let action = if event.id == settings_id {
                        TrayAction::ShowSettings
                    } else if event.id == copy_id {
                        TrayAction::CopyLastTranscript
                    } else if event.id == quit_id {
                        TrayAction::Quit
                    } else {
                        continue;
                    };
                    let _ = tx_clone.send(action);
                }
            }
        });

        Self { _icon: tray, rx }
    }
}
```

### Интеграция с eframe

```rust
// В HandyApp::update() — опрашиваем канал каждый кадр
fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
    while let Ok(action) = self.tray.rx.try_recv() {
        match action {
            TrayAction::ShowSettings => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
            TrayAction::CopyLastTranscript => self.copy_last_transcript(),
            TrayAction::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
        }
    }
    // ... рендер UI
}
```

### Иконка трея

```rust
// Загружаем PNG иконку из resources/
fn load_tray_icon() -> (Vec<u8>, u32, u32) {
    let img = image::load_from_memory(include_bytes!("../../resources/tray-icon.png"))
        .unwrap()
        .into_rgba8();
    let (w, h) = img.dimensions();
    (img.into_raw(), w, h)
}
```

**Задачи:**
- [ ] Реализовать `AppTray` с каналом событий
- [ ] Пункты меню: Settings, Copy Last Transcript, Unload Model, Cancel, Quit
- [ ] Тема иконки (светлая/тёмная) — слушать `ctx.style().visuals.dark_mode`
- [ ] Скрытие окна при закрытии (minimize to tray)
- [ ] macOS: скрыть dock-иконку при minimize (`NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory`)

---

## 1.3 i18n

### Зависимости

```toml
rust-i18n = "3"
```

### Структура файлов

```
src-egui/
└── locales/
    ├── en.json
    ├── de.json
    ├── es.json
    ├── fr.json
    ├── ja.json
    ├── ru.json
    ├── zh.json
    └── ...
```

Перенести из `src/i18n/locales/*/translation.json` → `src-egui/locales/*.json`.

Всего **20 локалей**: ar, bg, cs, de, en, es, fr, he, it, ja, ko, pl, pt, ru, sv, tr, uk, vi, zh, zh-TW.

> **Внимание:** i18next (текущий) поддерживает вложенный JSON, плюрализацию (`_one`, `_other`), интерполяцию (`{{value}}`). `rust-i18n` обрабатывает это иначе — нужно проверить совместимость на конкретных ключах (особенно плюрализация в ru, de, ar).

### Инициализация

```rust
// src-egui/main.rs
rust_i18n::i18n!("src-egui/locales");

fn main() -> eframe::Result {
    // Установить язык из настроек
    let settings = SettingsStore::new().load();
    rust_i18n::set_locale(&settings.app_language);
    // ...
}
```

### Использование в UI

```rust
use rust_i18n::t;

ui.label(t!("general.pushToTalk"));
ui.button(t!("common.save"));
```

### Смена языка в runtime

```rust
fn change_language(&mut self, lang: &str) {
    rust_i18n::set_locale(lang);
    self.settings.app_language = lang.to_string();
    self.settings_store.save(&self.settings);
    // egui перерисует UI автоматически на следующем кадре
}
```

**Задачи:**
- [ ] Перенести все 20 JSON файлов локализации
- [ ] Проверить совместимость i18next → rust-i18n (плюрализация, интерполяция)
- [ ] Конвертировать плюрализацию i18next (`_one`/`_other`) в формат rust-i18n
- [ ] RTL поддержка для арабского/иврита (`ctx.set_style` → `text_cursor` direction) — egui RTL ограничен, задокументировать лимиты
- [ ] Тест: смена языка без перезапуска приложения

---

### 1.4 Single Instance + IPC

```toml
single-instance = "0.3"
```

> **Важно:** `single-instance` 0.3 только предоставляет lock, но **не** межпроцессную коммуникацию. Для передачи CLI аргументов (`--toggle-transcription`, `--cancel`) нужен отдельный IPC канал.

```rust
// main.rs — самое начало
fn main() -> eframe::Result {
    let _instance = single_instance::SingleInstance::new("handy-egui-app")
        .expect("Failed to create single instance lock");

    if !_instance.is_single() {
        // Другой экземпляр уже запущен — передать аргументы через IPC
        send_args_to_running_instance();
        return Ok(());
    }

    // Запустить IPC listener в отдельном потоке
    let (ipc_tx, ipc_rx) = std::sync::mpsc::channel();
    start_ipc_listener(ipc_tx);

    // ... запуск приложения с ipc_rx
}
```

#### IPC через named pipe (Windows) / Unix socket (macOS/Linux)

```rust
#[cfg(windows)]
mod ipc {
    use std::io::{Read, Write, BufRead, BufReader};
    const PIPE_NAME: &str = r"\\.\pipe\handy-ipc";

    pub fn start_listener(tx: Sender<Vec<String>>) {
        std::thread::spawn(move || {
            loop {
                // Создать named pipe, ждать подключения
                // Прочитать аргументы, отправить в tx
            }
        });
    }

    pub fn send_args(args: &[String]) {
        // Подключиться к named pipe, отправить аргументы
    }
}

#[cfg(unix)]
mod ipc {
    const SOCK_PATH: &str = "/tmp/handy.sock";

    pub fn start_listener(tx: Sender<Vec<String>>) {
        let _ = std::fs::remove_file(SOCK_PATH);
        let listener = std::os::unix::net::UnixListener::bind(SOCK_PATH).unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                // Прочитать аргументы, отправить в tx
            }
        });
    }

    pub fn send_args(args: &[String]) {
        let mut stream = std::os::unix::net::UnixStream::connect(SOCK_PATH).unwrap();
        // Отправить аргументы
    }
}
```

**Задачи:**
- [ ] Реализовать single-instance lock
- [ ] Реализовать IPC через named pipe (Windows) / Unix socket (macOS/Linux)
- [ ] При повторном запуске — передать аргументы и показать окно существующего процесса
- [ ] CLI флаги (`--toggle-transcription`, `--cancel`) через IPC канал
- [ ] Тесты: параллельный запуск двух экземпляров

---

## 1.5 Autostart

```toml
auto-launch = "0.5"
```

```rust
use auto_launch::AutoLaunchBuilder;

fn set_autostart(enabled: bool) {
    let auto = AutoLaunchBuilder::new()
        .set_app_name("Handy")
        .set_app_path(std::env::current_exe().unwrap().to_str().unwrap())
        .set_args(&["--start-hidden"])
        .build()
        .unwrap();

    if enabled {
        let _ = auto.enable();
    } else {
        let _ = auto.disable();
    }
}
```

**Задачи:**
- [ ] Вызывать `set_autostart()` при изменении настройки
- [ ] Проверить на Windows (реестр), macOS (LaunchAgent), Linux (.desktop)

---

## 1.6 Логирование (замена tauri-plugin-log)

Текущее приложение использует `tauri-plugin-log`. Нужна замена:

```toml
# Зависимости
env_logger = "0.11"
log = "0.4"           # уже есть
```

```rust
// main.rs — инициализация
fn main() -> eframe::Result {
    env_logger::Builder::new()
        .filter_level(log::LevelFilter::Info)
        .parse_default_env()       // RUST_LOG переменная окружения
        .format_timestamp_secs()
        .init();

    log::info!("Handy v{} starting", env!("CARGO_PKG_VERSION"));
    // ...
}
```

**Задачи:**
- [ ] Настроить `env_logger` с записью в файл (для debug диагностики)
- [ ] Уровень по умолчанию: Info, Debug через `--debug` CLI флаг
- [ ] Ротация логов (или использовать `tracing-appender` вместо `env_logger`)

---

## Определение готовности (DoD)

- [ ] `SettingsStore` загружает/сохраняет настройки без Tauri
- [ ] Миграция из `tauri-plugin-store` работает на реальных данных
- [ ] Tray иконка отображается на Windows, macOS, Linux
- [ ] Все пункты меню трея работают
- [ ] Строки UI переводятся через `t!()` макрос
- [ ] Смена языка работает без перезапуска
- [ ] Второй запуск приложения поднимает окно первого экземпляра
- [ ] CLI аргументы передаются через IPC при повторном запуске
- [ ] Autostart включается/выключается корректно
- [ ] Логирование работает в файл и stdout
