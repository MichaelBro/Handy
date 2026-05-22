# AGENTS.md

This file provides guidance to AI coding assistants working with code in this repository.

## Development Commands

**Prerequisites:**

- [Rust](https://rustup.rs/) (latest stable)

**Core Development:**

```bash
# Run in development mode
cargo run

# Build for production
cargo build --release
```

**Linting and Formatting (run before committing):**

```bash
cargo fmt                  # Format all Rust code
cargo clippy               # Run Clippy lints
cargo check                # Validate compilation
```

**Model Setup (Required for Development):**

```bash
mkdir -p resources/models
curl -o resources/models/silero_vad_v4.onnx https://blob.handy.computer/silero_vad_v4.onnx
```

For detailed platform-specific build setup, see [BUILD.md](BUILD.md).

## Architecture Overview

Handy is a cross-platform desktop speech-to-text application built with **egui** and **eframe** (pure Rust architecture, eliminating Tauri and React).

### Code Structure (src/)

- `main.rs` - Main entry point, sets up the Tokio runtime, initializes the Egui app, system tray, and runs the event channel polling loop.
- `app.rs` - Core egui application struct (`HandyApp`) and UI render loop. Coordinates view states (onboarding, main panel, settings, etc.) and processes background events.
- `context.rs` - Central app context (`HandyContext`) wrapping shared managers and settings so components can access them easily.
- `events.rs` - Central backend-to-frontend event enum (`AppEvent`).
- `onboarding.rs` - Renders the first-run experience: accessibility permission checks, model download selection, and configuration.
- `overlay.rs` - Renders the platform-specific visual recording overlay (always-on-top, click-through window).
- `tray.rs` - Cross-platform system tray menu and status icon.
- `settings_store.rs` - Persistence and handling of app configurations.
- `actions.rs` - Handles triggers (start/stop/cancel recording, settings toggles) and clipboard operations.
- `transcription_coordinator.rs` - Manages Whisper/Parakeet pipeline operations, coordinate audio capture and text parsing.
- `clipboard.rs` - Systems clipboard integration using the `arboard` library.
- `shortcut/` - Global keyboard shortcut handling using `rdev`.
- `managers/` - Core backend logical managers:
  - `audio.rs` - Audio recording and device enumeration.
  - `model.rs` - Whisper/Parakeet model downloading and management.
  - `transcription.rs` - Local ML speech-to-text inference pipeline.
  - `history.rs` - SQLite database wrapper for storing transcription history.
- `audio_toolkit/` - Low-level audio utilities (resampling, silero Voice Activity Detection).
- `ui/` - egui visual sections:
  - `sections/` - Individual settings tabs (audio, models, history, behavior, onboarding, overlay).
  - `theme.rs` - The app's visual identity (modern dark theme, harmonic colors, premium typography, custom widget extensions).

### Key Architecture Patterns

**Central Manager Pattern:** Backend services are encapsulated in robust manager structs (`AudioRecordingManager`, `ModelManager`, `TranscriptionManager`, `HistoryManager`) initialized at startup and shared via `Arc`.

**Thread-Safe Event Channel:** The backend communicates asynchronously with the UI via a standard `std::sync::mpsc` channel. The UI thread non-blockingly polls this channel on every frame update (`AppEvent`), reacting to mic level updates, overlay commands, or download progress.

**State Flow:** Persistent changes are committed to `settings_store.rs` and applied instantly across modules via shared references.

**Unified Core Stack:**
- `egui` & `eframe` - Immediate-mode UI layout and platform shell integration.
- `whisper-rs` - Local speech recognition with Whisper models.
- `transcribe-rs` - CPU-optimized speech recognition with Parakeet, SenseVoice, Moonshine, and GigaAM models.
- `cpal` - Cross-platform audio I/O.
- `vad-rs` - Voice Activity Detection.
- `rdev` - Global keyboard shortcuts and system events.
- `rubato` - Audio resampling.
- `rodio` - Audio playback for feedback sounds.

## Internationalization (i18n)

All user-facing strings must use internationalization powered by `rust-i18n`.

**Adding new text:**
1. Open the English translation file: `locales/en.json`.
2. Add your translation key and value in flat JSON format.
3. Access it in the UI codebase using the `t!` macro: `rust_i18n::t!("key.path")` or `t!("key.path")`.

Translation locales are located under:
```
locales/
├── en.json            # English (source)
├── de.json            # German
├── es.json            # Spanish
├── ru.json            # Russian
└── ...
```

## CLI Parameters

Handy supports command-line parameters on all platforms for integration with scripts, window managers, and autostart configurations.

| Flag                     | Description                                                    |
| ------------------------ | -------------------------------------------------------------- |
| `--toggle-transcription` | Toggle recording on/off on a running instance                  |
| `--toggle-post-process`  | Toggle recording with post-processing on/off                   |
| `--cancel`               | Cancel the current operation on a running instance             |
| `--start-hidden`         | Launch without showing the main window (tray icon visible)     |
| `--no-tray`              | Launch without system tray (closing window quits the app)      |
| `--debug`                | Enable debug mode with verbose (Trace) logging                 |

## Platform Notes

- **macOS**: Apple Silicon Metal acceleration, accessibility permissions required for global hotkeys.
- **Windows**: Vulkan/DirectX backend acceleration, portable-mode auto-detection.
- **Linux**: OpenBLAS/Vulkan acceleration, Wayland global hotkey bindings through custom signals (`SIGUSR1` and `SIGUSR2`).

## Code Style

- Run `cargo fmt` and `cargo clippy` before committing code.
- Avoid `.unwrap()` in production; write robust error handling using `anyhow` or standard `Result` wrappers.
- Keep egui components modularized and utilize custom widgets in `src/ui/theme.rs` to maintain the premium dark mode look.
