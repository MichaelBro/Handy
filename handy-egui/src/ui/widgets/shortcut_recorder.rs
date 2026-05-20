/// Returns true if the binding string changed.
pub fn show_shortcut_recorder(
    ui: &mut egui::Ui,
    _binding_id: &str,
    current: &mut String,
    recording: &mut bool,
) -> bool {
    let label = if *recording {
        egui::WidgetText::from("Press keys…").color(egui::Color32::from_rgb(240, 100, 100))
    } else {
        egui::WidgetText::from(current.as_str())
    };

    let btn_resp = ui.add(egui::Button::new(label).min_size(egui::vec2(120.0, 24.0)));
    if btn_resp.clicked() {
        *recording = true;
    }

    if *recording {
        let mut changed = false;
        ui.input(|i| {
            for event in &i.events {
                if let egui::Event::Key { key, pressed: true, modifiers, .. } = event {
                    // Avoid modifier-only registrations (e.g. pressing just Ctrl)
                    if is_modifier_key(*key) {
                        continue;
                    }
                    *current = format_shortcut(*modifiers, *key);
                    *recording = false;
                    changed = true;
                    break;
                }
            }
        });

        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            *recording = false;
        }

        ui.ctx().request_repaint();
        return changed;
    }
    false
}

fn is_modifier_key(key: egui::Key) -> bool {
    // In egui, modifier keys (Ctrl, Alt, Shift, Cmd) are not represented in the Key enum.
    // They are tracked via the egui::Modifiers struct instead. Therefore, no Event::Key events
    // are ever emitted for modifiers alone, and they cannot be registered as shortcut keys.
    // We return false for all logical Key variants, but we explicitly filter out Escape to prevent
    // registering it as a shortcut, since it is used to cancel the recording state.
    matches!(key, egui::Key::Escape)
}

fn format_shortcut(m: egui::Modifiers, key: egui::Key) -> String {
    let mut parts = Vec::new();
    
    // Windows/Linux uses Ctrl, Mac uses Cmd
    #[cfg(target_os = "macos")]
    {
        if m.mac_cmd || m.command { parts.push("Cmd"); }
        if m.ctrl  { parts.push("Ctrl");  }
    }
    #[cfg(not(target_os = "macos"))]
    {
        if m.ctrl || m.command { parts.push("Ctrl"); }
    }

    if m.alt   { parts.push("Alt");   }
    if m.shift { parts.push("Shift"); }
    
    parts.push(key.name());
    parts.join("+")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_shortcut_ctrl_k() {
        let m = egui::Modifiers { ctrl: true, ..Default::default() };
        assert_eq!(format_shortcut(m, egui::Key::K), "Ctrl+K");
    }

    #[test]
    fn test_format_shortcut_ctrl_alt_shift() {
        let m = egui::Modifiers { ctrl: true, alt: true, shift: true, ..Default::default() };
        assert_eq!(format_shortcut(m, egui::Key::Space), "Ctrl+Alt+Shift+Space");
    }
}
