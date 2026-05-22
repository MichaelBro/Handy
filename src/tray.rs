use image::GenericImageView;
use muda::{Menu, MenuItem, PredefinedMenuItem};
use std::path::Path;
use tracing::{debug, error, info};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayTheme {
    Dark,
    Light,
    Colored,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayState {
    Idle,
    Recording,
    Transcribing,
}

pub struct AppTray {
    tray: Option<TrayIcon>,
    menu: Menu,
    pub item_settings: MenuItem,
    pub item_copy: MenuItem,
    pub item_unload: MenuItem,
    pub item_cancel: MenuItem,
    pub item_quit: MenuItem,
}

fn load_icon(path: &Path) -> Result<Icon, Box<dyn std::error::Error>> {
    let image = image::open(path)?;
    let (width, height) = image.dimensions();
    let rgba = image.to_rgba8().into_raw();
    let icon = Icon::from_rgba(rgba, width, height)?;
    Ok(icon)
}

impl Default for AppTray {
    fn default() -> Self {
        Self::new()
    }
}

impl AppTray {
    pub fn new() -> Self {
        let menu = Menu::new();
        let item_settings = MenuItem::new(rust_i18n::t!("tray.settings"), true, None);
        let item_copy = MenuItem::new(rust_i18n::t!("tray.copyLastTranscript"), true, None);
        let item_unload = MenuItem::new(rust_i18n::t!("tray.unloadModel"), true, None);
        let item_cancel = MenuItem::new(rust_i18n::t!("tray.cancel"), true, None);
        let item_quit = MenuItem::new(rust_i18n::t!("tray.quit"), true, None);

        item_cancel.set_enabled(false);

        let _ = menu.append_items(&[
            &item_settings,
            &item_copy,
            &item_unload,
            &item_cancel,
            &PredefinedMenuItem::separator(),
            &item_quit,
        ]);

        Self {
            tray: None,
            menu,
            item_settings,
            item_copy,
            item_unload,
            item_cancel,
            item_quit,
        }
    }

    /// Initialize the tray icon.
    pub fn init(&mut self) {
        let icon_path = Path::new("resources/tray_idle.png");
        let icon = load_icon(icon_path).ok();

        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(self.menu.clone()))
            .with_tooltip("Handy")
            .with_icon(icon.unwrap_or_else(|| {
                warn_fallback_icon();
                Icon::from_rgba(vec![0; 4], 1, 1).unwrap()
            }))
            .build()
            .ok();

        self.tray = tray;
        info!("TrayIcon successfully initialized.");
    }

    /// Update the tray icon image based on current state and theme.
    pub fn update_state(&mut self, state: TrayState, theme: TrayTheme) {
        let icon_name = match (state, theme) {
            (TrayState::Idle, TrayTheme::Dark) => "tray_idle_dark.png",
            (TrayState::Idle, TrayTheme::Light) => "tray_idle.png",
            (TrayState::Idle, TrayTheme::Colored) => "handy.png",

            (TrayState::Recording, TrayTheme::Dark) => "tray_recording_dark.png",
            (TrayState::Recording, TrayTheme::Light) => "tray_recording.png",
            (TrayState::Recording, TrayTheme::Colored) => "recording.png",

            (TrayState::Transcribing, TrayTheme::Dark) => "tray_transcribing_dark.png",
            (TrayState::Transcribing, TrayTheme::Light) => "tray_transcribing.png",
            (TrayState::Transcribing, TrayTheme::Colored) => "transcribing.png",
        };

        let icon_path = Path::new("resources").join(icon_name);
        debug!("Updating tray icon to {:?}", icon_path);
        if let Ok(icon) = load_icon(&icon_path) {
            if let Some(ref mut tray) = self.tray {
                let _ = tray.set_icon(Some(icon));
            }
        } else {
            error!("Failed to load tray icon at {:?}", icon_path);
        }

        // Dynamically update menu item states
        match state {
            TrayState::Idle => {
                self.item_cancel.set_enabled(false);
            }
            TrayState::Recording | TrayState::Transcribing => {
                self.item_cancel.set_enabled(true);
            }
        }
    }
}

fn warn_fallback_icon() {
    tracing::warn!("Could not load standard tray icon. Falling back to 1x1 empty icon.");
}
