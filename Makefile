# Handy Unified Makefile
# Manage both Egui prototype and Tauri application development

.PHONY: all run-egui build-egui release-egui fmt-egui clippy-egui run-tauri build-tauri install help

# Default target: show help
all: help

# ── EGUI PROTOTYPE DEVELOPMENT ────────────────────────────────────────

## run-egui: Run the egui application in development (debug) mode
run-egui:
	cargo run --manifest-path handy-egui/Cargo.toml

## build-egui: Build the egui application in debug mode
build-egui:
	cargo build --manifest-path handy-egui/Cargo.toml

## release-egui: Build the egui application in optimized release mode
release-egui:
	cargo build --release --manifest-path handy-egui/Cargo.toml

## fmt-egui: Format the egui prototype code
fmt-egui:
	cargo fmt --manifest-path handy-egui/Cargo.toml --all

## clippy-egui: Run clippy static analysis on the egui prototype
clippy-egui:
	cargo clippy --manifest-path handy-egui/Cargo.toml --all-targets -- -D warnings


# ── TAURI MAIN APP DEVELOPMENT ────────────────────────────────────────

## install: Install all frontend node package dependencies via Bun
install:
	bun install

## run-tauri: Start the Tauri application in development mode
run-tauri:
	bun run tauri dev

## build-tauri: Build the Tauri application for production
build-tauri:
	bun run tauri build

## format-tauri: Format the frontend and backend of the Tauri project
format-tauri:
	bun run format


# ── GENERAL HELP ──────────────────────────────────────────────────────

## help: Show this help message
help:
	@echo Unified Development Commands for Handy
	@echo =======================================
	@echo Available commands:
	@echo   Egui App (Desktop Rust Prototype):
	@echo     run-egui      - Run the egui application in development mode
	@echo     build-egui    - Build the egui application in debug mode
	@echo     release-egui  - Build the egui application in optimized release mode
	@echo     fmt-egui      - Format the egui prototype code
	@echo     clippy-egui   - Run clippy static analysis on the egui prototype
	@echo
	@echo   Tauri App (React + Rust Desktop App):
	@echo     install       - Install all frontend dependencies via Bun
	@echo     run-tauri     - Start the Tauri application in development mode
	@echo     build-tauri   - Build the Tauri application for production
	@echo     format-tauri  - Format the frontend/backend codebase
