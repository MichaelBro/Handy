use handy_core::settings::{ensure_post_process_defaults, get_default_settings, AppSettings};
use std::fs;
use std::path::{Path, PathBuf};
use tracing::{debug, info, warn};

/// Path to the new settings file.
pub fn get_settings_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            return Path::new(&local_app_data)
                .join("Handy")
                .join("settings.json");
        }
    }
    dirs::config_dir()
        .unwrap_or_default()
        .join("Handy")
        .join("settings.json")
}

/// Path to the legacy Tauri store file.
pub fn get_legacy_store_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_default()
        .join("com.handy.app")
        .join("settings_store.json")
}

/// Load app settings, performing auto-migration from the legacy store if needed.
pub fn load_settings() -> AppSettings {
    let settings_path = get_settings_path();
    let legacy_path = get_legacy_store_path();

    if settings_path.exists() {
        debug!("Loading settings from {:?}", settings_path);
        match fs::read_to_string(&settings_path) {
            Ok(content) => match serde_json::from_str::<AppSettings>(&content) {
                Ok(mut settings) => {
                    let mut changed = false;
                    let default_settings = get_default_settings();

                    // Merge missing bindings
                    for (key, val) in default_settings.bindings {
                        if let std::collections::hash_map::Entry::Vacant(e) = settings.bindings.entry(key.clone()) {
                            debug!("Adding missing binding: {}", key);
                            e.insert(val);
                            changed = true;
                        }
                    }

                    // Ensure post process defaults are present
                    if ensure_post_process_defaults(&mut settings) {
                        changed = true;
                    }

                    if changed {
                        debug!("Saving updated settings after migration/defaults ensure.");
                        let _ = save_settings(&settings);
                    }

                    return settings;
                }
                Err(e) => {
                    warn!(
                        "Failed to parse settings at {:?}: {}. Falling back.",
                        settings_path, e
                    );
                }
            },
            Err(e) => {
                warn!("Failed to read settings file at {:?}: {}", settings_path, e);
            }
        }
    }

    // Try legacy migration if new settings do not exist or failed to parse
    if legacy_path.exists() {
        info!(
            "Legacy settings file found at {:?}. Attempting migration.",
            legacy_path
        );
        match fs::read_to_string(&legacy_path) {
            Ok(content) => {
                if let Ok(root_val) = serde_json::from_str::<serde_json::Value>(&content) {
                    if let Some(settings_val) = root_val.get("settings") {
                        match serde_json::from_value::<AppSettings>(settings_val.clone()) {
                            Ok(mut settings) => {
                                info!("Successfully migrated legacy settings!");
                                // Ensure all new fields are present
                                let default_settings = get_default_settings();
                                for (key, val) in default_settings.bindings {
                                    settings.bindings.entry(key).or_insert(val);
                                }
                                ensure_post_process_defaults(&mut settings);

                                // Save to new location
                                if let Err(e) = save_settings(&settings) {
                                    warn!("Failed to save migrated settings: {}", e);
                                }
                                return settings;
                            }
                            Err(e) => {
                                warn!("Failed to parse nested settings in legacy file: {}", e);
                            }
                        }
                    } else {
                        warn!("Legacy settings file did not contain 'settings' key.");
                    }
                }
            }
            Err(e) => {
                warn!("Failed to read legacy settings file: {}", e);
            }
        }
    }

    // Fallback to default settings
    info!("Initializing default settings.");
    let mut default_settings = get_default_settings();
    ensure_post_process_defaults(&mut default_settings);
    if let Err(e) = save_settings(&default_settings) {
        warn!("Failed to save initial default settings: {}", e);
    }
    default_settings
}

/// Save the current settings to the settings path.
pub fn save_settings(settings: &AppSettings) -> Result<(), std::io::Error> {
    let settings_path = get_settings_path();
    if let Some(parent) = settings_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let serialized = serde_json::to_string_pretty(settings)?;
    fs::write(&settings_path, serialized)?;
    debug!("Settings successfully saved to {:?}", settings_path);
    Ok(())
}
