# Makefile for Handy Egui Prototype
# Targets are designed to run cargo commands for the egui-based desktop application.

.PHONY: all run run-release build release check clippy fmt clean send-toggle send-cancel help

# Default target: show help
all: help

## run: Run the egui application in development (debug) mode
run:
	cargo run

## run-release: Run the egui application in optimized release mode
run-release:
	cargo run --release

## build: Build the egui application in debug mode
build:
	cargo build

## release: Build the egui application in optimized release mode
release:
	cargo build --release

## check: Check the code for compiler errors without building
check:
	cargo check

## clippy: Run clippy static analysis lints
clippy:
	cargo clippy --all-targets -- -D warnings

## fmt: Format the codebase using cargo fmt
fmt:
	cargo fmt --all

## clean: Clean the target build directory
clean:
	cargo clean

## send-toggle: IPC test - send toggle-transcription command to a running instance
send-toggle:
	cargo run -- --send "--toggle-transcription"

## send-cancel: IPC test - send cancel command to a running instance
send-cancel:
	cargo run -- --send "--cancel"

## help: Show this help message
help:
	@echo Handy Egui Prototype Makefile
	@echo =============================
	@echo Available commands:
	@echo   run           - Run the egui application in development (debug) mode
	@echo   run-release   - Run the egui application in optimized release mode
	@echo   build         - Build the egui application in debug mode
	@echo   release       - Build the egui application in optimized release mode
	@echo   check         - Check the code for compiler errors without building
	@echo   clippy        - Run clippy static analysis lints
	@echo   fmt           - Format the codebase using cargo fmt
	@echo   clean         - Clean the target build directory
	@echo   send-toggle   - IPC test: send toggle-transcription command to a running instance
	@echo   send-cancel   - IPC test: send cancel command to a running instance
