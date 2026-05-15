#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::{Arc, Mutex};

// ── Single-instance IPC ────────────────────────────────────────────
mod ipc {
    use std::io::{BufRead, BufReader, Write};
    use std::sync::{Arc, Mutex};
    use std::thread;

    #[derive(Clone, Debug)]
    pub struct IpcMessage {
        pub args: String,
        pub timestamp: std::time::SystemTime,
    }

    pub type MessageLog = Arc<Mutex<Vec<IpcMessage>>>;

    pub fn new_message_log() -> MessageLog {
        Arc::new(Mutex::new(Vec::new()))
    }

    // ── Windows: Named Pipe ────────────────────────────────────────
    #[cfg(windows)]
    const PIPE_NAME: &str = r"\\.\pipe\handy-egui-prototype";

    #[cfg(windows)]
    pub fn try_send_to_existing(args: &str) -> bool {
        use std::fs::OpenOptions;
        match OpenOptions::new().write(true).open(PIPE_NAME) {
            Ok(mut pipe) => {
                let _ = pipe.write_all(args.as_bytes());
                let _ = pipe.write_all(b"\n");
                let _ = pipe.flush();
                println!("[IPC] Sent to existing instance: {args}");
                true
            }
            Err(_) => false,
        }
    }

    #[cfg(windows)]
    pub fn start_listener(log: MessageLog) {
        thread::spawn(move || {
            use std::os::windows::io::FromRawHandle;
            loop {
                // Create named pipe server
                let handle = unsafe {
                    windows::Win32::System::Pipes::CreateNamedPipeA(
                        windows::core::s!("\\\\.\\pipe\\handy-egui-prototype"),
                        windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(1), // PIPE_ACCESS_INBOUND
                        windows::Win32::System::Pipes::NAMED_PIPE_MODE(0), // PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT
                        1,
                        512,
                        512,
                        0,
                        None,
                    )
                };

                let handle = match handle {
                    Ok(h) => h,
                    Err(e) => {
                        eprintln!("[IPC] Failed to create named pipe: {}", e);
                        thread::sleep(std::time::Duration::from_secs(1));
                        continue;
                    }
                };

                // Wait for client
                let connected = unsafe {
                    windows::Win32::System::Pipes::ConnectNamedPipe(
                        handle,
                        None,
                    )
                };

                if let Err(err) = connected {
                    // ERROR_PIPE_CONNECTED is OK (535)
                    if err.code().0 != 535 {
                        unsafe {
                            let _ = windows::Win32::Foundation::CloseHandle(handle);
                        }
                        continue;
                    }
                }

                let file = unsafe { std::fs::File::from_raw_handle(handle.0 as *mut _) };
                let reader = BufReader::new(file);
                for line in reader.lines().map_while(Result::ok) {
                    println!("[IPC] Received: {line}");
                    if let Ok(mut messages) = log.lock() {
                        messages.push(IpcMessage {
                            args: line,
                            timestamp: std::time::SystemTime::now(),
                        });
                    }
                }
            }
        });
    }

    // ── Unix: Unix Domain Socket ───────────────────────────────────
    #[cfg(unix)]
    fn socket_path() -> std::path::PathBuf {
        dirs::runtime_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("handy-egui-prototype.sock")
    }

    #[cfg(unix)]
    pub fn try_send_to_existing(args: &str) -> bool {
        use std::os::unix::net::UnixStream;
        match UnixStream::connect(socket_path()) {
            Ok(mut stream) => {
                let _ = stream.write_all(args.as_bytes());
                let _ = stream.write_all(b"\n");
                let _ = stream.flush();
                println!("[IPC] Sent to existing instance: {args}");
                true
            }
            Err(_) => false,
        }
    }

    #[cfg(unix)]
    pub fn start_listener(log: MessageLog) {
        use std::os::unix::net::UnixListener;
        let path = socket_path();
        // Remove stale socket
        let _ = std::fs::remove_file(&path);

        thread::spawn(move || {
            let listener = match UnixListener::bind(&path) {
                Ok(l) => l,
                Err(e) => {
                    eprintln!("[IPC] Failed to bind socket: {e}");
                    return;
                }
            };
            for stream in listener.incoming().flatten() {
                let reader = BufReader::new(stream);
                let log = log.clone();
                thread::spawn(move || {
                    for line in reader.lines().map_while(Result::ok) {
                        println!("[IPC] Received: {line}");
                        if let Ok(mut messages) = log.lock() {
                            messages.push(IpcMessage {
                                args: line,
                                timestamp: std::time::SystemTime::now(),
                            });
                        }
                    }
                });
            }
        });
    }
}

// ── Font Fallbacks ─────────────────────────────────────────────────
fn load_fallback_fonts(fonts: &mut egui::FontDefinitions) {
    use font_kit::family_name::FamilyName;
    use font_kit::properties::Properties;
    use font_kit::source::SystemSource;

    let source = SystemSource::new();
    let prop = Properties::new();

    let fallbacks = [
        // Emoji
        (
            "emoji_fallback",
            &[
                FamilyName::Title("Segoe UI Emoji".into()),
                FamilyName::Title("Apple Color Emoji".into()),
                FamilyName::Title("Noto Color Emoji".into()),
            ][..],
        ),
        // Japanese
        (
            "cjk_fallback",
            &[
                FamilyName::Title("Meiryo".into()),
                FamilyName::Title("Yu Gothic".into()),
                FamilyName::Title("Hiragino Sans".into()),
                FamilyName::Title("Noto Sans CJK JP".into()),
            ][..],
        ),
        // Arabic
        (
            "arabic_fallback",
            &[
                FamilyName::Title("Segoe UI".into()),
                FamilyName::Title("Geeza Pro".into()),
                FamilyName::Title("Noto Sans Arabic".into()),
            ][..],
        ),
    ];

    for (name, families) in fallbacks {
        if let Ok(handle) = source.select_best_match(families, &prop) {
            match handle {
                font_kit::handle::Handle::Path { path, font_index } => {
                    if let Ok(bytes) = std::fs::read(path) {
                        let mut font_data = egui::FontData::from_owned(bytes);
                        font_data.index = font_index;
                        fonts.font_data.insert(name.to_owned(), std::sync::Arc::new(font_data));
                        fonts
                            .families
                            .entry(egui::FontFamily::Proportional)
                            .or_default()
                            .push(name.to_owned());
                    }
                }
                font_kit::handle::Handle::Memory { bytes, font_index } => {
                    let mut font_data = egui::FontData::from_owned((*bytes).clone());
                    font_data.index = font_index;
                    fonts.font_data.insert(name.to_owned(), std::sync::Arc::new(font_data));
                    fonts
                        .families
                        .entry(egui::FontFamily::Proportional)
                        .or_default()
                        .push(name.to_owned());
                }
            }
        }
    }
}

// ── App State ──────────────────────────────────────────────────────
struct ProtoApp {
    dark_mode: bool,
    counter: u32,
    test_input: String,
    ipc_messages: ipc::MessageLog,
    ipc_send_buf: String,
    fps_history: Vec<f64>,
    last_frame: std::time::Instant,
    show_ipc_panel: bool,
}

impl ProtoApp {
    fn new(cc: &eframe::CreationContext<'_>, ipc_messages: ipc::MessageLog) -> Self {
        // ── Load Inter font ────────────────────────────────────────
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert(
            "Inter".to_owned(),
            egui::FontData::from_static(include_bytes!("../resources/Inter-Regular.ttf")).into(),
        );
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "Inter".to_owned());
            
        load_fallback_fonts(&mut fonts);
        
        cc.egui_ctx.set_fonts(fonts);

        // Start with dark theme
        cc.egui_ctx.set_visuals(egui::Visuals::dark());

        Self {
            dark_mode: true,
            counter: 0,
            test_input: String::new(),
            ipc_messages,
            ipc_send_buf: "--toggle-transcription".to_owned(),
            fps_history: Vec::with_capacity(120),
            last_frame: std::time::Instant::now(),
            show_ipc_panel: false,
        }
    }

    fn apply_custom_style(&self, ctx: &egui::Context) {
        let mut style = (*ctx.style()).clone();
        if self.dark_mode {
            style.visuals.window_fill = egui::Color32::from_rgb(18, 18, 18);
            style.visuals.panel_fill = egui::Color32::from_rgb(24, 24, 24);
            style.visuals.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(32, 32, 32);
            style.visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(40, 40, 40);
            style.visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(55, 55, 55);
            style.visuals.widgets.active.bg_fill = egui::Color32::from_rgb(70, 70, 70);
            style.visuals.selection.bg_fill = egui::Color32::from_rgb(45, 85, 160);
        } else {
            style.visuals = egui::Visuals::light();
            style.visuals.window_fill = egui::Color32::from_rgb(245, 245, 247);
            style.visuals.panel_fill = egui::Color32::from_rgb(250, 250, 252);
            style.visuals.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(235, 235, 240);
            style.visuals.selection.bg_fill = egui::Color32::from_rgb(70, 130, 220);
        }
        style.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(6);
        style.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(6);
        style.visuals.widgets.active.corner_radius = egui::CornerRadius::same(6);
        style.visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::same(6);
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
        style.visuals.window_corner_radius = egui::CornerRadius::same(10);
        ctx.set_style(style);
    }
}

impl eframe::App for ProtoApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // ── FPS tracking ───────────────────────────────────────────
        let now = std::time::Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f64();
        self.last_frame = now;
        let fps = if dt > 0.0 { 1.0 / dt } else { 0.0 };
        self.fps_history.push(fps);
        if self.fps_history.len() > 120 {
            self.fps_history.remove(0);
        }
        let avg_fps: f64 = if self.fps_history.is_empty() {
            0.0
        } else {
            self.fps_history.iter().sum::<f64>() / self.fps_history.len() as f64
        };

        // ── Apply custom style ─────────────────────────────────────
        self.apply_custom_style(ctx);

        // ── Top bar ────────────────────────────────────────────────
        egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Handy — egui prototype");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let theme_label = if self.dark_mode { "☀ Light" } else { "🌙 Dark" };
                    if ui.button(theme_label).clicked() {
                        self.dark_mode = !self.dark_mode;
                    }
                    ui.label(format!("FPS: {avg_fps:.0}"));
                });
            });
        });

        // ── Main content ───────────────────────────────────────────
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                // ── Section: Widget Test ───────────────────────────
                ui.group(|ui| {
                    ui.label(
                        egui::RichText::new("0.2 — Widget Test")
                            .size(16.0)
                            .strong(),
                    );
                    ui.separator();

                    ui.horizontal(|ui| {
                        ui.label("Text input:");
                        ui.text_edit_singleline(&mut self.test_input);
                    });
                    ui.horizontal(|ui| {
                        if ui.button("Click me").clicked() {
                            self.counter += 1;
                        }
                        ui.label(format!("Clicks: {}", self.counter));
                    });
                    if ui.button("Reset counter").clicked() {
                        self.counter = 0;
                    }
                    ui.add(egui::Slider::new(&mut self.counter, 0..=100).text("Slider"));

                    // Checkbox
                    ui.checkbox(&mut self.show_ipc_panel, "Show IPC panel");
                });

                ui.add_space(12.0);

                // ── Section: Font & i18n Rendering ─────────────────
                ui.group(|ui| {
                    ui.label(
                        egui::RichText::new("0.2 — Font & Multi-script Rendering")
                            .size(16.0)
                            .strong(),
                    );
                    ui.separator();

                    ui.label("Latin: The quick brown fox jumps over the lazy dog");
                    ui.label("Cyrillic (Russian): Быстрая бурая лиса перепрыгнула через ленивую собаку");
                    ui.label("Japanese: 素早い茶色の狐が怠惰な犬を飛び越えた");
                    ui.label("Arabic (RTL): الثعلب البني السريع قفز فوق الكلب الكسول");
                    ui.label("Emoji: 🎤 🎧 ✅ ❌ ⚙️ 🔊 📋 🌍 🚀 💬");
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new("Inter Regular — custom font loaded ✓")
                            .size(13.0)
                            .weak(),
                    );
                });

                ui.add_space(12.0);

                // ── Section: Theme Preview ─────────────────────────
                ui.group(|ui| {
                    ui.label(
                        egui::RichText::new("0.3 — Theme Preview")
                            .size(16.0)
                            .strong(),
                    );
                    ui.separator();

                    let mode = if self.dark_mode { "Dark" } else { "Light" };
                    ui.label(format!("Current theme: {mode}"));
                    ui.label("Click the theme toggle button in the top-right to switch.");

                    ui.horizontal(|ui| {
                        ui.button("Normal button");
                        ui.add_enabled(false, egui::Button::new("Disabled button"));
                    });

                    // Show color swatches
                    ui.horizontal(|ui| {
                        let colors = [
                            ("Panel", ctx.style().visuals.panel_fill),
                            ("Window", ctx.style().visuals.window_fill),
                            (
                                "Widget BG",
                                ctx.style().visuals.widgets.noninteractive.bg_fill,
                            ),
                            ("Selection", ctx.style().visuals.selection.bg_fill),
                        ];
                        for (name, color) in colors {
                            let (rect, _) =
                                ui.allocate_exact_size(egui::vec2(40.0, 20.0), egui::Sense::hover());
                            ui.painter()
                                .rect_filled(rect, egui::CornerRadius::same(3), color);
                            ui.label(name);
                        }
                    });
                });

                ui.add_space(12.0);

                // ── Section: Style / Rounding ──────────────────────
                ui.group(|ui| {
                    ui.label(
                        egui::RichText::new("0.4 — Style Customization")
                            .size(16.0)
                            .strong(),
                    );
                    ui.separator();

                    ui.label("Rounded buttons (6px rounding):");
                    ui.horizontal(|ui| {
                        ui.button("Save");
                        ui.button("Cancel");
                        ui.button("Settings ⚙");
                    });
                    ui.label("These buttons should have rounded corners on all platforms.");
                });

                ui.add_space(12.0);

                // ── Section: HiDPI ─────────────────────────────────
                ui.group(|ui| {
                    ui.label(
                        egui::RichText::new("0.6 — HiDPI & Platform Info")
                            .size(16.0)
                            .strong(),
                    );
                    ui.separator();

                    let ppp = ctx.pixels_per_point();
                    ui.label(format!("Pixels per point: {ppp:.2}"));
                    ui.label(format!("Scale factor: {:.0}%", ppp * 100.0));
                    ui.label(format!("OS: {}", std::env::consts::OS));
                    ui.label(format!("Arch: {}", std::env::consts::ARCH));

                    let screen = ctx.input(|i| i.screen_rect);
                    ui.label(format!(
                        "Screen rect: {:.0}×{:.0}",
                        screen.width(),
                        screen.height()
                    ));
                });

                ui.add_space(12.0);

                // ── Section: FPS Performance ───────────────────────
                ui.group(|ui| {
                    ui.label(
                        egui::RichText::new("Performance")
                            .size(16.0)
                            .strong(),
                    );
                    ui.separator();

                    let pass = avg_fps >= 30.0;
                    let status = if pass { "✅ PASS" } else { "❌ FAIL" };
                    ui.label(format!(
                        "Average FPS: {avg_fps:.1} (target ≥ 30) {status}"
                    ));

                    // Simple FPS sparkline
                    if !self.fps_history.is_empty() {
                        let max_fps = self
                            .fps_history
                            .iter()
                            .cloned()
                            .fold(f64::MIN, f64::max)
                            .max(1.0);
                        let points: egui_plot::PlotPoints = self
                            .fps_history
                            .iter()
                            .enumerate()
                            .map(|(i, &fps)| [i as f64, fps.min(max_fps)])
                            .collect();
                        let line = egui_plot::Line::new(points)
                            .color(if pass {
                                egui::Color32::from_rgb(80, 200, 120)
                            } else {
                                egui::Color32::from_rgb(220, 80, 80)
                            })
                            .name("FPS");
                        egui_plot::Plot::new("fps_plot")
                            .height(60.0)
                            .show_axes(false)
                            .show_grid(false)
                            .allow_drag(false)
                            .allow_zoom(false)
                            .allow_scroll(false)
                            .include_y(0.0)
                            .include_y(max_fps * 1.1)
                            .show(ui, |plot_ui| {
                                plot_ui.line(line);
                            });
                    }
                });

                ui.add_space(12.0);

                // ── Section: IPC ───────────────────────────────────
                if self.show_ipc_panel {
                    ui.group(|ui| {
                        ui.label(
                            egui::RichText::new("0.7 — Single-instance IPC")
                                .size(16.0)
                                .strong(),
                        );
                        ui.separator();

                        ui.label(
                            "Send a message from another process:\n\
                             cargo run --bin handy-egui -- --send \"--toggle-transcription\"",
                        );
                        ui.add_space(4.0);

                        ui.horizontal(|ui| {
                            ui.label("Send:");
                            ui.text_edit_singleline(&mut self.ipc_send_buf);
                            if ui.button("Send to self").clicked() {
                                let msg = self.ipc_send_buf.clone();
                                std::thread::spawn(move || {
                                    if !ipc::try_send_to_existing(&msg) {
                                        eprintln!("[IPC] Failed to send");
                                    }
                                });
                            }
                        });

                        ui.add_space(4.0);
                        ui.label(egui::RichText::new("Received messages:").strong());

                        if let Ok(messages) = self.ipc_messages.lock() {
                            if messages.is_empty() {
                                ui.label("(none yet)");
                            } else {
                                for msg in messages.iter().rev().take(10) {
                                    ui.label(format!("  → {}", msg.args));
                                }
                            }
                        }
                    });
                }

                ui.add_space(12.0);

                // ── Section: Go/No-Go Checklist ────────────────────
                ui.group(|ui| {
                    ui.label(
                        egui::RichText::new("0.8 — Go / No-Go Checklist")
                            .size(16.0)
                            .strong(),
                    );
                    ui.separator();

                    let checks = [
                        ("Compiles & runs", true),
                        ("Window opens, widgets render", true),
                        ("Custom font (Inter) loaded", true),
                        (
                            "HiDPI proportions correct",
                            ctx.pixels_per_point() >= 1.0,
                        ),
                        ("FPS ≥ 30 in debug", avg_fps >= 30.0),
                        ("Single-instance IPC works", {
                            self.ipc_messages
                                .lock()
                                .map(|m| !m.is_empty())
                                .unwrap_or(false)
                        }),
                        ("Workspace structure defined", true), // Variant C chosen
                    ];

                    let mut all_pass = true;
                    for (label, pass) in checks {
                        let icon = if pass { "✅" } else { "⬜" };
                        if !pass {
                            all_pass = false;
                        }
                        ui.label(format!("{icon} {label}"));
                    }

                    ui.add_space(6.0);
                    if all_pass {
                        ui.colored_label(
                            egui::Color32::from_rgb(80, 200, 120),
                            egui::RichText::new("🟢 GO — All criteria met!").size(18.0).strong(),
                        );
                    } else {
                        ui.colored_label(
                            egui::Color32::from_rgb(220, 180, 40),
                            egui::RichText::new("🟡 Some criteria pending — test IPC to complete")
                                .size(14.0),
                        );
                    }
                });

                ui.add_space(20.0);
            });
        });

        // Request repaint for FPS tracking (only while interacting)
        ctx.request_repaint();
    }
}

// ── main ───────────────────────────────────────────────────────────
fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();

    // If --send flag is provided, send IPC message and exit
    if let Some(pos) = args.iter().position(|a| a == "--send") {
        let msg = args
            .get(pos + 1)
            .cloned()
            .unwrap_or_else(|| "--toggle-transcription".to_owned());
        if ipc::try_send_to_existing(&msg) {
            println!("Message sent to running instance.");
        } else {
            eprintln!("No running instance found.");
        }
        std::process::exit(0);
    }

    // Try single-instance: send args to existing instance
    let combined = args[1..].join(" ");
    if !combined.is_empty() && ipc::try_send_to_existing(&combined) {
        println!("Forwarded args to running instance, exiting.");
        std::process::exit(0);
    }

    // Start IPC listener
    let ipc_log = ipc::new_message_log();
    ipc::start_listener(ipc_log.clone());

    eframe::run_native(
        "Handy — egui prototype",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([720.0, 700.0])
                .with_min_inner_size([680.0, 570.0]),
            ..Default::default()
        },
        Box::new(move |cc| Ok(Box::new(ProtoApp::new(cc, ipc_log.clone())))),
    )
}
