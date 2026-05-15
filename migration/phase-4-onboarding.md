# Фаза 4 — Onboarding

**Срок:** 0.5 недели  
**Цель:** реализовать flow первого запуска — запрос разрешений и выбор модели — аналогично текущему React onboarding.

**Зависит от:** Фаза 1, Фаза 3 (Model секция должна быть готова)

---

## Текущий flow (React)

```
App.tsx checkOnboardingStatus()
  ├── hasAnyModelsAvailable?
  │   ├── Да → проверить permissions
  │   │   ├── macOS: checkAccessibilityPermission + checkMicrophonePermission
  │   │   ├── Windows: getWindowsMicrophonePermissionStatus
  │   │   └── Всё OK → OnboardingStep::Done
  │   └── Нет → OnboardingStep::Accessibility (новый пользователь)
  └── ...
```

---

## 4.1 Enum состояний

```rust
// src-egui/src/onboarding.rs
#[derive(Clone, PartialEq)]
pub enum OnboardingStep {
    Checking,         // проверяем статус (splash/loading)
    Permissions,      // запрос разрешений
    ModelSelect,      // выбор первой модели (только новый пользователь)
    Done,             // переходим в основной UI
}
```

---

## 4.2 Проверка статуса при старте

```rust
fn check_onboarding_status(
    model_mgr: &ModelManager,
    settings: &AppSettings,
) -> OnboardingStep {
    // Есть ли хоть одна скачанная модель?
    let has_models = model_mgr
        .get_available_models()
        .iter()
        .any(|m| m.is_downloaded);

    if has_models {
        // Возвращающийся пользователь — проверить права
        if needs_permissions() {
            return OnboardingStep::Permissions;
        }
        OnboardingStep::Done
    } else {
        // Новый пользователь
        OnboardingStep::Permissions
    }
}

fn needs_permissions() -> bool {
    #[cfg(target_os = "macos")]
    {
        !check_accessibility() || !check_microphone()
    }
    #[cfg(target_os = "windows")]
    {
        let status = get_windows_microphone_status();
        status.supported && status.overall_access == PermissionAccess::Denied
    }
    #[cfg(target_os = "linux")]
    {
        false // Linux не требует явных разрешений
    }
}
```

> **Реализация permission-проверок без Tauri:**
>
> Текущие функции `check_accessibility()`, `check_microphone()`, `get_windows_microphone_status()` живут в `tauri-plugin-macos-permissions`. Их нужно реализовать напрямую:
>
> - **macOS Accessibility:** вызов `AXIsProcessTrusted()` через `objc2` / `core-foundation`
> - **macOS Microphone:** `AVCaptureDevice::authorizationStatus(for: .audio)` через `objc2`
> - **Windows Microphone:** вызов `Windows.Devices.Enumeration.DeviceAccessInformation` через `windows-rs`
> - **`open_accessibility_settings()`:** `open::that("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")`
> - **`open_microphone_settings()`:** `open::that("x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone")`
> - **Windows Privacy:** `open::that("ms-settings:privacy-microphone")`



---

## 4.3 Экран разрешений

```rust
fn render_permissions(&mut self, ui: &mut egui::Ui) {
    ui.vertical_centered(|ui| {
        ui.add_space(40.0);

        // Иконка
        ui.label(egui::RichText::new("🎙").size(48.0));
        ui.add_space(16.0);

        ui.heading(t!("onboarding.permissions.title"));
        ui.add_space(8.0);
        ui.label(t!("onboarding.permissions.description"));
        ui.add_space(24.0);

        // Список разрешений
        #[cfg(target_os = "macos")]
        {
            let has_acc = check_accessibility();
            let has_mic = check_microphone();

            permission_row(ui, t!("onboarding.permissions.accessibility"), has_acc, || {
                open_accessibility_settings();
            });
            permission_row(ui, t!("onboarding.permissions.microphone"), has_mic, || {
                open_microphone_settings();
            });

            if has_acc && has_mic {
                ui.add_space(16.0);
                if ui.button(t!("onboarding.permissions.continue")).clicked() {
                    self.advance_onboarding();
                }
            }
        }

        #[cfg(target_os = "windows")]
        {
            let status = get_windows_microphone_status();
            let denied = status.supported && status.overall_access == PermissionAccess::Denied;

            if denied {
                permission_row(ui, t!("onboarding.permissions.microphone"), false, || {
                    open_microphone_privacy_settings();
                });
            } else {
                self.advance_onboarding();
            }
        }

        #[cfg(target_os = "linux")]
        {
            self.advance_onboarding();
        }
    });
}

fn permission_row(
    ui: &mut egui::Ui,
    label: &str,
    granted: bool,
    open_settings: impl FnOnce(),
) {
    ui.horizontal(|ui| {
        if granted {
            ui.colored_label(egui::Color32::GREEN, "✓");
        } else {
            ui.colored_label(egui::Color32::RED, "✗");
        }
        ui.label(label);
        if !granted {
            if ui.small_button(t!("onboarding.permissions.grant")).clicked() {
                open_settings();
            }
        }
    });
}
```

---

## 4.4 Экран выбора модели

Показывается **только для новых пользователей** (нет ни одной скачанной модели).

```rust
fn render_model_select(&mut self, ui: &mut egui::Ui) {
    ui.vertical_centered(|ui| {
        ui.add_space(40.0);
        ui.label(egui::RichText::new("🧠").size(48.0));
        ui.add_space(16.0);
        ui.heading(t!("onboarding.model.title"));
        ui.add_space(8.0);
        ui.label(t!("onboarding.model.description"));
        ui.add_space(24.0);

        let models = self.model_manager.get_available_models();

        for model in models.iter().filter(|m| !m.is_downloaded) {
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.strong(&model.name);
                        ui.small(format!("{:.1} GB", model.size_gb));
                        ui.small(&model.description);
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let is_downloading = self.is_downloading(&model.id);
                        let is_selected    = self.onboarding_selected_model.as_deref() == Some(&model.id);

                        if is_downloading {
                            ui.add(egui::ProgressBar::new(self.download_progress)
                                .desired_width(120.0));
                        } else if is_selected {
                            ui.colored_label(egui::Color32::LIGHT_BLUE, t!("onboarding.model.queued"));
                        } else {
                            if ui.button(t!("onboarding.model.select")).clicked() {
                                self.onboarding_selected_model = Some(model.id.clone());
                                self.start_download(&model.id);
                            }
                        }
                    });
                });
            });
            ui.add_space(4.0);
        }

        // Кнопка "Продолжить" появляется после начала загрузки
        if self.download_promise.is_some() || self.onboarding_selected_model.is_some() {
            ui.add_space(16.0);
            if ui.button(t!("onboarding.model.continueInBackground")).clicked() {
                self.onboarding_step = OnboardingStep::Done;
            }
        }
    });
}
```

---

## 4.5 Переход между шагами

```rust
fn advance_onboarding(&mut self) {
    self.onboarding_step = match self.onboarding_step {
        OnboardingStep::Checking => {
            check_onboarding_status(&self.model_manager, &self.settings)
        }
        OnboardingStep::Permissions => {
            let has_models = self.model_manager
                .get_available_models()
                .iter()
                .any(|m| m.is_downloaded);
            if has_models {
                // Возвращающийся пользователь — сразу в приложение
                OnboardingStep::Done
            } else {
                // Новый пользователь — выбор модели
                OnboardingStep::ModelSelect
            }
        }
        OnboardingStep::ModelSelect => OnboardingStep::Done,
        OnboardingStep::Done        => OnboardingStep::Done,
    };

    // При переходе в Done — инициализировать shortcuts и enigo
    if self.onboarding_step == OnboardingStep::Done {
        self.initialize_after_onboarding();
    }
}

fn initialize_after_onboarding(&mut self) {
    // Аналог commands.initializeEnigo() + commands.initializeShortcuts() в React
    let _ = self.shortcut_manager.initialize(&self.settings);
    self.audio_manager.refresh_devices();
}
```

---

## 4.6 Splash / Loading экран

Пока `OnboardingStep::Checking`:

```rust
fn render_checking(&self, ui: &mut egui::Ui) {
    ui.vertical_centered(|ui| {
        ui.add_space(ui.available_height() / 3.0);
        ui.add(egui::Spinner::new().size(32.0));
        ui.add_space(8.0);
        ui.label(t!("onboarding.checking"));
    });
}
```

---

## Определение готовности (DoD)

- [ ] Новый пользователь: видит экран разрешений → выбор модели → основное приложение
- [ ] Возвращающийся пользователь с правами: сразу попадает в основное приложение
- [ ] Возвращающийся пользователь без прав: видит экран разрешений → основное приложение
- [ ] macOS: ссылки открывают System Settings → Accessibility / Microphone
- [ ] Windows: ссылка открывает Privacy Settings → Microphone
- [ ] После выбора модели можно продолжить работу пока модель загружается в фоне
- [ ] Переход в Done инициализирует shortcuts и audio devices
