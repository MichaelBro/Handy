use rust_i18n::t;
use crate::app::HandyApp;
use crate::ui::widgets::show_shortcut_recorder;

pub fn render(ui: &mut egui::Ui, app: &mut HandyApp) {
    ui.heading(t!("settings.general.shortcut.title", fallback = "Handy Shortcuts"));
    ui.add_space(6.0);
    ui.label(t!("settings.general.shortcut.description", fallback = "Configure keyboard shortcuts to trigger speech-to-text recording."));
    ui.add_space(12.0);

    let mut changed = false;

    // Collect keys to avoid concurrent mutable borrowing issues
    let ids: Vec<String> = app.settings.bindings.keys().cloned().collect();

    for id in &ids {
        let recording = app.shortcut_recording.entry(id.clone()).or_insert(false);
        let binding = app.settings.bindings.get_mut(id).unwrap();

        let name_key = format!("settings.general.shortcut.bindings.{}.name", id);
        let desc_key = format!("settings.general.shortcut.bindings.{}.description", id);
        let name = t!(&name_key, fallback = &binding.name);
        let description = t!(&desc_key, fallback = &binding.description);

        egui::Frame::default()
            .fill(egui::Color32::from_rgb(26, 26, 26))
            .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(40, 40, 40)))
            .corner_radius(egui::CornerRadius::same(6))
            .inner_margin(12.0)
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(name).strong());
                            if !description.is_empty() {
                                ui.small(description);
                            }
                        });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let recorder_changed = show_shortcut_recorder(
                                ui,
                                id,
                                &mut binding.current_binding,
                                recording,
                            );
                            if recorder_changed {
                                changed = true;
                            }
                            
                            // Reset to default button (only if current != default)
                            if binding.current_binding != binding.default_binding
                                && ui.button(t!("common.reset", fallback = "Reset")).on_hover_text(format!("Default: {}", binding.default_binding)).clicked()
                            {
                                binding.current_binding = binding.default_binding.clone();
                                *recording = false;
                                changed = true;
                            }
                        });
                    });
                });
            });
        ui.add_space(8.0);
    }

    if changed {
        let _ = crate::settings_store::save_settings(&app.settings);
    }
}
