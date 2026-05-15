# Фаза 2 — Overlay окно

**Срок:** 1 неделя  
**Цель:** заменить `overlay.rs` (Tauri WebviewWindow) на egui Viewport — прозрачное окно поверх всех приложений, которое показывает состояния Recording / Transcribing / Processing.

**Зависит от:** Фаза 1 (инфраструктура готова)

> **Внимание:** текущий `overlay.rs` — 14 KB и содержит multi-monitor позиционирование, drag-поддержку, платформенные window flags и анимации. Перенос потребует аккуратной декомпозиции.

---

## Текущая реализация (Tauri)

Сейчас overlay — это второй `WebviewWindow` с React-компонентом внутри:
- `overlay.rs` — создаёт/показывает/скрывает окно, управляет позицией
- `src/overlay/` — React UI с CSS анимациями
- На macOS: `NSPanel` через `tauri-nspanel` (чтобы не скрывалось за dock)
- На Windows: `SetWindowPos(HWND_TOPMOST)` через `windows-rs`
- На Linux: GTK Layer Shell для Wayland

---

## 2.1 Overlay через egui Viewport

egui поддерживает несколько окон (`Viewport`) в рамках одного приложения.

```rust
// src-egui/src/overlay.rs
use egui::{ViewportBuilder, ViewportId, ViewportCommand};

#[derive(Clone, PartialEq)]
pub enum OverlayState {
    Hidden,
    Recording,
    Transcribing,
    Processing,
}

pub struct RecordingOverlay {
    pub state: OverlayState,
    pub mic_levels: Vec<f32>,
    pub position: egui::Pos2,
}

impl RecordingOverlay {
    pub fn show(&self, ctx: &egui::Context) {
        if self.state == OverlayState::Hidden {
            return;
        }

        let id = ViewportId::from_hash_of("recording_overlay");

        ctx.show_viewport_immediate(
            id,
            ViewportBuilder::default()
                .with_decorations(false)
                .with_transparent(true)
                .with_always_on_top()
                .with_mouse_passthrough(true)   // клики проходят сквозь overlay
                                                // ВНИМАНИЕ: не работает на Wayland
                .with_inner_size([172.0, 36.0])
                .with_position(self.position)
                .with_resizable(false)
                .with_taskbar(false),
            |ctx, _class| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::none())
                    .show(ctx, |ui| {
                        self.render(ui);
                    });
            },
        );
    }

    fn render(&self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();

        // Фон — скруглённый прямоугольник с прозрачностью
        ui.painter().rect_filled(
            rect,
            egui::Rounding::same(18.0),
            egui::Color32::from_rgba_premultiplied(30, 30, 30, 210),
        );

        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.add_space(12.0);

            match &self.state {
                OverlayState::Recording    => self.render_waveform(ui),
                OverlayState::Transcribing => self.render_spinner(ui, "Transcribing..."),
                OverlayState::Processing   => self.render_spinner(ui, "Processing..."),
                OverlayState::Hidden       => {}
            }
        });
    }

    fn render_waveform(&self, ui: &mut egui::Ui) {
        let (response, painter) = ui.allocate_painter(
            egui::vec2(80.0, 20.0),
            egui::Sense::hover(),
        );
        let rect = response.rect;

        // Рисуем полосы уровня микрофона
        let bar_count = self.mic_levels.len().min(16);
        let bar_width = rect.width() / bar_count as f32;

        for (i, &level) in self.mic_levels.iter().take(bar_count).enumerate() {
            let bar_h = (level * rect.height()).max(2.0);
            let x = rect.left() + i as f32 * bar_width + bar_width * 0.15;
            let bar_rect = egui::Rect::from_min_size(
                egui::pos2(x, rect.center().y - bar_h / 2.0),
                egui::vec2(bar_width * 0.7, bar_h),
            );
            painter.rect_filled(
                bar_rect,
                egui::Rounding::same(2.0),
                egui::Color32::from_rgb(99, 179, 237), // синий акцент
            );
        }

        // Анимация — запросить следующий кадр
        ui.ctx().request_repaint();
    }

    fn render_spinner(&self, ui: &mut egui::Ui, label: &str) {
        ui.add(egui::Spinner::new().size(16.0));
        ui.add_space(6.0);
        ui.colored_label(egui::Color32::WHITE, label);
        ui.ctx().request_repaint();
    }
}
```

---

## 2.2 Позиционирование overlay

```rust
// src-egui/src/overlay.rs
use egui::Pos2;

const OVERLAY_W: f32 = 172.0;
const OVERLAY_H: f32 = 36.0;

pub fn calculate_position(ctx: &egui::Context, position: OverlayPosition) -> Pos2 {
    // Получить размер основного монитора
    let screen = ctx.input(|i| i.screen_rect());

    match position {
        OverlayPosition::Top => Pos2 {
            x: (screen.width() - OVERLAY_W) / 2.0,
            y: 46.0, // под menubar на macOS / под краем на Windows
        },
        OverlayPosition::Bottom => Pos2 {
            x: (screen.width() - OVERLAY_W) / 2.0,
            y: screen.height() - OVERLAY_H - 40.0,
        },
        OverlayPosition::None => Pos2::ZERO,
    }
}
```

> **Проблема:** `ctx.input(|i| i.screen_rect())` возвращает rect самого viewport, не монитора.  
> **Решение:** `frame.info().window_info` — **устарел** в eframe 0.31. Нужно использовать `raw-window-handle` + `winit::monitor::MonitorHandle` для получения размеров монитора, либо хранить размер монитора при инициализации.

---

## 2.3 Windows — принудительный HWND_TOPMOST

Если `with_always_on_top()` не работает надёжно:

```rust
#[cfg(target_os = "windows")]
fn force_topmost(hwnd: windows::Win32::Foundation::HWND) {
    use windows::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            0, 0, 0, 0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
}
```

Интеграция с eframe — получить HWND из Viewport:

```rust
// В callback show_viewport_immediate:
|ctx, _| {
    #[cfg(target_os = "windows")]
    ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(
        egui::UserAttentionType::Informational
    ));
    // ... рендер
}
```

> Прямой доступ к HWND из egui Viewport пока ограничен — потребуется `raw-window-handle` crate.

---

## 2.4 macOS — NSPanel (overlay поверх dock/fullscreen)

В текущем Tauri-коде используется `tauri-nspanel`. В egui нет эквивалента.

**Варианты:**

**Вариант A:** `objc2` — вызвать NSPanel напрямую **(Рекомендован)**

```toml
objc2            = "0.5"
objc2-app-kit    = "0.2"
```

```rust
#[cfg(target_os = "macos")]
fn promote_to_nspanel(ns_window: *mut objc2::runtime::AnyObject) {
    // Установить window level на floating panel
    // NSFloatingWindowLevel = 3
}
```

**Вариант B:** Отдельный `eframe::run_native` в дочернем процессе

> **Проблема:** требует IPC для передачи mic levels, два бинаря в пакете, задержка запуска overlay.

```rust
// При запуске overlay:
std::process::Command::new(std::env::current_exe().unwrap())
    .arg("--overlay-mode")
    .arg("recording")
    .spawn();
```

Дочерний процесс — минимальное eframe окно без tray, без UI:

```rust
if args.overlay_mode.is_some() {
    return run_overlay_process();
}
```

**Вариант C (Минимальный):** ограничить overlay только `OverlayPosition::Top`  
На macOS menubar всегда видна — overlay под ней отображается корректно.

---

## 2.5 Linux Wayland — без Layer Shell

eframe использует `winit`, который не поддерживает `gtk4-layer-shell`.

**Варианты:**
- **X11:** `always_on_top` работает через EWMH (`_NET_WM_STATE_ABOVE`)
- **Wayland:** overlay отображается как обычное окно поверх других, без гарантий z-order
- **Опция:** `HANDY_NO_OVERLAY=1` — переменная окружения для отключения overlay (как текущий `HANDY_NO_GTK_LAYER_SHELL`)

---

## 2.6 Управление состоянием overlay из managers

Overlay состояние обновляется из Rust-менеджеров (не из UI). Используем `Arc<Mutex<>>` + канал:

```rust
// src-egui/src/app.rs
struct HandyApp {
    overlay: RecordingOverlay,
    overlay_rx: std::sync::mpsc::Receiver<OverlayCommand>,
    // ...
}

pub enum OverlayCommand {
    Show(OverlayState),
    Hide,
    UpdateLevels(Vec<f32>),
}

impl eframe::App for HandyApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Принять команды от managers
        while let Ok(cmd) = self.overlay_rx.try_recv() {
            match cmd {
                OverlayCommand::Show(state) => self.overlay.state = state,
                OverlayCommand::Hide        => self.overlay.state = OverlayState::Hidden,
                OverlayCommand::UpdateLevels(v) => self.overlay.mic_levels = v,
            }
        }

        // Показать overlay (если не Hidden)
        self.overlay.show(ctx);

        // Основной UI
        self.render_main(ctx);
    }
}
```

Интеграция с `audio.rs` менеджером:

```rust
// В AudioRecordingManager — вместо app_handle.emit()
self.overlay_tx.send(OverlayCommand::UpdateLevels(levels)).ok();
```

---

## Определение готовности (DoD)

- [ ] Overlay появляется при старте записи и скрывается после
- [ ] Три состояния работают: Recording (waveform), Transcribing (spinner), Processing (spinner)
- [ ] Уровни микрофона анимируются в реальном времени
- [ ] Overlay поверх других окон на Windows (HWND_TOPMOST)
- [ ] Overlay видим при смене рабочего стола на macOS
- [ ] Позиция: Top и Bottom настраивается через Settings
- [ ] `OverlayPosition::None` — overlay не показывается
- [ ] Прозрачный фон без чёрного прямоугольника
