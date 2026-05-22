use crate::app::HandyApp;
use crate::managers::model::ModelManager;
use egui::Ui;
use rust_i18n::t;

#[derive(Clone, PartialEq, Debug)]
pub enum OnboardingStep {
    Checking,
    Permissions,
    ModelSelect,
    Done,
}

pub fn check_onboarding_status(model_mgr: &ModelManager) -> OnboardingStep {
    let models = model_mgr.get_available_models();
    let has_models = models.iter().any(|m| m.is_downloaded);

    let needs_perm = needs_permissions();

    if has_models {
        if needs_perm {
            OnboardingStep::Permissions
        } else {
            OnboardingStep::Done
        }
    } else {
        if needs_perm {
            OnboardingStep::Permissions
        } else {
            OnboardingStep::ModelSelect
        }
    }
}

pub fn needs_permissions() -> bool {
    #[cfg(target_os = "macos")]
    {
        !check_accessibility() || !check_microphone()
    }
    #[cfg(target_os = "windows")]
    {
        let status = get_windows_microphone_status();
        status.supported && status.denied
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        false
    }
}

#[cfg(target_os = "macos")]
fn check_accessibility() -> bool {
    #[link(name = "ApplicationServices", kind = "framework")]
    extern "C" {
        pub fn AXIsProcessTrusted() -> bool;
    }
    unsafe { AXIsProcessTrusted() }
}

#[cfg(target_os = "macos")]
fn check_microphone() -> bool {
    use objc2::msg_send;
    use objc2::runtime::{Class, Object};

    // AVAudioSessionRecordPermission:
    // 1970168948 = AVAudioSessionRecordPermissionUndetermined
    // 1734437985 = AVAudioSessionRecordPermissionDenied
    // 1734437989 = AVAudioSessionRecordPermissionGranted
    // Using AVCaptureDevice is better for macOS:
    // AVAuthorizationStatusAuthorized = 3
    let cls = match Class::get("AVCaptureDevice") {
        Some(c) => c,
        None => return true, // fallback to avoid block if API missing
    };

    // AVMediaTypeAudio is @"soun"
    use objc2::rc::Id;
    use objc2::ClassType;
    let soun: *mut Object = unsafe {
        let nsstring = Class::get("NSString").unwrap();
        msg_send![nsstring, stringWithUTF8String: b"soun\0".as_ptr()]
    };

    let status: isize = unsafe { msg_send![cls, authorizationStatusForMediaType: soun] };
    status == 3 // AVAuthorizationStatusAuthorized
}

struct WinMicStatus {
    supported: bool,
    denied: bool,
}

#[cfg(target_os = "windows")]
fn get_windows_microphone_status() -> WinMicStatus {
    use windows::Devices::Enumeration::{DeviceAccessInformation, DeviceClass};
    use windows::Devices::Enumeration::DeviceAccessStatus;

    match DeviceAccessInformation::CreateFromDeviceClass(DeviceClass::AudioCapture) {
        Ok(info) => {
            let status = info.CurrentStatus().unwrap_or(DeviceAccessStatus::Unspecified);
            WinMicStatus {
                supported: true,
                denied: status == DeviceAccessStatus::DeniedBySystem || status == DeviceAccessStatus::DeniedByUser,
            }
        }
        Err(_) => WinMicStatus { supported: false, denied: false },
    }
}

#[cfg(target_os = "macos")]
fn open_accessibility_settings() {
    let _ = open::that("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility");
}

fn open_microphone_settings() {
    #[cfg(target_os = "macos")]
    let _ = open::that("x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone");
    #[cfg(target_os = "windows")]
    let _ = open::that("ms-settings:privacy-microphone");
}

pub fn render_onboarding(app: &mut HandyApp, ui: &mut Ui, ctx: &egui::Context) {
    match app.onboarding_step {
        OnboardingStep::Checking => render_checking(ui),
        OnboardingStep::Permissions => render_permissions(app, ui, ctx),
        OnboardingStep::ModelSelect => render_model_select(app, ui),
        OnboardingStep::Done => {}
    }
}

fn render_checking(ui: &mut Ui) {
    ui.vertical_centered(|ui| {
        ui.add_space(ui.available_height() / 3.0);
        ui.add(egui::Spinner::new().size(32.0));
        ui.add_space(8.0);
        ui.label(t!("onboarding.checking", default = "Checking status..."));
    });
}

fn render_permissions(app: &mut HandyApp, ui: &mut Ui, ctx: &egui::Context) {
    ui.vertical_centered(|ui| {
        ui.add_space(40.0);
        ui.label(egui::RichText::new("🎙").size(48.0));
        ui.add_space(16.0);
        ui.heading(t!("onboarding.permissions.title", default = "Permissions Required"));
        ui.add_space(8.0);
        ui.label(t!("onboarding.permissions.description", default = "Handy needs permissions to function."));
        ui.add_space(24.0);

        #[cfg(target_os = "macos")]
        {
            let has_acc = check_accessibility();
            let has_mic = check_microphone();

            permission_row(ui, &t!("onboarding.permissions.accessibility", default = "Accessibility"), has_acc, || open_accessibility_settings());
            permission_row(ui, &t!("onboarding.permissions.microphone", default = "Microphone"), has_mic, || open_microphone_settings());

            if has_acc && has_mic {
                ui.add_space(16.0);
                if ui.button(t!("onboarding.permissions.continue", default = "Continue")).clicked() {
                    app.advance_onboarding();
                }
            } else {
                ctx.request_repaint_after(std::time::Duration::from_secs(1));
            }
        }

        #[cfg(target_os = "windows")]
        {
            let status = get_windows_microphone_status();
            if status.supported && status.denied {
                permission_row(ui, &t!("onboarding.permissions.microphone", default = "Microphone"), false, || open_microphone_settings());
                ctx.request_repaint_after(std::time::Duration::from_secs(1));
            } else {
                app.advance_onboarding();
            }
        }

        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            app.advance_onboarding();
        }
    });
}

fn permission_row(ui: &mut Ui, label: &str, granted: bool, open_settings: impl FnOnce()) {
    ui.horizontal(|ui| {
        if granted {
            ui.colored_label(egui::Color32::GREEN, "✓");
        } else {
            ui.colored_label(egui::Color32::RED, "✗");
        }
        ui.label(label);
        if !granted {
            if ui.small_button(t!("onboarding.permissions.grant", default = "Grant")).clicked() {
                open_settings();
            }
        }
    });
}

fn render_model_select(app: &mut HandyApp, ui: &mut Ui) {
    ui.vertical_centered(|ui| {
        ui.add_space(40.0);
        ui.label(egui::RichText::new("🧠").size(48.0));
        ui.add_space(16.0);
        ui.heading(t!("onboarding.model.title", default = "Select Model"));
        ui.add_space(8.0);
        ui.label(t!("onboarding.model.description", default = "Choose a model to download."));
        ui.add_space(24.0);
    });

    let models = app.model_mgr.get_available_models();
    let mut selected_model_id = None;

    for model in models.iter().filter(|m| !m.is_downloaded) {
        ui.group(|ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.strong(&model.name);
                        if model.is_recommended {
                            ui.label(egui::RichText::new("⭐ Recommended").color(egui::Color32::GOLD));
                        }
                    });
                    ui.small(format!("{:.1} GB", (model.size_mb as f32 / 1024.0)));
                    ui.small(&model.description);
                });
                
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let is_downloading = app.download_state.downloading_id.as_deref() == Some(&model.id);

                    if is_downloading {
                        ui.add(egui::ProgressBar::new(app.download_state.progress).desired_width(120.0));
                    } else {
                        if ui.button(t!("onboarding.model.select", default = "Select")).clicked() {
                            selected_model_id = Some(model.id.clone());
                        }
                    }
                });
            });
        });
        ui.add_space(4.0);
    }

    if let Some(id) = selected_model_id {
        let mgr = app.model_mgr.clone();
        let id_clone = id.clone();
        
        app.download_state.promise = Some(poll_promise::Promise::spawn_thread(
            "download",
            move || {
                tokio::runtime::Runtime::new()
                    .unwrap()
                    .block_on(async { mgr.download_model(&id_clone).await })
                    .map_err(|e| e.to_string())
            }
        ));
        app.download_state.rx = None;
        app.download_state.downloading_id = Some(id.clone());
        app.download_state.progress = 0.0;
        
        // Transition immediately after queuing
        app.advance_onboarding();
    }
}
