pub fn render_footer(ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        
        // App Version
        let version = env!("CARGO_PKG_VERSION");
        ui.label(
            egui::RichText::new(format!("Handy v{}", version))
                .size(11.0)
                .weak(),
        );

        // Spacer to push content to the right
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(8.0);
            
            // Dynamic Engine status indicator
            ui.horizontal(|ui| {
                // Little green dot for "Ready"
                let (rect, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                ui.painter().circle_filled(
                    rect.center(),
                    4.0,
                    egui::Color32::from_rgb(50, 200, 100),
                );
                
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new("Local Engine Ready")
                        .size(11.0)
                        .weak(),
                );
            });
        });
    });
}
