#![allow(static_mut_refs)]
use handy_keys::{Hotkey, HotkeyId, HotkeyManager, HotkeyState};
use log::{debug, error, info};
use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Mutex;
use std::thread::{self, JoinHandle};

use crate::context::HandyContext;
use handy_core::settings::ShortcutBinding;
use super::handler::handle_shortcut_event;

enum ManagerCommand {
    Register {
        binding_id: String,
        hotkey_string: String,
        response: Sender<Result<(), String>>,
    },
    Unregister {
        binding_id: String,
        response: Sender<Result<(), String>>,
    },
    Shutdown,
}

pub struct HandyKeysState {
    command_sender: Mutex<Sender<ManagerCommand>>,
    thread_handle: Mutex<Option<JoinHandle<()>>>,
}

impl HandyKeysState {
    pub fn new(ctx: HandyContext) -> Result<Self, String> {
        let (cmd_tx, cmd_rx) = mpsc::channel::<ManagerCommand>();

        let ctx_clone = ctx.clone();
        let thread_handle = thread::spawn(move || {
            Self::manager_thread(cmd_rx, ctx_clone);
        });

        Ok(Self {
            command_sender: Mutex::new(cmd_tx),
            thread_handle: Mutex::new(Some(thread_handle)),
        })
    }

    fn manager_thread(cmd_rx: Receiver<ManagerCommand>, ctx: HandyContext) {
        info!("handy-keys manager thread started");

        let manager = match HotkeyManager::new_with_blocking() {
            Ok(m) => m,
            Err(e) => {
                error!("Failed to create HotkeyManager: {}", e);
                return;
            }
        };

        let mut binding_to_hotkey: HashMap<String, HotkeyId> = HashMap::new();
        let mut hotkey_to_binding: HashMap<HotkeyId, (String, String)> = HashMap::new();

        loop {
            while let Some(event) = manager.try_recv() {
                if let Some((binding_id, hotkey_string)) = hotkey_to_binding.get(&event.id) {
                    debug!(
                        "handy-keys event: binding={}, hotkey={}, state={:?}",
                        binding_id, hotkey_string, event.state
                    );
                    let is_pressed = event.state == HotkeyState::Pressed;
                    handle_shortcut_event(&ctx, binding_id, hotkey_string, is_pressed);
                }
            }

            match cmd_rx.recv_timeout(std::time::Duration::from_millis(10)) {
                Ok(cmd) => match cmd {
                    ManagerCommand::Register {
                        binding_id,
                        hotkey_string,
                        response,
                    } => {
                        let result = Self::do_register(
                            &manager,
                            &mut binding_to_hotkey,
                            &mut hotkey_to_binding,
                            &binding_id,
                            &hotkey_string,
                        );
                        let _ = response.send(result);
                    }
                    ManagerCommand::Unregister {
                        binding_id,
                        response,
                    } => {
                        let result = Self::do_unregister(
                            &manager,
                            &mut binding_to_hotkey,
                            &mut hotkey_to_binding,
                            &binding_id,
                        );
                        let _ = response.send(result);
                    }
                    ManagerCommand::Shutdown => {
                        info!("handy-keys manager thread shutting down");
                        break;
                    }
                },
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    info!("Command channel disconnected, shutting down");
                    break;
                }
            }
        }
        info!("handy-keys manager thread stopped");
    }

    fn do_register(
        manager: &HotkeyManager,
        binding_to_hotkey: &mut HashMap<String, HotkeyId>,
        hotkey_to_binding: &mut HashMap<HotkeyId, (String, String)>,
        binding_id: &str,
        hotkey_string: &str,
    ) -> Result<(), String> {
        let hotkey: Hotkey = hotkey_string
            .parse()
            .map_err(|e| format!("Failed to parse hotkey '{}': {}", hotkey_string, e))?;

        let id = manager
            .register(hotkey)
            .map_err(|e| format!("Failed to register hotkey: {}", e))?;

        binding_to_hotkey.insert(binding_id.to_string(), id);
        hotkey_to_binding.insert(id, (binding_id.to_string(), hotkey_string.to_string()));

        debug!(
            "Registered handy-keys shortcut: {} -> {:?}",
            binding_id, hotkey
        );
        Ok(())
    }

    fn do_unregister(
        manager: &HotkeyManager,
        binding_to_hotkey: &mut HashMap<String, HotkeyId>,
        hotkey_to_binding: &mut HashMap<HotkeyId, (String, String)>,
        binding_id: &str,
    ) -> Result<(), String> {
        if let Some(id) = binding_to_hotkey.remove(binding_id) {
            manager
                .unregister(id)
                .map_err(|e| format!("Failed to unregister hotkey: {}", e))?;
            hotkey_to_binding.remove(&id);
            debug!("Unregistered handy-keys shortcut: {}", binding_id);
        }
        Ok(())
    }

    pub fn register(&self, binding: &ShortcutBinding) -> Result<(), String> {
        let (tx, rx) = mpsc::channel();
        self.command_sender
            .lock()
            .map_err(|_| "Failed to lock command_sender")?
            .send(ManagerCommand::Register {
                binding_id: binding.id.clone(),
                hotkey_string: binding.current_binding.clone(),
                response: tx,
            })
            .map_err(|_| "Failed to send register command")?;

        rx.recv()
            .map_err(|_| "Failed to receive register response")?
    }

    pub fn unregister(&self, binding: &ShortcutBinding) -> Result<(), String> {
        let (tx, rx) = mpsc::channel();
        self.command_sender
            .lock()
            .map_err(|_| "Failed to lock command_sender")?
            .send(ManagerCommand::Unregister {
                binding_id: binding.id.clone(),
                response: tx,
            })
            .map_err(|_| "Failed to send unregister command")?;

        rx.recv()
            .map_err(|_| "Failed to receive unregister response")?
    }
}

impl Drop for HandyKeysState {
    fn drop(&mut self) {
        if let Ok(sender) = self.command_sender.lock() {
            let _ = sender.send(ManagerCommand::Shutdown);
        }
        if let Ok(mut handle) = self.thread_handle.lock() {
            if let Some(h) = handle.take() {
                let _ = h.join();
            }
        }
    }
}

pub fn validate_shortcut(raw: &str) -> Result<(), String> {
    if raw.trim().is_empty() {
        return Err("Shortcut cannot be empty".into());
    }
    raw.parse::<Hotkey>()
        .map(|_| ())
        .map_err(|e| format!("Invalid shortcut for HandyKeys: {}", e))
}

static mut HANDY_KEYS_STATE: Option<HandyKeysState> = None;

pub fn init_shortcuts(ctx: &HandyContext) -> Result<(), String> {
    let state = HandyKeysState::new(ctx.clone())?;

    let default_bindings = handy_core::settings::get_default_settings().bindings;
    let user_settings = ctx.settings.lock().unwrap().clone();

    for (id, default_binding) in default_bindings {
        if id == "cancel" {
            continue;
        }
        if id == "transcribe_with_post_process" && !user_settings.post_process_enabled {
            continue;
        }

        let binding = user_settings
            .bindings
            .get(&id)
            .cloned()
            .unwrap_or(default_binding);

        if let Err(e) = state.register(&binding) {
            error!("Failed to register handy-keys shortcut {} during init: {}", id, e);
        }
    }

    unsafe {
        HANDY_KEYS_STATE = Some(state);
    }

    info!("handy-keys shortcuts initialized");
    Ok(())
}

pub fn register_cancel_shortcut(ctx: &HandyContext) {
    #[cfg(not(target_os = "linux"))]
    {
        let settings = ctx.settings.lock().unwrap().clone();
        if let Some(cancel_binding) = settings.bindings.get("cancel").cloned() {
            unsafe {
                if let Some(state) = &HANDY_KEYS_STATE {
                    if let Err(e) = state.register(&cancel_binding) {
                        error!("Failed to register cancel shortcut: {}", e);
                    }
                }
            }
        }
    }
}

pub fn unregister_cancel_shortcut(ctx: &HandyContext) {
    #[cfg(not(target_os = "linux"))]
    {
        let settings = ctx.settings.lock().unwrap().clone();
        if let Some(cancel_binding) = settings.bindings.get("cancel").cloned() {
            unsafe {
                if let Some(state) = &HANDY_KEYS_STATE {
                    let _ = state.unregister(&cancel_binding);
                }
            }
        }
    }
}

pub fn register_shortcut(_ctx: &HandyContext, binding: ShortcutBinding) -> Result<(), String> {
    unsafe {
        if let Some(state) = &HANDY_KEYS_STATE {
            state.register(&binding)
        } else {
            Err("HandyKeysState not initialized".into())
        }
    }
}

pub fn unregister_shortcut(_ctx: &HandyContext, binding: ShortcutBinding) -> Result<(), String> {
    unsafe {
        if let Some(state) = &HANDY_KEYS_STATE {
            state.unregister(&binding)
        } else {
            Err("HandyKeysState not initialized".into())
        }
    }
}
