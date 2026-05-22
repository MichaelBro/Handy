use crate::context::HandyContext;
use handy_core::settings::ShortcutBinding;

pub fn init_shortcuts(_ctx: &HandyContext) {
    log::info!("rdev shortcuts initialized (stub)");
}

pub fn register_cancel_shortcut(_ctx: &HandyContext) {
}

pub fn unregister_cancel_shortcut(_ctx: &HandyContext) {
}

pub fn register_shortcut(_ctx: &HandyContext, _binding: ShortcutBinding) -> Result<(), String> {
    Ok(())
}

pub fn unregister_shortcut(_ctx: &HandyContext, _binding: ShortcutBinding) -> Result<(), String> {
    Ok(())
}
