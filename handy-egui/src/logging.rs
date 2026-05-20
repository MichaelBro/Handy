use std::path::{Path, PathBuf};
use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::{fmt, prelude::*, EnvFilter};

/// Get the log files directory path.
pub fn get_logs_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            return Path::new(&local_app_data).join("Handy").join("logs");
        }
    }
    dirs::config_dir()
        .unwrap_or_default()
        .join("Handy")
        .join("logs")
}

/// Initialize tracing with both file rotation (daily rolling appender) and standard output.
/// Returns a WorkerGuard which must be held to prevent log flusher thread from exiting.
pub fn init_logging(debug_mode: bool) -> WorkerGuard {
    let logs_dir = get_logs_dir();
    let file_appender = tracing_appender::rolling::daily(logs_dir, "handy.log");
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);

    let filter_str = if debug_mode {
        "handy_egui=trace,handy_core=trace,info"
    } else {
        "handy_egui=info,handy_core=info,warn"
    };
    let env_filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(filter_str));

    // File logging layer (disable colors)
    let file_layer = fmt::layer().with_ansi(false).with_writer(non_blocking);

    // Stdout logging layer
    let stdout_layer = fmt::layer().with_writer(std::io::stdout);

    tracing_subscriber::registry()
        .with(env_filter)
        .with(file_layer)
        .with(stdout_layer)
        .init();

    tracing::info!(
        "Tracing logger successfully initialized. Logs stored in {:?}",
        get_logs_dir()
    );
    guard
}
