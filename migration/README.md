# Handy — Миграция с Tauri/React на egui (eframe)

Этот каталог содержит детальные планы по каждой фазе миграции.

## Общая сводка

| Фаза | Файл | Недель | Статус |
|------|------|--------|--------|
| 0 — Прототип | [phase-0-prototype.md](phase-0-prototype.md) | 1 | ✅ |
| 1 — Инфраструктура | [phase-1-infrastructure.md](phase-1-infrastructure.md) | 2–3 | ⬜ |
| 2 — Overlay окно | [phase-2-overlay.md](phase-2-overlay.md) | 1 | ⬜ |
| 3 — UI компоненты | [phase-3-ui-components.md](phase-3-ui-components.md) | 7–8 | ⬜ |
| 4 — Onboarding | [phase-4-onboarding.md](phase-4-onboarding.md) | 0.5 | ⬜ |
| 5 — Удаление Tauri | [phase-5-remove-tauri.md](phase-5-remove-tauri.md) | 1.5–2 | ⬜ |
| 6 — Тест и деплой | [phase-6-test-deploy.md](phase-6-test-deploy.md) | 1–2 | ⬜ |
| **Итого** | | **14–17.5** | |

## Что меняется

**Удаляется:**
- Tauri 2.x + WebView2
- React + TypeScript + Vite
- `bun`, `node_modules`, `package.json`
- `src/` (весь фронтенд)
- `bindings.ts` (tauri-specta)

**Остаётся без изменений:**
- `src-tauri/src/managers/` — Audio, Model, Transcription, History
- `src-tauri/src/audio_toolkit/` — VAD, resampling
- `src-tauri/src/llm_client.rs` — LLM API клиент
- `src-tauri/src/audio_feedback.rs` — звуковая обратная связь
- `src-tauri/src/cli.rs`

**Требует рефакторинга (убрать зависимости от Tauri):**
- `src-tauri/src/shortcut/` — глобальные хоткеи (удалить `tauri_impl.rs`, адаптировать `handy_keys.rs`)
- `src-tauri/src/clipboard.rs` (23 KB) — заменить `tauri-plugin-clipboard-manager` на `arboard`
- `src-tauri/src/signal_handle.rs` — заменить `AppHandle` на каналы
- `src-tauri/src/actions.rs` (28 KB) — убрать Tauri IPC, интегрировать напрямую
- `src-tauri/src/transcription_coordinator.rs` (7 KB) — адаптировать под каналы
- `src-tauri/src/overlay.rs` (15 KB) — полная замена на egui Viewport
- `src-tauri/src/tray.rs` + `tray_i18n.rs` — замена на `tray-icon` + `muda`
- `src-tauri/src/settings.rs` (32 KB) — убрать `tauri-plugin-store`, `specta`
- `src-tauri/src/portable.rs` (6 KB) — адаптировать пути
- `src-tauri/src/apple_intelligence.rs` — оставить (macOS only)

## Новый стек

```
eframe 0.31 (egui + wgpu)
egui_extras 0.31
tray-icon 0.17 + muda 0.15
rust-i18n 3
poll-promise 0.6
dirs 5
single-instance 0.3
auto-launch 0.5
self-update 0.41
arboard 3                  # замена tauri-plugin-clipboard-manager
rfd 0.15                   # замена tauri-plugin-dialog (подтверждения, выбор файлов)
open 5                     # замена tauri-plugin-opener
env_logger 0.11            # замена tauri-plugin-log
image 0.25                 # загрузка иконок для трея
```
