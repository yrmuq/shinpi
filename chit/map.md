# map

- `src/main.rs`, `src/app.rs` — запуск, CLI, опрос через Tokio, события, жизненный цикл окон и сохранение состояния.
- `src/device.rs` — устройства с отдельным ID на источник, общие проценты для числовых/словесных показаний и ступени заполнения значка.
- `src/system.rs` — Linux `power_supply`, BlueZ и UPower через `zbus`.
- `src/hid.rs` — ограниченный выбор HID-интерфейсов и запросы заряда через `hidapi`.
- `src/config.rs` — настройки, выбранные источники, последние показания, история и время уведомлений в `~/.config/shinpi/config.json`, размеры Dev и раздельные сбросы оформления/размеров.
- `src/notices.rs` — ограничение истории уведомлений, время записей и анимация удаления.
- `src/notify.rs` — общий порог/интервал, причины блокировки уведомлений и отправка с проверкой ответа `org.freedesktop.Notifications` для автоматического и тестового режимов.
- `src/i18n.rs`, `languages/*.ini` — English/русский, системная локаль, ручной выбор и внешние переводы.
- `src/theme.rs`, `src/icons.rs` — темы, шрифты KDE, значки из каталогов хоста в Flatpak с ограниченным кешем SVG и общая шкала цветов заряда.
- `src/about.rs` — таблица компонентов из README и пять быстрых нажатий на логотип для переключения Dev.
- `src/updates.rs` — автоматическая или ручная проверка стабильного релиза GitHub с защитой от повторных запросов и открытие разрешённых ссылок через desktop portal.
- `src/tray.rs` — StatusNotifier через `ksni`.
- `src/shell.rs`, `src/layer.rs` — выбор по реестру Wayland, геометрия на нескольких мониторах, слой `iced_exwlshell` и резервный путь через `iced` на X11 и Wayland.
- `src/ui.rs` — общая панель устройств и истории, окно настроек, диалоги и вкладка Dev на `iced` с рендерером `tiny-skia`.
- `packaging/` — desktop entry и правила `udev` для поддерживаемых HID.
- `.github/workflows/` — вызовы общих процессов `yrmuq/.github` для проверок PR, черновиков dev, синхронизации, Trivy, стабильных выпусков и проверки установленных пакетов. Интеграция Plasma проверяется отдельно.
- `renovate.json` — общий пресет обновлений зависимостей в main.
- `packaging/release/`, `packaging/tools/src/flow.rs` — выбор версии, резервирование и публикация стабильной сборки с единым `SHA256SUMS`.
- `packaging/security/` — проверка охвата Cargo.lock и применимости исправлений перед выпуском.
- `packaging/tests/` — запуск пакетов в Wayland/X11, проверка Plasma и обновления через Gear Lever.
- `.github/actions/`, `packaging/check.sh` — инструменты выпуска, Rust, кеши и проверки для CI.
- `packaging/tools/src/{draft,checks,notes}.rs` — обновление черновика, контрольные суммы и метаданные пакетов, заметки к еженедельным релизам.
- `packaging/appimage/` — сборка x86_64 AppImage, проверка стабильных метаданных zsync. Проверка состава и запуск в Wayland/X11 используют общие скрипты из `yrmuq/.github/desktop`.
- `packaging/tools/tests/`, `tests/distribution.mjs` — проверка выпуска, стабильных пакетов и обработки результатов Trivy.
- `assets/icon.svg`, `assets/logo.webp`, `assets/screenshot.webp` — значок приложения, копия логотипа и настоящий скриншот настроек для README.

- `packaging/flatpak/` — сборка x86_64 в Freedesktop SDK, подпись, сохранение истории и проверка репозитория обновлений GitHub Pages.
- `packaging/release/build.sh` — полная сборка x86_64 AppImage и Flatpak.
