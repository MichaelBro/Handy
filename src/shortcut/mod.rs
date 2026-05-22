mod handler;
pub mod handy_keys;
pub mod rdev_impl;

use crate::context::HandyContext;
use handy_core::settings::{KeyboardImplementation, ShortcutBinding};

pub fn init_shortcuts(ctx: &HandyContext) {
    let settings = ctx.settings.lock().unwrap().clone();
    match settings.keyboard_implementation {
        KeyboardImplementation::Tauri => {
            // Tauri impl removed, fallback to rdev
            rdev_impl::init_shortcuts(ctx);
        }
        KeyboardImplementation::HandyKeys => {
            if let Err(e) = handy_keys::init_shortcuts(ctx) {
                log::error!("Failed to initialize handy-keys shortcuts: {}", e);
                rdev_impl::init_shortcuts(ctx);
            }
        }
    }
}

pub fn register_cancel_shortcut(ctx: &HandyContext) {
    let settings = ctx.settings.lock().unwrap().clone();
    match settings.keyboard_implementation {
        KeyboardImplementation::HandyKeys => handy_keys::register_cancel_shortcut(ctx),
        _ => rdev_impl::register_cancel_shortcut(ctx),
    }
}

pub fn unregister_cancel_shortcut(ctx: &HandyContext) {
    let settings = ctx.settings.lock().unwrap().clone();
    match settings.keyboard_implementation {
        KeyboardImplementation::HandyKeys => handy_keys::unregister_cancel_shortcut(ctx),
        _ => rdev_impl::unregister_cancel_shortcut(ctx),
    }
}

pub fn register_shortcut(ctx: &HandyContext, binding: ShortcutBinding) -> Result<(), String> {
    let settings = ctx.settings.lock().unwrap().clone();
    match settings.keyboard_implementation {
        KeyboardImplementation::HandyKeys => handy_keys::register_shortcut(ctx, binding),
        _ => rdev_impl::register_shortcut(ctx, binding),
    }
}

pub fn unregister_shortcut(ctx: &HandyContext, binding: ShortcutBinding) -> Result<(), String> {
    let settings = ctx.settings.lock().unwrap().clone();
    match settings.keyboard_implementation {
        KeyboardImplementation::HandyKeys => handy_keys::unregister_shortcut(ctx, binding),
        _ => rdev_impl::unregister_shortcut(ctx, binding),
    }
}
