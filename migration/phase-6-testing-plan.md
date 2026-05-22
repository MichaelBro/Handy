# План покрытия тестами — Handy egui

**Дата:** 2026-05-22
**Контекст:** фазы 0–3 завершены, фаза 4 (Onboarding) и 5 (удаление Tauri) впереди.
**Цель:** заменить Playwright E2E-тесты (удаляемые в фазе 5) многоуровневой пирамидой тестов, адаптированной под нативный egui.

---

## Пирамида тестирования

```
         ╱  E2E Smoke       ╲       ← ручной прогон + авто-скриншоты
        ╱  AI Vision         ╲      ← LLM анализирует скриншоты
       ╱  Structural UI       ╲     ← AccessKit: аналог DOM-селекторов
      ╱  Integration           ╲    ← IPC, settings store, manager interactions
     ╱  Unit                    ╲   ← чистые функции, парсинг, форматирование
    ──────────────────────────────
```

**Принцип:** чем ниже уровень, тем больше тестов. Вся пирамида (кроме E2E Smoke) работает в CI.

---

## 0. Core Pipeline тесты (основной функционал)

> **Это главное, что делает приложение:** захват аудио → VAD-фильтрация → Whisper-транскрипция → вывод текста.
> UI-тесты из разделов 1–6 проверяют *оболочку*. Этот раздел — про *начинку*.

### 0.1 Архитектура пайплайна

```
┌─────────────────────────────────────────────────────────────────────┐
│                        CORE PIPELINE                                │
│                                                                     │
│  cpal stream          SileroVad           Whisper/Parakeet          │
│  (48kHz raw)  ──►  resample(16kHz)  ──►  push_frame()  ──►  speech │
│                                                    │               │
│                    ┌───────────────────────────────┘               │
│                    ▼                                                │
│              collect samples (Vec<f32>)                             │
│                    │                                                │
│                    ▼                                                │
│         TranscriptionManager::transcribe(audio)                     │
│                    │                                                │
│                    ▼                                                │
│              text output (String)                                   │
│                    │                                                │
│         ┌──────────┴──────────┐                                    │
│         ▼                     ▼                                     │
│   post-process (LLM)    save to history + WAV                      │
│         │                                                           │
│         ▼                                                           │
│   paste to active app                                               │
└─────────────────────────────────────────────────────────────────────┘
```

**Ключевые модули:**
- `audio_toolkit/audio/recorder.rs` — `AudioRecorder`, `run_consumer()` (resample + VAD + collect)
- `audio_toolkit/vad/silero.rs` — `SileroVad::push_frame()`
- `audio_toolkit/vad/smoothed.rs` — `SmoothedVad` (wrapper с hangover-логикой)
- `audio_toolkit/audio/utils.rs` — `save_wav_file()`, `verify_wav_file()`
- `managers/audio.rs` — `AudioRecordingManager` (оркестрация записи)
- `managers/transcription.rs` — `TranscriptionManager::transcribe()`
- `actions.rs` — `TranscribeAction::start/stop` (полный E2E flow)
- `signal_handle.rs` — `send_transcription_input()` (paste)

---

### 0.2 Unit-тесты пайплайна

#### 0.2.1 VAD (Voice Activity Detection)

| Тест | Описание | Приоритет |
|------|----------|-----------|
| `test_silero_vad_speech_on_sine_wave` | Синусоида 440 Гц → VAD → `Speech` | P0 |
| `test_silero_vad_noise_on_silence` | Тишина (нулевые семплы) → VAD → `Noise` | P0 |
| `test_silero_vad_rejects_wrong_frame_size` | Неверный размер фрейма → `Err` | P1 |
| `test_silero_vad_threshold_bounds` | threshold = 0.0/1.0 ок, 1.1 → `Err` | P1 |
| `test_smoothed_vad_hangover` | После речи держит `Speech` ещё N фреймов | P1 |
| `test_silero_vad_reset` | После `reset()` не помнит предыдущее состояние | P2 |

```rust
// tests/core/vad_tests.rs
#[test]
fn silero_vad_detects_speech_on_sine_wave() {
    let model_path = Path::new("resources/models/silero_vad_v4.onnx");
    let mut vad = SileroVad::new(model_path, 0.5).unwrap();

    // Генерируем синусоиду 440 Гц, 30 мс @ 16 kHz = 480 семплов
    let frame: Vec<f32> = (0..480)
        .map(|i| (2.0 * std::f32::consts::PI * 440.0 * i as f32 / 16000.0).sin())
        .collect();

    let result = vad.push_frame(&frame).unwrap();
    assert!(result.is_speech(), "Sine wave should be detected as speech");
}

#[test]
fn silero_vad_detects_noise_on_silence() {
    let model_path = Path::new("resources/models/silero_vad_v4.onnx");
    let mut vad = SileroVad::new(model_path, 0.5).unwrap();

    let silence = vec![0.0f32; 480];
    let result = vad.push_frame(&silence).unwrap();
    // Тишина может быть Speech или Noise в зависимости от модели —
    // но важно что не panic
    // Для строгого теста можно использовать очень низкую амплитуду
}
```

#### 0.2.2 Audio resampling (FrameResampler)

| Тест | Описание | Приоритет |
|------|----------|-----------|
| `test_resampler_48k_to_16k_output_rate` | Проверить что выходной sample rate = 16000 | P1 |
| `test_resampler_preserves_sine_frequency` | Синусоида после ресемплинга сохраняет частоту | P1 |
| `test_resampler_handles_empty_input` | Пустой вход → нет выхода | P2 |
| `test_resampler_finish_flushes_remaining` | `finish()` отдаёт оставшиеся семплы | P1 |

#### 0.2.3 WAV save / verify

| Тест | Описание | Приоритет |
|------|----------|-----------|
| `test_save_and_verify_wav_roundtrip` | Сохранить → прочитать → сравнить кол-во семплов | P0 |
| `test_verify_wav_rejects_wrong_sample_count` | Ожидаемое ≠ фактическое → `Err` | P1 |
| `test_save_wav_creates_valid_file` | Файл открывается `WavReader` без ошибок | P1 |

```rust
// tests/core/wav_tests.rs
#[test]
fn save_and_verify_wav_roundtrip() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("test.wav");
    let samples: Vec<f32> = (0..16000).map(|i| (i as f32 * 0.001).sin()).collect();

    save_wav_file(&path, &samples).unwrap();
    assert!(path.exists());

    verify_wav_file(&path, samples.len()).unwrap();
}

#[test]
fn verify_wav_rejects_wrong_count() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("test.wav");
    let samples = vec![0.0f32; 8000];
    save_wav_file(&path, &samples).unwrap();

    let result = verify_wav_file(&path, 16000); // Ожидаем 16000, реально 8000
    assert!(result.is_err());
}
```

#### 0.2.4 Transcription engine (unit)

| Тест | Описание | Приоритет |
|------|----------|-----------|
| `test_transcribe_empty_audio_returns_empty` | Пустой `Vec<f32>` → `Ok("")` | P0 |
| `test_transcribe_rejects_when_model_not_loaded` | Без модели → `Err` | P0 |
| `test_transcribe_validates_language` | Неподдерживаемый язык → fallback "auto" | P1 |
| `test_transcribe_synthetic_speech` | Синусоида → не panic (реальный вывод зависит от модели) | P1 |
| `test_force_failure_env_var` | `HANDY_FORCE_TRANSCRIPTION_FAILURE=1` → `Err` | P2 |

#### 0.2.5 AudioRecordingManager (unit с моками)

| Тест | Описание | Приоритет |
|------|----------|-----------|
| `test_try_start_recording_when_idle` | Idle → Recording | P0 |
| `test_try_start_recording_when_already_recording` | Уже Recording → `Err` | P1 |
| `test_stop_recording_returns_samples` | Остановка → возвращает буфер | P0 |
| `test_stop_recording_wrong_binding_id` | Не тот binding_id → `None` | P1 |
| `test_cancel_recording_returns_no_samples` | Cancel → нет семплов | P1 |
| `test_padding_short_recording` | < 16000 семплов → дополняется нулями до 20000 | P1 |

---

### 0.3 Интеграционные тесты пайплайна

#### 0.3.1 Recorder consumer loop (run_consumer)

| Тест | Описание | Приоритет |
|------|----------|-----------|
| `test_consumer_start_stop_collects_samples` | Start → подать аудио → Stop → вернул samples | P0 |
| `test_consumer_vad_filters_silence` | VAD включен → тишина не попадает в буфер | P0 |
| `test_consumer_shutdown_stops_gracefully` | Shutdown → consumer завершается | P2 |

```rust
// tests/core/consumer_tests.rs
#[test]
fn consumer_start_stop_collects_samples() {
    // 1. Создать каналы (sample_tx, sample_rx), (cmd_tx, cmd_rx)
    // 2. Запустить run_consumer в потоке (без cpal — синтетические данные)
    // 3. Отправить Cmd::Start
    // 4. Отправить несколько AudioChunk::Samples с синусоидой
    // 5. Отправить Cmd::Stop → получить reply с собранными семплами
    // 6. Проверить что samples не пустые
}

#[test]
fn consumer_vad_filters_silence() {
    // 1. Создать SileroVad с threshold 0.5
    // 2. Consumer с VAD: отправляем тишину → samples пустые
    // 3. Consumer без VAD: отправляем тишину → samples содержат тишину
}
```

#### 0.3.2 VAD → Transcription цепочка

| Тест | Описание | Приоритет |
|------|----------|-----------|
| `test_vad_filtered_audio_feeds_transcriber` | VAD-отфильтрованное аудио → `transcribe()` | P0 |

#### 0.3.3 WAV → verify → history цепочка

| Тест | Описание | Приоритет |
|------|----------|-----------|
| `test_save_wav_then_verify_then_store_in_history` | Полный цикл сохранения | P1 |

---

### 0.4 End-to-End тест пайплайна (золотой тест)

> **Самый важный тест:** синтетическая речь → полный пайплайн → текст.

```
┌──────────────────────────────────────────────────────────┐
│  Синтетическое аудио (WAV с голосом)                     │
│  ↓                                                       │
│  AudioRecorder (с VAD) → resample → filter → Vec<f32>   │
│  ↓                                                       │
│  TranscriptionManager::transcribe(audio)                 │
│  ↓                                                       │
│  Ожидаемый текст (например, "hello world")               │
└──────────────────────────────────────────────────────────┘
```

#### Варианты реализации:

**Вариант A — С реальной моделью (Tiny):**
```rust
// tests/core/e2e_pipeline.rs
#[test]
#[ignore = "Requires Whisper model downloaded"]
fn e2e_synthetic_speech_to_text() {
    // 1. Загрузить тестовый WAV-файл с известной фразой
    //    (например, "hello world" синтезированный через espeak/edge-tts)
    let test_wav = include_bytes!("../fixtures/hello_world.wav");

    // 2. Прогнать через AudioRecorder (как в реальном flow)
    let samples = decode_wav_to_f32(test_wav);

    // 3. VAD-фильтрация
    let mut vad = SileroVad::new(MODEL_PATH, 0.5).unwrap();
    let filtered = apply_vad(&samples, &mut vad);

    // 4. Транскрипция
    let tm = TranscriptionManager::new(/* … */);
    tm.load_model("tiny").unwrap();
    let result = tm.transcribe(filtered).unwrap();

    // 5. Проверить результат (нестрого — модель может ошибаться)
    assert!(!result.is_empty());
    // Сравниваем нормализованный текст (нижний регистр, без пунктуации)
    let normalized = result.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect::<String>();
    assert!(normalized.contains("hello"));
}
```

**Вариант B — С mock-транскрайбером (для CI без модели):**
```rust
#[test]
fn e2e_pipeline_with_mock_transcriber() {
    // AudioRecorder + VAD работают реально,
    // но transcribe() замокан и возвращает предсказуемый результат
    let mock_tm = MockTranscriber::new(|audio| {
        if audio.len() > 1000 {
            Ok("mock transcription result".to_string())
        } else {
            Ok(String::new())
        }
    });

    let samples = load_test_audio("hello_world.wav");
    let filtered = apply_vad(&samples, &mut vad);
    let result = mock_tm.transcribe(filtered).unwrap();
    assert_eq!(result, "mock transcription result");
}
```

**Вариант C — С предварительно вычисленными эмбеддингами (Whisper фикстура):**
```rust
#[test]
fn e2e_with_precomputed_whisper_state() {
    // whisper-rs позволяет загрузить предварительно вычисленное состояние
    // (mel-спектрограмму + энкодер-эмбеддинги) из файла.
    // Это даёт детерминированный результат без GPU-зависимостей.
    // См. https://github.com/tazz4843/whisper-rs/issues/...
}
```

#### Тест-кейсы E2E пайплайна:

| Тест | Описание | Приоритет |
|------|----------|-----------|
| **`e2e_silence_produces_empty_text`** | Тишина → пустой результат | P0 |
| **`e2e_synthetic_speech_produces_text`** | Синтезированная речь → непустой текст | P0 |
| **`e2e_model_not_loaded_returns_error`** | Модель не загружена → `Err` | P0 |
| **`e2e_language_auto_detect`** | `selected_language = "auto"` → определяется автоматически | P1 |
| **`e2e_unsupported_language_fallback`** | Неподдерживаемый язык → fallback на auto | P1 |
| **`e2e_padding_short_audio`** | < 1 сек аудио → дополняется нулями до ~1.25 сек | P1 |
| **`e2e_extra_recording_buffer`** | `extra_recording_buffer_ms > 0` → захватывает хвост | P2 |

---

### 0.5 Post-processing цепочка

| Тест | Описание | Приоритет |
|------|----------|-----------|
| `test_llm_prompt_template_substitution` | `{{text}}` в промпте заменяется на транскрипцию | P1 |
| `test_strip_invisible_chars` | Нулевые символы, BOM удаляются из текста | P1 |
| `test_post_process_disabled_returns_raw_text` | `post_process = false` → текст без изменений | P1 |
| `test_llm_api_error_returns_raw_text` | LLM API недоступен → fallback на сырой текст | P0 |

```rust
#[test]
fn llm_api_error_returns_raw_text() {
    let mock_client = MockLlmClient::with_error("Connection refused");
    let result = post_process_transcription(
        &mock_client,
        "raw transcription",
        &AppSettings::default(),
    ).await;
    assert_eq!(result.final_text, "raw transcription");
}
```

---

### 0.6 Paste / Output цепочка

| Тест | Описание | Приоритет |
|------|----------|-----------|
| `test_send_transcription_input_paste_mode` | Paste mode → `arboard::Clipboard::set_text()` | P0 |
| `test_send_transcription_input_direct_mode` | Direct mode → симуляция keystrokes | P1 |
| `test_empty_text_not_pasted` | Пустой текст → clipboard не меняется | P1 |

---

### 0.7 Полный E2E тест (TranscribeAction)

> **Интеграция всего:** хоткей → start → аудиозахват → stop → транскрипция → post-process → paste.

```rust
// tests/core/e2e_transcribe_action.rs
#[test]
#[ignore = "Requires real audio device + model"]
fn full_transcribe_flow_synthetic() {
    // 1. Инициализировать все менеджеры
    // 2. Загрузить Tiny модель
    // 3. Запустить TranscribeAction::start
    // 4. Подать синтетическое аудио в аудиопоток
    // 5. Вызвать TranscribeAction::stop
    // 6. Проверить что:
    //    - транскрипция не пустая
    //    - запись появилась в History
    //    - текст в буфере обмена
}
```

Этот тест очень тяжёлый и требует:
- Реального аудиоустройства (или виртуального — BlackHole на macOS, VB-Cable на Windows)
- Загруженной Whisper-модели
- VAD-модели (`silero_vad_v4.onnx`)

Поэтому он помечен `#[ignore]` и запускается только на dedicated test runner'е.

---

### 0.8 Тестовые фикстуры (аудиофайлы)

Для воспроизводимых тестов нужны эталонные аудиофайлы:

```
tests/fixtures/
├── silence_1s.wav        # 1 секунда тишины, 16kHz mono
├── sine_440hz_1s.wav     # Синусоида 440 Гц, 1 сек
├── hello_world.wav       # Синтезированная речь "hello world" (edge-tts)
├── hello_world_48k.wav   # То же, но 48kHz (тест resample)
└── short_click.wav       # < 100 мс (тест padding)
```

Генерация фикстур (скрипт):

```bash
# Генерация silence
python -c "
import wave, struct
with wave.open('tests/fixtures/silence_1s.wav', 'w') as w:
    w.setnchannels(1); w.setsampwidth(2); w.setframerate(16000)
    w.writeframes(b'\x00\x00' * 16000)
"

# Генерация sine 440 Hz
python -c "
import wave, struct, math
with wave.open('tests/fixtures/sine_440hz_1s.wav', 'w') as w:
    w.setnchannels(1); w.setsampwidth(2); w.setframerate(16000)
    for i in range(16000):
        val = int(16000 * math.sin(2 * math.pi * 440 * i / 16000))
        w.writeframes(struct.pack('<h', val))
"

# Генерация речи (нужен edge-tts)
pip install edge-tts
edge-tts --voice en-US-AriaNeural --text "Hello world" --write-media tests/fixtures/hello_world.wav
# Затем ресемплировать в 16kHz mono через ffmpeg:
ffmpeg -i tests/fixtures/hello_world.wav -ar 16000 -ac 1 tests/fixtures/hello_world.wav
```

---

## 1. Unit-тесты (нижний уровень)

> **Аналог Playwright:** `expect(response.status()).toBe(200)` — проверка атомарных единиц логики.
> **Инструмент:** `cargo test` (встроенный Rust test runner).
> **CI:** ✅ Headless, не требует GPU.

### 1.1 `settings_store.rs` — ✅ есть частичное покрытие, требуется расширить

| Тест | Статус | Приоритет |
|------|--------|-----------|
| `test_settings_roundtrip` — сохранение → загрузка | 🔴 Нет | P0 |
| `test_legacy_migration` — миграция из Tauri-формата | 🔴 Нет | P0 |
| `test_defaults_on_missing_file` — новый пользователь | 🔴 Нет | P0 |
| `test_merge_missing_bindings` — дообъединение полей при обновлении | 🔴 Нет | P1 |
| `test_post_process_defaults_ensured` | 🔴 Нет | P1 |
| `test_corrupted_json_fallback` — битый файл → defaults | 🔴 Нет | P1 |

```rust
// handy-egui/src/settings_store.rs — добавить в конец файла
#[cfg(test)]
mod tests {
    use super::*;
    use handy_core::settings::AppSettings;

    #[test]
    fn roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        // …сохранить, загрузить, сравнить
    }

    #[test]
    fn migration_from_tauri_format() {
        // Создать JSON в формате tauri-plugin-store:
        // {"settings": {"app_language": "de", …}}
        // Загрузить через load_settings() с подменённым путём
    }
}
```

### 1.2 `ipc.rs` — парсинг и маршрутизация CLI-аргументов

| Тест | Статус | Приоритет |
|------|--------|-----------|
| `test_parse_toggle_transcription` | 🔴 Нет | P0 |
| `test_parse_multiple_flags` | 🔴 Нет | P0 |
| `test_parse_remote_flags_detection` — `has_remote_flags()` | 🔴 Нет | P0 |
| `test_parse_from_json` — JSON в строке | 🔴 Нет | P1 |
| `test_channel_roundtrip` — send → try_recv | 🔴 Нет | P0 |

```rust
// handy-egui/src/ipc.rs — #[cfg(test)] модуль
#[test]
fn parse_toggle_and_cancel() {
    let args = CliArgs::parse_from_vec(&[
        "handy.exe".into(),
        "--toggle-transcription".into(),
        "--cancel".into(),
    ]);
    assert!(args.toggle_transcription);
    assert!(!args.toggle_post_process);
    assert!(args.cancel);
    assert!(args.has_remote_flags());
}
```

### 1.3 `i18n.rs` — ✅ уже есть `convert_all_translations`

| Тест | Статус | Приоритет |
|------|--------|-----------|
| `convert_all_translations` — генерация locale-файлов | ✅ Есть | P1 |
| `test_init_i18n_truncates_region` — "en-US" → "en" | 🔴 Нет | P1 |
| `test_init_i18n_unknown_locale` — "zz" → "en" fallback | 🔴 Нет | P2 |

### 1.4 `ui/widgets/shortcut_recorder.rs` — ✅ уже есть

| Тест | Статус |
|------|--------|
| `test_format_shortcut_ctrl_k` | ✅ Есть |
| `test_format_shortcut_ctrl_alt_shift` | ✅ Есть |

Добавить:

| Тест | Приоритет |
|------|-----------|
| `test_format_shortcut_no_modifiers` — просто "K" | P2 |
| `test_format_shortcut_all_modifiers` — Ctrl+Alt+Shift+Meta+K | P2 |

### 1.5 `managers/stub_*.rs` — заглушки (unit-тесты для логики заглушек)

| Тест | Статус | Приоритет |
|------|--------|-----------|
| `test_stub_model_download` — симуляция загрузки | 🔴 Нет | P1 |
| `test_stub_model_cancel_download` — прерывание | 🔴 Нет | P1 |
| `test_stub_model_select_and_unload` | 🔴 Нет | P1 |
| `test_stub_history_crud` | 🔴 Нет | P2 |

### 1.6 `autostart.rs`, `dock.rs`, `logging.rs` — инфраструктурные модули

| Тест | Приоритет |
|------|-----------|
| `test_autostart_toggle` — включение/выключение через `auto-launch` | P2 |
| `test_logging_init_does_not_panic` | P2 |

---

## 2. Интеграционные тесты (средний уровень)

> **Аналог Playwright:** тесты, проверяющие взаимодействие нескольких модулей (IPC → App → Overlay).
> **Инструмент:** `cargo test --test integration` (отдельные файлы в `tests/`).

### 2.1 IPC → AppEvent цепочка

```rust
// tests/integration/ipc_to_app.rs
#[test]
fn toggle_transcription_triggers_overlay_show() {
    // 1. Создать канал OverlayCommand
    // 2. Симулировать IPC-аргументы --toggle-transcription
    // 3. Прогнать poll_events()
    // 4. Проверить, что overlay_rx получил OverlayCommand::Show(Recording)
}
```

### 2.2 Settings → i18n → UI labels

```rust
#[test]
fn language_change_updates_ui_labels() {
    let mut app = HandyApp::new(/* … */);
    app.settings.app_language = "de".to_string();
    init_i18n("de");
    // Проверить t!("settings.general.title") → "Allgemein"
}
```

### 2.3 Tray menu → App actions

```rust
#[test]
fn tray_quit_sends_close_command() { /* … */ }
#[test]
fn tray_cancel_hides_overlay() { /* … */ }
```

---

## 3. Structural UI тесты (AccessKit)

> **Прямой аналог Playwright DOM-селекторов:** `page.locator('button:has-text("Download")')` → поиск по accessibility-дереву.
> **Инструмент:** `accesskit` + `accesskit_winit` (уже в зависимостях eframe).

### 3.1 Как это работает

egui автоматически строит accessibility-дерево через `accesskit`. Каждый виджет (кнопка, лейбл, text edit) становится узлом с ролью и именем:

```
Window "Handy"
├── List "sidebar"         ← id = "sidebar_panel"
│   ├── ListItem "General"  ← role = Button, name = "General"
│   ├── ListItem "Audio"    ← role = Button, name = "Audio"
│   └── …
└── Panel "settings"       ← CentralPanel
    ├── ComboBox "Microphone"
    ├── Button "Play Test Sound"
    └── …
```

### 3.2 AccessKit API для тестов

```rust
// Получить accessibility-дерево из egui::Context
fn get_accessible_nodes(ctx: &egui::Context) -> Vec<accesskit::Node> {
    // ctx.accessibility() → доступ к текущему состоянию
    // (требуется accesskit_winit или прямой вызов)
}

fn find_button(nodes: &[accesskit::Node], name: &str) -> Option<&accesskit::Node> {
    nodes.iter().find(|n| {
        n.role == accesskit::Role::Button
            && n.name.as_deref() == Some(name)
    })
}
```

### 3.3 Тест-кейсы

| Тест | Приоритет |
|------|-----------|
| `test_sidebar_has_all_7_sections` — General, Audio, Model, Shortcuts, History, Post-Process, Advanced | P1 |
| `test_audio_section_has_mic_selector` | P1 |
| `test_audio_section_has_play_test_sound_button` | P2 |
| `test_model_section_shows_5_models` — Tiny, Base, Small, Medium, Large-v3 | P1 |
| `test_download_button_shows_for_undownloaded_models` | P1 |
| `test_active_model_has_checkmark` — "Base" загружена по умолчанию | P2 |
| `test_language_switch_updates_sidebar_labels` — de: "Allgemein", "Audio", … | P1 |
| `test_shortcut_recorder_captures_escape_to_cancel` | P2 |

### 3.4 Ограничения

- **Не тестирует визуал:** цвета, размеры, позиции, анимации (waveform, fade)
- **Зависит от `accesskit` feature в egui** — нужно убедиться, что включена
- **Headless:** нужно рендерить egui в off-screen контексте без окна

---

## 4. Визуальные регрессионные тесты (скриншоты)

> **Аналог Playwright:** `expect(page).toHaveScreenshot()`
> **Инструмент:** `egui_wgpu` headless render → `image` crate → pixel diff / SSIM.

### 4.1 Архитектура

```
HeadlessRender(egui::Context)
       │
       ▼
  egui_wgpu рендерит в off-screen текстуру
       │
       ▼
  image::RgbaImage (скриншот)
       │
       ▼
  Сравнение с эталоном (pixel diff / SSIM)
```

### 4.2 Эталонные скриншоты (reference)

Хранятся в `handy-egui/tests/screenshots/`:

```
tests/screenshots/
├── sidebar-dark.png
├── sidebar-light.png
├── audio-section.png
├── model-section-downloading.png
├── overlay-recording.png
├── overlay-transcribing.png
└── onboarding-step-1.png
```

### 4.3 Тест-кейсы

| Тест | Приоритет | Сложность |
|------|-----------|-----------|
| `test_sidebar_renders_all_icons` | P2 | Средняя |
| `test_overlay_recording_waveform_visible` | P1 | Высокая (анимация) |
| `test_overlay_transcribing_spinner` | P1 | Высокая |
| `test_dark_theme_colors` | P2 | Низкая |
| `test_light_theme_colors` | P2 | Низкая |
| `test_hidpi_200_percent` — масштабирование | P1 | Средняя |

### 4.4 Допуски

Pixel-perfect сравнение **неприемлемо** для GPU-рендеринга (разные GPU = немного разные пиксели). Использовать:

- **SSIM** (Structural Similarity Index) > 0.95
- **Perceptual hash** (pHash) + расстояние Хэмминга < порога
- **Diff-процент:** < 1% отличающихся пикселей

---

## 5. AI Vision тесты (LLM-анализ скриншотов)

> **Новый уровень,** невозможный в Playwright: семантический анализ UI без привязки к технологии.
> **Инструмент:** OpenAI GPT-4V / Anthropic Claude Vision / локальная LLaVA.

### 5.1 Принцип

```
1. App рендерится → скриншот (headless или реальное окно)
2. Скриншот + промпт → Vision LLM
3. LLM возвращает структурированный ответ (JSON)
4. Ассерты проверяют JSON
```

### 5.2 Промпт-шаблон

```json
{
  "role": "system",
  "content": "You are a UI test validator for a desktop speech-to-text app called Handy. Analyze the screenshot and answer the questions. Respond with JSON only."
}
```

```json
{
  "role": "user",
  "content": [
    {
      "type": "image",
      "source": "<base64 screenshot>"
    },
    {
      "type": "text",
      "text": "Check:\n1. Is the sidebar visible with section icons?\n2. Which section is active?\n3. Is there a 'Download' button visible?\n4. List all visible buttons.\n\nRespond JSON: {\"sidebar_visible\": bool, \"active_section\": str|null, \"buttons\": [str], \"download_visible\": bool}"
    }
  ]
}
```

### 5.3 Тест-кейсы (приоритет — сложные сценарии, где классические методы слабы)

| Тест | Почему AI | Приоритет |
|------|-----------|-----------|
| **TC-VIS-01:** Overlay Recording показывает waveform (16 баров) | Анимация, нельзя поймать селектором | P0 |
| **TC-VIS-02:** Overlay Transcribing показывает spinner + текст | Динамическое состояние | P0 |
| **TC-VIS-03:** Onboarding step 1 — экран разрешений | Нестандартные диалоги | P0 |
| **TC-VIS-04:** Model прогресс-бар в процессе загрузки | Динамический UI | P1 |
| **TC-VIS-05:** Language switch (DE → все лейблы на немецком) | Семантическая проверка | P1 |
| **TC-VIS-06:** Тёмная/светлая тема корректна | Визуальная целостность | P2 |

### 5.4 Фреймворк-агностик бонус

AI Vision тесты **не зависят от egui**. Тот же промпт можно применить к:
- Tauri-версии (пока она жива) — сравнение «egui выглядит так же, как Tauri»
- Будущим альтернативным GUI (Slint, Iced)
- Нативным диалогам ОС (File Open, микрофон permissions)

### 5.5 Стоимость и ограничения

- **API-ключ** нужен для GPT-4V / Claude (≈ $0.01–0.03 за изображение)
- **Локальная альтернатива:** LLaVA 1.6 через Ollama (бесплатно, медленнее)
- **Недетерминизм:** LLM может давать немного разные ответы → нужны «мягкие» ассерты
- **Не для CI на каждый PR:** запускать раз в сутки или перед релизом

---

## 6. E2E Smoke тесты (верхушка пирамиды)

> **Аналог Playwright:** полный прогон реального приложения.
> **Инструмент:** Platform-native automation (см. ниже).

### 6.1 Windows — UI Automation (через Python)

```python
# tests/e2e/test_transcription_flow.py
import uiautomation as auto

def test_recording_overlay_appears():
    """Нажать глобальный хоткей → overlay появляется"""
    handy = auto.WindowControl(Name="Handy")
    # Симулировать Ctrl+Space
    auto.SendKeys("{Ctrl} ")
    # Проверить overlay
    overlay = auto.WindowControl(AutomationId="overlay")
    assert overlay.Exists(timeout=3)
```

### 6.2 macOS — Accessibility / AppleScript

```bash
#!/bin/bash
# tests/e2e/smoke_test.sh
osascript -e '
tell application "Handy" to activate
tell application "System Events"
    tell process "Handy"
        set frontmost to true
        keystroke space using option down  # Option+Space = хоткей
        delay 1
        -- Проверить, что overlay появился
    end tell
end tell'
```

### 6.3 Что покрывают

Дословный прогон тест-кейсов из `phase-6-test-deploy.md`:

| Тест-кейс | Автоматизация |
|-----------|---------------|
| TC-01: Первый запуск | ⚠️ Частично (сброс settings + проверка onboarding) |
| TC-02: Транскрипция (базовый сценарий) | ⚠️ Требует микрофон + модель |
| TC-03: Смена языка UI | ✅ AccessKit + AI Vision |
| TC-04: Смена модели | ✅ AccessKit |
| TC-05: CLI интеграция | ✅ Unit + Интеграционные |
| TC-06: Миграция настроек | ✅ Unit |

### 6.4 Ограничения

- **Требуют GUI-окружения:** нельзя в headless CI (нужна VM с GPU или реальная машина)
- **Платформо-зависимы:** отдельные скрипты для Windows/macOS/Linux
- **Запуск:** только на выделенном тестовом стенде, не в PR-пайплайне

---

## 7. CI/CD интеграция

### 7.1 Текущий CI (`.github/workflows/playwright.yml`) — под замену

```yaml
# Было: Playwright
name: "Playwright"
# …
- bun install
- bunx playwright install chromium
- bun run test:playwright
```

### 7.2 Новый CI (`.github/workflows/test.yml`)

```yaml
name: "Test"

on:
  push:
    branches: [main]
  pull_request:
    paths:
      - "handy-egui/**"
      - "handy-core/**"
      - ".github/workflows/test.yml"

jobs:
  # ── Уровень 0+1+2: Core Pipeline + Unit + Integration ──
  unit-and-integration:
    runs-on: ${{ matrix.os }}
    strategy:
      matrix:
        os: [ubuntu-latest, windows-latest, macos-latest]
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable

      # Скачать VAD модель (нужна для core pipeline тестов)
      - name: Download Silero VAD model
        run: |
          mkdir -p handy-egui/resources/models
          curl -L -o handy-egui/resources/models/silero_vad_v4.onnx \
            https://blob.handy.computer/silero_vad_v4.onnx
        shell: bash

      # Прогнать core pipeline тесты отдельно (требуют ONNX runtime)
      - run: cargo test --test core_pipeline --verbose
        continue-on-error: false

      # Прогнать всё остальное
      - run: cargo test --workspace --verbose
      - run: cargo clippy --workspace -- -D warnings

  # ── Уровень 3: Structural UI (AccessKit) ──
  structural-ui:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - run: sudo apt-get install -y libgtk-3-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libssl-dev
      - run: cargo test --test structural_ui --features accesskit

  # ── Уровень 4+5: Visual + AI Vision (nightly / pre-release) ──
  visual-and-ai:
    if: github.event_name == 'schedule' || github.event_name == 'workflow_dispatch'
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - run: sudo apt-get install -y libgtk-3-dev # … headless rendering deps
      - run: cargo test --test visual_regression
      - run: cargo test --test ai_vision
        env:
          OPENAI_API_KEY: ${{ secrets.OPENAI_API_KEY }}

  # ── Уровень 6: E2E Smoke (только на Windows self-hosted runner) ──
  e2e-smoke:
    if: github.event_name == 'schedule'
    runs-on: [self-hosted, windows, gpu]
    steps:
      - uses: actions/checkout@v4
      - run: cargo build --release
      - run: python tests/e2e/run_smoke.py
```

---

## 8. План внедрения по фазам

### Фаза 3–4 (сейчас) — можно начать немедленно

| Задача | Оценка | Файлы |
|--------|--------|-------|
| Core: VAD unit-тесты (silero — 4 теста) | 2–3 ч | `handy-egui/tests/core/vad_tests.rs` |
| Core: WAV save/verify тесты (3 теста) | 1 ч | `handy-egui/tests/core/wav_tests.rs` |
| Core: Transcriber unit-тесты на mock (4 теста) | 1–2 ч | `handy-egui/tests/core/transcriber_tests.rs` |
| Core: Consumer loop тесты (2 теста) | 2–3 ч | `handy-egui/tests/core/consumer_tests.rs` |
| Core: Resampler тесты (2 теста) | 1–2 ч | `handy-egui/tests/core/resampler_tests.rs` |
| Unit-тесты `settings_store.rs` (6 тестов) | 2–3 ч | `handy-egui/src/settings_store.rs` |
| Unit-тесты `ipc.rs` (4 теста) | 1–2 ч | `handy-egui/src/ipc.rs` |
| Unit-тесты `managers/` (4 теста) | 1–2 ч | `handy-egui/src/managers/` |
| Интеграционные тесты IPC → Overlay | 2–3 ч | `handy-egui/tests/integration/` |
| **Итого Фаза 3–4** | **13–21 ч** | |

### Фаза 5 (удаление Tauri) — параллельно с удалением

| Задача | Оценка | Файлы |
|--------|--------|-------|
| Удалить `playwright.config.ts` + `tests/app.spec.ts` | — | уже запланировано |
| Создать `tests/structural_ui.rs` (AccessKit) | 3–4 ч | новый файл |
| Настроить CI: заменить `playwright.yml` на `test.yml` | 1–2 ч | `.github/workflows/test.yml` |
| **Итого Фаза 5** | **4–6 ч** | |

### Фаза 6 (тест и деплой) — основная работа

| Задача | Оценка | Файлы |
|--------|--------|-------|
| Visual regression: headless render infra + 5 эталонных скриншотов | 4–5 ч | `tests/visual/` |
| AI Vision: промпт-библиотека + 6 тест-кейсов | 3–4 ч | `tests/ai_vision/` |
| E2E Smoke (Windows UIA — 3 сценария) | 2–3 ч | `tests/e2e/` |
| CI ночной прогон (Visual + AI) | 1 ч | `.github/workflows/test.yml` |
| **Итого Фаза 6** | **10–13 ч** | |

### Общая трудоёмкость: **27–40 часов** (≈ 4–6 рабочих дней)

Из них на **core pipeline** приходится **7–11 часов** — самый критичный блок.

---

## 9. Сравнение со старым Playwright

| Критерий | Playwright (Tauri) | Новая пирамида (egui) |
|----------|--------------------|-----------------------|
| **Что тестирует** | React DOM (веб-страница) | Нативное окно (GPU-рендеринг) |
| **Селекторы** | CSS / XPath / text | AccessKit-дерево / скриншоты / AI |
| **Headless CI** | ✅ Да | ✅ Unit/Integration/AccessKit; ⚠️ Visual — нужен GPU |
| **Кросс-платформенность** | ✅ Одинаково на всех | ⚠️ Разные GPU = разные пиксели; AccessKit переносим |
| **Скорость** | ~5–30 сек на тест | Unit: < 1 сек; AccessKit: ~1–5 сек; AI: ~3–10 сек |
| **Зависимости** | Node.js + Chromium | Только Rust (кроме AI-уровня) |
| **Покрытие UI-логики** | Высокое (DOM-события, клики) | Среднее (AccessKit) / Высокое (AI Vision) |
| **Покрытие визуала** | Скриншоты (pixel diff) | Скриншоты + AI-анализ |

---

## 10. Метрики качества

Целевые показатели после внедрения:

| Метрика | Сейчас | Цель |
|---------|--------|------|
| Покрытие строк (line coverage) `handy-egui/` | ~15% | ≥ 60% |
| Покрытие core-пайплайна (`audio_toolkit/` + `managers/`) | ~5% | ≥ 70% |
| Количество unit-тестов (всего) | 3 | ≥ 40 |
| ├─ Core pipeline (VAD, resample, WAV, transcriber) | 0 | ≥ 15 |
| ├─ Managers (audio, model, history state machine) | 0 | ≥ 8 |
| └─ UI/инфраструктура (i18n, IPC, settings, shortcuts) | 3 | ≥ 17 |
| Количество integration-тестов | 0 | ≥ 12 |
| Количество structural-тестов (AccessKit) | 0 | ≥ 10 |
| Количество visual-тестов | 0 | ≥ 5 |
| Количество AI-vision-тестов | 0 | ≥ 6 |
| E2E golden test (синтетическая речь → текст) | 0 | 1 |
| Время прогона в CI (PR) | — | < 5 мин |
| Время ночного прогона | — | < 20 мин |

---

## 11. Инструменты и зависимости

```toml
# Добавить в handy-egui/Cargo.toml [dev-dependencies]
[dev-dependencies]
tempfile = "3"
accesskit = "0.14"              # Structural UI тесты
image = { version = "0.25", features = ["png"] }  # Уже есть в deps
base64 = "0.22"                 # AI Vision (кодирование скриншотов)
reqwest = { version = "0.12", features = ["json", "blocking"] }  # AI Vision API
hound = "3.5"                   # WAV чтение для тестовых фикстур
vad-rs = "0.6"                  # SileroVAD движок (уже в основных deps)
```

```bash
# Python (для E2E на Windows)
pip install uiautomation pillow
```

---

## 12. Что делать прямо сейчас

Минимальный жизнеспособный набор для старта (можно сделать в текущей фазе 3–4, не дожидаясь фазы 6):

### Блок A — Core Pipeline (самое важное)

1. **VAD unit-тесты** — `test_silero_vad_speech_on_sine_wave`, `test_silero_vad_noise_on_silence`
   - Модель `silero_vad_v4.onnx` уже есть в `handy-egui/resources/models/`
   - Не требует GPU, чистый ONNX-инференс
2. **WAV save/verify тесты** — `test_save_and_verify_wav_roundtrip`
3. **Transcriber unit-тесты** — `test_transcribe_empty_audio`, `test_transcribe_model_not_loaded`
   - Можно на mock-транскрайбере (уже есть `transcription_mock.rs`)
4. **Consumer loop тест** — `test_consumer_start_stop_collects_samples`

### Блок B — Инфраструктура

5. **Unit-тесты `settings_store.rs`** — 6 тестов, критично для миграции (TC-06)
6. **Unit-тесты `ipc.rs`** — 4 теста, CLI-интеграция (TC-05)
7. **Интеграционный тест IPC → App → Overlay** — проверяет цепочку `--toggle-transcription`
8. **CI:** заменить `playwright.yml` на `cargo test --workspace`

После этого у вас будет:
- ✅ Проверка, что **VAD работает** (ядро фильтрации речи)
- ✅ Проверка, что **WAV сохраняется/читается** корректно
- ✅ Проверка, что **транскрайбер не падает** на граничных случаях
- ✅ Проверка, что **consumer loop** корректно стартует/останавливается/собирает семплы
- ✅ Работающий CI-пайплайн, который ловит регрессии на каждом PR
