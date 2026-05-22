use rust_i18n::t;
use crate::app::HandyApp;
use crate::ui::widgets::row_toggle;

pub fn render(ui: &mut egui::Ui, app: &mut HandyApp) {
    ui.heading(t!("settings.sound.title", fallback = "Audio"));
    ui.add_space(10.0);

    let mut changed = false;

    // Microphone selector
    ui.horizontal(|ui| {
        ui.label(t!("settings.sound.microphone.title", fallback = "Microphone"));
        
        let mics = crate::audio_toolkit::list_input_devices().unwrap_or_default();
        let current_mic = app.settings.selected_microphone.clone().unwrap_or_default();
        let selected_label: egui::WidgetText = if current_mic.is_empty() {
            t!("settings.sound.microphone.placeholder", fallback = "Select microphone...").into()
        } else {
            current_mic.as_str().into()
        };

        egui::ComboBox::from_id_salt("microphone_combo")
            .selected_text(selected_label)
            .width(220.0)
            .show_ui(ui, |ui| {
                for mic in &mics {
                    let is_selected = app.settings.selected_microphone.as_ref() == Some(&mic.name);
                    if ui.selectable_label(is_selected, &mic.name).clicked() {
                        app.settings.selected_microphone = Some(mic.name.clone());
                        changed = true;
                    }
                }
            });
    });
    ui.add_space(8.0);

    // Live level visualizer (waveform display)
    ui.label(t!("settings.sound.waveform.visualizer", fallback = "Live Microphone Level:"));
    ui.add_space(4.0);

    let (rect, _response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 50.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::CornerRadius::same(6), egui::Color32::from_rgb(30, 30, 30));

    let num_bars = 16;
    let spacing = 6.0;
    let bar_width = (rect.width() - 20.0 - (spacing * (num_bars - 1) as f32)) / num_bars as f32;
    let levels = vec![0.0; 16];

    for i in 0..num_bars {
        let lvl = levels.get(i).cloned().unwrap_or(0.0);
        let max_height = rect.height() - 10.0;
        let h = 4.0 + lvl * max_height;
        let x = rect.left() + 10.0 + i as f32 * (bar_width + spacing);
        let y = rect.center().y - h / 2.0;

        let bar_rect = egui::Rect::from_min_max(
            egui::pos2(x, y),
            egui::pos2(x + bar_width, y + h)
        );

        // Harmonious dynamic color gradient from blue to bright cyan
        let color = egui::Color32::from_rgb(
            (30.0 + lvl * 40.0) as u8,
            (120.0 + lvl * 100.0) as u8,
            (240.0 + lvl * 15.0) as u8
        );
        painter.rect_filled(bar_rect, egui::CornerRadius::same(2), color);
    }
    ui.add_space(10.0);

    ui.separator();
    ui.add_space(6.0);

    // Output Device selector
    ui.horizontal(|ui| {
        ui.label(t!("settings.sound.outputDevice.title", fallback = "Output Device"));

        let outputs = crate::audio_toolkit::list_output_devices().unwrap_or_default().into_iter().map(|d| d.name).collect::<Vec<_>>();
        let current_out = app.settings.selected_output_device.clone().unwrap_or_default();
        let selected_label: egui::WidgetText = if current_out.is_empty() {
            t!("settings.sound.outputDevice.placeholder", fallback = "Select output device...").into()
        } else {
            current_out.as_str().into()
        };

        egui::ComboBox::from_id_salt("output_device_combo")
            .selected_text(selected_label)
            .width(220.0)
            .show_ui(ui, |ui| {
                for out in &outputs {
                    let is_selected = app.settings.selected_output_device.as_ref() == Some(out);
                    if ui.selectable_label(is_selected, out).clicked() {
                        app.settings.selected_output_device = Some(out.clone());
                        changed = true;
                    }
                }
            });
    });
    ui.add_space(12.0);

    // Always-On Microphone
    if row_toggle(
        ui,
        t!("settings.debug.alwaysOnMicrophone.label", fallback = "Always-On Microphone"),
        t!("settings.debug.alwaysOnMicrophone.description", fallback = "Keep microphone active for faster response"),
        &mut app.settings.always_on_microphone,
    ) {
        changed = true;
    }

    ui.separator();
    ui.add_space(6.0);

    // Mute while recording
    if row_toggle(
        ui,
        t!("settings.debug.muteWhileRecording.label", fallback = "Mute While Recording"),
        t!("settings.debug.muteWhileRecording.description", fallback = "Mute system audio feedback sounds during recording"),
        &mut app.settings.mute_while_recording,
    ) {
        changed = true;
    }

    ui.separator();
    ui.add_space(10.0);

    // Action buttons
    ui.horizontal(|ui| {
        if ui.button(t!("settings.sound.playTestSound", fallback = "🎵 Play Test Sound")).clicked() {
            crate::audio_feedback::play_test_sound(&app.settings, crate::audio_feedback::SoundType::Start);
        }

        #[cfg(target_os = "windows")]
        {
            if ui.button(t!("accessibility.openSettings", fallback = "🎙 Windows Mic Settings")).clicked() {
                let _ = open::that("ms-settings:privacy-microphone");
            }
        }
    });

    if changed {
        let _ = crate::settings_store::save_settings(&app.settings);
    }
}
