# Handy — Миграция с Tauri/React на egui (eframe)

Этот каталог содержит детальные планы по каждой фазе миграции.

## Общая сводка

| Фаза | Файл | Недель | Статус |
|------|------|--------|--------|
| 0 — Прототип | [phase-0-prototype.md](phase-0-prototype.md) | 1 | ⬜ |
| 1 — Инфраструктура | [phase-1-infrastructure.md](phase-1-infrastructure.md) | 2 | ⬜ |
| 2 — Overlay окно | [phase-2-overlay.md](phase-2-overlay.md) | 1 | ⬜ |
| 3 — UI компоненты | [phase-3-ui-components.md](phase-3-ui-components.md) | 5–6 | ⬜ |
| 4 — Onboarding | [phase-4-onboarding.md](phase-4-onboarding.md) | 0.5 | ⬜ |
| 5 — Удаление Tauri | [phase-5-remove-tauri.md](phase-5-remove-tauri.md) | 1 | ⬜ |
| 6 — Тест и деплой | [phase-6-test-deploy.md](phase-6-test-deploy.md) | 1–2 | ⬜ |
| **Итого** | | **11.5–13.5** | |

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
- `src-tauri/src/shortcut/` — глобальные хоткеи
- `src-tauri/src/clipboard.rs`
- `src-tauri/src/cli.rs`
- `src-tauri/src/signal_handle.rs`

## Новый стек

```
eframe 0.31 (egui + wgpu)
tray-icon 0.17 + muda 0.15
rust-i18n 3
poll-promise 0.6
dirs 5
single-instance 0.3
auto-launch 0.5
self-update 0.41
```
