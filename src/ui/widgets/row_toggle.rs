/// Returns true ONLY when the value changed this frame.
pub fn row_toggle(
    ui: &mut egui::Ui,
    label: impl Into<egui::WidgetText>,
    description: impl AsRef<str>,
    value: &mut bool,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(label);
            let desc_str = description.as_ref();
            if !desc_str.is_empty() {
                ui.label(
                    egui::RichText::new(desc_str)
                        .size(11.0)
                        .weak(),
                );
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // Remove spacing inside checkbox to make it pure toggle on the right
            if ui.checkbox(value, "").changed() {
                changed = true;
            }
        });
    });
    ui.add_space(6.0);
    changed
}
