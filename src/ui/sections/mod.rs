pub mod general;
pub mod audio;
pub mod model;
pub mod shortcuts;
pub mod history;
pub mod post_process;
pub mod advanced;

use crate::app::HandyApp;
use crate::ui::Section;

pub fn render_section(ui: &mut egui::Ui, app: &mut HandyApp) {
    match app.active_section {
        Section::General => general::render(ui, app),
        Section::Audio => audio::render(ui, app),
        Section::Model => model::render(ui, app),
        Section::Shortcuts => shortcuts::render(ui, app),
        Section::History => history::render(ui, app),
        Section::PostProcess => post_process::render(ui, app),
        Section::Advanced => advanced::render(ui, app),
    }
}
