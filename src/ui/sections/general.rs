use rust_i18n::t;
use crate::app::HandyApp;
use crate::ui::widgets::row_toggle;

pub fn render(ui: &mut egui::Ui, app: &mut HandyApp) {
    ui.heading(t!("settings.general.title", fallback = "General"));
    ui.add_space(10.0);

    let mut changed = false;

    // Push to Talk
    if row_toggle(
        ui,
        t!("settings.general.pushToTalk.label", fallback = "Push To Talk"),
        t!("settings.general.pushToTalk.description", fallback = "Hold to record, release to stop"),
        &mut app.settings.push_to_talk,
    ) {
        changed = true;
    }

    ui.separator();
    ui.add_space(6.0);

    // Audio Feedback
    if row_toggle(
        ui,
        t!("settings.sound.audioFeedback.label", fallback = "Audio Feedback"),
        t!("settings.sound.audioFeedback.description", fallback = "Play sound when recording starts and stops"),
        &mut app.settings.audio_feedback,
    ) {
        changed = true;
    }

    if app.settings.audio_feedback {
        ui.horizontal(|ui| {
            ui.label(t!("settings.sound.volume.title", fallback = "Feedback Volume"));
            let slider = ui.add(egui::Slider::new(&mut app.settings.audio_feedback_volume, 0.0..=1.0).text(""));
            if slider.changed() {
                changed = true;
            }
        });
        ui.add_space(4.0);

        ui.horizontal(|ui| {
            ui.label(t!("settings.debug.soundTheme.description", fallback = "Sound Theme"));
            egui::ComboBox::from_id_salt("sound_theme_combo")
                .selected_text(match app.settings.sound_theme {
                    handy_core::settings::SoundTheme::Marimba => "Marimba",
                    handy_core::settings::SoundTheme::Pop => "Pop",
                    handy_core::settings::SoundTheme::Custom => "Custom",
                })
                .show_ui(ui, |ui| {
                    if ui.selectable_value(&mut app.settings.sound_theme, handy_core::settings::SoundTheme::Marimba, "Marimba").changed() {
                        changed = true;
                    }
                    if ui.selectable_value(&mut app.settings.sound_theme, handy_core::settings::SoundTheme::Pop, "Pop").changed() {
                        changed = true;
                    }
                    if ui.selectable_value(&mut app.settings.sound_theme, handy_core::settings::SoundTheme::Custom, "Custom").changed() {
                        changed = true;
                    }
                });
        });
        ui.add_space(8.0);
    }

    ui.separator();
    ui.add_space(6.0);

    // App Language
    ui.horizontal(|ui| {
        ui.label(t!("appLanguage.title", fallback = "Application Language"));
        let langs = [
            ("en", "English"),
            ("de", "Deutsch"),
            ("es", "Español"),
            ("fr", "Français"),
            ("it", "Italiano"),
            ("ja", "日本語"),
            ("ko", "한국어"),
            ("pl", "Polski"),
            ("pt", "Português"),
            ("ru", "Русский"),
            ("tr", "Türkçe"),
            ("uk", "Українська"),
            ("vi", "Tiếng Việt"),
            ("zh", "简体中文"),
            ("zh-TW", "繁體中文"),
        ];
        let current_lang = app.settings.app_language.clone();
        let selected_label = langs.iter().find(|(code, _)| *code == current_lang).map(|(_, label)| *label).unwrap_or("English");
        egui::ComboBox::from_id_salt("app_language_combo")
            .selected_text(selected_label)
            .show_ui(ui, |ui| {
                for (code, label) in langs.iter() {
                    if ui.selectable_value(&mut app.settings.app_language, code.to_string(), *label).changed() {
                        changed = true;
                        // Re-initialize i18n
                        crate::i18n::init_i18n(&app.settings.app_language);
                    }
                }
            });
    });
    ui.add_space(6.0);

    // Speech Recognition Language
    ui.horizontal(|ui| {
        ui.label(t!("settings.general.language.title", fallback = "Speech Language"));
        let speech_langs = [
            ("auto", "Auto Detect"),
            ("en", "English"),
            ("zh", "Chinese"),
            ("es", "Spanish"),
            ("fr", "French"),
            ("de", "German"),
            ("ja", "Japanese"),
            ("ko", "Korean"),
            ("ru", "Russian"),
            ("it", "Italian"),
            ("pt", "Portuguese"),
        ];
        let current_speech = app.settings.selected_language.clone();
        let selected_label = speech_langs.iter().find(|(code, _)| *code == current_speech).map(|(_, label)| *label).unwrap_or("Auto Detect");
        egui::ComboBox::from_id_salt("speech_language_combo")
            .selected_text(selected_label)
            .show_ui(ui, |ui| {
                for (code, label) in speech_langs.iter() {
                    if ui.selectable_value(&mut app.settings.selected_language, code.to_string(), *label).changed() {
                        changed = true;
                    }
                }
            });
    });
    ui.add_space(10.0);

    ui.separator();
    ui.add_space(6.0);

    // Start Hidden
    if row_toggle(
        ui,
        t!("settings.advanced.startHidden.label", fallback = "Start Hidden"),
        t!("settings.advanced.startHidden.description", fallback = "Launch to system tray without opening the window"),
        &mut app.settings.start_hidden,
    ) {
        changed = true;
    }

    ui.separator();
    ui.add_space(6.0);

    // Autostart
    if row_toggle(
        ui,
        t!("settings.advanced.autostart.label", fallback = "Launch on Startup"),
        t!("settings.advanced.autostart.description", fallback = "Automatically start Handy when you log in to your computer"),
        &mut app.settings.autostart_enabled,
    ) {
        changed = true;
        crate::autostart::set_autostart(app.settings.autostart_enabled);
    }

    ui.separator();
    ui.add_space(6.0);

    // Show Tray Icon
    if row_toggle(
        ui,
        t!("settings.advanced.showTrayIcon.label", fallback = "Show Tray Icon"),
        t!("settings.advanced.showTrayIcon.description", fallback = "Display the Handy icon in the system tray"),
        &mut app.settings.show_tray_icon,
    ) {
        changed = true;
    }

    ui.separator();
    ui.add_space(6.0);

    // Update Checks
    if row_toggle(
        ui,
        t!("settings.general.updateChecks.label", fallback = "Check for Updates"),
        t!("settings.general.updateChecks.description", fallback = "Automatically check for application updates on startup"),
        &mut app.settings.update_checks_enabled,
    ) {
        changed = true;
    }

    ui.separator();
    ui.add_space(6.0);

    // Overlay Position
    ui.horizontal(|ui| {
        ui.label(t!("settings.advanced.overlay.title", fallback = "Overlay Position"));
        egui::ComboBox::from_id_salt("overlay_position_combo")
            .selected_text(match app.settings.overlay_position {
                handy_core::settings::OverlayPosition::None => t!("settings.advanced.overlay.options.none", fallback = "None"),
                handy_core::settings::OverlayPosition::Top => t!("settings.advanced.overlay.options.top", fallback = "Top"),
                handy_core::settings::OverlayPosition::Bottom => t!("settings.advanced.overlay.options.bottom", fallback = "Bottom"),
            })
            .show_ui(ui, |ui| {
                if ui.selectable_value(&mut app.settings.overlay_position, handy_core::settings::OverlayPosition::None, t!("settings.advanced.overlay.options.none", fallback = "None")).changed() {
                    changed = true;
                }
                if ui.selectable_value(&mut app.settings.overlay_position, handy_core::settings::OverlayPosition::Top, t!("settings.advanced.overlay.options.top", fallback = "Top")).changed() {
                    changed = true;
                }
                if ui.selectable_value(&mut app.settings.overlay_position, handy_core::settings::OverlayPosition::Bottom, t!("settings.advanced.overlay.options.bottom", fallback = "Bottom")).changed() {
                    changed = true;
                }
            });
    });
    ui.add_space(6.0);

    if changed {
        let _ = crate::settings_store::save_settings(&app.settings);
    }
}
