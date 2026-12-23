# r11-launcher — OpenSpec project context

## What this project is

`r11-launcher` — независимый лаунчер для ROSA R11 / X11-сред (KDE4/Plasma4, Plasma5,
GNOME, XFCE и др.), написанный на **чистом Rust без FFI**. Визуал и базовые функции
ориентированы на `rosa-launcher` 2.1.6 (QML-эталон), но проект не является его
продолжением: собственные имя, пакет, конфиг, D-Bus-имя и домен переводов.

## Source of truth

1. `docs/TZ.md` — утверждённое техническое задание (ревизия 3).
2. `docs/OPENSPEC.md` — OpenSpec: proposal, design, capability specs, tasks, traceability.
3. `reference/` — эталонные материалы `rosa-launcher` 2.1.6 (только для сверки и тестов,
   не исполняются и не входят в поставку).
4. `CHANGELOG.md` — история версий по SemVer / Keep a Changelog.

## Non-negotiable constraints

- **Чистый Rust без FFI:** `#![forbid(unsafe_code)]`; запрещены `extern "C"`, `bindgen`,
  `cc`, `libloading`, C ABI-плагины, `*-sys`-крейты, C/C++/Qt/GTK-библиотеки.
  Системные интерфейсы — через `x11rb`, `zbus`, `rustix`, файлы и дочерние процессы.
- **Ядро + плагины:** базовые функции и весь визуал эталона — в ядре; не базовое
  (соцсети, доп. раннеры/превью/видео, DE-интеграции) — в плагинах.
- **Соцсети — заглушки:** без сети, OAuth и токенов.
- **DE-независимость:** KDE4/Plasma4, Plasma5, GNOME, XFCE; иконка в панели/трее —
  StatusNotifierItem + XEmbed + dock.
- **Графические эффекты эталона обязательны:** тени, box blur (3 прохода, ≤128,
  SourceIn), Opacity, скругления, прозрачность фона, анимации.
- **Версионирование:** SemVer 2.0.0; до 1.0.0 — `0.MINOR.PATCH`; единственный источник
  версии — `[workspace.package].version`; каждое изменение — в `CHANGELOG.md`.

## Repository map

```
crates/r11-core        общие типы, версия, D-Bus-константы
crates/r11-config      TOML-конфиг, XDG-пути, атомарная запись
crates/r11-layout      SizesCalculator эталона
crates/r11-catalog     .desktop/XDG-каталог, Exec, запуск
crates/r11-recent      недавние приложения
crates/r11-places      XBEL-закладки
crates/r11-documents   недавние документы
crates/r11-search      базовые раннеры поиска, DnD URL
crates/r11-timeline    локальный индекс и модели
crates/r11-render      композитор и эталонные эффекты
crates/r11-icons       PNG/JPEG, XDG-иконки, фон, аватар
crates/r11-ui          состояние UI и софтверный рендер каркаса
crates/r11-platform    X11 (x11rb)
crates/r11-i18n        .mo-каталоги и локали
crates/r11-plugin      манифесты/права плагинов, соцзаглушки
crates/r11-tray        StatusNotifierItem (SNI) иконка в панели/трее
crates/r11-dbus        D-Bus-сервис org.r11.Launcher, сессия
crates/r11-app         CLI, IPC, runtime
```

## Current version

**0.47.0** (GitHub Actions CI адаптирован под r11-launcher: `test` с fmt/сборкой/`dbus-run-session` тестами/clippy; `build-gnu` x86_64/i686/aarch64; `build-musl-static` через `cross`; `build-alpine`; `release` по тегу `v*` с `SHA256SUMS` и артефактами `r11-launcher-<target>`/`r11-mo-compile-<target>`; плюс ввод кириллицы/нелатинских раскладок 0.46.0: `xkb_use_extension` перед `xkb_get_state`, `keysym_from_keymap` по группе/Shift/Caps, `MappingNotify`; переводы: `preferred_locale_candidates_from_env_values` не теряет `LANGUAGE`/`LC_MESSAGES` при `LC_ALL=C.UTF-8`, встроенные эталонные каталоги как fallback без установленных `.mo`; плюс редактирование названия группы значков 0.45.0: курсор/выделение, `Left`/`Right`/`Home`/`End`/`Shift`+стрелки/`Delete`/`Ctrl+A`/`C`/`X`/`V`, клик по заголовку ставит каретку, отрисовка каретки и выделения; точки страниц скрыты под popup; плюс исправления соцзаглушки/popup 0.44.0, GNU gettext `LANGUAGE` 0.43.0, KLook-ховер 0.42.0, корректные `file://` URL 0.41.0, имена стеков из `.directory` 0.40.0, Home/End и нажатие соцкарточек 0.39.0, надёжность инлайн-видео 0.38.0, клавиатурные переходы страниц 0.37.0, инерционный флик и переход Search↔Welcome 0.36.0, переводы раннеров/трея 0.35.0, XDND drag-иконка 0.34.0, инлайн-видео 0.33.0, hover-соцзаглушка и анимация фильтров 0.32.0, TimeScale/соцзаглушка/KLook 0.31.0, drag/flick/лента галереи 0.30.0, полировка 0.29.0, TimeFrame dropdown/Enable и группы 0.28.0, сближение базы 0.27.0; расширения/реальные соцсети/DE-интеграция в бэклоге). Подробности — в `CHANGELOG.md`. Текущий change-план —
`openspec/changes/init-r11-launcher/`.

## Build and test

```sh
cargo test --workspace --offline
cargo clippy --workspace --all-targets --offline -- -D warnings
cargo fmt --all -- --check
```

Диагностика без X11: `r11-launcher --version`, `--help`, `--dump-apps`, `--dump-places`,
`--dump-docs`, `--dump-search <q>`, `--dump-timeline`, `--dump-config`, `--plugins`.
