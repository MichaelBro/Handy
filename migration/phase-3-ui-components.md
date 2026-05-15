# Фаза 3 — UI компоненты

**Срок:** 7–8 недель  
**Цель:** реализовать все 7 разделов настроек + Sidebar + Footer на egui, полностью заменив React-компоненты.

**Зависит от:** Фаза 1 (инфраструктура), Фаза 2 (overlay)

---

## Структура приложения

```rust
// src-egui/src/app.rs
pub struct HandyApp {
    // Состояние
    settings:        AppSettings,
    settings_store:  SettingsStore,
    active_section:  Section,
    onboarding_step: OnboardingStep,

    // Менеджеры (shared с backend)
    model_manager:       Arc<ModelManager>,
    audio_manager:       Arc<AudioRecordingManager>,
    transcription_mgr:   Arc<TranscriptionManager>,
    history_manager:     Arc<HistoryManager>,
    shortcut_manager:    Arc<ShortcutManager>,

    // Overlay
    overlay:   RecordingOverlay,
    overlay_rx: Receiver<OverlayCommand>,

    // Tray
    tray: AppTray,

    // Канал событий от managers
    event_rx: Receiver<AppEvent>,

    // Async операции
    download_promise: Option<poll_promise::Promise<Result<(), String>>>,
    download_progress: f32,
    download_rx: Option<Receiver<f32>>,

    // UI state
    last_mic_levels: Option<Vec<f32>>,
    onboarding_selected_model: Option<String>,
    available_update: Option<self_update::update::Release>,
}

impl eframe::App for HandyApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.poll_events(frame);
        self.overlay.show(ctx);

        match self.onboarding_step {
            OnboardingStep::Done => self.render_main(ctx),
            _                   => self.render_onboarding(ctx),
        }
    }
}
```

---

## 3.1 Sidebar + основной layout

```rust
// src-egui/src/ui/sidebar.rs
#[derive(Clone, Copy, PartialEq)]
pub enum Section {
    General,
    Audio,
    Model,
    Shortcuts,
    History,
    PostProcess,
    Advanced,
}

impl Section {
    pub fn all() -> &'static [Section] {
        &[
            Section::General, Section::Audio, Section::Model,
            Section::Shortcuts, Section::History,
            Section::PostProcess, Section::Advanced,
        ]
    }

    pub fn label_key(self) -> &'static str {
        // Возвращаем i18n ключ, не хардкод
        match self {
            Section::General     => "sidebar.general",
            Section::Audio       => "sidebar.audio",
            Section::Model       => "sidebar.model",
            Section::Shortcuts   => "sidebar.shortcuts",
            Section::History     => "sidebar.history",
            Section::PostProcess => "sidebar.postProcess",
            Section::Advanced    => "sidebar.advanced",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Section::General     => "⚙",
            Section::Audio       => "🎙",
            Section::Model       => "🧠",
            Section::Shortcuts   => "⌨",
            Section::History     => "📋",
            Section::PostProcess => "✨",
            Section::Advanced    => "🔬",
        }
    }
}

// В HandyApp::render_main()
fn render_main(&mut self, ctx: &egui::Context) {
    // Sidebar слева
    egui::SidePanel::left("sidebar")
        .exact_width(160.0)
        .resizable(false)
        .show(ctx, |ui| {
            ui.add_space(8.0);
            for &section in Section::all() {
                let selected = self.active_section == section;
                let label = format!("{} {}", section.icon(), t!(section.label_key()));

                let btn = ui.add_sized(
                    [ui.available_width(), 32.0],
                    egui::SelectableLabel::new(selected, label),
                );
                if btn.clicked() {
                    self.active_section = section;
                }
            }
        });

    // Footer снизу
    egui::TopBottomPanel::bottom("footer")
        .exact_height(32.0)
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                ui.label(format!("Handy v{}", env!("CARGO_PKG_VERSION")));
            });
        });

    // Основной контент
    egui::CentralPanel::default().show(ctx, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            match self.active_section {
                Section::General     => self.render_general(ui),
                Section::Audio       => self.render_audio(ui),
                Section::Model       => self.render_model(ui),
                Section::Shortcuts   => self.render_shortcuts(ui),
                Section::History     => self.render_history(ui),
                Section::PostProcess => self.render_post_process(ui),
                Section::Advanced    => self.render_advanced(ui),
            }
        });
    });
}
```

---

## 3.2 Секция General

```rust
// src-egui/src/ui/sections/general.rs
fn render_general(&mut self, ui: &mut egui::Ui) {
    ui.heading(t!("general.title"));
    ui.separator();
    ui.add_space(8.0);

    // Push to Talk toggle
    row_toggle(ui, t!("general.pushToTalk"),
        t!("general.pushToTalkDesc"),
        &mut self.settings.push_to_talk,
        |v| { self.save_setting("push_to_talk", v); }
    );

    // Audio Feedback toggle
    row_toggle(ui, t!("general.audioFeedback"),
        t!("general.audioFeedbackDesc"),
        &mut self.settings.audio_feedback,
        |v| { self.save_setting("audio_feedback", v); }
    );

    // Volume slider (только если audio_feedback включён)
    if self.settings.audio_feedback {
        ui.indent("volume_indent", |ui| {
            ui.add(egui::Slider::new(
                &mut self.settings.audio_feedback_volume, 0.0..=1.0
            ).text(t!("general.volume")));
        });
    }

    // Language selector
    ui.separator();
    ui.label(t!("general.appLanguage"));
    egui::ComboBox::from_id_salt("language_combo")
        .selected_text(lang_name(&self.settings.app_language))
        .show_ui(ui, |ui| {
            for (code, name) in LANGUAGE_OPTIONS {
                let resp = ui.selectable_value(
                    &mut self.settings.app_language, code.to_string(), name
                );
                if resp.changed() {
                    rust_i18n::set_locale(code);
                    self.settings_store.save(&self.settings);
                }
            }
        });

    // Start hidden
    row_toggle(ui, t!("general.startHidden"),
        t!("general.startHiddenDesc"),
        &mut self.settings.start_hidden, |_| {}
    );

    // Autostart
    row_toggle(ui, t!("general.autostart"),
        t!("general.autostartDesc"),
        &mut self.settings.autostart_enabled,
        |v| { set_autostart(v); }
    );

    // Tray icon
    row_toggle(ui, t!("general.showTrayIcon"),
        t!("general.showTrayIconDesc"),
        &mut self.settings.show_tray_icon, |_| {}
    );

    // Update checks
    row_toggle(ui, t!("general.updateChecks"), "",
        &mut self.settings.update_checks_enabled, |_| {}
    );

    save_button(ui, || self.settings_store.save(&self.settings));
}
```

**Вспомогательные виджеты:**

> **Внимание (borrow checker):** `on_change` принимает `FnOnce(bool)`, но замыкание может захватить `&mut self`, который уже заимствован `ui`. Решение: `row_toggle` возвращает `bool` (изменилось ли), вызывающий код сам выполняет действие после.

```rust
fn row_toggle(
    ui: &mut egui::Ui,
    label: impl Into<egui::WidgetText>,
    description: &str,
    value: &mut bool,
    on_change: impl FnOnce(bool),
) {
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.vertical(|ui| {
                ui.label(label);
                if !description.is_empty() {
                    ui.small(description);
                }
            });
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.checkbox(value, "").changed() {
                on_change(*value);
            }
        });
    });
    ui.add_space(4.0);
}
```

**Задачи:**
- [ ] Push to Talk, Audio Feedback, Volume
- [ ] Language selector (все 10+ языков)
- [ ] Start Hidden, Autostart, Show Tray Icon, Update Checks
- [ ] Overlay Position (None / Top / Bottom)
- [ ] Sound Theme (Marimba / Pop / Custom)

---

## 3.3 Секция Audio

```rust
fn render_audio(&mut self, ui: &mut egui::Ui) {
    ui.heading(t!("audio.title"));
    ui.separator();

    // Выбор микрофона
    ui.label(t!("audio.microphone"));
    let mics = self.audio_manager.get_available_microphones();
    let selected_mic = self.settings.selected_microphone
        .clone()
        .unwrap_or_else(|| t!("audio.defaultDevice").to_string());

    egui::ComboBox::from_id_salt("mic_combo")
        .selected_text(&selected_mic)
        .show_ui(ui, |ui| {
            for mic in &mics {
                let resp = ui.selectable_label(
                    self.settings.selected_microphone.as_deref() == Some(&mic.name),
                    &mic.name,
                );
                if resp.clicked() {
                    self.settings.selected_microphone = Some(mic.name.clone());
                    self.settings_store.save(&self.settings);
                }
            }
        });

    // Уровень микрофона (live waveform)
    if let Some(levels) = &self.last_mic_levels {
        render_mini_waveform(ui, levels);
    }

    // Выбор выходного устройства
    ui.separator();
    ui.label(t!("audio.outputDevice"));
    // ... аналогично

    // Always on microphone
    row_toggle(ui, t!("audio.alwaysOnMic"), "", &mut self.settings.always_on_microphone, |_| {});

    // Mute while recording
    row_toggle(ui, t!("audio.muteWhileRecording"), "", &mut self.settings.mute_while_recording, |_| {});

    // Кнопка проверки звука
    if ui.button(t!("audio.playTestSound")).clicked() {
        self.audio_manager.play_test_sound();
    }
}
```

**Задачи:**
- [ ] Список микрофонов (live обновление)
- [ ] Live waveform уровня микрофона
- [ ] Список выходных устройств
- [ ] Always on Microphone, Mute While Recording
- [ ] Play Test Sound кнопка
- [ ] Windows: кнопка открытия системных настроек микрофона

---

## 3.4 Секция Model

```rust
fn render_model(&mut self, ui: &mut egui::Ui) {
    ui.heading(t!("model.title"));
    ui.separator();

    let models = self.model_manager.get_available_models();

    for model in &models {
        ui.group(|ui| {
            ui.horizontal(|ui| {
                // Название и описание
                ui.vertical(|ui| {
                    ui.strong(&model.name);
                    ui.small(format!("{:.1} GB — {}", model.size_gb, model.description));
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if model.is_downloaded {
                        // Выбрать / Удалить
                        if self.settings.selected_model == model.id {
                            ui.colored_label(egui::Color32::GREEN, "✓ Active");
                        } else {
                            if ui.button(t!("model.select")).clicked() {
                                self.select_model(&model.id);
                            }
                        }
                        if ui.button("🗑").clicked() {
                            self.delete_model(&model.id);
                        }
                    } else {
                        // Скачать / Прогресс
                        if self.is_downloading(&model.id) {
                            ui.add(egui::ProgressBar::new(self.download_progress)
                                .text(format!("{:.0}%", self.download_progress * 100.0)));
                            if ui.small_button(t!("model.cancel")).clicked() {
                                self.cancel_download();
                            }
                        } else {
                            if ui.button(t!("model.download")).clicked() {
                                self.start_download(&model.id);
                            }
                        }
                    }
                });
            });
        });
        ui.add_space(4.0);
    }

    // Unload model
    if self.transcription_mgr.is_model_loaded() {
        if ui.button(t!("model.unload")).clicked() {
            let _ = self.transcription_mgr.unload_model();
        }
    }

    // Model Unload Timeout
    ui.separator();
    ui.label(t!("model.unloadTimeout"));
    egui::ComboBox::from_id_salt("unload_timeout")
        .selected_text(self.settings.model_unload_timeout.label())
        .show_ui(ui, |ui| {
            for variant in ModelUnloadTimeout::all() {
                ui.selectable_value(
                    &mut self.settings.model_unload_timeout,
                    variant,
                    variant.label(),
                );
            }
        });
}
```

**Async загрузка:**

```rust
fn start_download(&mut self, model_id: &str) {
    let mgr = self.model_manager.clone();
    let id  = model_id.to_string();
    let (progress_tx, progress_rx) = std::sync::mpsc::channel();
    self.download_rx    = Some(progress_rx);
    self.download_promise = Some(poll_promise::Promise::spawn_thread(
        "model_download",
        move || mgr.download_model(&id, move |p| { let _ = progress_tx.send(p); })
    ));
}

// В poll_events():
if let Some(rx) = &self.download_rx {
    while let Ok(p) = rx.try_recv() {
        self.download_progress = p;
    }
}
```

**Задачи:**
- [ ] Карточки моделей (Tiny, Small, Medium, Large, Turbo)
- [ ] Прогресс загрузки с отменой
- [ ] Выбор/активация модели
- [ ] Удаление модели с подтверждением
- [ ] Unload Model / Unload Timeout selector

---

## 3.5 Секция Shortcuts

Требует кастомный виджет `ShortcutRecorder`.

```rust
// src-egui/src/ui/widgets/shortcut_recorder.rs
pub struct ShortcutRecorder {
    pub binding:   String,
    pub recording: bool,
    id:            egui::Id,
}

impl ShortcutRecorder {
    pub fn new(id: impl std::hash::Hash, binding: String) -> Self {
        Self { binding, recording: false, id: egui::Id::new(id) }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) -> bool {
        let label = if self.recording { "Press keys..." } else { &self.binding };
        let btn   = ui.button(label);

        if btn.clicked() {
            self.recording = true;
        }

        if self.recording {
            // Захват нажатий
            let changed = ui.input(|i| {
                // Ждём пока не будет нажата не-модификаторная клавиша
                for event in &i.events {
                    if let egui::Event::Key { key, pressed: true, modifiers, .. } = event {
                        self.binding = format_shortcut(*modifiers, *key);
                        self.recording = false;
                        return true;
                    }
                }
                false
            });

            if changed { return true; }

            // Отмена по Escape
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.recording = false;
            }
        }

        false
    }
}

fn format_shortcut(m: egui::Modifiers, key: egui::Key) -> String {
    let mut parts = vec![];
    if m.ctrl  { parts.push("Ctrl");  }
    if m.alt   { parts.push("Alt");   }
    if m.shift { parts.push("Shift"); }
    if m.mac_cmd || m.command { parts.push("Cmd"); }
    parts.push(key.name());
    parts.join("+")
}
```

```rust
fn render_shortcuts(&mut self, ui: &mut egui::Ui) {
    ui.heading(t!("shortcuts.title"));
    ui.separator();

    for (id, binding) in self.settings.bindings.iter_mut() {
        ui.horizontal(|ui| {
            ui.label(&binding.name);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut recorder = ShortcutRecorder::new(id, binding.current_binding.clone());
                if recorder.show(ui) {
                    binding.current_binding = recorder.binding;
                    self.settings_store.save(&self.settings);
                    // Перерегистрировать хоткей через shortcut manager
                }
            });
        });
        ui.add_space(4.0);
    }

    // Push to Talk toggle (входит в shortcuts)
    ui.separator();
    row_toggle(ui, t!("shortcuts.pushToTalk"), "", &mut self.settings.push_to_talk, |_| {});
}
```

**Задачи:**
- [ ] `ShortcutRecorder` виджет
- [ ] Биндинги: Transcribe, Transcribe with Post-Process, Cancel
- [ ] Suspend/Resume биндингов
- [ ] Push to Talk mode

---

## 3.6 Секция History

```rust
fn render_history(&mut self, ui: &mut egui::Ui) {
    ui.heading(t!("history.title"));
    ui.separator();

    let entries = self.history_manager.get_history_entries();

    if entries.is_empty() {
        ui.centered_and_justified(|ui| {
            ui.label(t!("history.empty"));
        });
        return;
    }

    // Таблица с историей
    egui_extras::TableBuilder::new(ui)
        .striped(true)
        .column(egui_extras::Column::remainder())   // текст
        .column(egui_extras::Column::exact(80.0))  // время
        .column(egui_extras::Column::exact(100.0)) // действия
        .header(24.0, |mut h| {
            h.col(|ui| { ui.strong(t!("history.text")); });
            h.col(|ui| { ui.strong(t!("history.time")); });
            h.col(|ui| { ui.strong(t!("history.actions")); });
        })
        .body(|mut body| {
            for entry in &entries {
                body.row(48.0, |mut row| {
                    row.col(|ui| {
                        ui.add(egui::Label::new(&entry.transcription).wrap(true));
                    });
                    row.col(|ui| {
                        ui.label(format_time(entry.timestamp));
                    });
                    row.col(|ui| {
                        if ui.small_button("📋").clicked() {
                            // ВНИМАНИЕ: ctx.copy_text() не существует.
                            // Использовать arboard:
                            if let Ok(mut cb) = arboard::Clipboard::new() {
                                let _ = cb.set_text(entry.transcription.clone());
                            }
                        }
                        if ui.small_button("🗑").clicked() {
                            self.history_manager.delete_entry(entry.id);
                        }
                    });
                });
            }
        });

    // Настройки лимита
    ui.separator();
    ui.horizontal(|ui| {
        ui.label(t!("history.limit"));
        ui.add(egui::DragValue::new(&mut self.settings.history_limit).range(1..=100));
    });
}
```

**Задачи:**
- [ ] Таблица транскрипций (`egui_extras::TableBuilder`)
- [ ] Copy, Delete, Toggle Saved для каждой записи
- [ ] Retry транскрипции
- [ ] Воспроизведение аудио (через `rodio`)
- [ ] Limit и Retention Period настройки

---

## 3.7 Секция Post-Process

```rust
fn render_post_process(&mut self, ui: &mut egui::Ui) {
    ui.heading(t!("postProcess.title"));
    ui.separator();

    // Включить/выключить
    row_toggle(ui, t!("postProcess.enable"), "",
        &mut self.settings.post_process_enabled, |_| {});

    if !self.settings.post_process_enabled {
        return;
    }

    // Выбор провайдера
    ui.label(t!("postProcess.provider"));
    let providers = &self.settings.post_process_providers;
    let current = providers.iter()
        .find(|p| p.id == self.settings.post_process_provider_id)
        .map(|p| p.label.as_str())
        .unwrap_or("Unknown");

    egui::ComboBox::from_id_salt("provider_combo")
        .selected_text(current)
        .show_ui(ui, |ui| {
            for provider in providers {
                ui.selectable_value(
                    &mut self.settings.post_process_provider_id,
                    provider.id.clone(),
                    &provider.label,
                );
            }
        });

    // API Key
    let api_key = self.settings.post_process_api_keys
        .entry(self.settings.post_process_provider_id.clone())
        .or_default();

    ui.horizontal(|ui| {
        ui.label(t!("postProcess.apiKey"));
        ui.add(egui::TextEdit::singleline(api_key).password(true));
    });

    // Список промптов
    ui.separator();
    ui.label(t!("postProcess.prompts"));
    for (i, prompt) in self.settings.post_process_prompts.iter_mut().enumerate() {
        ui.group(|ui| {
            ui.text_edit_singleline(&mut prompt.name);
            ui.text_edit_multiline(&mut prompt.prompt);
        });
    }

    if ui.button(t!("postProcess.addPrompt")).clicked() {
        self.settings.post_process_prompts.push(LLMPrompt::default());
    }
}
```

**Задачи:**
- [ ] Enable/Disable toggle
- [ ] Provider selector (OpenAI, Groq, Anthropic, OpenRouter, Custom, Apple Intelligence)
- [ ] API Key input (masked)
- [ ] Base URL editor (для Custom)
- [ ] Model selector (загрузка из API)
- [ ] Prompt list (Add / Edit / Delete / Select active)

---

## 3.8 Секция Advanced

```rust
fn render_advanced(&mut self, ui: &mut egui::Ui) {
    ui.heading(t!("advanced.title"));
    ui.separator();

    // Accelerator selector
    ui.label(t!("advanced.whisperAccelerator"));
    egui::ComboBox::from_id_salt("accelerator")
        .selected_text(self.settings.whisper_accelerator.label())
        .show_ui(ui, |ui| {
            for acc in WhisperAcceleratorSetting::all() {
                ui.selectable_value(&mut self.settings.whisper_accelerator, acc, acc.label());
            }
        });

    // ORT Accelerator
    ui.label(t!("advanced.ortAccelerator"));
    egui::ComboBox::from_id_salt("ort_accelerator")
        .selected_text(self.settings.ort_accelerator.label())
        .show_ui(ui, |ui| { /* ... */ });

    // Paste method
    ui.label(t!("advanced.pasteMethod"));
    egui::ComboBox::from_id_salt("paste_method")
        .selected_text(self.settings.paste_method.label())
        .show_ui(ui, |ui| { /* ... */ });

    // Paste delay
    ui.horizontal(|ui| {
        ui.label(t!("advanced.pasteDelay"));
        ui.add(egui::DragValue::new(&mut self.settings.paste_delay_ms)
            .suffix(" ms").range(0..=5000));
    });

    // Word correction threshold
    ui.horizontal(|ui| {
        ui.label(t!("advanced.wordCorrection"));
        ui.add(egui::Slider::new(
            &mut self.settings.word_correction_threshold, 0.0..=1.0
        ));
    });

    // Debug mode (Ctrl+Shift+D)
    row_toggle(ui, t!("advanced.debugMode"), "", &mut self.settings.debug_mode, |_| {});

    // Log level
    // Открыть папку логов
    if ui.button(t!("advanced.openLogs")).clicked() {
        let _ = open::that(log_dir_path());
    }

    // Custom words
    ui.separator();
    ui.label(t!("advanced.customWords"));
    let words = self.settings.custom_words.join(", ");
    let mut words_edit = words.clone();
    if ui.text_edit_multiline(&mut words_edit).changed() {
        self.settings.custom_words = words_edit
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
    }
}
```

**Задачи:**
- [ ] Whisper Accelerator (Auto / CPU / GPU)
- [ ] ORT Accelerator (Auto / CPU / CUDA / DirectML / ROCm)
- [ ] GPU Device selector
- [ ] Paste Method + Delay
- [ ] Clipboard Handling
- [ ] Auto Submit + Key
- [ ] Word Correction Threshold
- [ ] Extra Recording Buffer
- [ ] Debug Mode toggle
- [ ] Log Level selector
- [ ] Open Logs / Open App Data Dir
- [ ] Custom Words editor
- [ ] Custom Filler Words

---

## Определение готовности (DoD)

- [ ] Все 7 секций отображают корректные данные из `AppSettings`
- [ ] Изменения сохраняются в JSON сразу при изменении
- [ ] `ShortcutRecorder` корректно захватывает комбинации клавиш
- [ ] Model download с прогрессом работает в background потоке
- [ ] History таблица поддерживает scroll с большим числом записей
- [ ] Post-process: смена провайдера обновляет список моделей
- [ ] Все строки отображаются через `t!()` макрос (нет хардкода)
- [ ] HiDPI: UI не "ломается" при масштабе 150% / 200%
