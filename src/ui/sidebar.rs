use rust_i18n::t;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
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
            Section::General,
            Section::Audio,
            Section::Model,
            Section::Shortcuts,
            Section::History,
            Section::PostProcess,
            Section::Advanced,
        ]
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Section::General => "sidebar.general",
            Section::Audio => "sidebar.audio",
            Section::Model => "sidebar.models",
            Section::Shortcuts => "sidebar.shortcuts",
            Section::History => "sidebar.history",
            Section::PostProcess => "sidebar.postProcessing",
            Section::Advanced => "sidebar.advanced",
        }
    }

    pub fn fallback_label(self) -> &'static str {
        match self {
            Section::General => "General",
            Section::Audio => "Audio",
            Section::Model => "Model",
            Section::Shortcuts => "Shortcuts",
            Section::History => "History",
            Section::PostProcess => "Post-Process",
            Section::Advanced => "Advanced",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Section::General => "⚙",
            Section::Audio => "🎙",
            Section::Model => "🧠",
            Section::Shortcuts => "⌨",
            Section::History => "📜",
            Section::PostProcess => "💬",
            Section::Advanced => "🛠",
        }
    }
}

pub fn render_sidebar(ui: &mut egui::Ui, active_section: &mut Section) {
    ui.add_space(16.0);
    
    // App Logo / Title Header
    ui.vertical_centered(|ui| {
        ui.label(
            egui::RichText::new("🖐 Handy")
                .size(22.0)
                .strong()
                .color(egui::Color32::from_rgb(45, 120, 240)),
        );
        ui.label(
            egui::RichText::new("Egui Edition")
                .size(10.0)
                .weak(),
        );
    });

    ui.add_space(20.0);
    ui.separator();
    ui.add_space(12.0);

    // Sidebar navigation buttons
    ui.vertical(|ui| {
        for section in Section::all() {
            let label = t!(section.label_key(), fallback = section.fallback_label());
            let icon = section.icon();
            
            // Format icon and text neatly
            let button_text = format!("{}  {}", icon, label);
            
            ui.horizontal(|ui| {
                ui.add_space(4.0);
                
                // Active button style override
                let is_active = *active_section == *section;
                
                // Let's create a beautiful selectable row
                let resp = ui.selectable_label(is_active, button_text);
                if resp.clicked() {
                    *active_section = *section;
                }
            });
            ui.add_space(6.0);
        }
    });
}
