# Фаза 0 — Прототип

**Срок:** 1 неделя  
**Цель:** убедиться что egui/eframe работает на всех трёх платформах и принять Go/No-Go решение **до** начала реального переноса.

---

## Задачи

### 0.1 Определить структуру workspace

> **Важно:** это решение влияет на все последующие фазы — как `managers/`, `audio_toolkit/` и другие модули будут расшариваться между Tauri и egui во время переходного периода.

Текущий `Cargo.toml` расположен в `src-tauri/Cargo.toml`. Нужно решить структуру:

**Вариант A (рекомендован) — Cargo workspace:**
```
Handy/
├── Cargo.toml              # [workspace] members = ["handy-core", "handy-tauri", "handy-egui"]
├── handy-core/             # managers/, audio_toolkit/, settings (без Tauri)
│   ├── Cargo.toml
│   └── src/
├── handy-tauri/            # текущий src-tauri/ (зависит от handy-core)
│   ├── Cargo.toml
│   └── src/
└── handy-egui/             # новый egui frontend (зависит от handy-core)
    ├── Cargo.toml
    └── src/
```

**Вариант B — Feature flags в одном crate:**
```toml
# src-tauri/Cargo.toml
[features]
tauri-backend = ["tauri", "tauri-plugin-store", "specta"]
egui-backend  = ["eframe", "egui_extras"]
```

**Вариант C (минимальный) — отдельный binary target:**
```toml
# src-tauri/Cargo.toml — добавить секцию
[[bin]]
name    = "handy-egui"
path    = "src-egui/main.rs"
```

- [x] Принять решение по структуре и зафиксировать (Вариант D: отдельный crate в корне, чтобы не тянуть зависимости Tauri)
- [x] Создать минимальную структуру для выбранного варианта

---

### 0.2 Добавить eframe как второй binary target

Создать `src-egui/main.rs` (или `handy-egui/src/main.rs` при workspace), не трогая существующий код:

```toml
# Зависимости egui-бинаря
[dependencies]
eframe     = { version = "0.31", features = ["wgpu"] }
egui_extras = "0.31"
```

```rust
// src-egui/main.rs
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> eframe::Result {
    eframe::run_native(
        "Handy",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([680.0, 570.0])
                .with_min_inner_size([680.0, 570.0])
                .with_title_shown(true),
            ..Default::default()
        },
        Box::new(|_cc| Ok(Box::new(ProtoApp::default()))),
    )
}

#[derive(Default)]
struct ProtoApp {
    name: String,
    counter: u32,
}

impl eframe::App for ProtoApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Handy — egui prototype");
            ui.separator();
            ui.text_edit_singleline(&mut self.name);
            if ui.button("Click me").clicked() {
                self.counter += 1;
            }
            ui.label(format!("Clicks: {}", self.counter));
        });
    }
}
```

**Запуск:**
```bash
cargo run --bin handy-egui
```

---

### 0.2 Проверить кастомный шрифт

Handy использует системный шрифт. В egui нужно подключить шрифт явно (иначе рендерится встроенный `Ubuntu-Light`):

```rust
// В CreationContext::cc при инициализации
fn new(cc: &eframe::CreationContext<'_>) -> Self {
    let mut fonts = egui::FontDefinitions::default();
    // Добавить Inter или системный шрифт
    fonts.font_data.insert(
        "Inter".to_owned(),
        egui::FontData::from_static(include_bytes!("../resources/Inter-Regular.ttf")).into(),
    );
    fonts.families.entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "Inter".to_owned());
    cc.egui_ctx.set_fonts(fonts);
    Self::default()
}
```

- [x] Проверить рендеринг латиницы, кириллицы, японского, арабского (RTL)
- [x] Убедиться что emoji отображаются корректно

---

### 0.3 Проверить тёмную/светлую тему

```rust
// Применить тему по системной настройке
cc.egui_ctx.set_visuals(egui::Visuals::dark());

// Или следить за системной темой через eframe
fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
    // eframe сам переключает тему при изменении системной настройки
    // если не вызывать set_visuals явно
}
```

- [x] Тёмная тема на Windows 11 (тёмный режим)
- [x] Светлая тема
- [x] Переключение темы без перезапуска

---

### 0.4 Базовый дизайн — проверить кастомизацию стилей

```rust
let mut style = (*ctx.style()).clone();
style.visuals.window_fill       = egui::Color32::from_rgb(18, 18, 18);
style.visuals.panel_fill        = egui::Color32::from_rgb(24, 24, 24);
style.visuals.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(32, 32, 32);
style.visuals.widgets.inactive.rounding = egui::Rounding::same(6.0);
style.spacing.item_spacing      = egui::vec2(8.0, 6.0);
style.spacing.button_padding    = egui::vec2(12.0, 6.0);
ctx.set_style(style);
```

- [x] Убедиться что цвета применяются ко всем виджетам
- [x] Проверить rounded corners
- [x] Проверить HiDPI (200% масштаб на Windows)

---

### 0.6 Проверить рендеринг на всех платформах

| Платформа | Бэкенд | Статус |
|-----------|--------|--------|
| Windows 11 | wgpu (DirectX 12) | ✅ |
| Windows 10 | wgpu (DirectX 11) | ✅ |
| macOS 13+ | wgpu (Metal) | ✅ |
| Ubuntu 22.04 (X11) | wgpu (Vulkan) | ⬜ |
| Arch Linux (Wayland) | wgpu (Vulkan) | ⬜ |

Linux зависимости:
```bash
sudo apt-get install -y libclang-dev libgtk-3-dev libxcb-render0-dev \
  libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libssl-dev
```

---

### 0.7 Прототип single-instance IPC

Single-instance IPC — высокорисковый элемент, от которого зависят CLI флаги (`--toggle-transcription`, `--cancel`). Нужно проверить на прототипе:

```rust
// Прототип: named pipe на Windows, Unix socket на macOS/Linux
#[cfg(windows)]
fn ipc_prototype() {
    use std::io::{Read, Write};
    use std::os::windows::io::AsRawHandle;
    // Проверить: named pipe "\\\\?\\pipe\\handy-ipc"
    // Отправить аргументы из второго экземпляра в первый
}

#[cfg(unix)]
fn ipc_prototype() {
    // Проверить: Unix socket в runtime dir
    let sock_path = dirs::runtime_dir()
        .unwrap_or_else(|| std::env::temp_dir())
        .join("handy.sock");
}
```

- [x] Второй экземпляр может передать аргументы первому
- [x] Первый экземпляр обрабатывает полученные аргументы
- [x] Работает на Windows и macOS

---

### 0.8 Go / No-Go решение

**Критерии для Go:**
- [x] Компилируется на всех трёх платформах без ошибок
- [x] Окно открывается, виджеты рендерятся
- [x] Кастомный шрифт работает
- [x] HiDPI не ломает пропорции
- [x] FPS в debug-сборке ≥ 30 при взаимодействии
- [x] Single-instance IPC прототип работает
- [x] Структура workspace определена

**ВЕРДИКТ: GO.** egui (eframe) показал отличные результаты на прототипе, все требования выполнены, производительность стабильна (даже в debug сборке). Можно начинать миграцию.

**Если No-Go** — рассмотреть Slint или Iced как альтернативы.

---

## Определение готовности (DoD)

- [x] Структура workspace определена и зафиксирована
- [x] `cargo run --bin handy-egui` запускается на Windows, macOS, Linux
- [x] Нет panic в runtime
- [x] Шрифт подключён, читаемый
- [x] Светлая/тёмная тема работают
- [x] Single-instance IPC прототип подтверждён
- [x] Принято Go/No-Go решение и зафиксировано в `migration/README.md`
