use log::warn;
use crate::context::HandyContext;
use crate::actions::ACTION_MAP;
use crate::transcription_coordinator::is_transcribe_binding;

pub fn handle_shortcut_event(
    ctx: &HandyContext,
    binding_id: &str,
    hotkey_string: &str,
    is_pressed: bool,
) {
    let settings = ctx.settings.lock().unwrap().clone();

    if is_transcribe_binding(binding_id) {
        ctx.coordinator.send_input(binding_id, hotkey_string, is_pressed, settings.push_to_talk);
        return;
    }

    let Some(action) = ACTION_MAP.get(binding_id) else {
        warn!(
            "No action defined in ACTION_MAP for shortcut ID '{}'. Shortcut: '{}', Pressed: {}",
            binding_id, hotkey_string, is_pressed
        );
        return;
    };

    if binding_id == "cancel" {
        if ctx.audio_manager.is_recording() && is_pressed {
            action.start(ctx, binding_id, hotkey_string);
        }
        return;
    }

    if is_pressed {
        action.start(ctx, binding_id, hotkey_string);
    } else {
        action.stop(ctx, binding_id, hotkey_string);
    }
}
