use rust_i18n::t;
use crate::app::HandyApp;
use crate::ui::widgets::row_toggle;

pub fn render(ui: &mut egui::Ui, app: &mut HandyApp) {
    ui.heading(t!("sidebar.postProcessing", fallback = "Post Process"));
    ui.add_space(6.0);
    ui.label(t!("settings.debug.postProcessingToggle.description", fallback = "Enable AI-powered text refinement after transcription."));
    ui.add_space(12.0);

    let mut changed = false;

    // Enable/Disable toggle
    if row_toggle(
        ui,
        t!("settings.debug.postProcessingToggle.label", fallback = "Post Processing"),
        t!("settings.debug.postProcessingToggle.description", fallback = "Apply LLM refinement after speech transcription completes"),
        &mut app.settings.post_process_enabled,
    ) {
        changed = true;
    }

    if app.settings.post_process_enabled {
        ui.separator();
        ui.add_space(10.0);

        // Provider select
        let provider_id = app.settings.post_process_provider_id.clone();
        let selected_label = app.settings.post_process_providers.iter()
            .find(|p| p.id == provider_id)
            .map(|p| p.label.as_str())
            .unwrap_or("Select Provider...");

        ui.horizontal(|ui| {
            ui.label("AI Provider");
            egui::ComboBox::from_id_salt("provider_combo")
                .selected_text(selected_label)
                .show_ui(ui, |ui| {
                    for prov in &app.settings.post_process_providers {
                        let is_selected = prov.id == provider_id;
                        if ui.selectable_label(is_selected, &prov.label).clicked() {
                            app.settings.post_process_provider_id = prov.id.clone();
                            changed = true;
                        }
                    }
                });
        });
        ui.add_space(10.0);

        // Active provider settings
        let active_prov_idx_opt = app.settings.post_process_providers.iter().position(|p| p.id == provider_id);
        if let Some(idx) = active_prov_idx_opt {
            let provider = &mut app.settings.post_process_providers[idx];

            // API key
            let api_key = app.settings.post_process_api_keys.0.entry(provider_id.clone()).or_default();
            ui.horizontal(|ui| {
                ui.label("API Key");
                let edit = ui.add(egui::TextEdit::singleline(api_key).password(true).desired_width(250.0));
                if edit.changed() {
                    changed = true;
                }
            });
            ui.add_space(6.0);

            // Base URL (optional/conditional)
            if provider.allow_base_url_edit {
                ui.horizontal(|ui| {
                    ui.label("Base URL");
                    let edit = ui.add(egui::TextEdit::singleline(&mut provider.base_url).desired_width(300.0));
                    if edit.changed() {
                        changed = true;
                    }
                });
                ui.add_space(6.0);
            }

            // Model name
            let model_str = app.settings.post_process_models.entry(provider_id.clone()).or_default();
            ui.horizontal(|ui| {
                ui.label("Model Name");
                let edit = ui.add(egui::TextEdit::singleline(model_str).desired_width(200.0));
                if edit.changed() {
                    changed = true;
                }
            });
            ui.add_space(12.0);
        }

        ui.separator();
        ui.add_space(10.0);

        // Prompt templates CRUD
        ui.heading("Prompt Templates");
        ui.add_space(6.0);

        // Selected template selector
        let active_id = app.settings.post_process_selected_prompt_id.clone().unwrap_or_default();
        let active_name = app.settings.post_process_prompts.iter()
            .find(|p| p.id == active_id)
            .map(|p| p.name.as_str())
            .unwrap_or("None");

        ui.horizontal(|ui| {
            ui.label("Selected Template");
            egui::ComboBox::from_id_salt("prompt_combo")
                .selected_text(active_name)
                .show_ui(ui, |ui| {
                    for prompt in &app.settings.post_process_prompts {
                        let is_selected = Some(prompt.id.clone()) == app.settings.post_process_selected_prompt_id;
                        if ui.selectable_label(is_selected, &prompt.name).clicked() {
                            app.settings.post_process_selected_prompt_id = Some(prompt.id.clone());
                            changed = true;
                        }
                    }
                });
        });
        ui.add_space(8.0);

        // Template editor
        let active_id_opt = app.settings.post_process_selected_prompt_id.clone();
        if let Some(active_id) = active_id_opt {
            let active_idx_opt = app.settings.post_process_prompts.iter().position(|p| p.id == active_id);
            if let Some(idx) = active_idx_opt {
                let mut delete_clicked = false;
                let mut new_name = app.settings.post_process_prompts[idx].name.clone();
                let mut new_prompt_text = app.settings.post_process_prompts[idx].prompt.clone();
                let prompts_len = app.settings.post_process_prompts.len();

                egui::Frame::default()
                    .fill(egui::Color32::from_rgb(26, 26, 26))
                    .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(40, 40, 40)))
                    .corner_radius(egui::CornerRadius::same(6))
                    .inner_margin(12.0)
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label("Template Name");
                                let edit = ui.add(egui::TextEdit::singleline(&mut new_name).desired_width(200.0));
                                if edit.changed() {
                                    changed = true;
                                }

                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if prompts_len > 1 && ui.button("🗑 Delete").clicked() {
                                        delete_clicked = true;
                                    }
                                });
                            });
                            ui.add_space(8.0);

                            ui.label("Prompt Text");
                            let edit = ui.add(egui::TextEdit::multiline(&mut new_prompt_text)
                                .desired_width(ui.available_width())
                                .desired_rows(4));
                            if edit.changed() {
                                changed = true;
                            }
                        });
                    });

                // Apply changes after Frame borrow has ended
                if delete_clicked {
                    app.settings.post_process_prompts.retain(|p| p.id != active_id);
                    app.settings.post_process_selected_prompt_id = app.settings.post_process_prompts.first().map(|p| p.id.clone());
                    changed = true;
                } else {
                    let prompt = &mut app.settings.post_process_prompts[idx];
                    if prompt.name != new_name {
                        prompt.name = new_name;
                        changed = true;
                    }
                    if prompt.prompt != new_prompt_text {
                        prompt.prompt = new_prompt_text;
                        changed = true;
                    }
                }
            }
        }
        ui.add_space(8.0);

        if ui.button("✚ Add New Template").clicked() {
            let new_id = format!("prompt_{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis());
            let new_prompt = handy_core::settings::LLMPrompt {
                id: new_id.clone(),
                name: "New Prompt Template".to_string(),
                prompt: "Refine the following transcription to be grammatically correct, remove filler words, and preserve the original meaning:\n\n{text}".to_string(),
            };
            app.settings.post_process_prompts.push(new_prompt);
            app.settings.post_process_selected_prompt_id = Some(new_id);
            changed = true;
        }
    }

    if changed {
        let _ = crate::settings_store::save_settings(&app.settings);
    }
}
