use rust_i18n::t;
use crate::app::HandyApp;

pub fn render(ui: &mut egui::Ui, app: &mut HandyApp) {
    ui.heading(t!("sidebar.models", fallback = "Models"));
    ui.add_space(10.0);

    let models = app.model_mgr.get_available_models();
    let is_any_loaded = app.ctx.transcription_manager.is_model_loaded();
    
    // Model status overview
    ui.horizontal(|ui| {
        ui.label(t!("modelSelector.active", fallback = "Active Model:"));
        let active_model: egui::WidgetText = if app.settings.selected_model.is_empty() {
            t!("modelSelector.noModelDownloadRequired", fallback = "None").into()
        } else {
            egui::WidgetText::from(app.settings.selected_model.as_str()).strong()
        };
        ui.label(active_model);

        if is_any_loaded {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(t!("tray.unloadModel", fallback = "Unload Model")).clicked() {
                    let _ = app.ctx.transcription_manager.unload_model();
                }
            });
        }
    });
    ui.add_space(12.0);

    let mut changed = false;

    // Render model list
    for model in &models {
        let is_selected = app.settings.selected_model == model.id;
        let is_downloading = app.download_state.downloading_id.as_ref() == Some(&model.id);

        egui::Frame::default()
            .fill(if is_selected {
                egui::Color32::from_rgb(32, 45, 70) // Blue-ish selection
            } else {
                egui::Color32::from_rgb(26, 26, 26) // Standard frame
            })
            .stroke(egui::Stroke::new(1.0, if is_selected {
                egui::Color32::from_rgb(45, 120, 240)
            } else {
                egui::Color32::from_rgb(40, 40, 40)
            }))
            .corner_radius(egui::CornerRadius::same(8))
            .inner_margin(12.0)
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    // Header row
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(&model.name).strong().size(15.0));
                        ui.label(egui::RichText::new(format!("({:.2} GB)", model.size_mb as f32 / 1024.0)).weak().size(11.0));
                        
                        if model.is_downloaded {
                            ui.label(egui::RichText::new(format!("  ✓ {}", t!("modelSelector.modelReady", fallback = "Downloaded"))).color(egui::Color32::from_rgb(76, 175, 80)).size(12.0));
                        }
                    });
                    ui.add_space(4.0);

                    // Description
                    ui.label(egui::RichText::new(&model.description).weak());
                    ui.add_space(6.0);

                    // Actions
                    if is_downloading {
                        ui.horizontal(|ui| {
                            let progress = app.download_state.progress;
                            ui.add(egui::ProgressBar::new(progress).text(format!("{:.0}%", progress * 100.0)).show_percentage());
                            if ui.button(t!("modelSelector.cancel", fallback = "Cancel")).clicked() {
                                app.download_state.promise = None;
                                app.download_state.rx = None;
                                app.download_state.downloading_id = None;
                                app.download_state.progress = 0.0;
                            }
                        });
                    } else {
                        ui.horizontal(|ui| {
                            if model.is_downloaded {
                                if is_selected {
                                    ui.label(egui::RichText::new(t!("modelSelector.active", fallback = "Selected & Active")).color(egui::Color32::from_rgb(45, 120, 240)).strong());
                                } else {
                                    if ui.button(t!("common.open", fallback = "Select Model")).clicked() {
                                        app.settings.selected_model = model.id.clone();
                                        
                                        changed = true;
                                    }
                                }

                                // Delete button
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.button(t!("common.delete", fallback = "Delete")).clicked() {
                                        let _ = app.model_mgr.delete_model(&model.id);
                                        if app.settings.selected_model == model.id {
                                            app.settings.selected_model = String::new();
                                            changed = true;
                                        }
                                    }
                                });
                            } else {
                                // If any download is in progress, disable download buttons
                                let any_downloading = app.download_state.downloading_id.is_some();
                                ui.add_enabled_ui(!any_downloading, |ui| {
                                    if ui.button(t!("onboarding.download", fallback = "Download")).clicked() {
                                        let mgr = app.model_mgr.clone();
                                        let id = model.id.clone();
                                        let (_tx, rx) = std::sync::mpsc::channel::<f32>();
                                        app.download_state.rx = Some(rx);
                                        app.download_state.downloading_id = Some(id.clone());
                                        app.download_state.progress = 0.0;
                                        app.download_state.promise = Some(poll_promise::Promise::spawn_thread(
                                            "model_download",
                                            move || {
                                                tokio::runtime::Runtime::new()
                                                    .unwrap()
                                                    .block_on(async { mgr.download_model(&id).await })
                                                    .map_err(|e| e.to_string())
                                            }
                                        ));
                                    }
                                });
                            }
                        });
                    }
                });
            });
        ui.add_space(8.0);
    }

    if changed {
        let _ = crate::settings_store::save_settings(&app.settings);
    }
}
