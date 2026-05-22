use rust_i18n::t;
use crate::app::HandyApp;
use crate::ui::widgets::row_toggle;

pub fn render(ui: &mut egui::Ui, app: &mut HandyApp) {
    ui.heading(t!("settings.advanced.title", fallback = "Advanced"));
    ui.add_space(10.0);

    let mut changed = false;

    // ── Acceleration Settings ──────────────────────────────────────
    ui.collapsing("Hardware Acceleration", |ui| {
        // Whisper Accelerator
        ui.horizontal(|ui| {
            ui.label(t!("settings.advanced.acceleration.whisper.title", fallback = "Whisper Acceleration"));
            egui::ComboBox::from_id_salt("whisper_acc_combo")
                .selected_text(match app.settings.whisper_accelerator {
                    handy_core::settings::WhisperAcceleratorSetting::Auto => "Auto",
                    handy_core::settings::WhisperAcceleratorSetting::Cpu => "CPU",
                    handy_core::settings::WhisperAcceleratorSetting::Gpu => "GPU",
                })
                .show_ui(ui, |ui| {
                    if ui.selectable_value(&mut app.settings.whisper_accelerator, handy_core::settings::WhisperAcceleratorSetting::Auto, "Auto").changed() {
                        changed = true;
                    }
                    if ui.selectable_value(&mut app.settings.whisper_accelerator, handy_core::settings::WhisperAcceleratorSetting::Cpu, "CPU").changed() {
                        changed = true;
                    }
                    if ui.selectable_value(&mut app.settings.whisper_accelerator, handy_core::settings::WhisperAcceleratorSetting::Gpu, "GPU").changed() {
                        changed = true;
                    }
                });
        });
        ui.add_space(4.0);

        // ONNX Accelerator
        ui.horizontal(|ui| {
            ui.label(t!("settings.advanced.acceleration.ort.title", fallback = "ONNX Acceleration"));
            egui::ComboBox::from_id_salt("onnx_acc_combo")
                .selected_text(match app.settings.ort_accelerator {
                    handy_core::settings::OrtAcceleratorSetting::Auto => "Auto",
                    handy_core::settings::OrtAcceleratorSetting::Cpu => "CPU",
                    handy_core::settings::OrtAcceleratorSetting::Cuda => "CUDA (NVIDIA)",
                    handy_core::settings::OrtAcceleratorSetting::DirectMl => "DirectML (Windows)",
                    handy_core::settings::OrtAcceleratorSetting::Rocm => "ROCm (AMD)",
                })
                .show_ui(ui, |ui| {
                    if ui.selectable_value(&mut app.settings.ort_accelerator, handy_core::settings::OrtAcceleratorSetting::Auto, "Auto").changed() {
                        changed = true;
                    }
                    if ui.selectable_value(&mut app.settings.ort_accelerator, handy_core::settings::OrtAcceleratorSetting::Cpu, "CPU").changed() {
                        changed = true;
                    }
                    if ui.selectable_value(&mut app.settings.ort_accelerator, handy_core::settings::OrtAcceleratorSetting::Cuda, "CUDA (NVIDIA)").changed() {
                        changed = true;
                    }
                    if ui.selectable_value(&mut app.settings.ort_accelerator, handy_core::settings::OrtAcceleratorSetting::DirectMl, "DirectML (Windows)").changed() {
                        changed = true;
                    }
                    if ui.selectable_value(&mut app.settings.ort_accelerator, handy_core::settings::OrtAcceleratorSetting::Rocm, "ROCm (AMD)").changed() {
                        changed = true;
                    }
                });
        });
        ui.add_space(4.0);

        // GPU Device selection
        ui.horizontal(|ui| {
            ui.label(t!("settings.advanced.acceleration.gpuDevice.title", fallback = "GPU Device"));
            let text = if app.settings.whisper_gpu_device == -1 {
                t!("settings.advanced.acceleration.gpuDevice.auto", fallback = "Auto").to_string()
            } else {
                app.settings.whisper_gpu_device.to_string()
            };
            
            egui::ComboBox::from_id_salt("gpu_device_combo")
                .selected_text(text)
                .show_ui(ui, |ui| {
                    if ui.selectable_value(&mut app.settings.whisper_gpu_device, -1, t!("settings.advanced.acceleration.gpuDevice.auto", fallback = "Auto")).changed() {
                        changed = true;
                    }
                    for i in 0..8 {
                        if ui.selectable_value(&mut app.settings.whisper_gpu_device, i, i.to_string()).changed() {
                            changed = true;
                        }
                    }
                });
        });
    });
    ui.add_space(10.0);

    // ── Output & Clipboard ──────────────────────────────────────────
    ui.collapsing("Output & Insertion", |ui| {
        // Paste Method
        ui.horizontal(|ui| {
            ui.label(t!("settings.advanced.pasteMethod.title", fallback = "Paste Method"));
            egui::ComboBox::from_id_salt("paste_method_combo")
                .selected_text(match app.settings.paste_method {
                    handy_core::settings::PasteMethod::CtrlV => "Clipboard (Ctrl+V)",
                    handy_core::settings::PasteMethod::Direct => "Direct typing simulation",
                    handy_core::settings::PasteMethod::None => "None (History only)",
                    handy_core::settings::PasteMethod::ShiftInsert => "Clipboard (Shift+Insert)",
                    handy_core::settings::PasteMethod::CtrlShiftV => "Clipboard (Ctrl+Shift+V)",
                    handy_core::settings::PasteMethod::ExternalScript => "External Script",
                })
                .show_ui(ui, |ui| {
                    if ui.selectable_value(&mut app.settings.paste_method, handy_core::settings::PasteMethod::CtrlV, "Clipboard (Ctrl+V)").changed() {
                        changed = true;
                    }
                    if ui.selectable_value(&mut app.settings.paste_method, handy_core::settings::PasteMethod::Direct, "Direct typing simulation").changed() {
                        changed = true;
                    }
                    if ui.selectable_value(&mut app.settings.paste_method, handy_core::settings::PasteMethod::None, "None (History only)").changed() {
                        changed = true;
                    }
                    if ui.selectable_value(&mut app.settings.paste_method, handy_core::settings::PasteMethod::ShiftInsert, "Clipboard (Shift+Insert)").changed() {
                        changed = true;
                    }
                    if ui.selectable_value(&mut app.settings.paste_method, handy_core::settings::PasteMethod::CtrlShiftV, "Clipboard (Ctrl+Shift+V)").changed() {
                        changed = true;
                    }
                    if ui.selectable_value(&mut app.settings.paste_method, handy_core::settings::PasteMethod::ExternalScript, "External Script").changed() {
                        changed = true;
                    }
                });
        });
        ui.add_space(4.0);

        // Clipboard Handling
        ui.horizontal(|ui| {
            ui.label(t!("settings.advanced.clipboardHandling.title", fallback = "Clipboard Handling"));
            egui::ComboBox::from_id_salt("clipboard_handling_combo")
                .selected_text(match app.settings.clipboard_handling {
                    handy_core::settings::ClipboardHandling::DontModify => t!("settings.advanced.clipboardHandling.options.dontModify", fallback = "Preserve original clipboard"),
                    handy_core::settings::ClipboardHandling::CopyToClipboard => t!("settings.advanced.clipboardHandling.options.copyToClipboard", fallback = "Leave transcription in clipboard"),
                })
                .show_ui(ui, |ui| {
                    if ui.selectable_value(&mut app.settings.clipboard_handling, handy_core::settings::ClipboardHandling::DontModify, t!("settings.advanced.clipboardHandling.options.dontModify", fallback = "Preserve original clipboard")).changed() {
                        changed = true;
                    }
                    if ui.selectable_value(&mut app.settings.clipboard_handling, handy_core::settings::ClipboardHandling::CopyToClipboard, t!("settings.advanced.clipboardHandling.options.copyToClipboard", fallback = "Leave transcription in clipboard")).changed() {
                        changed = true;
                    }
                });
        });
        ui.add_space(8.0);

        // Auto Submit checkbox + dropdown
        if row_toggle(
            ui,
            t!("settings.advanced.autoSubmit.title", fallback = "Auto Submit"),
            t!("settings.advanced.autoSubmit.description", fallback = "Automatically press enter after inserting text"),
            &mut app.settings.auto_submit,
        ) {
            changed = true;
        }

        if app.settings.auto_submit {
            ui.horizontal(|ui| {
                ui.label("Submit Key");
                egui::ComboBox::from_id_salt("auto_submit_key_combo")
                    .selected_text(match app.settings.auto_submit_key {
                        handy_core::settings::AutoSubmitKey::Enter => "Enter",
                        handy_core::settings::AutoSubmitKey::CtrlEnter => "Ctrl+Enter",
                        handy_core::settings::AutoSubmitKey::CmdEnter => "Cmd+Enter",
                    })
                    .show_ui(ui, |ui| {
                        if ui.selectable_value(&mut app.settings.auto_submit_key, handy_core::settings::AutoSubmitKey::Enter, "Enter").changed() {
                            changed = true;
                        }
                        if ui.selectable_value(&mut app.settings.auto_submit_key, handy_core::settings::AutoSubmitKey::CtrlEnter, "Ctrl+Enter").changed() {
                            changed = true;
                        }
                        if ui.selectable_value(&mut app.settings.auto_submit_key, handy_core::settings::AutoSubmitKey::CmdEnter, "Cmd+Enter").changed() {
                            changed = true;
                        }
                    });
            });
            ui.add_space(6.0);
        }

        // Paste delay
        ui.horizontal(|ui| {
            ui.label(t!("settings.debug.pasteDelay.title", fallback = "Paste Delay (ms)"));
            let slider = ui.add(egui::Slider::new(&mut app.settings.paste_delay_ms, 0..=1000));
            if slider.changed() {
                changed = true;
            }
        });
    });
    ui.add_space(10.0);

    // ── Translation & Parameters ────────────────────────────────────
    ui.collapsing("Transcription Parameters", |ui| {
        // Translate to English
        if row_toggle(
            ui,
            t!("settings.advanced.translateToEnglish.label", fallback = "Translate to English"),
            t!("settings.advanced.translateToEnglish.description", fallback = "Translate non-English audio directly into English text"),
            &mut app.settings.translate_to_english,
        ) {
            changed = true;
        }

        ui.separator();
        ui.add_space(4.0);

        // Word Correction Threshold
        ui.horizontal(|ui| {
            ui.label("Word Correction Threshold");
            let slider = ui.add(egui::Slider::new(&mut app.settings.word_correction_threshold, 0.0..=1.0));
            if slider.changed() {
                changed = true;
            }
        });
        ui.add_space(4.0);

        // Extra recording buffer
        ui.horizontal(|ui| {
            ui.label(t!("settings.debug.recordingBuffer.title", fallback = "Extra Recording Buffer (ms)"));
            let slider = ui.add(egui::Slider::new(&mut app.settings.extra_recording_buffer_ms, 0..=2000));
            if slider.changed() {
                changed = true;
            }
        });
        ui.add_space(4.0);

        // Model Auto Unload Timeout
        ui.horizontal(|ui| {
            ui.label(t!("settings.advanced.modelUnload.title", fallback = "Unload Model Timeout"));
            egui::ComboBox::from_id_salt("model_unload_combo")
                .selected_text(match app.settings.model_unload_timeout {
                    handy_core::settings::ModelUnloadTimeout::Never => "Never",
                    handy_core::settings::ModelUnloadTimeout::Immediately => "Immediately",
                    handy_core::settings::ModelUnloadTimeout::Min2 => "After 2 minutes",
                    handy_core::settings::ModelUnloadTimeout::Min5 => "After 5 minutes",
                    handy_core::settings::ModelUnloadTimeout::Min10 => "After 10 minutes",
                    handy_core::settings::ModelUnloadTimeout::Min15 => "After 15 minutes",
                    handy_core::settings::ModelUnloadTimeout::Hour1 => "After 1 hour",
                    handy_core::settings::ModelUnloadTimeout::Sec15 => "After 15 seconds (Debug)",
                })
                .show_ui(ui, |ui| {
                    if ui.selectable_value(&mut app.settings.model_unload_timeout, handy_core::settings::ModelUnloadTimeout::Never, "Never").changed() {
                        changed = true;
                    }
                    if ui.selectable_value(&mut app.settings.model_unload_timeout, handy_core::settings::ModelUnloadTimeout::Immediately, "Immediately").changed() {
                        changed = true;
                    }
                    if ui.selectable_value(&mut app.settings.model_unload_timeout, handy_core::settings::ModelUnloadTimeout::Min2, "After 2 minutes").changed() {
                        changed = true;
                    }
                    if ui.selectable_value(&mut app.settings.model_unload_timeout, handy_core::settings::ModelUnloadTimeout::Min5, "After 5 minutes").changed() {
                        changed = true;
                    }
                    if ui.selectable_value(&mut app.settings.model_unload_timeout, handy_core::settings::ModelUnloadTimeout::Min10, "After 10 minutes").changed() {
                        changed = true;
                    }
                    if ui.selectable_value(&mut app.settings.model_unload_timeout, handy_core::settings::ModelUnloadTimeout::Min15, "After 15 minutes").changed() {
                        changed = true;
                    }
                    if ui.selectable_value(&mut app.settings.model_unload_timeout, handy_core::settings::ModelUnloadTimeout::Hour1, "After 1 hour").changed() {
                        changed = true;
                    }
                    if ui.selectable_value(&mut app.settings.model_unload_timeout, handy_core::settings::ModelUnloadTimeout::Sec15, "After 15 seconds (Debug)").changed() {
                        changed = true;
                    }
                });
        });
    });
    ui.add_space(10.0);

    // ── Custom Words ────────────────────────────────────────────────
    ui.heading(t!("settings.advanced.customWords.title", fallback = "Custom Words"));
    ui.label(t!("settings.advanced.customWords.description", fallback = "Add words that are often misheard during transcription to improve accuracy."));
    ui.add_space(6.0);

    let mut word_input = ui.data(|d| d.get_temp::<String>(egui::Id::new("custom_word_input_id"))).unwrap_or_default();
    ui.horizontal(|ui| {
        let edit = ui.add(egui::TextEdit::singleline(&mut word_input).hint_text(t!("settings.advanced.customWords.placeholder", fallback = "Add a word...")));
        if edit.changed() {
            ui.data_mut(|d| d.insert_temp(egui::Id::new("custom_word_input_id"), word_input.clone()));
        }

        if ui.button(t!("settings.advanced.customWords.add", fallback = "Add")).clicked() && !word_input.trim().is_empty() {
            let trimmed = word_input.trim().to_string();
            if !app.settings.custom_words.contains(&trimmed) {
                app.settings.custom_words.push(trimmed);
                changed = true;
            }
            word_input.clear();
            ui.data_mut(|d| d.insert_temp(egui::Id::new("custom_word_input_id"), String::new()));
        }
    });
    ui.add_space(4.0);

    // Render word chips/tags
    ui.horizontal_wrapped(|ui| {
        let mut to_remove = None;
        for (i, word) in app.settings.custom_words.iter().enumerate() {
            egui::Frame::default()
                .fill(egui::Color32::from_rgb(45, 85, 160))
                .corner_radius(egui::CornerRadius::same(4))
                .inner_margin(egui::Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(word).color(egui::Color32::WHITE));
                        if ui.button("x").clicked() {
                            to_remove = Some(i);
                        }
                    });
                });
        }
        if let Some(i) = to_remove {
            app.settings.custom_words.remove(i);
            changed = true;
        }
    });
    ui.add_space(10.0);

    ui.separator();
    ui.add_space(10.0);

    // ── Application Debug & Logs ────────────────────────────────────
    ui.heading("Debugging & Directory Utilities");
    ui.add_space(6.0);

    // Debug Mode
    if row_toggle(
        ui,
        t!("settings.advanced.experimentalToggle.label", fallback = "Debug Mode"),
        t!("settings.advanced.experimentalToggle.description", fallback = "Enable verbose logs and additional testing utilities"),
        &mut app.settings.debug_mode,
    ) {
        changed = true;
    }
    ui.add_space(4.0);

    // Log Level
    ui.horizontal(|ui| {
        ui.label(t!("settings.debug.logLevel.title", fallback = "Log Level"));
        egui::ComboBox::from_id_salt("log_level_combo")
            .selected_text(match app.settings.log_level {
                handy_core::settings::LogLevel::Trace => "Trace",
                handy_core::settings::LogLevel::Debug => "Debug",
                handy_core::settings::LogLevel::Info => "Info",
                handy_core::settings::LogLevel::Warn => "Warn",
                handy_core::settings::LogLevel::Error => "Error",
            })
            .show_ui(ui, |ui| {
                if ui.selectable_value(&mut app.settings.log_level, handy_core::settings::LogLevel::Trace, "Trace").changed() {
                    changed = true;
                }
                if ui.selectable_value(&mut app.settings.log_level, handy_core::settings::LogLevel::Debug, "Debug").changed() {
                    changed = true;
                }
                if ui.selectable_value(&mut app.settings.log_level, handy_core::settings::LogLevel::Info, "Info").changed() {
                    changed = true;
                }
                if ui.selectable_value(&mut app.settings.log_level, handy_core::settings::LogLevel::Warn, "Warn").changed() {
                    changed = true;
                }
                if ui.selectable_value(&mut app.settings.log_level, handy_core::settings::LogLevel::Error, "Error").changed() {
                    changed = true;
                }
            });
    });
    ui.add_space(10.0);

    // Folder open buttons
    ui.horizontal(|ui| {
        if ui.button("📂 Open Logs Folder").clicked() {
            let logs_dir = crate::logging::get_logs_dir();
            let _ = open::that(logs_dir);
        }

        if ui.button("📂 Open App Data Folder").clicked() {
            if let Some(dir) = crate::settings_store::get_settings_path().parent() {
                let _ = open::that(dir);
            }
        }
    });

    if changed {
        let _ = crate::settings_store::save_settings(&app.settings);
    }
}
