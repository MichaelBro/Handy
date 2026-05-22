use rust_i18n::t;
use crate::app::HandyApp;

pub fn render(ui: &mut egui::Ui, app: &mut HandyApp) {
    ui.heading(t!("sidebar.history", fallback = "History"));
    ui.add_space(6.0);
    ui.label(t!("settings.advanced.groups.history", fallback = "View and manage past transcriptions."));
    ui.add_space(12.0);

    let mut changed = false;

    // History settings
    ui.horizontal(|ui| {
        ui.label(t!("settings.debug.historyLimit.title", fallback = "History Limit"));
        let slider = ui.add(egui::Slider::new(&mut app.settings.history_limit, 5..=200).text(t!("settings.debug.historyLimit.entries", fallback = "entries")));
        if slider.changed() {
            changed = true;
        }
    });
    ui.add_space(6.0);

    ui.horizontal(|ui| {
        ui.label(t!("settings.advanced.groups.history.retention", fallback = "Recording Retention"));
        egui::ComboBox::from_id_salt("retention_combo")
            .selected_text(match app.settings.recording_retention_period {
                handy_core::settings::RecordingRetentionPeriod::Never => "Never",
                handy_core::settings::RecordingRetentionPeriod::PreserveLimit => "Match History Limit",
                handy_core::settings::RecordingRetentionPeriod::Days3 => "3 Days",
                handy_core::settings::RecordingRetentionPeriod::Weeks2 => "2 Weeks",
                handy_core::settings::RecordingRetentionPeriod::Months3 => "3 Months",
            })
            .show_ui(ui, |ui| {
                if ui.selectable_value(&mut app.settings.recording_retention_period, handy_core::settings::RecordingRetentionPeriod::Never, "Never").changed() {
                    changed = true;
                }
                if ui.selectable_value(&mut app.settings.recording_retention_period, handy_core::settings::RecordingRetentionPeriod::PreserveLimit, "Match History Limit").changed() {
                    changed = true;
                }
                if ui.selectable_value(&mut app.settings.recording_retention_period, handy_core::settings::RecordingRetentionPeriod::Days3, "3 Days").changed() {
                    changed = true;
                }
                if ui.selectable_value(&mut app.settings.recording_retention_period, handy_core::settings::RecordingRetentionPeriod::Weeks2, "2 Weeks").changed() {
                    changed = true;
                }
                if ui.selectable_value(&mut app.settings.recording_retention_period, handy_core::settings::RecordingRetentionPeriod::Months3, "3 Months").changed() {
                    changed = true;
                }
            });
    });
    ui.add_space(10.0);

    ui.separator();
    ui.add_space(10.0);

    // Render list of entries
    let entries = tokio::runtime::Runtime::new()
        .unwrap()
        .block_on(async { app.history_mgr.get_history_entries(None, None).await.unwrap_or(crate::managers::history::PaginatedHistory { entries: vec![], has_more: false }).entries });
    if entries.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(20.0);
            ui.label(t!("settings.general.shortcut.none", fallback = "No history entries found."));
        });
    } else {
        // Collect entry deletions
        let mut entry_to_delete = None;

        for entry in &entries {
            // Human readable "time ago"
            let entry_time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(entry.timestamp as u64);
            let ago = match std::time::SystemTime::now().duration_since(entry_time) {
                Ok(d) => {
                    if d.as_secs() < 60 {
                        format!("{}s ago", d.as_secs())
                    } else if d.as_secs() < 3600 {
                        format!("{}m ago", d.as_secs() / 60)
                    } else if d.as_secs() < 86400 {
                        format!("{}h ago", d.as_secs() / 3600)
                    } else {
                        format!("{}d ago", d.as_secs() / 86400)
                    }
                }
                Err(_) => "Just now".to_string(),
            };

            egui::Frame::default()
                .fill(egui::Color32::from_rgb(26, 26, 26))
                .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(40, 40, 40)))
                .corner_radius(egui::CornerRadius::same(6))
                .inner_margin(12.0)
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(ago).weak().size(11.0));
                            
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                // Delete row
                                if ui.button("🗑").on_hover_text(t!("common.delete", fallback = "Delete")).clicked() {
                                    entry_to_delete = Some(entry.id);
                                }

                                // Copy to Clipboard via arboard
                                if ui.button("📋").on_hover_text(t!("settings.advanced.clipboardHandling.options.copyToClipboard", fallback = "Copy to Clipboard")).clicked() {
                                    if let Ok(mut cb) = arboard::Clipboard::new() {
                                        let _ = cb.set_text(entry.transcription_text.clone());
                                    }
                                }
                            });
                        });
                        ui.add_space(4.0);
                        
                        // Text body
                        ui.label(egui::RichText::new(&entry.transcription_text).size(13.0));
                    });
                });
            ui.add_space(8.0);
        }

        if let Some(id) = entry_to_delete {
            let _ = tokio::runtime::Runtime::new().unwrap().block_on(async { app.history_mgr.delete_entry(id).await });
        }
    }

    if changed {
        let _ = crate::settings_store::save_settings(&app.settings);
    }
}
