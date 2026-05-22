use std::io::{BufRead, BufReader, Write};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use std::thread;
use tracing::{debug, error, info};

static IPC_TX: OnceLock<Mutex<Sender<CliArgs>>> = OnceLock::new();
static IPC_RX: OnceLock<Mutex<Receiver<CliArgs>>> = OnceLock::new();

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct CliArgs {
    pub toggle_transcription: bool,
    pub toggle_post_process: bool,
    pub cancel: bool,
    pub debug: bool,
    pub start_hidden: bool,
    pub no_tray: bool,
}

impl CliArgs {
    pub fn parse_from_env() -> Self {
        let args: Vec<String> = std::env::args().collect();
        Self::parse_from_vec(&args)
    }

    pub fn parse_from_vec(args: &[String]) -> Self {
        Self {
            toggle_transcription: args.iter().any(|a| a == "--toggle-transcription"),
            toggle_post_process: args.iter().any(|a| a == "--toggle-post-process"),
            cancel: args.iter().any(|a| a == "--cancel"),
            debug: args.iter().any(|a| a == "--debug"),
            start_hidden: args.iter().any(|a| a == "--start-hidden"),
            no_tray: args.iter().any(|a| a == "--no-tray"),
        }
    }

    pub fn has_remote_flags(&self) -> bool {
        self.toggle_transcription || self.toggle_post_process || self.cancel
    }
}

/// Initialize IPC channels. Must be called once before start_listener or send_to_queue.
pub fn init_ipc_channels() {
    let (tx, rx) = channel();
    let _ = IPC_TX.set(Mutex::new(tx));
    let _ = IPC_RX.set(Mutex::new(rx));
}

/// Queue received CLI arguments to the main thread's processing channel.
pub fn send_to_queue(args: CliArgs) {
    if let Some(tx_mutex) = IPC_TX.get() {
        if let Ok(tx) = tx_mutex.lock() {
            let _ = tx.send(args);
        }
    }
}

/// Attempt to non-blockingly receive forwarded CLI arguments in the main thread loop.
pub fn try_recv() -> Option<CliArgs> {
    if let Some(rx_mutex) = IPC_RX.get() {
        if let Ok(rx) = rx_mutex.lock() {
            return rx.try_recv().ok();
        }
    }
    None
}

// ── Windows: Named Pipe ────────────────────────────────────────
#[cfg(windows)]
const PIPE_NAME: &str = r"\\.\pipe\handy-egui-prototype";

#[cfg(windows)]
pub fn try_send_to_existing(args: &CliArgs) -> bool {
    use std::fs::OpenOptions;
    match OpenOptions::new().write(true).open(PIPE_NAME) {
        Ok(mut pipe) => {
            if let Ok(serialized) = serde_json::to_string(args) {
                let _ = pipe.write_all(serialized.as_bytes());
                let _ = pipe.write_all(b"\n");
                let _ = pipe.flush();
                info!("[IPC] Sent CLI arguments to existing instance: {:?}", args);
                true
            } else {
                false
            }
        }
        Err(_) => false,
    }
}

#[cfg(windows)]
pub fn start_listener() {
    thread::spawn(move || {
        use std::os::windows::io::FromRawHandle;
        loop {
            let handle = unsafe {
                windows::Win32::System::Pipes::CreateNamedPipeA(
                    windows::core::s!(r"\\.\pipe\handy-egui-prototype"),
                    windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(3), // PIPE_ACCESS_DUPLEX
                    windows::Win32::System::Pipes::NAMED_PIPE_MODE(0), // PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT
                    1,
                    512,
                    512,
                    0,
                    None,
                )
            };

            let handle = match handle {
                Ok(h) => h,
                Err(e) => {
                    error!("[IPC] Failed to create named pipe: {}", e);
                    thread::sleep(std::time::Duration::from_secs(1));
                    continue;
                }
            };

            let connected =
                unsafe { windows::Win32::System::Pipes::ConnectNamedPipe(handle, None) };

            if let Err(err) = connected {
                if err.code().0 != 535 {
                    // ERROR_PIPE_CONNECTED is OK (535)
                    unsafe {
                        let _ = windows::Win32::Foundation::CloseHandle(handle);
                    }
                    continue;
                }
            }

            let file = unsafe { std::fs::File::from_raw_handle(handle.0 as *mut _) };
            let reader = BufReader::new(file);
            for line in reader.lines().map_while(Result::ok) {
                debug!("[IPC] Received: {}", line);
                if let Ok(parsed) = serde_json::from_str::<CliArgs>(&line) {
                    send_to_queue(parsed);
                } else {
                    let parts: Vec<String> =
                        line.split_whitespace().map(|s| s.to_string()).collect();
                    let plain_args = CliArgs::parse_from_vec(&parts);
                    send_to_queue(plain_args);
                }
            }
        }
    });
}

// ── Unix: Unix Domain Socket ───────────────────────────────────
#[cfg(unix)]
fn socket_path() -> std::path::PathBuf {
    dirs::runtime_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("handy-egui-prototype.sock")
}

#[cfg(unix)]
pub fn try_send_to_existing(args: &CliArgs) -> bool {
    use std::os::unix::net::UnixStream;
    match UnixStream::connect(socket_path()) {
        Ok(mut stream) => {
            if let Ok(serialized) = serde_json::to_string(args) {
                let _ = stream.write_all(serialized.as_bytes());
                let _ = stream.write_all(b"\n");
                let _ = stream.flush();
                info!("[IPC] Sent CLI arguments to existing instance: {:?}", args);
                true
            } else {
                false
            }
        }
        Err(_) => false,
    }
}

#[cfg(unix)]
pub fn start_listener() {
    use std::os::unix::net::UnixListener;
    let path = socket_path();
    let _ = std::fs::remove_file(&path);

    thread::spawn(move || {
        let listener = match UnixListener::bind(&path) {
            Ok(l) => l,
            Err(e) => {
                error!("[IPC] Failed to bind socket: {e}");
                return;
            }
        };
        for stream in listener.incoming().flatten() {
            let reader = BufReader::new(stream);
            thread::spawn(move || {
                for line in reader.lines().map_while(Result::ok) {
                    debug!("[IPC] Received: {line}");
                    if let Ok(parsed) = serde_json::from_str::<CliArgs>(&line) {
                        send_to_queue(parsed);
                    } else {
                        let parts: Vec<String> =
                            line.split_whitespace().map(|s| s.to_string()).collect();
                        let plain_args = CliArgs::parse_from_vec(&parts);
                        send_to_queue(plain_args);
                    }
                }
            });
        }
    });
}
