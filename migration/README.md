# Handy — Миграция с Tauri/React на egui (eframe)

Этот каталог содержит детальные планы по каждой фазе миграции.

## Общая сводка

| Фаза | Файл | Недель | Статус |
|------|------|--------|--------|
| 0 — Прототип | [phase-0-prototype.md](phase-0-prototype.md) | 1 | ✅ |
| 1 — Инфраструктура | [phase-1-infrastructure.md](phase-1-infrastructure.md) | 2–3 | ✅ |
| 2 — Overlay окно | [phase-2-overlay.md](phase-2-overlay.md) | 1 | ✅ |
| 3 — UI компоненты | [phase-3-ui-components.md](phase-3-ui-components.md) | 7–8 | ✅ |
| 4 — Onboarding | [phase-4-onboarding.md](phase-4-onboarding.md) | 0.5 | ✅ |
| 5 — Удаление Tauri | [phase-5-remove-tauri.md](phase-5-remove-tauri.md) | 1.5–2 | ⬜ |
| 6 — Тест и деплой | [phase-6-test-deploy.md](phase-6-test-deploy.md) | 1–2 | ⬜ |
| **Итого** | | **14–17.5** | |

## Что выполнено

### ✅ Фаза 0 — Прототип (`handy-egui`)

Создан каркас нового приложения `handy-egui` на базе `eframe 0.31`:

- Загрузка и сохранение настроек (`handy-core` settings store, совместимость с legacy Tauri-store)
- Автозапуск (`auto-launch`)
- Системный трей (`tray-icon` + `muda`) с динамическим меню и поддержкой тем иконок (Light / Dark / Colored)
- Локализация (`rust-i18n 3`) с поддержкой EN, RU, DE и других языков
- Межпроцессное взаимодействие (Named Pipes / Unix Socket) — Single-Instance, форвардинг CLI-аргументов
- CLI-параметры: `--toggle-transcription`, `--toggle-post-process`, `--cancel`, `--start-hidden`, `--no-tray`, `--debug`
- Шрифт Inter + fallback-шрифты (emoji, CJK, Arabic) через `font-kit`
- Рендеринг через wgpu (Vulkan / DirectX 12 / Metal)
- Фикс: 64 МБ стека на Windows через `.cargo/config.toml` (`/STACK:67108864`) для обхода `STATUS_STACK_OVERFLOW` в debug-сборках на wgpu/Vulkan

### ✅ Фаза 1 — Инфраструктура

- Панель верификации настроек (раздел 1): отображение, редактирование и сохранение `AppSettings`
- Панель трея (раздел 2): симуляция состояний Idle / Recording / Transcribing, переключение тем
- Панель i18n (раздел 3): переключение языка, отображение локализованных строк в реальном времени
- Панель IPC (раздел 4): логирование входящих команд с форвардинга
- Панель шрифтов (раздел 5): верификация multi-script рендеринга (Latin, Cyrillic, Japanese, Arabic, Emoji)
- Политика скрытия окна в трей: `CancelClose` + `Visible(false)`

### ✅ Фаза 2 — Overlay окно

Реализован нативный `egui` Viewport-оверлей (`show_viewport_immediate`) в замену устаревшего Tauri `WebviewWindow`:

- **`src/overlay.rs`** — новый модуль:
  - `OverlayState`: `Hidden`, `Recording`, `Transcribing`, `Processing`
  - `OverlayCommand`: `Show(OverlayState)`, `Hide`, `UpdateLevels(Vec<f32>)`
  - Плавное затухание через линейную интерполяцию `fade_alpha → target_alpha` (×0.15 за кадр)
  - Нативное определение монитора под курсором без `AppHandle`:
    - Windows: `GetCursorPos` + `MonitorFromPoint` + `GetMonitorInfoW`
    - macOS: `NSEvent::mouseLocation()` + `NSScreen::screens()`
  - Принудительный `HWND_TOPMOST` на Windows (`FindWindowW` + `SetWindowPos`) каждый кадр
  - Премиум UI: тёмный глассморфизм-капсул (`CornerRadius::same(18)`), 16-барный waveform визуализатор, spinner
  - Локализованные лейблы: `rust_i18n::t!("overlay.transcribing")` / `"overlay.processing"`
- **`src/main.rs`** — интеграция:
  - `overlay`, `overlay_rx`, `overlay_tx`, `simulate_audio` поля в `ProtoApp`
  - IPC и события трея отправляют `OverlayCommand` в канал
  - Фикс throttling: ранний `return` (100 мс) только если окно скрыто И оверлей полностью затух — иначе 16 мс для плавной анимации
  - **Раздел 2.5** — панель симуляции оверлея:
    - Кнопки: Hide / Recording / Transcribing / Processing
    - Чекбокс "Simulate Audio Levels" — 16 синусоидальных баров
    - Radio: позиция оверлея (None / Top / Bottom) с сохранением в настройки

### ✅ Фаза 3 — UI компоненты (handy-egui)

Реализованы все 7 разделов настроек и вспомогательные виджеты UI в `handy-egui` на базе заглушек менеджеров (`AudioManagerTrait`, `ModelManagerTrait`, `HistoryManagerTrait`):

- **7 полноценных панелей настроек**:
  - **General (Общие)**: Выбор языка с поддержкой i18n, переключение темы (Dark/Light/System) и переключение автозапуска.
  - **Audio (Аудио)**: Выбор устройств ввода/вывода, регулировка чувствительности VAD, переключение системных звуков и визуализатор уровня аудио.
    - Добавлен анимированный HSL холст с волновым графиком (waveform visualizer) для красивого отображения аудиосигнала.
  - **Model (Модель)**: Выбор моделей Whisper, отображение статусов (Not Downloaded, Downloaded, Downloading, Active).
    - Реализована симуляция скачивания в фоновом потоке с поддержкой прерывания загрузки. Отмена операции корректно останавливает поток через коллбек обратного вызова `Fn(f32) -> bool` (посредством дропа receiver'а канала).
  - **Shortcuts (Горячие клавиши)**: Настройка глобального хоткея для диктовки с поддержкой push-to-talk.
    - Разработан кастомный виджет записи ярлыков (`shortcut_recorder.rs`), поддерживающий отслеживание модификаторов и фильтрацию клавиши `Escape` для отмены записи без привязки её как хоткея.
  - **History (История)**: Список прошлых транскрипций.
    - Реализована таблица со стильными чередующимися полосами (striped rows), поддержкой прокрутки и мгновенным копированием текста в буфер обмена.
  - **Post-Process (Пост-обработка)**: Настройка промпта, переключение перевода, выбор LLM провайдера и ввод API ключа с маскированием символов.
  - **Advanced (Дополнительно)**: Расширенные параметры производительности, выбор аппаратного ускорения, опции автоотправки результатов и интерактивный CRUD-виджет (добавление и удаление чипов/тегов) для кастомных слов Whisper.
- **Интеграция и архитектура**:
  - Полное разделение `main.rs` на модули: `app.rs`, `managers/`, `ui/sidebar.rs`, `ui/footer.rs`, `ui/widgets/` и `ui/sections/`.
  - Устранены все предупреждения компилятора (`cargo check` и `cargo clippy` выполняются успешно и без предупреждений).

### ✅ Фаза 4 — Onboarding

- Реализован экран приветствия и настройки для первого запуска (Onboarding)
- **Нативные проверки разрешений**:
  - macOS: Доступ к микрофону через `AVFoundation` и доступность (Accessibility) через `ApplicationServices`
  - Windows: Использование WinRT `DeviceAccessInformation` для проверки доступа к микрофону
- **Динамический интерфейс**: Автоматическое обновление UI без перезагрузки (polling) при выдаче прав в системных настройках
- Выбор скачиваемой модели с наглядной меткой "⭐ Recommended"
- Автоматический переход к главному окну после старта загрузки модели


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
- `src-tauri/src/overlay.rs` (15 KB) — полная замена на egui Viewport ✅ _выполнено в Phase 2_
- `src-tauri/src/tray.rs` + `tray_i18n.rs` — замена на `tray-icon` + `muda` ✅ _выполнено в Phase 1_
- `src-tauri/src/settings.rs` (32 KB) — убрать `tauri-plugin-store`, `specta` ✅ _выполнено в Phase 0_
- `src-tauri/src/portable.rs` (6 KB) — адаптировать пути
- `src-tauri/src/apple_intelligence.rs` — оставить (macOS only)

## Новый стек

```
eframe 0.31 (egui + wgpu)
egui_extras 0.31
tray-icon 0.19 + muda 0.15
rust-i18n 3
poll-promise 0.6
dirs 5
single-instance 0.3
auto-launch 0.4
self-update 0.41
arboard 3                  # замена tauri-plugin-clipboard-manager
rfd 0.15                   # замена tauri-plugin-dialog (подтверждения, выбор файлов)
open 5                     # замена tauri-plugin-opener
tracing + tracing-appender # замена tauri-plugin-log
image 0.25                 # загрузка иконок для трея
windows 0.58               # Windows GDI / WinMsg API (monitor bounds, HWND_TOPMOST)
objc2 + objc2-app-kit      # macOS NSScreen / NSEvent API
```

## Запуск прототипа (Makefile)

Для удобства сборки, проверки и запуска прототипа добавлены файлы `Makefile`.

### Запуск из корневого каталога проекта:
* `make run-egui` — Запустить прототип Egui в режиме разработки (debug)
* `make build-egui` — Собрать прототип Egui в режиме отладки
* `make release-egui` — Собрать оптимизированный релиз Egui
* `make fmt-egui` — Отформатировать код прототипа Egui
* `make clippy-egui` — Запустить линтер Clippy на прототипе Egui
* `make run-tauri` — Запустить существующее Tauri-приложение в режиме разработчика

### Запуск из каталога `handy-egui`:
* `make run` — Запустить приложение в режиме разработки
* `make run-release` — Запустить оптимизированную релизную сборку
* `make build` — Собрать приложение в режиме отладки
* `make release` — Собрать релизную версию
* `make clippy` — Запустить clippy-проверки
* `make fmt` — Отформатировать исходный код
* `make send-toggle` — Отправить команду `--toggle-transcription` через IPC (Named Pipes / Unix Sockets)
* `make send-cancel` — Отправить команду `--cancel` через IPC
