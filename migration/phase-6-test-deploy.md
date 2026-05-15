# Фаза 6 — Тестирование и деплой

**Срок:** 1–2 недели  
**Цель:** убедиться что egui-версия работает на всех платформах, собирается в релизный пакет и готова к публикации.

**Зависит от:** Фаза 5 завершена (Tauri удалён)

---

## 6.1 Матрица тестирования платформ

### Windows

| Сценарий | Win 10 | Win 11 | Статус |
|----------|--------|--------|--------|
| Запуск приложения | ⬜ | ⬜ | |
| Тёмная тема (системная) | ⬜ | ⬜ | |
| Светлая тема (системная) | ⬜ | ⬜ | |
| HiDPI 150% | ⬜ | ⬜ | |
| HiDPI 200% | ⬜ | ⬜ | |
| System Tray (иконка, меню) | ⬜ | ⬜ | |
| Overlay поверх других окон | ⬜ | ⬜ | |
| Overlay position Top | ⬜ | ⬜ | |
| Overlay position Bottom | ⬜ | ⬜ | |
| Запись + транскрипция | ⬜ | ⬜ | |
| Paste через Ctrl+V | ⬜ | ⬜ | |
| Paste Direct | ⬜ | ⬜ | |
| Глобальный хоткей (Ctrl+Space) | ⬜ | ⬜ | |
| Push to Talk | ⬜ | ⬜ | |
| Onboarding (новый пользователь) | ⬜ | ⬜ | |
| Разрешение микрофона (denied) | ⬜ | ⬜ | |
| Minimize to tray | ⬜ | ⬜ | |
| Single instance | ⬜ | ⬜ | |
| Autostart | ⬜ | ⬜ | |
| CLI `--toggle-transcription` | ⬜ | ⬜ | |
| CLI `--start-hidden` | ⬜ | ⬜ | |
| CLI `--cancel` | ⬜ | ⬜ | |

### macOS

| Сценарий | macOS 13 | macOS 14 | macOS 15 | Статус |
|----------|----------|----------|----------|--------|
| Запуск приложения | ⬜ | ⬜ | ⬜ | |
| Metal рендеринг | ⬜ | ⬜ | ⬜ | |
| Тёмная/светлая тема | ⬜ | ⬜ | ⬜ | |
| Accessibility permission | ⬜ | ⬜ | ⬜ | |
| Microphone permission | ⬜ | ⬜ | ⬜ | |
| Overlay на fullscreen приложении | ⬜ | ⬜ | ⬜ | |
| Глобальный хоткей (Option+Space) | ⬜ | ⬜ | ⬜ | |
| Скрытие dock-иконки при minimize | ⬜ | ⬜ | ⬜ | |
| macOS Gatekeeper (подписанный бинарь) | ⬜ | ⬜ | ⬜ | |

### Linux

| Сценарий | Ubuntu 22.04 (X11) | Ubuntu 22.04 (Wayland) | Arch (Wayland) | Статус |
|----------|--------------------|------------------------|----------------|--------|
| Запуск приложения | ⬜ | ⬜ | ⬜ | |
| System Tray | ⬜ | ⬜ | ⬜ | |
| Overlay always_on_top | ⬜ | ⬜ | ⬜ | |
| Глобальный хоткей | ⬜ | ⬜ | ⬜ | |
| GTK зависимости | ⬜ | ⬜ | ⬜ | |

---

## 6.2 Функциональные тест-кейсы

### TC-01: Первый запуск (новый пользователь)

```
1. Удалить ~/.local/share/Handy/settings.json (или аналог)
2. Запустить приложение
3. Ожидать: экран разрешений
4. Выдать разрешения
5. Ожидать: экран выбора модели
6. Выбрать Tiny модель, нажать Download
7. Ожидать: прогресс загрузки отображается
8. Нажать "Continue in background"
9. Ожидать: открывается основное приложение
10. Ожидать: загрузка завершается в фоне
```

### TC-02: Транскрипция (базовый сценарий)

```
1. Запустить приложение (модель уже загружена)
2. Нажать глобальный хоткей (Ctrl+Space / Option+Space)
3. Ожидать: overlay показывает "Recording" + waveform
4. Произнести фразу
5. Отпустить хоткей (push-to-talk) или нажать снова (toggle)
6. Ожидать: overlay → "Transcribing..."
7. Ожидать: текст вставлен в активное приложение
8. Ожидать: overlay скрывается
9. Проверить: запись появилась в History
```

### TC-03: Смена языка UI

```
1. Settings → General → App Language → Deutsch
2. Ожидать: все строки UI переводятся немедленно (без перезапуска)
3. Settings → General → App Language → Русский
4. Ожидать: строки на русском
5. Перезапустить приложение
6. Ожидать: язык сохранён
```

### TC-04: Смена модели

```
1. Settings → Model → скачать Medium модель
2. После загрузки — нажать "Select"
3. Ожидать: модель активирована (галочка / "Active")
4. Выполнить транскрипцию
5. Ожидать: используется Medium модель
```

### TC-05: CLI интеграция

```powershell
# Windows
$proc = Start-Process handy.exe -PassThru
Start-Sleep 2
Start-Process handy.exe -ArgumentList "--toggle-transcription"
# Ожидать: начинается запись

Start-Process handy.exe -ArgumentList "--cancel"
# Ожидать: запись отменена

Start-Process handy.exe -ArgumentList "--toggle-transcription"
# Ожидать: запись начинается снова
```

---

### TC-06: Миграция настроек с Tauri-версии

> **Критично** для существующих пользователей — при обновлении настройки должны сохраняться.

```
1. Установить Tauri-версию, настроить:
   - Выбрать модель Medium
   - Сменить язык на Deutsch
   - Изменить хоткей на Ctrl+Shift+Space
   - Включить Push to Talk
   - Добавить custom words
2. Закрыть Tauri-версию
3. Запустить egui-версию
4. Ожидать: все настройки сохранены
5. Ожидать: UI на немецком
6. Ожидать: хоткей Ctrl+Shift+Space работает
7. Ожидать: custom words присутствуют
```

---

## 6.3 Юнит-тесты Rust


```rust
// tests/settings_store_test.rs
#[test]
fn test_settings_roundtrip() {
    let tmp = tempfile::tempdir().unwrap();
    let store = SettingsStore::with_path(tmp.path().join("settings.json"));

    let mut settings = AppSettings::default();
    settings.push_to_talk = false;
    settings.app_language = "de".to_string();

    store.save(&settings);
    let loaded = store.load();

    assert_eq!(loaded.push_to_talk, false);
    assert_eq!(loaded.app_language, "de");
}

#[test]
fn test_settings_migration_from_tauri() {
    // Создать файл в формате tauri-plugin-store
    // Загрузить через migrate_from_tauri_store()
    // Проверить что значения корректны
}

#[test]
fn test_settings_defaults_on_missing_file() {
    let tmp = tempfile::tempdir().unwrap();
    let store = SettingsStore::with_path(tmp.path().join("nonexistent.json"));
    let settings = store.load();
    assert_eq!(settings, AppSettings::default());
}
```

---

## 6.4 Сборка релизного пакета

### Windows — NSIS установщик через cargo-wix

```toml
# Cargo.toml
[package.metadata.wix]
upgrade-guid = "..."
path-guid    = "..."
```

```bash
cargo install cargo-wix
cargo wix --no-build --nocapture
```

Подпись (Authenticode):

```powershell
# Authenticode подпись для Windows
signtool sign /f certificate.pfx /p <password> /tr http://timestamp.digicert.com /td sha256 /fd sha256 handy.exe
# Или через Azure SignTool для CI:
azuresigntool sign -kvu <vault-uri> -kvi <client-id> -kvs <secret> -kvc <cert-name> -tr http://timestamp.digicert.com handy.exe
```

### macOS — .app bundle + DMG

```bash
cargo bundle --release
# Создаёт: target/release/bundle/osx/Handy.app

# Подписать:
codesign --force --options runtime \
  --sign "Developer ID Application: ..." \
  target/release/bundle/osx/Handy.app

# Нотаризовать:
xcrun notarytool submit Handy.dmg --apple-id ... --wait

# Staple:
xcrun stapler staple Handy.dmg
```

### Linux — AppImage / .deb

```bash
cargo bundle --release
# Создаёт: target/release/bundle/deb/handy_*.deb

# AppImage через linuxdeploy:
linuxdeploy --appdir AppDir --executable target/release/handy \
  --output appimage
```

---

## 6.5 Auto-updater

Замена `tauri-plugin-updater` на `self-update`:

```toml
self-update = { version = "0.41", features = ["archive-tar", "archive-zip", "compression-flate2"] }
```

```rust
// src-egui/src/updater.rs
use self_update::cargo_crate_version;

pub fn check_for_updates() -> Option<self_update::update::Release> {
    let releases = self_update::backends::github::ReleaseList::configure()
        .repo_owner("cjpais")
        .repo_name("Handy")
        .build()
        .ok()?
        .fetch()
        .ok()?;

    let current = cargo_crate_version!();
    releases.into_iter().find(|r| r.version > current)
}

pub fn apply_update(release: &self_update::update::Release) -> Result<(), Box<dyn std::error::Error>> {
    self_update::backends::github::Update::configure()
        .repo_owner("cjpais")
        .repo_name("Handy")
        .bin_name("handy")
        .current_version(cargo_crate_version!())
        .build()?
        .update()?;
    Ok(())
}
```

В UI — кнопка "Check for Updates" в Footer:

```rust
fn render_footer(&mut self, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.label(format!("v{}", env!("CARGO_PKG_VERSION")));

        if let Some(release) = &self.available_update {
            ui.separator();
            if ui.button(format!("Update to v{}", release.version)).clicked() {
                self.apply_update();
            }
        } else {
            if ui.small_button("Check for updates").clicked() {
                self.check_updates_async();
            }
        }
    });
}
```

---

## 6.6 Производительность

| Метрика | Цель | Инструмент |
|---------|------|------------|
| Время холодного запуска | < 500ms | `std::time::Instant` в main() |
| RAM в idle | < 80 MB | Task Manager / Activity Monitor |
| CPU в idle (нет записи) | < 1% | Task Manager |
| FPS при взаимодействии | ≥ 60 FPS | egui debug overlay (`ctx.set_debug_on_hover(true)`) |
| Задержка вставки текста | < 100ms после транскрипции | ручное измерение |

Включить egui profiling в debug-сборке:

```rust
#[cfg(debug_assertions)]
ctx.set_debug_on_hover(true);
```

---

## Определение готовности (DoD)

- [ ] Все тест-кейсы TC-01..TC-05 пройдены на Windows и macOS
- [ ] Linux: базовый запуск + транскрипция работают на Ubuntu X11
- [ ] Релизный бинарь собирается через `cargo build --release`
- [ ] Windows installer (.msi или .exe) создаётся без ошибок
- [ ] macOS .app bundle подписан и нотаризован
- [ ] Размер бинаря: ≤ 50 MB (без модели)
- [ ] Время запуска: ≤ 500ms
- [ ] Нет критических ошибок в логах при нормальной работе
- [ ] `README.md` обновлён с новыми инструкциями сборки и установки
- [ ] GitHub Release создан с артефактами для всех платформ
