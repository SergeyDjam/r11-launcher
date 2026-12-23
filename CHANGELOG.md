# Changelog

Все значимые изменения проекта `r11-launcher` документируются в этом файле.

Формат основан на [Keep a Changelog](https://keepachangelog.com/ru/1.1.0/),
проект следует [Semantic Versioning 2.0.0](https://semver.org/lang/ru/).

## [Unreleased]

### Planned

- Приоритет — базовый и основной функционал до эталонного рабочего состояния
  (расширения отложены): ручная проверка базовых сценариев в реальном DE/R11.1,
  переводы новых строк, 300ms opacity-анимация булавки, DnD-полировка, RPM.

## [0.47.0] - 2026-12-22

CI адаптирован под `r11-launcher`.

### Added

- **GitHub Actions CI (`.github/workflows/ci.yml`):**
  - `test` на Ubuntu: `cargo fmt --check`, сборка workspace,
    `dbus-run-session -- cargo test --workspace --release --locked`
    (D-Bus/tray-тесты выполняются на реальной сессионной шине) и
    `clippy --workspace --all-targets --locked -- -D warnings`;
  - `build-gnu`: кросс-сборки `x86_64`, `i686`, `aarch64`
    (`r11-launcher` и `r11-mo-compile`) с установкой линкеров
    (`gcc-multilib`, `gcc-aarch64-linux-gnu`);
  - `build-musl-static`: статические сборки через `cross` для
    `x86_64`, `i686`, `aarch64`, `armv7` musl;
  - `build-alpine`: нативная musl-сборка и тесты в `alpine:3.24`;
  - `release` по тегу `v*`: скачивает артефакты, формирует
    `SHA256SUMS` и публикует GitHub Release; ждёт успешного `test` и
    всех сборочных job'ов.
- Артефакты CI — `r11-launcher-<target>` и `r11-mo-compile-<target>`;
  rabf-специфичные job'ы (`native-tls-vendored`, self-hosted
  riscv64/loongarch64, экспериментальные musl-цели) удалены.

### Fixed

- **Сборка в чистом checkout:** все job'ы CI (`test`, `build-gnu`,
  `build-musl-static`, `build-alpine`) перед сборкой генерируют
  `plugins/*/plugin.wasm` через `plugins-src/extra-plugins` и
  `plugins-src/social-stub` (`cargo run --release --locked --manifest-path`),
  иначе `include_bytes!` в `r11-plugin` падал с `No such file or directory`;
  команды добавлены в README, `.gitignore` игнорирует вложенные `target/`.

### Changed

- Версия workspace, пакета и плагинов — `0.47.0`; обновлены
  `packaging/r11-launcher.spec`, манифесты плагинов, документация и тесты.

## [0.46.0] - 2026-12-22

Исправления: ввод кириллицы в поиске (раскладка XKB) и загрузка переводов.

### Fixed

- **Ввод нелатинских раскладок (кириллица и др.):**
  - при подключении к X11 вызывается `xkb_use_extension(1, 0)`; без него
    сервер отвечал `BadAccess` на `xkb_get_state`, активная группа XKB
    всегда оставалась 0 и ввод шёл только латиницей;
  - выбор keysym по группе/Shift/CapsLock вынесен в
    `keysym_from_keymap` (тест `keymap_group_selects_cyrillic_layout` для
    раскладки us+ru);
  - `MappingNotify` перезагружает карту клавиатуры, если она меняется
    (`xmodmap`/`setxkbmap`).
- **Переводы интерфейса:**
  - выбор локали из окружения больше не теряет явные
    `LANGUAGE`/`LC_MESSAGES` из-за `LC_ALL=C.UTF-8`/`LANG=C.UTF-8`
    (`preferred_locale_candidates_from_env_values`: `LANGUAGE` →
    `LC_ALL` → `LC_MESSAGES` → `LANG`, значения C/POSIX пропускаются);
  - 13 эталонных `.po` встроены в бинарник
    (`EMBEDDED_CATALOGS`, `embedded_catalog_for_locales`) как fallback,
    если установленные `.mo` не найдены (запуск из собранного дерева);
  - тесты `env_candidates_ignore_c_locale_when_explicit_language_exists`,
    `embedded_reference_catalogs_translate_ui`.

### Changed

- Версия workspace, пакета и плагинов — `0.46.0`; обновлены
  `packaging/r11-launcher.spec`, манифесты плагинов, документация и тесты.

## [0.45.0] - 2026-12-21

Исправления редактирования названия группы значков и визуала popup.

### Fixed

- **Редактирование названия группы значков в popup:**
  - добавлены курсор и выделение (`popup_title_cursor`,
    `popup_title_sel_anchor`), редактирование идёт по символам Unicode, а
    не только удаление с конца;
  - `Left`/`Right`, `Home`/`End`, `Shift`+стрелки, `Delete`,
    `Backspace`, `Ctrl+A`/`C`/`X`/`V`, вставка текста в произвольную
    позицию; клик по заголовку ставит курсор в ближайшую позицию
    (`popup_title_cursor_from_x`);
  - в заголовке рисуются выделение и каретка по позиции курсора;
    `pen` не уходит за край панели при длинном названии;
  - тест `popup_title_editing_moves_cursor_and_edits_text`.
- **Popup группы:** точки страниц сетки скрываются под затемнением
  popup (`draw_page_dots` не рисуется при `popup_open`/`popup_closing`),
  как в эталоне.

### Changed

- Версия workspace, пакета и плагинов — `0.45.0`; обновлены
  `packaging/r11-launcher.spec`, манифесты плагинов, документация и тесты.

## [0.44.0] - 2026-12-21

Исправления по отчёту: клики на соцзаглушке и фокус popup-групп.

### Fixed

- **Соцзаглушка TimeFrame:** в состоянии `social_stub_notice` отключены
  hit-test и клавиатурные хиты локальной ленты (`hit_test`,
  `timeline_hits`, `flattened_hits`) — клик по пустым/заглушечным
  областям больше не открывает скрытый локальный файл (скриншот), а
  hover/выделение не цепляют невидимые элементы.
- **Popup группы значков:**
  - при открытии popup сохраняется выбранный значок-стек
    (`popup_restore_selection`), при закрытии (анимацией или сразу)
    выделение/фокус возвращается на него, а не на крайний верхний левый
    значок;
  - навигация стрелками внутри popup не переключает страницы сетки под
    ним (`move_selection` учитывает `popup_open`/`popup_closing`);
  - количество значков в группе ограничено эталонными 4×7 = 28
    (`apps_stack_source_into_target`), чтобы popup не выходил за сетку
    4 рядов.
- Тесты: `popup_close_restores_previous_grid_selection`,
  `social_stub_blocks_hidden_local_timeline_hits`,
  `stack_grouping_is_limited_to_28_items`.

### Changed

- Версия workspace, пакета и плагинов — `0.44.0`; обновлены
  `packaging/r11-launcher.spec`, манифесты плагинов, документация и тесты.

## [0.43.0] - 2026-12-21

Локализация: приоритет `LANGUAGE` и упорядоченный поиск каталога.

### Added

- **GNU gettext `LANGUAGE` в выборе локали:**
  - `preferred_locale_candidates_from(locale, language)` учитывает
    двоеточие-разделённый список `LANGUAGE` (например `de:fr:de` →
    `de`, `fr`) перед кандидатами `LC_ALL`/`LC_MESSAGES`/`LANG`; в
    локали `C`/`POSIX` переменная `LANGUAGE` игнорируется, как в GNU
    gettext;
  - `preferred_locale_candidates()` читает окружение процесса,
    `find_mo_file_for_locales` ищет `.mo` по упорядоченному списку,
    `load_default` использует его; `find_mo_file` сохранён для явной
    локали;
  - тест `locale_candidates_and_lookup` расширен проверками приоритетов и
    дедупликации кандидатов.

### Changed

- Версия workspace, пакета и плагинов — `0.43.0`; обновлены
  `packaging/r11-launcher.spec`, манифесты плагинов, документация и тесты.

## [0.42.0] - 2026-12-21

KLook-ховер: загрузка иконки из темы и видимый fallback.

### Added

- **KLook-иконка при наведении на облачную плитку:**
  - имя `klook` добавлено в набор загружаемых иконок темы (`IconTheme`),
    поэтому на системах с установленной иконкой `klook` она рисуется как в
    `CloudRect.qml`;
  - если в теме иконки `klook` нет, рисуется компактный синий бейдж «K»
    24×24 в правом верхнем углу плитки, чтобы аффорданс и клик по KLook
    оставались видимыми;
  - тест `cloud_hover_shows_klook_badge`.

### Changed

- Версия workspace, пакета и плагинов — `0.42.0`; обновлены
  `packaging/r11-launcher.spec`, манифесты плагинов, документация и тесты.

## [0.41.0] - 2026-12-21

Корректное percent-кодирование `file://` URL для XDND/открытия файлов.

### Added

- **`r11_core::file_url_from_path`:**
  - формирует `file://` URL из локального пути, кодируя байты вне RFC 3986
    unreserved и `/` (пробелы → `%20`, кириллица → UTF-8 `%XX`, `%` → `%25`);
    уже начинающиеся с `file://` строки возвращаются без изменений;
  - используется в `LauncherItem::file_url` (пути приложений/стеков),
    `Catalog::item_url_dnd`, `r11-search::item_url_dnd`,
    `RecentApps::item_url_dnd`, `Activity::url` (TimeFrame) и финальном
    формировании URL в runtime `item_drag_url`; не-`file` схемы
    (`http://`, `file://` из XBEL/документов) не перекодируются.
- Тест: `file_urls_percent_encode_spaces_and_unicode`.

### Changed

- Версия workspace, пакета и плагинов — `0.41.0`; обновлены
  `packaging/r11-launcher.spec`, манифесты плагинов, документация и тесты.

## [0.40.0] - 2026-12-20

Имена групп из `.directory`-каталога (как `loadStacks` эталона).

### Added

- **Разрешение подписи стека `{caption}` через `.directory`:**
  - `r11-catalog::directory_name_for_stack(key, data_dirs)` ищет
    `mandriva-<caption-lower>.directory` в `desktop-directories` (XDG) и
    `apps/desktop-directories` (KDE4) и читает локализованное `Name`
    через парсер `.desktop`;
  - `build_apps_with_stacks` принимает `data_dirs` и при загрузке стека с
    ключом `{...}` использует найденное имя каталога (например,
    `{Office}` → «Office» из `mandriva-office.directory`), иначе — текст из
    фигурных скобок;
  - все вызовы в runtime передают `data.data_dirs`.
- Тесты: `stack_caption_resolves_mandriva_directory` (r11-catalog),
  `build_apps_resolves_stack_caption_from_directory` (runtime).

### Changed

- Версия workspace, пакета и плагинов — `0.40.0`; обновлены
  `packaging/r11-launcher.spec`, манифесты плагинов, документация и тесты.

## [0.39.0] - 2026-12-20

Полировка соцкарточек и клавиш Home/End в сетках.

### Added

- **Карточки авторизации — нажатие (`SocialAuthorization.qml`):**
  - `social_press_scale` (100 ms): при нажатии карточка плавно сжимается к
    базовому размеру (иконка 134→128, кнопка 24→22), при отпускании снова
    увеличивается; сбрасывается при скрытии окна.
- **Home/End в сетках (`IconGridView.processKeyboard`):**
  - в многостраничных Welcome/Applications/Search `Home`/`End` переключают
    на первую/последнюю страницу через `set_page_animated` (слайд 240 ms и
    точки), выбор сбрасывается на первый элемент;
  - на одностраничных сетках и в popup-группе `Home`/`End` выбирают
    первый/последний элемент, как раньше; в поле поиска с текстом — переводят
    каретку в начало/конец; в TimeFrame — первый/последний день.
- Тесты: расширен `social_authorization_stub_toggles_and_renders`
  (анимация нажатия); `home_end_jump_grid_pages`.

### Changed

- Версия workspace, пакета и плагинов — `0.39.0`; обновлены
  `packaging/r11-launcher.spec`, манифесты плагинов, документация и тесты.

## [0.38.0] - 2026-12-20

Надёжность инлайн-видео: настраиваемый декодер и fallback при сбое.

### Added

- **Инлайн-видео — настраиваемый декодер и деградация:**
  - переменная окружения `R11_VIDEO_DECODER` задаёт программу-декодер
    (по умолчанию `ffmpeg`), пустое значение игнорируется
    (`decoder_program`, `resolve_decoder_program`);
  - `VideoPlayer::has_exited` определяет завершение процесса декодера;
  - если декодер завершился, не выдав ни одного кадра (неподдерживаемый
    кодек/сломанный ffmpeg), runtime останавливает инлайн-сессию и
    переходит к безопасному fallback: плагин `media-video` (с MIME
    активности), затем внешнее приложение (`open_video_externally`);
  - при штатном завершении после показа кадров последний кадр остаётся на
    плитке (fallback не срабатывает).
- Тест: `detects_finished_decoder_process`; расширены проверки
  `decoder_args_emit_mjpeg_pipe` (резолвинг `R11_VIDEO_DECODER`).

### Changed

- Версия workspace, пакета и плагинов — `0.38.0`; обновлены
  `packaging/r11-launcher.spec`, манифесты плагинов, документация и тесты.

## [0.37.0] - 2026-12-20

Клавиатурное переключение страниц сеток как в `IconGridView.processKeyboard`.

### Added

- **Стрелки на границах страниц (`IconGridView.processKeyboard`):**
  - `move_selection` при достижении края первой/последней группы
    многостраничной сетки переключает страницу с закольцовыванием
    (`set_page_animated`, слайд 240 ms и обновление точек страниц);
  - `Left` с первого элемента уходит на последнюю страницу (последний
    элемент), `Right` с последнего — на первую (первый элемент), `Down` с
    последнего ряда — на следующую страницу (та же колонка), `Up` с первой
    строки — на предыдущую (позиция в последней группе по
    `prev_group_pos`);
  - для `TimeFrame` логика прежняя (стрелки листают дни), для одностраничных
    сеток сохраняется закольцовывание внутри страницы.
- Тест: `move_selection_switches_pages_without_animation_skip`.

### Changed

- Версия workspace, пакета и плагинов — `0.37.0`; обновлены
  `packaging/r11-launcher.spec`, манифесты плагинов, документация и тесты.

## [0.36.0] - 2026-12-20

Инерционный флик TimeFrame и анимированный переход вкладки поиска.

### Added

- **Инерционный флик TimeFrame (`ListView.flickDeceleration = 5000`):**
  - `release_timeline_scroll` принимает ширину дня и учитывает тормозной
    путь `100·v²` пикселей (`v` в px/ms, `a = 5000 px/s²`): сильный флик
    пролетает несколько дней (с ограничением 4 дня), слабый — соседний;
  - минимум один день при превышении порога 0.30 px/ms; для медленного
    свайпа — ближайший день; ease-out длительность 200–480 ms;
  - работает и в облачной ленте (ширина дня `width/3`), и в горизонтальной
    галерее (ширина блока текущего дня).
- **Переход вкладки поиска:** набор текста и очистка поля переключают
  Search ↔ Welcome через `set_tab_animated` (240 ms слайд, как
  `tabListView.highlightMoveDuration` в эталоне).
- Тесты: `search_typing_and_clearing_slide_tabs`; расширен
  `timeline_swipe_flick_and_gallery_strip` (многодневный флик).

### Changed

- Версия workspace, пакета и плагинов — `0.36.0`; обновлены
  `packaging/r11-launcher.spec`, манифесты плагинов, документация и тесты.

## [0.35.0] - 2026-12-20

Переводы оставшихся строк раннеров поиска и меню трея.

### Added

- **Локализация раннеров и трея (13 локалей):**
  - в `.po` добавлены строки `Shell`, `Web Search`, `Plugin`,
    `Run command`, `Application Launcher`, а также пункты DBusMenu
    `Open / Close`, `Lock Screen`, `Log Out`, `Quit` с переводами для
    ar/de/es/et/eu/fr/it/pt_BR/ru/sl/sw/tr/zh_TW;
  - `r11-tray` получил зависимость `r11-i18n`: `DbusMenu` и
    `StatusNotifierItem::tool_tip` переводят подписи и описание через
    каталог домена `r11-launcher` (`dbus_menu_labels_use_translation_catalog`);
  - runtime переводит описание shell-результата «Run command» при показе
    tooltip (`data.tr("Run command")`);
  - заголовки групп поиска (`Shell`/`Recent Documents`/`Applications`/
    `Web Search`/`Plugin`) уже рендерятся через `assets.tr`.
- Тест: `dbus_menu_labels_use_translation_catalog`; `r11-mo-compile`
  успешно компилирует все 13 локалей (87 msgid на локаль).

### Changed

- Версия workspace, пакета и плагинов — `0.35.0`; обновлены
  `packaging/r11-launcher.spec`, манифесты плагинов, документация и тесты.

## [0.34.0] - 2026-12-20

XDND: drag-иконка под курсором; актуализация документации.

### Added

- **XDND drag-иконка:**
  - `X11Window::xdnd_begin(url, icon)` создаёт override-redirect окно
    48×48 с переданным изображением (`PutImage`, отдельный GC),
    отображает его и перемещает за указателем в `xdnd_update`
    (`move_xdnd_icon`), уничтожает окно/GC в `xdnd_finish`/`xdnd_cancel`;
  - runtime формирует плитку 48×48 (`xdnd_drag_pixmap`): тёмный скруглённый
    фон + иконка перетаскиваемого элемента 34×34 по центру, передаёт её в
    `xdnd_begin` при выходе drag за пределы лаунчера;
  - тест `xdnd_drag_pixmap_is_48px_tile_with_icon`.
- **Документация:** обновлён `README.md` — актуальное описание X11/XDND,
  UI/TimeFrame (свайпы, шкала, инлайн-видео, соцзаглушка, менеджер плагинов)
  и перечень отложенных возможностей вместо устаревших пунктов.

### Changed

- Версия workspace, пакета и плагинов — `0.34.0`; обновлены
  `packaging/r11-launcher.spec`, манифесты плагинов, документация и тесты.

## [0.33.0] - 2026-12-20

TimeFrame: инлайн-воспроизведение видео через внешний декодер (`ffmpeg`)
с безопасным fallback.

### Added

- **Инлайн-видео (`Video.qml`):**
  - новый модуль `r11-app::video`: запуск внешнего `ffmpeg` без FFI
    (`-re -an -vf fps=10,scale=320:-2 -f image2pipe -vcodec mjpeg -`),
    потокобезопасное чтение stdout, разбиение MJPEG-потока на JPEG-кадры по
    маркерам SOI/EOI и декодирование через `r11-icons`; ограниченный канал
    (`sync_channel(1)`) даёт естественный backpressure на паузе; `Drop`
    завершает процесс декодера;
  - `UiState::video_path`/`video_paused`/`video_control_alpha`,
    `UiAssets::video_frame`; клик по видео-плитке запускает воспроизведение
    в самой плитке, повторный клик ставит/снимает паузу;
  - при наведении на активную плитку плавно (300 ms) появляется
    центральный контрол: пауза (две полосы) или воспроизведение (треугольник)
    по `state.video_paused`;
  - декодер останавливается при скрытии окна, смене вкладки/фильтра/дня,
    когда плитка перестаёт быть видимой; если `ffmpeg` недоступен или не
    запускается — прежний безопасный fallback (`media-video` плагин →
    внешнее приложение);
  - тесты: `decoder_args_emit_mjpeg_pipe`,
    `splits_and_decodes_concatenated_jpeg_frames` (mock-декодер через
    `/bin/sh`), `inline_video_frame_and_controls_render`.
- В `r11-app` добавлена dev-зависимость `image` (для генерации тестовых
  JPEG-кадров); в рантайме по-прежнему используется только `r11-icons`.

### Changed

- Версия workspace, пакета и плагинов — `0.33.0`; обновлены
  `packaging/r11-launcher.spec`, манифесты плагинов, документация и тесты.

## [0.32.0] - 2026-12-20

TimeFrame: hover-состояния и соцоблако/галерея заглушки, анимация
выпадающих фильтров, безопасный fallback видео.

### Added

- **Соцзаглушка — hover и визуальные состояния:**
  - карточки авторизации реагируют на наведение
    (`HitTarget::SocialAuth`, `HoverTarget::SocialAuth`): иконка плавно
    растёт 128→134 px, иконка Login/Logout 22→24 px за 100 ms, как
    `authorizationItem` state `hover` в `SocialAuthorization.qml`;
  - клик по карточке проходит через общий механизм pressed/hover/release
    (переключение `social_authorized` на отпускании);
  - на странице авторизации скрыты `galleryButton` и `TimeScale` (как в
    состояниях `socialAuthorization` эталона), клики по ним не срабатывают;
  - для авторизованных сетей вместо простого сообщения рисуется
    social-заглушка (`render_social_stub`): карточки постов с цветами
    VK/Facebook в облачной раскладке (над и под `TimeScale`) или
    горизонтальной лентой из 3 карточек в галерее, плюс поясняющая плашка;
    переключается кнопкой галереи (`social`/`socialGallery`).
- **Выпадающие фильтры (`DropFilterBox.qml`):**
  - 100 ms анимация раскрытия/сворачивания списка
    (`timeline_dropdown_prev`, `timeline_dropdown_blend`,
    `set_timeline_dropdown`, `close_timeline_dropdown`,
    `advance_timeline_dropdown`): высота списка растёт/сжимается построчно
    с сохранением предыдущего списка при закрытии.
- **Видео — безопасный fallback:** клик по видео пробует плагин
  `media-video`, при его отсутствии/отказе открывает файл внешним
  приложением (инлайн-декодер не входит в чистый Rust-рендер).
- Тесты: `dropdown_open_close_animates_over_100ms`; расширен
  `social_authorization_stub_toggles_and_renders` (hover, cloud/gallery
  заглушки).

### Changed

- Версия workspace, пакета и плагинов — `0.32.0`; обновлены
  `packaging/r11-launcher.spec`, манифесты плагинов, документация и тесты.

## [0.31.0] - 2026-12-20

TimeFrame: сортировка/анимация шкалы месяцев, соцзаглушка с авторизацией,
разделение клика по изображению и иконке KLook.

### Added

- **TimeScale (`TimeScale.qml`):**
  - месяцы отображаются в хронологическом порядке (старые слева, новые
    справа), как горизонтальный `ListView` эталона;
  - окно видимых месяцев следует за выбранным днём: у нового края остаётся
    прижатым к концу (`positionViewAtEnd`), при выборе более старого месяца
    начинается с него (`positionViewAtIndex(..., Beginning)`)
    (`timeline_months_visible`);
  - `timeline_month_rects` ключуется индексами `timeline_month_scale`,
    клик по месяцу корректно выбирает день;
  - 300ms анимация подсветки выбранного месяца
    (`month_scale_current`/`month_scale_prev`/`month_scale_blend`,
    `sync_timeline_month_scale` в тике TimeFrame) — `Behavior on x` эталона.
- **Соцзаглушка — страница авторизации (`SocialAuthorization.qml`):**
  - при выборе `Manage Networks`, `All` без авторизованных сетей или
    неавторизованной сети показываются две карточки (VKontakte/Facebook) с
    цветной иконкой 128px, кнопкой Login/Logout (`login.png`/`logout.png`,
    ассеты добавлены в embedded-набор) и подписью-заглушкой;
  - клик по карточке переключает локальное состояние
    `social_authorized` (`toggle_social_network`), без сети и OAuth;
    `social_show_auth` выбирает страницу авторизации или экран-заглушку.
- **Клик по TimeFrame:**
  - обычный клик по изображению/документу открывает файл внешне
    (`Qt.openUrlExternally`), видео пробует `media-video` плагин, затем
    внешнее открытие;
  - KLook запускается только по клику на иконку `klook` в правом верхнем
    углу облачной плитки (`PressState::klook`, `activate_timeline_klook`) с
    fallback на внешнее открытие.
- Тесты: `time_scale_chronological_window_and_highlight_animation`,
  `social_authorization_stub_toggles_and_renders`; расширен
  `timeline_dropdown_selection_and_month_navigation` (порядок месяцев и
  клик по ячейке).

### Changed

- Версия workspace, пакета и плагинов — `0.31.0`; обновлены
  `packaging/r11-launcher.spec`, манифесты плагинов, документация и тесты.

## [0.30.0] - 2026-12-20

TimeFrame: drag/flick дней, горизонтальная лента галереи, KLook-оверлей.

### Added

- **TimeFrame — drag/flick дней (как горизонтальные `ListView` эталона):**
  - `TimelineScroll` и `UiState::timeline_scroll`: `begin_timeline_scroll`,
    `drag_timeline_scroll`, `release_timeline_scroll`,
    `advance_timeline_scroll`, `timeline_position`;
  - в облачной ленте свайп сдвигает три колонки дней на фиксированную
    ширину `width/3` (`timeline_cloud_columns_at`), облака плавно едут
    вместе с контентом; в галерее свайп сдвигает ленту дней на ширину
    блока текущего дня;
  - флик ≥ 300 px/s перекидывает на соседний день, медленный свайп
    возвращается/округляется к ближайшему; ease-out 200–360 ms, резиновый
    край в начале/конце списка (0.35);
  - колесо, `Left/Right/Home/End`, выбор месяца и клик по шкале анимируют
    переход (`animate_timeline_to`) и плавно двигают облака/галерею;
  - `timeline_display_index` — шкала `TimeScale` подсвечивает месяц
    видимого во время свайпа дня.
- **TimeFrame — горизонтальная лента галереи (`GalleryDelegate.qml`):**
  - ширина блока дня `ceil(count / 3) * cellSize + 2*margin`
    (`gallery_day_width`, `gallery_cell_size`, `GalleryDayBlock`);
  - `timeline_gallery_blocks`/`timeline_gallery_blocks_current` раскладывают
    дни горизонтально, центрируя выбранный блок (или выравнивая по левому
    краю, если он шире вьюпорта); ячейки 3 строки × N столбцов, дата дня
    внутри блока;
  - `timeline_gallery_area` ограничена областью над `TimeScale` (как
    `galleryView.anchors.bottom: timeScale.top`), рендер галереи идёт в
    clipped-слой и не перекрывает шкалу;
  - hit-testing/flattened hits используют блоки текущей позиции.
- **KLook-ховер:** в облачной ленте при наведении на плитку показывается
  иконка `klook` в правом верхнем углу (как `CloudRect.qml`).
- Тесты: `timeline_swipe_flick_and_gallery_strip`; обновлён
  `timeframe_hits_filters_gallery_and_cloud_items` под блочную раскладку.

### Changed

- Runtime: `SwipeState` для TimeFrame запускает день-свайп вместо drag
  элемента (удержание ≥200 ms по-прежнему позволяет перетаскивать/XDND);
  `advance_timeline_scroll` в общем тике анимаций;
  `reset_after_hide`/смена вкладки/фильтра/вида сбрасывают `timeline_scroll`.
- Версия workspace, пакета и плагинов — `0.30.0`; обновлены
  `packaging/r11-launcher.spec`, манифесты плагинов, документация и тесты.

## [0.29.0] - 2026-12-20

Полировка анимаций и popup-геометрии, XDND Move/Link + отмена, переводы.

### Added

- **Анимации:**
  - `Behavior on opacity` 300ms для иконки булавки Recent Applications
    (`UiState::pin_alphas`, `advance_ui_animations`): появление/исчезновение
    при наведении и закреплении плавное, а не мгновенное;
  - `ColorAnimation` 200ms для точек страниц (`page_dot_prev`,
    `page_dot_blend`): переход белый↔серый при смене/свайпе страницы;
  - `ColorAnimation` 200ms для подписей нижних вкладок
    (`tab_label_prev`, `tab_label_blend`): плавная смена белого/чёрного
    при переключении вкладок.
- **Popup группы — геометрия как в `PopupFrame.qml`:**
  - панель во всю ширину вкладки, привязана под ячейкой стека, высота
    зависит от числа строк попапа и формулы
    `groupCellHeight = (tabRoot.height - 75 - tabRoot.height / 5 - 10) / 4 - 1`,
    с клампингом в область вкладки и эталонным +20px запасом под тень;
  - заголовок крупнее (18px), `pen.png` рядом, `grid_top = panel.y + 72`,
    стрелка над верхней кромкой панели.
- **XDND:**
  - `XdndActionList` с `Copy`/`Move`/`Link` при старте drag (как
    `Qt::CopyAction | Qt::MoveAction | Qt::LinkAction`, приоритет Copy);
  - разбор `XdndStatus` с выбором Move/Link/Copy (`xdnd_resolve_action`,
    `xdnd_action()`), освобождение клавиатуры/указателя в `xdnd_finish`;
  - `xdnd_cancel()` — `XdndLeave` цели, снятие grab'ов и владения
    `XdndSelection`; `Escape` во время исходящего XDND отменяет drag и
    возвращает окно лаунчера.
- **Переводы:**
  - 13 локалей дополнены новыми строками UI (соцзаглушка, ошибки/подсказки,
    менеджер плагинов, «No media indexed», «Configuration error»);
  - системные Places переводятся контекстом `KFile System Bookmarks` как
    `i18nc("KFile System Bookmarks", ...)` эталона
    (`localize_places` в `r11-app::data`, 11 стандартных мест);
  - менеджер плагинов использует `assets.tr` для «No plugins discovered»,
    «enabled/disabled», «no wasm».
- Тесты: `ui_animations_pin_opacity_page_dots_and_tab_labels`,
  `popup_geometry_tracks_rows_and_is_clamped_to_tab`,
  `localize_places_uses_system_bookmark_context`,
  `xdnd_negotiates_copy_move_and_link_actions`.

### Changed

- Версия workspace, пакета и плагинов — `0.29.0`; обновлены
  `packaging/r11-launcher.spec`, манифесты плагинов, каталоги `.po`,
  документация и тесты.

## [0.28.0] - 2026-12-20

Дальнейшее сближение TimeFrame и группировок с эталоном.

### Added

- **TimeFrame — выпадающие фильтры (`DropFilterBox.qml`):**
  - локальный фильтр открывает список `All / Images / Video / Documents`
    под полем (30px строки, выбранный пункт выделен жирным), выбор применяет
    `set_timeline_filter`; отображение поля — `My Local Documents` для All,
    иначе локализованное имя фильтра;
  - социальный фильтр открывает список `All / VKontakte / Facebook /
    Manage Networks`; выбор сохраняет `timeline_social_filter`, меняет
    подпись поля и показывает соответствующий текст соцзаглушки;
  - повторный клик по полю/клик вне списка/колесо закрывают dropdown;
  - `timezone_dropdown_box_rect`, `timeline_dropdown_item_rects` в
    `r11-ui`, отрисовка `draw_timeline_dropdown` поверх содержимого;
  - `TimelineDropdown`, `timeline_dropdown`, `timeline_social_filter`,
    `set_timeline_social_filter`, `timeline_social_label`,
    `timeline_dropdown_items`.
- **TimeFrame — шкала месяцев и колесо:**
  - клик по месяцу `TimeScale` выбирает первый день этого месяца
    (`timeline_select_month`, `timeline_month_at`, `timeline_month_rects`);
  - колесо над шкалой переключает месяцы (`timeline_step_month`), над
    лентой/галереей — дни (как `_processScroll` эталона);
  - кнопка `Enable…` при отключённом индексаторе теперь кликабельна
    (`timeline_enable_button_rect`): включает `config.timeline.enabled`,
    сохраняет конфиг, пересканирует индекс и ставит превью в очередь.
- **Popup группы — переименование:**
  - `pen.png` загружается и рисуется рядом с заголовком попапа; клик по
    заголовку включает редактирование (`UiState::popup_title_edit`) с
    курсором; ввод/Backspace/Enter/Escape обрабатываются в runtime;
  - `commit_popup_rename` сохраняет новое имя: меняет caption и storageId
    на `{Имя}` (с добавлением U+200B при коллизии, как в эталоне),
    переносит ключ в `Config::stacks` и `icon_positions`, обновляет popup
    и сохраняет конфиг; `build_apps_with_stacks` восстанавливает caption из
    ключа `{...}`;
  - новые группы при drag-группировке получают эталонный ключ `{Имя}`
    и caption «<Имя> Group» (после перезапуска — «<Имя>», как в эталоне).
- **Мелочи:** поле социального фильтра показывает выбранный пункт;
  сообщения соцзаглушки различаются для VK/Facebook/Manage Networks.
- Тесты: `popup_group_rename_updates_storage_positions_and_config`,
  `timeline_dropdown_selection_and_month_navigation`; обновлён тест
  live-группировки под ключ `{C}`.

### Changed

- Версия workspace, пакета и плагинов — `0.28.0`; обновлены
  `packaging/r11-launcher.spec`, манифесты плагинов, документация и тесты.

## [0.27.0] - 2026-12-20

Сближение базового функционала с эталоном по итогам ревизии 0.26.0:
рабочая область экрана, Unicode/буфер обмена в поиске, превью Recent
Documents, lifecycle окна и обновление данных.

### Added

- **Рабочая область (`availableGeometry`):**
  - `r11-platform` читает `_NET_WORKAREA`/`_NET_CURRENT_DESKTOP` и
    пересекает её с геометрией монитора под курсором
    (`available_geometry`, `intersect_work_area`); окно и UI занимают
    рабочую область без панелей, как `root` эталона;
  - `SizesCalculator` и сетки теперь считаются от рабочей области, поэтому
    `iconSize`/`cellHeight`/страницы совпадают с эталоном при наличии
    панелей; тест `work_area_intersects_monitor_and_handles_panels`.
- **Ввод поиска как QML `TextInput`:**
  - полная поддержка Unicode/кириллицы: XKB-группа (`xkb_get_state`), Shift,
    Caps Lock, X11 keysyms (`keysym_char`: ASCII, Latin-1, Unicode-keysyms,
    кириллический диапазон, keypad); тесты `keysym_char_supports_*`;
  - каретка, выделение (Shift+Home/End, Ctrl+A, клик по полю), `Delete`,
    `Home/End` при непустом запросе, замена выделения при вводе;
  - `CLIPBOARD`: `set_clipboard`/`request_clipboard` через X11 selection
    (`UTF8_STRING`/`TARGETS`), `Ctrl+C/Ctrl+X/Ctrl+V`, событие
    `PlatformEvent::PasteText`; клик по полю поиска ставит каретку по
    координате (`search_cursor_from_x`);
  - отрисовка поля поиска в отдельном слое с горизонтальной прокруткой к
    каретке, подсветкой выделения и курсором.
- **Превью Recent Documents (как `datasource_documents.cpp`):**
  - генерация миниатюр в фоне для локальных документов (изображения, а также
    PDF/видео при включённом `preview-extra`): вписывание в
    `thumbnailsSize`, скругление 5 px (`r11_render::round_corners`) и тень
    `draw_shadow_to_pixmap(5, rgba(0,0,0,80), 0, 2)`; кэш
    `UiAssets::doc_previews` по URL назначения;
  - отрисовка превью в ячейках Recent Documents с fallback на иконку типа;
  - клик по документу теперь перемещает его в начало списка (как эталон);
  - тесты `document_thumbnail_rounds_and_adds_reference_shadow`,
    `search_text_editing_and_document_preview_render`.
- **Lifecycle окна и обновление данных:**
  - при скрытии окна (`reset_after_hide`) очищается поиск/каретка/выделение,
    сбрасываются вкладка на Welcome, страницы/popup/plugin manager/tooltip/
    drag, фильтр и вид TimeFrame — как `onWindowHidden` эталона;
  - при показе (`state.refresh_pending`) выполняется
    `AppData::reload_dynamic()` (каталог приложений, recent apps,
    места, документы), пересборка сетки приложений, догрузка новых иконок и
    постановка превью новых документов в очередь;
  - при входе на TimeFrame выполняется `AppData::reload_timeline()` и
    обновление превью (аналог нового поиска Baloo при открытии вкладки);
  - `hover`-подсказка теперь появляется через 1000 ms (как эталон), даты
    TimeFrame используют переведённые сокращения месяцев из каталога.

### Changed

- Версия workspace, пакета и плагинов — `0.27.0`; обновлены
  `packaging/r11-launcher.spec`, манифесты плагинов, документация и тесты.

## [0.26.0] - 2026-12-20

Исправление отзывчивости перетаскивания иконок и сворачивание списка команд
плагинов.

### Fixed

- **Скорость и отзывчивость drag-анимаций:**
  - все `Motion`-события из одной порции `poll_events()` обрабатываются без
    промежуточной отрисовки; кадр рисуется один раз после обработки пачки
    (`needs_redraw`), поэтому плавающая иконка больше не отстаёт от курсора
    из-за рендера на каждое событие мыши;
  - `follow_drag_visual` при движении курсора сразу переводит плитку в режим
    следования 1:1 (подъём 100ms остаётся только для захвата без движения),
    так что иконка не «догоняет» указатель через ease-in-out;
  - в цикле событий во время активного drag/свайпа/анимации пауза
    опроса сокращена с 12ms до 1ms (без активных анимаций остаётся 12ms);
  - убран лишний `follow_drag_visual` при старте drag из tick-цикла, чтобы
    сохранить плавный подъём при удержании.
- **Сворачивание списка команд плагина:**
  - `PluginManagerState::expanded: bool` (`set_expanded`/`toggle_expanded`);
    `plugin_manager_specs` показывает строки возможностей только для
    выбранного плагина при `expanded == true`;
  - повторный клик по заголовку выбранного плагина сворачивает/разворачивает
    его список команд; клик по другому плагину выбирает и разворачивает его,
    клики по toggle/строкам возможностей работают как раньше;
  - клавиатура: `Left` сворачивает, `Right` разворачивает список команд
    выбранного плагина; `Up/Down` при свёрнутом списке переходят между
    плагинами, пропуская скрытые команды;
  - автопрокрутка к выбранному плагину сохраняется после сворачивания/
    разворачивания; подсказка внизу обновлена (`Left/Right fold`).
- Тест менеджера плагинов расширен проверкой сворачивания/разворачивания
  списка возможностей.

### Changed

- Версия workspace, пакета и плагинов — `0.26.0`; обновлены
  `packaging/r11-launcher.spec`, манифесты плагинов, документация и тесты.

## [0.25.0] - 2026-12-20

Захват иконок и группировка с живыми действиями и анимациями по мотивам
`Cell.qml`/`GridWithGroupTabMouse.qml`; возвращена прокрутка списка плагинов.

### Added

- **Анимация захвата и перетаскивания иконок (`DragVisual`, `Cell.qml`):**
  - `UiState::drag_visual` с фазами `Dragging` (подъём от ячейки к курсору,
    100ms InOutQuad), `Dropping` (возврат/переезд к новой ячейке, 100ms),
    `Removing` (scale→0 при уходе в группу, 250ms);
  - плавающая ячейка с иконкой/подписью (включая stacked-иконки) следует
    за курсором (`follow_drag_visual`), исходная ячейка скрыта, отрисовка
    обрезается по области вкладки (`composite_clipped`);
  - reflow соседних ячеек 150ms InOutQuad: `cell_moves` по `storage_id`
    (`set_cell_moves`/`cell_move_rect`/`advance_cell_moves`), применяется в
    сетках Welcome/Applications и popup стека.
- **Живые действия при перетаскивании:**
  - Applications: удержание 200ms в центральной части другой плитки
    образует группу (`apps_stack_source_into_target`, caption «<name> Group»,
    stacked-иконка обновляется сразу, исходная иконка удаляется из сетки и
    плавно сжимается в 0); при уводе с группы она разгруппировывается
    (`apps_unstack_current`, target восстанавливается); увод в промежуток
    или на не-центральную часть — live-reorder (`reorder_apps_live`) с
    анимацией; стек нельзя вложить в другой стек — только переместить;
    конфигурация stacks/icon_positions сохраняется при отпускании
    (`sync_apps_config`);
  - Recent Applications: live-reorder при движении (интервал 0 как в
    эталоне), сохранение `recent_apps` при отпускании, drop-анимация;
  - popup стека: live-reorder дочерних иконок с 150ms анимацией; вынос
    иконки за пределы popup (`convert_stack_drag_out`) разгруппировывает её
    и продолжает drag как обычную иконку Applications (можно перенести в
    другую группу);
  - перенос между страницами Applications: удержание у левого/правого края
    (15 px; 300ms до первого перехода, далее 800ms) переносит иконку в конец
    соседней страницы (`switch_drag_page`) с анимированным переключением
    страницы; уход за пределы окна восстанавливает live-изменения
    (`restore_drag_before_xdnd`) перед системным XDND;
  - удержание ≥200ms (как `mousePressTimer` эталона) в tick-цикле поднимает
    иконку и запускает drag без движения; быстрый горизонтальный сдвиг до
    200ms остаётся свайпом страницы; после удержания/сдвига клик не
    активирует элемент.
- **Прокрутка списка плагинов возвращена:**
  - `PluginManagerState::scroll`; колесо мыши прокручивает список на ±44 px,
    `PageUp`/`PageDown` — на ±180 px (`plugin_manager_scroll_by`);
  - автопрокрутка к выбранному плагину и его возможностям
    (`plugin_manager_ensure_selected_visible`) при навигации;
  - список рисуется в clipped-слое (строки не залезают на заголовок/подвал)
    и дополняется полосой прокрутки (`plugin_manager_scroll_metrics`);
    клики вне видимой области списка игнорируются.
- Тесты: `drag_visual_animations_and_cell_moves`,
  `live_grouping_stacks_and_unstack_restores_order`, расширенный тест
  прокрутки/метрик менеджера плагинов.

### Changed

- Версия workspace, пакета и плагинов — `0.25.0`; обновлены
  `packaging/r11-launcher.spec`, манифесты плагинов, документация и тесты.

## [0.24.0] - 2026-12-20

Листание страниц сеток мышью в стиле мобильного свайпа/флика, как
`ListView` (`snapMode: SnapOneItem`, `orientation: Horizontal`,
`flickDeceleration: 5000`, `interactive: true`) в эталоне.

### Added

- **Интерактивный свайп страниц (`UiState::page_scroll`, `PageScroll`):**
  - страницы следуют за курсором 1:1 во время перетаскивания
    (`begin_page_scroll`, `drag_page_scroll`, `release_page_scroll`),
    с резиновым сопротивлением (0.35) за первой/последней страницей;
  - при отпускании выбор страницы учитывает расстояние и скорость флика:
    быстрый свайп влево/вправо (`|v| ≥ 0.3 px/ms`) перелистывает на
    следующую/предыдущую страницу, медленный — притягивается к ближайшей
    (`round`), с ease-out cubic анимацией 180–320 мс (`advance_page_scroll`);
  - рендер `render_with_assets` рисует две соседние страницы в дробной
    позиции (`position` в единицах страниц), поэтому свайп непрерывный;
    выделение скрыто во время жеста; при смене страницы выбор сбрасывается;
  - колесо/точки/`PageUp`/`PageDown` по-прежнему работают и отменяют
    незавершённый свайп.
- **Жест в runtime:**
  - `SwipeState` + порог 8 px и горизонтальное преобладание запускают
    свайп в области `GridWithGroupTabListView` (от `topBar+16` до `H-84`,
    вся ширина) на Welcome/Applications/Search при наличии >1 страницы;
  - удержание на элементе ≥200 мс (как `mousePressTimer` эталона) перед
    перетаскиванием запускает внутренний drag/stack или XDND, а не свайп;
    быстрый горизонтальный сдвиг с иконки — свайп страницы; короткий клик
    без движения по-прежнему активирует элемент;
  - скорость флика сглаживается по событиям `Motion` (~0.65 новая выборка),
    ограничена ±8 px/ms.
- Тест `page_swipe_follows_drag_and_snaps_with_flick`: перетаскивание на
  полстраницы, флик влево/вправо, притягивание при медленном сдвиге,
  резиновый край первой страницы, отмена свайпа программным переходом.

### Changed

- Версия workspace, пакета и плагинов — `0.24.0`; обновлены
  `packaging/r11-launcher.spec`, манифесты плагинов, документация и тесты.

## [0.23.0] - 2026-12-20

Приведение сетки иконок на страницах к геометрии эталонных QML-компонентов
(`IconGridView.qml`, `Cell.qml`, `GridWithGroup.qml`, `ApplicationsTab.qml`,
`WelcomeTab.qml`).

### Fixed

- **Высота строк и число рядов на страницах:**
  - введена высота viewport `grid_list_height = height - topBar -
    BOTTOM_BAR_HEIGHT - 50` (соответствует `GridWithGroupTabListView.height`);
  - Applications: `cell_h = grid_list_height / 5 - 1` (167 px при 1280×1024
    вместо ошибочных 177) и число рядов `floor(grid_list_height / cell_h)` —
    **5 рядов × 7 = 35 значков на страницу** (ранее 4 ряда/28);
  - Welcome: `cell_h = (grid_list_height - 3·40 - 2·32) / 4` = 165 px при
    1280×1024 (вместо 177), фиксированная высота ячейки, одна страница
    (`isForceOnOneScreen`), без сжатия под число групп, контейнер выровнен по
    низу (4 ряда+заголовки точно заполняют 844 px);
  - Search: `cell_h = SizesCalculator::cell_height()` (170 px при 1280×1024),
    разбиение по строкам групп сохранено.
- **Горизонтальная сетка (`IconGridView`/`Cell`):**
  - `grid_geometry` теперь разделяет `stride` (`GridView.cellWidth =
    (width - spacing)/columns - 1`, дробный шаг слота) и `tile_w`
    (`Cell.width = constants.cellWidth`, 130 px при 1280×1024);
  - `cell_rect` возвращает плитку `tile_w × cell_h` в позиции
    `x = spacing + round(col * stride)` (делегаты выровнены по левому краю
    слота, как в QML), а не растянутую на весь слот ячейку;
  - иконка и подпись центрируются внутри плитки 130 px, ширина подписи
    `tile_w - 10` = 120 px (ранее 165 px), клики/selection/pin/arrow
    привязаны к плитке; промежутки между плитками не кликабельны.
- **Оформление групп:** отрисовывается `group_line.png` под заголовком
  (`x=3`, `width=width-67`, `y=header+23`, `height=3`, как `lineDecoration`
  в `GridWithGroup.qml`); ассет добавлен во встроенный fallback.
- **Stacked-иконки:** фон `stacked_icon_bg.png` рисуется nine-slice
  (границы 11/16/11/15) в `iconRect` размером `icon + 5×4`; дочерние иконки
  раскладываются по `GeneralIconProvider.cpp` (outline 4, margin 3, 3×3 при
  `iconSize >= 96`, иначе 2×2, последние N, без центрирования неполного
  ряда).
- Добавлен тест `grid_geometry_matches_reference_layout` (1280×1024:
  `cell_h=167`, 35 значков, `left=46`, `stride≈175.2857`, `tile_w=130`,
  шаг колонок/рядов, некликабельность промежутка).

### Changed

- Версия workspace, пакета и плагинов — `0.23.0`; обновлены
  `packaging/r11-launcher.spec`, манифесты плагинов, документация и тесты.

## [0.22.0] - 2026-12-20

Исправление пустых ярлыков и иконок приложений, установленных/созданных в
домашней директории пользователя.

### Fixed

- **Пользовательские каталоги приложений:** `AppData::load` сканирует не только
  `$XDG_DATA_HOME`, но и явно `~/.local/share`, `~/.kde/share`,
  `~/.kde4/share` (с дедупликацией), поэтому ярлыки из домашнего каталога
  KDE4/R11.1 читаются даже при нестандартном `XDG_DATA_HOME`.
- **Переопределения из дома:** `Catalog::scan` резервирует `storage_id` за
  первым (наиболее приоритетным) `.desktop`-файлом; `Hidden=true` /
  `NoDisplay=true` в домашнем каталоге теперь корректно скрывает системный
  дубликат, а не оставляет его видимым.
- **Пути к иконкам в домашних ярлыках:** `Icon=` поддерживает `~/`, `$HOME/`,
  `${HOME}/`, `file://` и относительные пути (разрешаются от каталога
  `.desktop`-файла, включая `./icon.png` и пути без расширения).
- **Форматы иконок:**
  - добавлен чистый Rust-декодер XPM (`parse_xpm`) для legacy-иконок KDE4,
    используемых в домашних темах/ярлыках;
  - расширение без известного типа определяется по сигнатуре файла;
  - поиск иконок без расширения (`Icon=/home/user/icon`) пробует `.png`,
    `.svg`, `.xpm`.
- **Темы иконок из дома:**
  - порядок корней поиска: `~/.local/share/icons`, `$XDG_DATA_HOME/icons`,
    `~/.icons`, `~/.kde/share/icons`, `~/.kde4/share/icons`, системные
    каталоги, `~/.local/share/pixmaps`, `/usr/local/share/pixmaps`,
    `/usr/share/pixmaps` (домашние имеют приоритет);
  - учитываются `ScaledDirectories`;
  - ленивый рекурсивный fallback-индекс по всем корням находит иконки в
    пользовательских темах без `index.theme`, с другим именем темы или в
    нестандартных подкаталогах (выбирается вариант из каталога `apps` с
    ближайшим размером).
- **Пустые подписи и заглушки:**
  - при отсутствии перевода в запрошенной локали и пустом базовом `Name`
    берётся любое локализованное `Name`;
  - в каталоге приложений пустой `Name` заменяется на `GenericName` или имя
    файла, а пустой `Icon` — на `application-x-executable`;
  - `draw_icon` при отсутствии иконки использует общий значок приложения
    (`application-x-executable`/`application-default-icon`), а не пустой
    квадрат.
- Добавлены тесты: декодирование XPM и поиск в теме без `index.theme`,
  абсолютные пути с неизвестным расширением, относительный `Icon=`,
  локализованный `Name` без базового поля, скрытие системного дубликата
  домашним `Hidden=true`.

### Changed

- Версия workspace, пакета и плагинов — `0.22.0`; обновлены
  `packaging/r11-launcher.spec`, манифесты плагинов, документация и тесты.

## [0.21.0] - 2026-12-20

Приведение прокрутки к эталонным горизонтальным страницам с точками,
кеширование рендера, встроенный fallback ассетов и исправление поиска.

### Fixed

- **Прокрутка приведена к эталону (`GridWithGroupTabListView`/`GridWithGroupTab`):**
  - вертикальный `scroll_y` заменён горизонтальными страницами
    (`UiState::page`/`page_transition`, `set_page_animated`,
    `advance_page_transition`, `clamp_page`);
  - Applications разбивается на страницы по `rowsFit × columns` (например,
    4×7 = 28 значков для 1280×1024; без частично обрезанного 5-го ряда);
  - Search: группы раннеров разбиваются на страницы по строкам
    (`split_pages`, как `createTabsFromGroups`);
  - Welcome: `isForceOnOneScreen` — все группы на одной странице; при
    переполнении cell height слегка уменьшается, чтобы всё осталось видимым;
  - внизу по центру — кликабельные точки страниц (6×6 px, шаг 20, активная
    белая/остальные серые, hit-зона 26×30, `HitTarget::PageDot`);
  - колесо мыши и `PageUp/PageDown` переключают страницы без закольцовывания;
    анимация сдвига страницы 240ms (`PageTransition`), выбор сбрасывается на
    первой ячейке новой страницы;
  - `flattened_hits`/`navigation_groups`/`hit_test` работают с текущей
    страницей и глобальными индексами (`GroupLayout::item_offset`), drag
    reorder учитывает offset страницы.
- **Активация результатов поиска:** `search_groups` теперь возвращает реальный
  id раннера (`services`/`shell`/`recentdocuments`), а не отображаемое имя;
  ранее `ItemSource::Search("Applications")` не находился в `SearchResults`,
  из-за чего клик/Enter по результатам поиска не работал.
- **Ассеты всегда доступны (исправление тёмного поля поиска, чёрного квадрата
  вместо кнопок питания, отсутствующей метлы и т. п.):**
  - `assets_dir()` проверяет наличие `search_bar_bg.png` у кандидатов и
    рассматривает каталог рядом с бинарником (`../share/r11-launcher/assets`),
    `R11_ASSETS_DIR`, `/usr/share/...`, локальный `assets` и путь от
    `CARGO_MANIFEST_DIR`;
  - все именованные PNG-ассеты, фон `background.jpg`, `rosa-icon.png` и
    `default_user_pic.png` встроены через `include_bytes!` как fallback, если
    файловый каталог отсутствует/неполный (`embedded_asset`,
    `load_asset_with_fallback`, `load_background_with_fallback`).
- **Скорость:**
  - кеши текста в `TextRenderer`: measure/wrap/clip/draw (рендер глифов в
    маску один раз, затем быстрый блендинг цветом); устранено повторное
    шейпинг-формование всех подписей каждый кадр;
  - кеш масштабированных иконок `UiAssets::scaled_cached` (по
    имени/размеру), `draw_icon` больше не вызывает `resize_exact` на каждый
    кадр;
  - быстрое композитирование фонового изображения напрямую по массиву
    пикселей вместо `blend_pixel` на каждый пиксель;
  - тестовый рендер 3 кадров 1280×1024 ускорился с ~8.7 с (debug) до ~0.3 с
    (release).
- **Недавние приложения/места:**
  - `Catalog::find_entry_flexible` + `RecentApps` — устойчивый поиск
    storage id (точное совпадение, workaround `kde4-`/`kde5-`, уникальное
    совпадение по basename), чтобы импортированные/устаревшие id находились;
  - добавлены KDE4-пути `kfileplaces/bookmarks.xml`
    (`~/.kde`, `~/.kde4`, `/usr/share/kde4/...`).
- **Список плагинов больше не пустой:**
  - `paths::plugin_dirs()` расширен: `R11_PLUGIN_DIRS`, `/usr/share/...`,
    `$XDG_DATA_HOME/r11-launcher/plugins`, `../share/r11-launcher/plugins`
    рядом с бинарником, локальный `plugins` (cwd) и `plugins` репозитория;
  - `r11_plugin::builtin_plugins`/`discover_with_builtins`: все 7 встроенных
    плагинов (`social-stub`, `media-video`, `preview-extra`,
    `import-rosa-launcher`, `de-kde`, `de-gnome`, `search-extra`) с
    манифестами и WASM встроены через `include_str!`/`include_bytes!` и
    добавляются, если не найдены на диске (`PluginDescriptor::embedded_wasm`);
  - `WasmPlugin` загружает `embedded_wasm`, если нет `wasm_path`;
  - `AppData`, CLI-управление (`--plugin-enable/--plugin-grant` и др.),
    импорт и менеджер плагинов используют `discover_with_builtins`;
    `plugin_entries`/`load_enabled_plugin` учитывают встроенный WASM.
  - Тест `builtin_plugins_list_and_load_embedded_wasm`.
- **Проверка ассетов:** тест `bundled_reference_assets_decode` декодирует все
  PNG в `assets/` и проверяет, что они не пустые/не полностью прозрачные.

### Changed

- Версия workspace и пакета — `0.21.0`; обновлены `packaging/r11-launcher.spec`,
  манифесты плагинов, документация и тесты.
- В `r11-ui` добавлены алиасы типов для кешей/страничных спецификаций,
  удалён устаревший вертикальный `scroll_y`/`scroll_metrics`.

### Known limitations

- Анимация страниц — горизонтальный слайд 240ms (аналог QML snap), без
  инерционного флика/тач-жеста; точки страниц без 200ms ColorAnimation.
- Страницы Search строятся по строкам групп; при очень большом числе
  результатов заголовок группы повторяется на следующей странице.
- Расширения (KRunner/Baloo, дополнительные раннеры `search-extra`, KLook
  `--embedded`, переводы новых строк) по-прежнему отложены до стабилизации
  базового функционала.

## [0.20.0] - 2026-12-19

Исправление базовых проблем основного окна: запуск программ по клику,
прокрутка сеток, кириллические шрифты и локализованные подписи, упаковка
сгруппированных иконок.

### Fixed

- **Запуск по клику:** в `ButtonRelease` `pending_press` забирался в локальную
  переменную и терялся, поэтому активация элементов (приложения, документы,
  места, поиск, стек) не срабатывала; теперь используется сохранённый
  `press` (`activate_press` сбрасывается только при drag/XDND).
- **Прокрутка основного окна:**
  - `UiState::scroll_y`, `scroll_metrics`, `scroll_step`; полный список
    приложений больше не обрезается до первой страницы (`item_count =
    apps.len()`);
  - `welcome_groups`/`applications_layout`/`search_groups` учитывают
    смещение; при переполнении контент выравнивается по верху и
    прокручивается, иначе сохраняется прежнее нижнее выравнивание;
  - прокрутка колесом мыши (кроме нижней панели и TimeFrame) и
    `PageUp/PageDown` на высоту страницы;
  - `ensure_selected_visible` автоматически подкручивает содержимое при
    клавиатурной навигации (стрелки/Home/End), не мешая ручной прокрутке;
  - отсечение содержимого вкладки слоем по viewport (`render_tab_with_scroll`)
    и учёт viewport в `hit_test`, чтобы прокрученные ячейки не рисовались и не
    нажимались поверх TopBar/BottomBar;
  - индикатор прокрутки справа (`draw_scrollbar`);
  - сброс `scroll_y` при смене вкладки/поиска/фильтра/вида, клампинг при
    изменении размера окна.
- **Пустые подписи/кириллица:**
  - встроенные шрифты заменены на Liberation Sans Regular/Bold
    (`assets/fonts/LiberationSans-*.ttf`, Latin+Greek+Cyrillic) вместо
    Bitstream Vera без кириллицы; sans-serif/serif/monospace-фолбэк указывает на
    Liberation Sans;
  - `r11-catalog`: поддержка локализованных полей `.desktop`
    (`Name[ru]`, `GenericName[ru]`, `Comment[ru]` и др.) по
    `LC_ALL`/`LC_MESSAGES`/`LANGUAGE`/`LANG` с приоритетом полной локали,
    затем языка, затем базового значения; работает и при отсутствии базового
    `Name`.
- **Сгруппированные иконки:** `draw_stacked_icon` показывает последние N
  дочерних иконок (как эталон) и динамически подбирает сетку/центрирует
  неполный ряд — без пустых квадрантов; для 2 иконок — две колонки, для 3 —
  2 сверху + 1 по центру снизу.
- **Иконки:** безымянные SVG-иконки ищутся и в fallback-каталогах
  (`pixmaps`/`hicolor`), снимается суффикс `.xpm`; добавлена
  `applications-internet` в базовый набор.
- **Кнопка очистки документов:** `documents_clear_rect` не возвращает область
  вне viewport (нельзя случайно очистить документы кликом по TopBar при
  прокрутке).
- Тесты: прокрутка Applications и достижимость последнего элемента,
  переполнение Welcome, локализованный разбор `.desktop`, шрифт с пустой
  базой, ранее — менеджер плагинов и плагины.

### Changed

- Версия workspace и пакета — `0.20.0`; обновлены `packaging/r11-launcher.spec`,
  манифесты плагинов, `assets/fonts/README.txt`, документация и тесты.

### Known limitations

- Прокрутка вертикальная постраничная/построчная (не горизонтальные
  ListView-страницы QML как в эталоне); инерции/плавного скролла нет,
  `scroll_y` общий для активной вкладки и сбрасывается при её смене.
- Расширения (KRunner/Baloo, дополнительные раннеры `search-extra`, KLook
  `--embedded`, переводы новых строк) отложены до стабилизации базового
  функционала.

## [0.19.0] - 2026-12-19

Фоновое read-действие DE-плагинов, мост KLook в `de-kde` и автопрокрутка
менеджера плагинов.

### Added

- DE background read action (`de-kde`/`de-gnome`):
  - `op=background` → `status=ok\ndir=/usr/share/backgrounds` (WAT-ветка в
    обоих плагинах; `de-gnome` перенёс буфер запроса на 2048, чтобы не
    пересекаться с новыми данными);
  - `plugins::de_background_dir` (проверка `read:<prefix>` через
    `check_read_permission`) и `background_from_dir` (сортированный поиск
    `png/jpg/jpeg/svg`);
  - runtime загружает фон из плагина (при включённом плагине и гранте
    `read:/usr/share/backgrounds`) до основного fallback
    `r11_icons::load_background`.
- KLook bridge (`de-kde`):
  - манифест дополнен `run:klook`; `op=klook` → `argv=klook\narg={path}`;
  - `plugins::de_klook_command` подставляет путь и проверяет грант
    `run:klook`;
  - активация активности TimeFrame (изображение/документ/видео после
    `media-video`) сначала пробует KLook, затем fallback `xdg-open`.
- Автопрокрутка UI-менеджера плагинов: если список не помещается в панель,
  `plugin_manager_rows` начинают окно с выбранного плагина (выделение всегда
  видимо при навигации).
- Тесты: `background_from_dir` (сортировка/фильтр расширений), гранты и
  ответы `de-kde`/`de-gnome` для background/klook, автопрокрутка строк
  менеджера.

### Changed

- Версия workspace и пакета — `0.19.0`; обновлены `packaging/r11-launcher.spec`,
  манифесты плагинов, `plugins-src/extra-plugins`, документация и тесты.

### Known limitations

- Фоновое действие ищет первый подходящий файл в `/usr/share/backgrounds` и не
  учитывает настройки темы Plasma/KDE помимо уже поддерживаемых ядром;
  `de-gnome` не имеет KLook-моста.
- KLook запускается как обычный внешний процесс `klook <path>` (без
  `--embedded`/D-Bus-оверлея `org.kde.klook` из эталона).
- `search-extra` по-прежнему даёт только веб-поиск; мосты KRunner/Baloo не
  реализованы; переводы новых строк менеджера плагинов и живой smoke
  RPM/XEmbed остаются впереди.

## [0.18.0] - 2026-12-19

UI-менеджер плагинов (просмотр, включение и выдача прав) и команда
`--plugin-manager`.

### Added

- UI-оверлей менеджера плагинов (`r11-ui`):
  - типы `PluginEntryView`, `PluginCapabilityView`, `PluginManagerState`,
    `PluginManagerAction`; `UiState::plugin_manager`,
    `open_plugin_manager(entries)`, `close_plugin_manager()`;
  - `PluginManagerState`: навигация Up/Down между плагинами и их
    возможностями, переключение enabled (`Space`/`Enter`) и grant
    (`Enter`) с возвратом действия для runtime;
  - `plugin_manager_panel`/`plugin_manager_rows` (панель, строки плагинов,
    чекбоксы возможностей) и `draw_plugin_manager`: тёмный backdrop, панель,
    название/тип/версия/id/wasm, кнопка enabled/disabled, раскрытые
    возможности выбранного плагина, подсказка управления;
  - открытие/закрытие по `F2`, `Esc`, клику вне панели; клик по строке
    плагина выбирает его, по кнопке — переключает enabled, по строке
    возможности — grant.
- Runtime-интеграция:
  - `plugin_entries()` в `r11-app/src/plugins.rs` — снимок плагинов и
    фактических прав из конфига;
  - `open_plugin_manager`, `apply_plugin_manager_action` (сохранение через
    `set_plugin_enabled_at`/`set_plugin_grant_at`, перечитывание
    `config.toml` и `discover`, синхронизация состояния с сохранением
    выбранного элемента), `handle_plugin_manager_click`;
  - `LauncherCommand::ShowPlugins` в D-Bus (`ShowPlugins`) и Unix-IPC
    (`show-plugins`/`plugins`); CLI `--plugin-manager` (запуск или
    переключение уже запущенного экземпляра);
  - `XK_F2` в `r11-platform`.
- Тесты: навигация/переключения менеджера и рендер оверлея,
  `plugin_entries` (enabled/granted/has_wasm), IPC-команда `show-plugins`,
  D-Bus `ShowPlugins` в roundtrip.

### Changed

- Версия workspace и пакета — `0.18.0`; обновлены `packaging/r11-launcher.spec`,
  манифесты плагинов, документация и тесты.

### Known limitations

- Строки оверлея («Plugins», «enabled/disabled», подсказка) пока не добавлены в
  `.po` и отображаются по-английски; прокрутка длинного списка плагинов не
  реализована (список обрезается по высоте панели).
- Клик по строке возможности переключает grant сразу (без отдельного
  подтверждения); менеджер сохраняет изменения немедленно.
- Мосты KRunner/Baloo/KLook, фоновые read-действия `de-kde`/`de-gnome` и
  расширенные раннеры `search-extra` (калькулятор/файлы) остаются на следующий
  релиз; ранее зафиксированные ограничения (ARGB-окно, DnD/XDND, 300ms
  opacity-анимация булавки, внешние утилиты превью/видео, живой smoke
  RPM/XEmbed) сохраняются.

## [0.17.0] - 2026-12-19

Визуальные детали взаимодействия: анимация высоты и стрелка попапа,
pressed-состояния, crossfade наведения и анимация вращения кнопки очистки.

### Added

- Попап стека:
  - `UiState::popup_anim` и `advance_popup_anim(dt_ms)` — раскрытие/сворачивание
    панели за 250ms с `InOutQuad` (`PopupFrame.qml` `NumberAnimation`);
  - рендер содержимого попапа в слой и выдача по высоте `ease_in_out_quad`;
    закрытие ждёт завершения и затемнения (200ms), и анимации высоты (250ms);
  - стрелка `popup_arrow.png` над панелью, привязанная к центру иконки-стека
    (`applications_layout` + `parent_storage_id`), с прозрачностью по анимации.
- Pressed-состояния и активация по отпусканию:
  - `UiState::pressed` (`HoverTarget`), `pressed_button` в runtime;
  - ассеты `lock_press.png`, `shutdown_press.png`, `clear_pressed.png`,
    `clip_pressed.png` загружаются и отрисовываются при нажатии;
  - Lock/Logout/Clear/Pin теперь срабатывают на `ButtonRelease` при сохранении
    наведения (как `SessionButton`/`GridWithGroupTabMouse` в эталоне), сброс
    pressed при уходе курсора.
- Crossfade наведения 100ms (`hover_prev`, `hover_blend`,
  `advance_hover`, `hover_alpha`) для `lock`/`shutdown`/`clear`:
  плавная смена normal ↔ hover и hover ↔ hover.
- Анимация вращения щётки очистки документов (`clear_anim_active/ms/done`,
  `start_clear_animation`, `advance_clear_animation`, `clear_rotation_deg`):
  углы 0→−90 (250ms) →0 (150ms) →−90 (250ms) →0 (150ms), поворот иконки
  (`rotate_image_deg` вокруг (17,5)); фактическая очистка документов
  выполняется по завершении анимации.
- Тесты: кадры анимации высоты и стрелки попапа, ожидание обоих таймеров
  закрытия, таймлайн вращения щётки, crossfade наведения, отрисовка
  pressed-ассета.

### Changed

- Версия workspace и пакета — `0.17.0`; обновлены `packaging/r11-launcher.spec`,
  манифесты плагинов, документация и тесты.
- Runtime загружает `popup_arrow.png`, `lock_press.png`, `shutdown_press.png`,
  `clear_pressed.png`, `clip_pressed.png`; таймер цикла (12ms) продвигает
  `advance_popup_anim`, `advance_hover`, `advance_clear_animation`.

### Known limitations

- Hover-crossfade применяется к `lock`/`shutdown`/`clear`; появление/исчезновение
  булавки и смена её hover-вариантов (`clip_*_hover`/`clip_pressed`) пока без
  300ms opacity-анимации (как в `Cell.qml`).
- Анимация высоты попапа реализована отсечением слоя по высоте (без
  перекладки дочерних элементов QML); при закрытии панель сворачивается
  одновременно с затемнением.
- Ранее зафиксированные ограничения (ARGB-окно, DnD/XDND без hover-стекинга,
  плагины без UI-управления и мостов KRunner/Baloo/KLook, внешние утилиты для
  превью/видео, живой smoke RPM/XEmbed) остаются.

## [0.16.0] - 2026-12-19

Плагины `de-kde`, `de-gnome` и `search-extra`: DE-действия через D-Bus/CLI,
веб-поиск как дополнительный раннер и отмена фоновых превью.

### Added

- `de-kde` и `de-gnome` (WAT-генерация в `plugins-src/extra-plugins`, WASM
  497 и 469 байт):
  - структурированные ответы `kind=de/op=lock|logout` с дескриптором
    `service/path/interface/method`; `de-kde` также `op=menu-editor` →
    `argv=kmenuedit`;
  - `r11-plugin::check_dbus_permission` (`dbus:<service>` + grant) и
    `parse_key_values`;
  - `r11-dbus::call_desktop_action` с фиксированными безопасными сигнатурами
    (`Lock()`, `ksmserver.logout(-1,-1,-1)`, GNOME `Logout(1)`), отклонение
    неизвестных сервисов/методов;
  - `plugins::de_dbus_action`, `resolve_session_action` (порядок по
    `XDG_CURRENT_DESKTOP`), `menu_editor_command`; кнопки Lock/Logout и
    D-Bus-команды в runtime сначала используют DE-плагин, затем fallback
    `r11-dbus`;
  - CLI `--menu-editor` запускает `kmenuedit` через `de-kde` при наличии
    `run:kmenuedit`;
  - манифесты дополнены `dbus:org.kde.screensaver` (`de-kde`) и
    `dbus:org.gnome.ScreenSaver` (`de-gnome`).
- `search-extra` (WASM 303 байта):
  - отвечает на `kind=search` предложением веб-поиска
    (`runner=web`, `url=https://duckduckgo.com/?q={query}`);
  - `plugins::search_extra_group` подставляет percent-encoded запрос и
    добавляет группу `plugin:web` («Web Search») в результаты поиска;
  - `r11-search`: `RUNNER_PLUGIN_WEB`, отображаемое имя «Web Search» и
    `SearchAction::OpenUrl` для результатов плагина; при выключенном плагине
    базовый поиск не меняется.
- Отмена фоновой загрузки превью: `Arc<AtomicBool>` проверяется между
  активностями и выставляется при `Quit`.
- Тесты: ответы и права `de-kde`/`de-gnome` (lock/logout/menu-editor),
  отклонение неизвестных D-Bus сигнатур, `search-extra` (веб-группа и
  percent-encoding), `parse_key_values`, `action_for` для `plugin:web`.

### Changed

- Версия workspace и пакета — `0.16.0`; обновлены `packaging/r11-launcher.spec`,
  манифесты плагинов (`de-kde`, `de-gnome`, `search-extra`), `plugins-src/*`,
  документация и тесты.

### Known limitations

- `de-kde`/`de-gnome` пока не используют `read:/usr/share/backgrounds` и
  `config:write` для фоновых/шрифтовых мостов (фон и `kdeglobals` читает ядро);
  мосты KRunner/Baloo/KLook не реализованы.
- `search-extra` предоставляет только веб-поиск (калькулятор/поиск файлов —
  в следующих версиях).
- UI-управления плагинами по-прежнему нет (CLI и `config.toml`); внешние
  `pdftoppm`/`ffmpeg`/`mpv` нужны для соответствующих плагинов; живой smoke
  RPM/XEmbed/DE остаётся впереди.

## [0.15.0] - 2026-12-19

Встроенный шрифт-фолбэк для рендера текста (работа без системных шрифтов) и
герметичный тест `r11-ui`.

### Fixed

- `r11-ui`: паника `no default font found` в `cosmic-text` на сборочных
  окружениях без установленных системных шрифтов (`renders_shell_with_reference_sizes`,
  `tab_transition_and_tooltip_render`, `stack_popup_renders_and_handles_hits`,
  `translations_are_used_by_renderer`, `truetype_text_measure_clip_and_cyrillic`,
  `renders_search_and_timeline_states`, `window_fade_and_popup_closing_render`):
  - в `assets/fonts/` добавлены `Vera.ttf`/`VeraBd.ttf` (Bitstream Vera Sans,
    эталонный шрифт QML) с заметкой о лицензии;
  - `TextRenderer` загружает их через `include_bytes!` в `FontSystem` независимо
    от системных шрифтов, назначает sans-serif/serif/monospace-фолбэк и
    использует семейство из `kdeglobals` только если оно реально доступно;
  - тест `bundled_font_renders_with_empty_font_database` проверяет измерение и
    отрисовку кириллицы/жирного на пустой базе шрифтов.

### Changed

- Версия workspace и пакета — `0.15.0`; обновлены `packaging/r11-launcher.spec`
  (`%files` включает `assets/fonts` через `cp -a assets`), манифесты плагинов,
  документация и тесты.
- В `Cargo.toml`/`r11-ui` закреплена dev-зависимость `fontdb = 0.16.2` для
  проверки сценария без системных шрифтов.

## [0.14.0] - 2026-12-19

Управление плагинами из CLI, импорт конфигурации `rosa-launcher`
(`import-rosa-launcher`), текстовые WAT-исходники плагинов и устойчивые к
отсутствию бинарных ассетов тесты.

### Added

- CLI-управление плагинами (`r11-app/src/cli.rs`, `plugins.rs`, `main.rs`):
  - `--plugin-enable ID`, `--plugin-disable ID`, `--plugin-grant ID CAP`,
    `--plugin-revoke ID CAP`, `--import-rosa FILE`;
  - `set_plugin_enabled_at`, `set_plugin_grant_at` (проверка существования
    плагина и объявленной возможности, дедупликация грантов, удаление пустых
    списков, атомарная запись конфига);
  - справка `--help` дополнена новыми опциями.
- Импорт эталонного конфига `rosa-launcher`:
  - `r11-config`: `parse_rosa_launcherrc` (KConfig-секции `[General]`
    `Recent applications`/`Pinned recent applications`/`Background opacity`,
    `[Stacks]`, `[Apps positions]`; экранированные запятые, ошибки на битых
    строках, конечная opacity с клампингом), `RosaLauncherImport`,
    `Config::apply_rosa_import`;
  - `r11-plugin::check_read_permission` — проверка manifest `read:<prefix>` и
    grant по префиксу пути (точное совпадение или вложенный путь);
  - `plugins/import-rosa-launcher/plugin.wasm` (225 байт) — структурированный
    ответ `status=ok\nimporter=rosa-launcher`;
  - `plugins::import_rosa_file` — проверка enabled/`read:`/`config:write`,
    канонизация пути, вызов плагина, импорт и сохранение конфига, сводка в CLI;
  - `plugins-src/extra-plugins` теперь также пишет текстовые WAT-исходники
    (`wat/media-video.wat`, `wat/preview-extra.wat`,
    `wat/import-rosa-launcher.wat`) и генерирует WASM импортёра.
- Устойчивые тесты плагинов: если бинарные `plugins/*/plugin.wasm` отсутствуют
  в тестовом окружении, тесты `r11-plugin`/`r11-app` собирают эквивалентные
  WASM из текстовых WAT-исходников во временном каталоге (устраняет падения
  `media_plugin_requires_grant...` и `preview_plugin_selects...`).
- Тесты: разбор/применение KConfig-импорта, управление плагинами и валидация
  прав, импорт через плагин с отказом вне разрешённого префикса, CLI
  `--plugin-enable/--plugin-grant/--plugin-revoke/--plugin-disable`.

### Fixed

- Тесты `media_plugin_requires_grant_and_substitutes_path` и
  `preview_plugin_selects_pdf_and_video_commands` больше не зависят от наличия
  бинарных `plugin.wasm` в сборочном окружении.

### Changed

- Версия workspace и пакета — `0.14.0`; обновлены `packaging/r11-launcher.spec`,
  манифесты плагинов, `plugins-src/*`, документация и тесты.

### Known limitations

- Плагины `de-kde`, `de-gnome`, `search-extra` остаются манифестами без
  `plugin.wasm` и хост-обработчиков; управления плагинами из UI нет (CLI и
  `config.toml`).
- Импорт `rosa-launcher` поддерживает подмножество KConfig (recent/pinned,
  stacks, icon positions, background opacity); остальные ключи игнорируются.
- Ранее зафиксированные ограничения (анимации окна без ARGB, попап без
  анимации высоты/стрелки, hover без pressed/переходов, DnD/XDND, фоновые
  превью без отмены, живой smoke RPM/XEmbed) остаются.

## [0.13.0] - 2026-12-19

Расширение plugin ABI (структурированные строковые запросы/ответы и права на
процессы), реальные плагины `media-video` и `preview-extra`, превью видео/PDF;
герметичный тест `r11-icons`.

### Added

- ABI v1 structured text (без импортов, обратносовместимо):
  - опциональные экспорты `r11_request_ptr/cap`, `r11_response_ptr/len` и
    операция `OP_EXEC_REQUEST = 16`;
  - `WasmPlugin::supports_requests()`, `call_request(op, request)`,
    `exec_request(request)` с проверкой границ памяти, лимитами запроса
    64 KiB / ответа 256 KiB, отдельным топливом на вызов;
  - протокол `key=value` (`encode_request`), разбор ответа
    `parse_exec_response` (`status=skip` или `argv=`/`arg=` → `PluginExec`);
    подстановка `{path}`/`{out}` выполняет хост;
  - `check_process_permission(plugin, config, program)` — проверка manifest
    `run:<program>` (точное имя или basename пути) и grant в конфиге.
- WASM-плагины действий (генератор `plugins-src/extra-plugins` на `wat`):
  - `plugins/media-video/plugin.wasm` (219 байт) — возвращает шаблон
    `mpv -- {path}`;
  - `plugins/preview-extra/plugin.wasm` (452 байта) — по `kind=pdf`/`video`
    возвращает шаблоны `pdftoppm`/`ffmpeg` для миниатюр.
- Хост-исполнение в `r11-app/src/plugins.rs`:
  - `load_enabled_plugin`, `resolve_plugin_argv`, `substitute_argv`,
    `request_argv`, `media_video_command`, `preview_command`,
    `spawn_detached`, `run_preview_command` (таймаут 10 с, очистка временных
    файлов, декодирование результата через `r11-icons`);
  - активация видео в TimeFrame: при включённом/разрешённом `media-video`
    запускается `mpv -- <path>`, иначе — прежний fallback `xdg-open`;
  - фоновый загрузчик превью теперь обрабатывает до 24 активностей
    Image/Video/Document: изображения декодируются как раньше, для PDF/видео
    при включённом `preview-extra` с грантами `run:pdftoppm`/`run:ffmpeg`
    генерируются миниатюры; при отказе/ошибке плитка остаётся с иконкой.
- Тесты: structured ABI/границы/парсинг ответа, загрузка и ответы реальных
  `media-video`/`preview-extra`, проверка прав и подстановки путей, запуск
  preview-хелпера и декодирование PNG.

### Fixed

- `r11-icons`: тест `user_identity_and_face_fallback` больше не зависит от
  окружения (`XDG_DATA_HOME/DIRS` с реальным `faces/<login>.png`): добавлен
  герметичный `load_user_face_from(assets, login, dirs)`, публичный
  `load_user_face` использует его; тест проверяет приоритет
  `faces/<login>.png` → `faces/default.png` → `default_user_pic.png`.

### Changed

- Версия workspace и пакета — `0.13.0`; обновлены `packaging/r11-launcher.spec`,
  манифесты плагинов, `plugins-src/social-stub`, документация и тесты.

### Known limitations

- Плагины `de-kde`, `de-gnome`, `search-extra`, `import-rosa-launcher` пока
  остаются манифестами без `plugin.wasm` и хост-обработчиков; управления
  плагинами из UI нет (включение и гранты задаются в `config.toml`:
  `[plugins] preview-extra = true`, `[plugin_grants] preview-extra =
  ["run:pdftoppm", "run:ffmpeg"]`).
- `preview-extra`/`media-video` требуют установленных внешних утилит
  (`pdftoppm`, `ffmpeg`, `mpv`); при их отсутствии/ошибке используется
  fallback (иконка / `xdg-open`), PDF-превью поддерживает только
  `application/pdf`/`.pdf`.
- Фоновые превью не отменяются при смене фильтра/дня (поток дочитывает первые
  24 активности, внешние команды ограничены таймаутом 10 с); временные файлы
  создаются в системном temp с pid/индексом.
- Ранее зафиксированные ограничения (анимации окна без ARGB, попап без
  анимации высоты/стрелки, hover без pressed/переходов, DnD/XDND, плагины
  кроме перечисленных, живой smoke RPM/XEmbed) остаются.

## [0.12.0] - 2026-12-19

Анимации состояния (подсветка, окно, попап, подсказка, индикатор вкладок),
hover-варианты иконок, точная навигация по группам и выбор плиток TimeFrame.

### Added

- Анимация подсветки выбора (150ms, `GridWithGroup.qml` Behavior):
  - `HighlightState`, `UiState::highlight`/`highlight_target`,
    `sync_highlight(w, h)`, `advance_highlight(dt_ms)`, `highlight_rect()`,
    `highlight_alpha()`;
  - плавное перемещение/изменение размера рамки `grid_selection.png`
    (линейная интерполяция from→to) и fade-in/out прозрачности;
  - при закрытии попапа подсветка скрывается и возвращается к элементу
    активной вкладки после завершения анимации затемнения.
- Появление окна (500ms): `window_fade`, `start_show_animation()`,
  `advance_window_fade(dt_ms)`; плавное проявление из чёрного при старте,
  `Toggle`/`Show` и возврате после отменённого XDND.
- Затемнение попапа (200ms): `popup_dim`/`popup_closing`,
  `open_popup()`, `close_popup()` (анимированное закрытие),
  `close_popup_immediate()`, `advance_popup_dim(dt_ms)`; затемнение 0.6
  плавно нарастает/угасает, панель рисуется до конца fade-out.
- Fade подсказки (300ms): `tooltip_alpha`/`tooltip_closing`,
  `show_tooltip()`, `hide_tooltip()`, `advance_tooltip(dt_ms)`; рендер
  подсказки через промежуточный слой с `with_opacity`.
- Анимация индикатора активной вкладки (200ms, BottomBar `Behavior on x`):
  позиция/ширина `tab_button.png` интерполируются по прогрессу
  `TabTransition`, ограниченному 200/240.
- Hover-варианты иконок: `HoverTarget` (`Lock`, `Shutdown`, `Clear`,
  `Pin(usize)`), `UiState::hover`/`hover_item`; runtime отслеживает
  `MotionNotify` и перерисовывает `lock_hover.png`/`shutdown_hover.png`,
  `clear_hover.png`, `clip_icon_hover.png`/`clip_button_hover.png`/
  `clip_active_hover.png` (для закреплённых и наведения на горячую зону
  булавки); загружены соответствующие ассеты.
- Точная клавиатурная навигация по группам (`IconGridView.processKeyboard`):
  - `navigation_groups()`, `NavDirection`, `move_selection(state, w, h, dir)`
    с переходом через границы групп Welcome (Recent Applications ↔ Places ↔
    Recent Documents) и групп Search, формулой `prev_group_pos` для `Up` и
    переносом внутри Applications/Search/попапа;
  - `Left/Right/Up/Down` в runtime используют `move_selection`; `Home/End`
    остаются первым/последним элементом (для TimeFrame — первым/последним днём).
- Выбор плиток TimeFrame: `timeline_hits()` (активности выбранного дня в Cloud
  или Gallery), `flattened_hits`/подсветка/tooltip для плиток; `Up/Down`
  перемещают выбор по плиткам, `Enter` открывает выбранный файл и скрывает
  окно; `Left/Right/Home/End` и колесо переключают день со сбросом выбора.

### Changed

- Версия workspace и пакета — `0.12.0`; обновлены `packaging/r11-launcher.spec`,
  манифесты плагинов, документация и тесты.
- Runtime `present()` синхронизирует цель подсветки; таймер цикла (12ms,
  ограничение dt ≤100ms) продвигает все анимации; `present`/`toggle_window`/
  `show_window` работают с `&mut UiState`.

### Known limitations

- Появление окна реализовано как fade из чёрного поверх полностью
  непрозрачного окна (без ARGB-композитинга); QML `opacity` корневого элемента
  не воспроизводится пиксельно.
- Закрытие попапа анимирует только затемнение (без `NumberAnimation` высоты
  `PopupFrame.qml` и без стрелки `popup_arrow.png`); панель исчезает по
  завершении fade-out.
- Hover-состояния без промежуточных opacity-анимаций (100ms/300ms) и без
  pressed-вариантов (`lock_press`, `shutdown_press`, `clear_pressed`,
  `clip_pressed`) и анимации вращения щётки; кнопка очистки документов
  по-прежнему видима постоянно.
- В TimeFrame `Up/Down` и `Enter` для плиток — расширение относительно
  эталонного QML (там стрелки меняют месяц/день, а плитки не имеют
  клавиатурного фокуса); `Left/Right` переключают день, а не месяц.
- Ранее зафиксированные ограничения (DnD/XDND без hover-стекинга и
  drag-иконки, фоновые превью только первых 24 изображений, плагины кроме
  `social-stub`, живой smoke RPM/XEmbed) остаются.

## [0.11.0] - 2026-12-19

Попапы стеков приложений, внутренний drag-and-drop, XDND-источник и фоновая
загрузка превью.

### Added

- Стеки приложений и попап (`StackPopup`):
  - `LauncherItem.stack` — дочерние приложения стека (формат конфига
    `stacks`: ключ → список storage id через запятую; стек из <2 элементов
    игнорируется);
  - `UiState::stack_popup`/`drag_highlight`, `UiState::close_popup()`;
    попап закрывается по Escape, клику вне панели и при смене вкладки;
  - рендер стопки иконок на `stacked_icon_bg.png` (сетка 2×2 или 3×3 в
    зависимости от размера иконки), `imagePath` вида
    `image://generalicon/stacked/a|b|...`;
  - `stack_popup_layout` — панель попапа в геометрии QML (`PopupFrame.qml`),
    сетка 4 строки, заголовок; рендер затемнения 0.6, рамки, панели и тени
    `popup_group_shadow.png`;
  - `ItemSource::StackItem { index }` в hit-test, `flattened_hits`,
    клавиатурном выборе, Enter и tooltip (заголовок/описание приложения).
- Внутренний drag-and-drop (порог 8 px, подсветка цели `grid_selection.png`):
  - Recent Applications — перестановка через `RecentApps::item_dragged` с
    сохранением конфига;
  - Applications — перетаскивание приложения на другое создаёт/расширяет стек
    (`merge_stack`, сохранение `stacks`), сброс на ячейку/пустую область сетки
    меняет порядок (`icon_positions`, сохраняется в конфиг и применяется при
    загрузке);
  - попап стека — перестановка дочерних элементов (сохраняется `stacks`),
    перетаскивание за пределы панели распаковывает элемент из стека.
- XDND-источник в `r11-platform` (чистый `x11rb`, без libX11):
  - атомы `XdndAware`/`XdndSelection`/`XdndEnter`/`XdndPosition`/`XdndStatus`/
    `XdndDrop`/`XdndFinished`/`XdndLeave`/`XdndActionCopy`/`text/uri-list`;
  - `xdnd_begin` (владение `XdndSelection`, активный grab указателя на root),
    `xdnd_update` (поиск XdndAware-окна под курсором обходом предков, отправка
    Enter/Position/Leave), `xdnd_finish` (Drop при принятой позиции, иначе Leave,
    снятие grab), обработка `XdndStatus`, `SelectionRequest` (ответ
    `text/uri-list`/UTF-8) и `SelectionClear`;
  - runtime: внешний drag из Places/Documents/Search/Timeline после движения
    >8 px, а из Applications/Recent Applications — при уходе в верхнюю/нижнюю
    зону; окно скрывается на время drag и восстанавливается при отмене; URL
    берутся из существующих `item_url_dnd`/`LauncherItem::file_url`.
- Фоновая загрузка превью TimeFrame: до 24 миниатюр 320×240 декодируются в
  отдельном потоке, результаты забираются событийным циклом; окно доступно
  сразу после старта.
- Runtime загружает `popup_group_shadow.png` и обрабатывает `ButtonRelease`
  для клика/завершения drag (клик активирует элемент только при совпадении
  press/release).

### Changed

- Версия workspace и пакета — `0.11.0`; обновлены `packaging/r11-launcher.spec`,
  манифесты плагинов, документация и тесты.
- `build_apps_with_stacks` учитывает `icon_positions` и порог стека ≥2;
  добавлены тесты на стеки/порядок и отрисовку попапа.

### Known limitations

- Попап стека без анимации высоты (`PopupFrame.qml` `NumberAnimation`), без
  стрелки `popup_arrow.png` над иконкой-источником и без hover-наведения
  (наведение на стек не открывает попап автоматически — только клик/Enter).
- Стеки создаются сбросом на другой элемент без 200ms-задержки наведения
  (`mousePressHoverTimer`); вложенные стеки сохраняются ограниченно; drag из
  попапа наружу распаковывает элемент, а не переносит его на сетку.
- XDND передаёт только `text/uri-list` (без пиксельной иконки drag, без
  `XdndActionMove`/`XdndActionLink` и без постраничного переноса по сеткам);
  внешний drag не отменяется по Escape до отпускания кнопки.
- Превью грузятся одним фоновым потоком для первых 24 изображений без
  отмены/перезапуска при смене фильтров; видео/PDF-превью по-прежнему нет.
- Ранее зафиксированные ограничения (анимации подсветки/окна/popup/fade
  подсказки, точная навигация по группам Welcome, выбор плиток TimeFrame,
  плагины кроме `social-stub`, живой smoke RPM/XEmbed) остаются.

## [0.10.0] - 2026-12-19

Анимация перехода вкладок и всплывающие подсказки (tooltip).

### Added

- Анимация перехода вкладок (`TabTransition`, 240ms, как `highlightMoveDuration` в
  `main.qml`):
  - `UiState::set_tab_animated`, `cycle_tab_animated`, `advance_transition(dt_ms)`;
  - рендер двух слоёв (старая и новая вкладка) с горизонтальным сдвигом
    `±progress*width` и наложением на общий фон/TopBar/BottomBar;
  - вкладки, переключаемые клавиатурой/колесом/кликом, используют анимированный
    переход; направление зависит от разницы индексов;
  - во время перехода подсветка выбора не рисуется.
- Всплывающие подсказки при наведении:
  - обработка `MotionNotify` в runtime через `hit_test`, отслеживание текущего
    элемента (`hover_hit`) и задержка 300ms (как `Tooltip.qml`);
  - `tooltip_data(state, hit)` — заголовок/описание для приложений, недавних
    приложений, мест, документов, результатов поиска и активностей TimeFrame;
  - рендер `draw_tooltip`: панель шириной ~200px на `tooltip.png` nine-slice
    (border 12/10/11/11), перенос заголовка (bold) и описания, переворот вверх при
    нехватке места, тень текста;
  - скрытие подсказки при движении вне элемента, клике или нажатии клавиши.
- Runtime загружает `tooltip.png` и использует реальный таймер цикла (12ms) для
  продвижения анимации и задержки подсказки.

### Changed

- Версия workspace и пакета — `0.10.0`; обновлены `packaging/r11-launcher.spec`,
  манифесты плагинов, документация и тесты.

### Known limitations

- Нет анимации перемещения подсветки выбора (Behavior 150ms), плавного появления
  окна (`NumberAnimation` 500ms), затемнения фона при popup (200ms) и fade-анимации
  самой подсказки (300ms); подсказка появляется/исчезает мгновенно.
- Значок булавки показывается только у закреплённых элементов (без hover-варианта
  `clip_icon_hover`); кнопка очистки документов видима постоянно.
- Попапы стеков, DnD/XDND, многопоточная загрузка превью и плагины кроме
  `social-stub` — в следующих версиях.

## [0.9.0] - 2026-12-19

Клавиатурная навигация по сеткам и подсветка выбранного элемента.

### Added

- Выбор элемента в активной вкладке (`UiState::selected_item`) и подсветка
  `grid_selection.png` (nine-slice border 5/7/5/7, рамка `cell + 2px`) поверх
  Welcome, Applications и Search.
- `r11-ui::shell`: `flattened_hits`, `selection_len`, `selected_hit` — плоский
  список навигируемых элементов активной вкладки (Welcome группы в порядке
  Recent Applications → Places → Recent Documents; Applications; группы Search).
- Клавиатура в runtime:
  - `Left/Right` — перемещение выбора на ±1 элемент в сетках (на TimeFrame —
    переключение дня, как раньше);
  - `Up/Down` — ±7 элементов (строка сетки), на TimeFrame — переключение дня;
  - `Home/End` — первый/последний элемент (на TimeFrame — первый/последний день);
  - `PageUp/PageDown` — предыдущая/следующая вкладка;
  - `Enter` — активация выбранного элемента (запуск приложения/открытие
    документа/места/результата поиска) и скрытие окна.
- Сброс выбора при смене вкладки, вводе/очистке поиска, смене фильтра и режима
  Cloud/Gallery.
- Runtime загружает `grid_selection.png` как именованный ассет.

### Changed

- Версия workspace и пакета — `0.9.0`; обновлены `packaging/r11-launcher.spec`,
  манифесты плагинов, документация и тесты.

### Known limitations

- Навигация по группам Welcome реализована как плоский список, а не как точный
  переход между GridView-группами QML (`prevGridGroup/nextGridGroup`).
- Нет плавной анимации перемещения подсветки (QML Behavior 150ms), hover-подсветки,
  попапов стеков и DnD/XDND.
- TimeFrame-плитки не участвуют в клавиатурном выборе/Enter (навигация по дням —
  колесо/стрелки).

## [0.8.0] - 2026-12-19

Горизонтальная лента дней TimeFrame, закрепление недавних приложений и очистка
недавних документов.

### Added

- TimeFrame Cloud: горизонтальная 3-колоночная лента дней (`TimelineDelegate`-стиль):
  выбранный день в центре, более старый слева, более новый справа; облака
  чередуются над/под центрированной шкалой времени по чётности дня
  (`timeline_cloud_columns`, `TimelineColumn`); соседние дни отображаются вместе с
  выбранным и кликабельны; колесо и `Left/Right` сдвигают выбранный день.
- Закрепление недавних приложений:
  - горячая зона в правом верхнем углу ячейки Recent Applications
    (`HitTarget::RecentPin(index)`, 24×24, отступ 6px);
  - значок булавки `clip_active.png` для закреплённых элементов;
  - клик переключает pinned, сохраняет конфиг и обновляет UI без скрытия окна.
- Очистка недавних документов:
  - кнопка `clear.png` 24×24 в заголовке группы Recent Documents
    (`documents_clear_rect`, позиция `39 + textWidth("Recent Documents") + 10`);
  - клик вызывает `RecentDocuments::clear_default()` и очищает группу в UI.
- `r11-documents::RecentDocuments::clear_default()` — очистка стандартных
  KDE/XDG recent-каталогов и `recently-used.xbel`.

### Changed

- Версия workspace и пакета — `0.8.0`; обновлены `packaging/r11-launcher.spec`,
  манифесты плагинов, документация и тесты.
- Runtime загружает ассеты `clip_active.png` и `clear.png` в `UiAssets::named`.

### Known limitations

- Нет плавной анимации перехода между днями/вкладками и hover-подсветки (значок
  булавки показывается только для закреплённых элементов; кнопка очистки видима
  постоянно, а не только при фокусе).
- DnD (перетаскивание приложений, стеков, наружу/внутрь), попапы стеков и
  клавиатурная навигация по сеткам ещё не реализованы.
- Раскладка облака 5–7 остаётся приближением; точная пиксельная сверка с QML
  не автоматизирована.

## [0.7.0] - 2026-12-19

Локализация UI и сборка `.mo` на чистом Rust.

### Added

- `r11-i18n`:
  - парсер gettext `.po` (`msgctxt`, многострочные строки, экранирование,
    `msgid_plural`/`msgstr[0]`, игнорирование комментариев и устаревших `#~` записей);
  - писатель GNU `.mo` (little-endian, таблицы original/translation, совместим с
    собственным `Catalog::parse` и gettext);
  - `compile_directory(po_root, out_root, domain)` — компиляция
    `po/<lang>/r11-launcher.po` в `<out>/<lang>/LC_MESSAGES/r11-launcher.mo`;
  - CLI `r11-mo-compile <po-root> <out-locale-dir> [domain]`;
  - тесты: разбор/сборка `.mo`, компиляция всех 13 локалей эталона, проверка
    переводов (`ru`: «Приветствие», «Приложения»; `zh_TW` отличается от английского).
- Локализованный UI (`r11-ui`):
  - `UiAssets::catalog` и `UiAssets::tr()`; runtime загружает каталог `r11-launcher`
    для текущей локали (`LANG`/`LC_MESSAGES`/`LC_ALL`);
  - переведены подписи вкладок (`Welcome`, `Applications`, `TimeFrame`), заголовки
    групп Welcome (`Recent Applications`, `Places`, `Recent Documents`), фильтры
    TimeFrame (`My Local Documents`, `Social Networking Sites`, `All`, `Images`,
    `Video`, `Documents`), месяцы шкалы (`JAN..DEC`, `UND`), состояние отключённого
    индексатора (`Baloo is disabled…`) и кнопка `Enable...`.
- RPM spec:
  - `%build` собирает `r11-launcher` и `r11-mo-compile`;
  - `%install` компилирует 13 локалей в `%{buildroot}%{_datadir}/locale`,
    `%find_lang r11-launcher` и `%files -f r11-launcher.lang`.

### Changed

- Версия workspace и пакета — `0.7.0`; обновлены манифесты плагинов, документация
  и тесты.

### Known limitations

- Тексты, отсутствующие в `.po` эталона (сообщение соцзаглушки, «No media indexed»,
  имена раннеров поиска, пункты DBusMenu), пока отображаются на английском.
- Оставшиеся QML-состояния (точная горизонтальная лента дней, анимации, попапы,
  DnD, контекстные меню, стек-иконки) и плагины кроме `social-stub` — в следующих
  версиях.
- RPM-сборка на реальном образе R11.1 не запускалась (нет сборочной среды в
  окружении); spec обновлён и подготовлен.

## [0.6.0] - 2026-12-19

Локальный TimeFrame: облако дня, галерея, фильтры, шкала и превью изображений.

### Added

- `r11-ui` TimeFrame UI (вкладка 3):
  - строка фильтров по `DropFilterBox.qml`: два блока 330×30 («My Local Documents»
    и «Social Networking Sites»), циклическое переключение локального фильтра
    `All → Images → Video → Documents → All`, социальный блок показывает
    уведомление-заглушку «Social networks are not implemented in this build»;
  - кнопка галереи/назад (`gallery.png` / `back.png`) 60×32 слева сверху,
    переключение Cloud ↔ Gallery;
  - шкала времени: год, месяцы из `TimeScaleModel` (`build_time_scale`), подсветка
    активного месяца ассетами `active-left/center/right.png`, фон
    `scale-left/center/right.png`, подписи `JAN..DEC`;
  - облако дня: раскладка до 7 элементов (изображения 4 / видео 2 / документ 1 для
    `All`, либо до 7 элементов выбранного типа для фильтров `Images/Video/Documents`),
    геометрия по мотивам `CloudOne..CloudSeven.qml`, дата `dd MMM yyyy`, подпись имени
    файла, play-иконка для видео;
  - галерея дня: сетка до 3 строк с превью, подписями и play-иконкой;
  - превью изображений: до 24 изображений из ленты декодируются при запуске
    (`r11-icons`), масштабируются до 320×240 и кэшируются в `UiAssets::previews`;
    для видео/документов и отсутствующих превью используется тематическая иконка;
  - состояния: отключённый индексатор («Indexing is disabled…»), пустая лента
    («No media indexed»), уведомление соцзаглушки;
  - навигация: колесо над областью ленты меняет день, `Left/Right` на TimeFrame
    переключают день; клик по плитке открывает файл через `xdg-open`.
- Скопированы ассеты TimeFrame (`assets/timeframe/*`: `gallery.png`, `back.png`,
  `drop-down.png`, `month1.png`, `scale-*.png`, `active-*.png`, `play-empty.png`
  и др.); runtime загружает их как `tf_*` и подключает иконки
  `image-x-generic`/`video-x-generic`/`application-pdf`.
- `UiState` хранит `timeline_days: Vec<DayGroup>`, `timeline_enabled`,
  `timeline_filter`, `timeline_index`, `timeline_view`, `social_stub_notice`;
  добавлены публичные помощники фильтрации/выбора активностей
  (`timeline_filtered_days`, `timeline_cloud_activities`,
  `timeline_gallery_activities`, `timeline_display_activities`,
  `timeline_selected_day`, `timeline_month_scale`).

### Changed

- Версия workspace и пакета — `0.6.0`; обновлены `packaging/r11-launcher.spec`,
  манифесты плагинов, документация и тесты.
- Ассеты `assets/timeframe/*` входят в пакет (каталог `assets/` уже включён в `%files`).

### Known limitations

- Лента дней пока показывает один выбранный день (без горизонтальной 3-колоночной
  ленты с чередованием облаков над/под шкалой, как в `TimeLineDelegate.qml`).
- Раскладка облака 5–7 элементов является приближением к `CloudFive..Seven.qml`.
- Нет анимаций перехода/масштаба, всплывающих попапов, DnD, контекстных меню,
  стек-иконок и кнопок очистки/закрепления.
- Превью генерируются только для изображений (видео/PDF-превью требуют плагинов).

## [0.5.0] - 2026-12-19

Завершение иконки в панели/трее: D-Bus-меню и XEmbed-fallback.

### Added

- `r11-tray`: реализовано `com.canonical.dbusmenu` на `/MenuBar`:
  - свойства `Version=3`, `TextDirection="ltr"`, `Status="normal"`, `IconThemePath=[]`;
  - `GetLayout(parent_id, recursion_depth, property_names)`, `GetGroupProperties`,
    `GetProperty`, `Event`, `AboutToShow`;
  - меню из 4 пунктов: `Open / Close` (Toggle), `Lock Screen` (Lock), `Log Out`
    (Logout), `Quit` (Quit); корневой пункт `children-display="submenu"`;
  - SNI-свойство `Menu` теперь указывает на `/MenuBar` (вместо `/NO_MENU`).
- `r11-tray::xembed`: XEmbed system tray fallback (`_NET_SYSTEM_TRAY_S<screen>`):
  - проверка selection owner, создание окна 22×22, `_XEMBED_INFO` (version 0),
    отправка `_NET_SYSTEM_TRAY_OPCODE`/`SYSTEM_TRAY_REQUEST_DOCK`;
  - обработка `ReparentNotify` (map), `Expose` (отрисовка), `ConfigureNotify`
    (перемасштабирование), `ButtonPress` (1 — Toggle, 2 — Show, 3 — Toggle);
  - рендер ARGB32-иконки в BGRA depth-24 с композитингом над чёрным и маска
    прозрачности через XShape (`shape_mask`), если расширение доступно;
  - запуск в отдельном потоке на собственном X11-соединении; отсутствие трея —
    не фатально.
- `r11-dbus::LauncherCommand`/D-Bus-сервис/Unix-socket IPC: команды `Lock`,
  `Logout`, `Quit` (методы `Lock`, `Logout`, `Quit` в `org.r11.Launcher`);
  runtime обрабатывает их без падения.
- Runtime: SNI используется как основной механизм; если watcher не зарегистрировал
  элемент (нет SNI-хоста), автоматически поднимается XEmbed-fallback.

### Changed

- Версия workspace и пакета — `0.5.0`; обновлены `packaging/r11-launcher.spec`,
  манифесты плагинов, документация и тесты.
- X11-зависимость `x11rb` добавлена в `r11-tray` (уже была в workspace; новых
  C/FFI-зависимостей нет).

### Known limitations

- XEmbed-fallback проверен юнит-тестом рендера/маски и компиляцией; живая проверка
  в панели KDE4/XFCE требует X11-сессии и вынесена в ручной smoke-чек.
- Dock-режим (отдельная всегда-видимая иконка без трея) не реализован.
- Оставшиеся QML-состояния (TimeFrame-лента/облако/галерея, попапы, анимации, DnD,
  контекстные меню, стек-иконки) и плагины, кроме `social-stub`, ещё впереди.

## [0.4.0] - 2026-12-19

Визуальный пасс оболочки по QML-эталону (main.qml/TopBar.qml/BottomBar.qml/Cell.qml)
и кликабельные базовые действия.

### Added

- Точная геометрия оболочки (`r11-ui::shell`):
  - фон: чёрный непрозрачный backdrop + растянутый (`Stretch`) wallpaper с
    `Background opacity` поверх чёрного (как `backgroundImage` в `main.qml`), вместо
    прежнего crop/overlay;
  - TopBar: высота `80` при высоте окна > 800, иначе `60`; аватар `16px` слева
    размером `topBar.height - 16`; имя пользователя 18pt `#eee` с тенью; поле поиска
    по центру шириной `400/250/200` и высотой `35/30` (скрыто на TimeFrame),
    `search_bar_bg.png` nine-slice (border 6), `search_pic.png`, ввод
    pixelSize `16/14`; кнопки сеанса `session_buttons_bg.png` (`114×68`/`85×51`),
    `lock.png` и `shutdown.png` нужных размеров; декоративная линия `lines_up.png`;
  - BottomBar: высота `50`, `tab_buttons_bg.png` (`width-39 × 49`, bottom margin 11),
    три вкладки `Welcome`/`Applications`/`TimeFrame` (`TabButton` 27px, шрифт 13px,
    активная — чёрный текст, неактивные — белый), активная подложка
    `tab_button.png` (nine-slice border 6/7); Search (0) не имеет кнопки в нижней панели;
  - сетки (`IconGridView`/`Cell`/`GridWithGroup`): `cellHorizontalSpacing =
    max(0, (width - cellWidth*7)/8)`, `cellWidth = (width - spacing)/7 - 1`,
    `iconSize/5` сверху, `iconSize/8` до подписи, подпись `bold` pointSize
    `iconTextSize` (`#eee`, тень, до 3 строк word-wrap по центру), группы Welcome
    (`Recent Applications`, `Places`, `Recent Documents`) с заголовком 14px bold,
    `groupTextHeight 24`, `textToGridSpacing 16`, `gridWithGroupsSpacing 32`,
    нижним выравниванием; Applications — одна сетка без заголовка с
    `groupCellHeight = tabHeight/5 - 1` и фильтром по числу помещающихся строк;
    Search — группы `Shell`/`Recent Documents`/`Applications` в той же сетке.
- Интерактивность оболочки:
  - `hit_test`: кнопки блокировки/завершения, поле поиска, три вкладки BottomBar,
    ячейки активной вкладки;
  - клик по приложению/недавнему приложению/месту/документу/результату поиска
    запускает соответствующий объект (или команду/URL), обновляет Recent Apps и
    сохраняет конфиг, скрывает окно;
  - блокировка и завершение сеанса из TopBar (порядок как в эталоне:
    `org.kde.screensaver` → `org.freedesktop.ScreenSaver` → logind для блокировки;
    `org.kde.ksmserver` → GNOME SessionManager для logout);
  - поведение поиска: набор текста переключает на вкладку Search (0), очистка поля
    возвращает Welcome (1); Space при пустом поле переключает вкладки, при непустом —
    добавляет пробел в запрос; колесо на BottomBar не выходит за 1..3.
- Загрузка всех используемых ассетов эталона в `UiAssets` (`tab_button`,
  `tab_buttons_bg`, `search_bar_bg`, `search_pic`, `session_buttons_bg`, `lock`,
  `shutdown`, `lines_up`, `user_face`, wallpaper).

### Changed

- `r11-dbus::lock_session`: порядок fallback приведён к эталонному KDE4 (сначала
  `org.kde.screensaver`), затем freedesktop и logind.
- Версия workspace и пакета — `0.4.0`; обновлены `packaging/r11-launcher.spec`,
  манифесты плагинов, документация и тесты.

### Known limitations

- Полный порт оставшихся QML-состояний (TimeFrame-лента/галерея/облако/соцсети,
  попапы, анимации переходов, drag-and-drop, контекстные меню, стек-иконки,
  кнопки очистки/закрепления) ещё впереди.
- Окно непрозрачное, как и эталон (ARGB/композитинг не требуется для паритета,
  отдельный режим прозрачности не реализован).
- Трей: XEmbed/dock-fallback и D-Bus-меню (`Menu` → `/NO_MENU`) не реализованы.
- Plugin ABI v1 по-прежнему только числовые экспорты без импортов; остальные
  плагины — только манифесты.

## [0.3.0] - 2026-12-19

Настоящие шрифты, SVG-иконки и песочница WASM-плагинов.

### Added

- Реальный рендер текста (`r11-ui` на `cosmic-text`/`fontdb`/`rustybuzz`/`swash`):
  загрузка системных шрифтов, шейпинг сложных письменностей (включая кириллицу),
  выбор семейства из `kdeglobals` `[General] Font=` (`r11_icons::kde_font_family`),
  измерение и обрезка текста по ширине, замена bitmap-шрифта 5×7.
- Рендер SVG (`r11-icons::render_svg` на `resvg`/`usvg`): масштабирование с сохранением
  пропорций, преобразование premultiplied RGBA в straight alpha; `IconTheme::load_icon`
  теперь декодирует и PNG, и SVG-иконки.
- WASM-хост плагинов (`r11-plugin`, `wasmi`, pure Rust, без FFI):
  - изолированные модули с отключёнными импортами (нет доступа к ФС/сети/окружению);
  - лимит топлива (`PLUGIN_FUEL_LIMIT = 1_000_000`) на каждый вызов, защита от
    бесконечных циклов;
  - ABI v1: `r11_api_version`, `r11_call(op)`, `memory`, опциональные
    `r11_message_ptr`/`r11_message_len`; проверка версии и обязательных экспортов;
  - операции `OP_PING`, `OP_SOCIAL_STATE`, `OP_SOCIAL_LOGIN`, `OP_SOCIAL_LOGOUT`;
  - ошибки загрузки/инициализации/трейпа не роняют хост.
- Собранный WASM-плагин заглушки соцсетей `plugins/social-stub/plugin.wasm`
  (249 байт, без импортов): `ping=42`, состояние `NotImplemented`, login отклоняется,
  logout успешен, сообщение «social networks are not implemented in this build».
  Генератор `plugins-src/social-stub` — безопасный Rust-код (`#![forbid(unsafe_code)]`)
  на `wat`, без `unsafe`/`no_mangle`/`extern "C"`.

### Changed

- Версия workspace и пакета — `0.3.0`; обновлены `packaging/r11-launcher.spec`,
  манифесты `plugins/*/plugin.toml`, документация и тесты.
- Новые зависимости — чистый Rust (`cosmic-text`, `resvg`, `wasmi`, `wat` только в
  генераторе плагина); C/C++/`*-sys`/FFI-зависимостей не добавлено.

### Known limitations

- Окно по-прежнему непрозрачное: ARGB-visual/композитинг не реализованы.
- Полный порт 58 QML-компонентов, анимаций и точная геометрия эталона ещё впереди.
- Для трея нет XEmbed/dock-fallback и D-Bus-меню (`Menu` → `/NO_MENU`).
- ABI v1 плагинов поддерживает только экспорты без импортов и числовые операции;
  полноценный обмен строковыми/структурированными данными и хост-функции с правами —
  в следующих версиях. Остальные плагины (`de-kde`, `de-gnome`, `preview-extra`,
  `media-video`, `search-extra`, `import-rosa-launcher`) пока только манифесты.

## [0.2.0] - 2026-12-19

Графический слой (изображения/иконки/фон) и иконка в панели/трее.

### Added

- Крейт `r11-icons`:
  - декодирование PNG/JPEG на чистом Rust (`image` с features `png`/`jpeg`), без системных
    image-библиотек;
  - билинейное масштабирование `resize_exact`, `resize_fit_within`, `resize_fit_cover`;
  - XDG Icon Theme: разбор `index.theme`, наследование тем, `hicolor`, выбор размера,
    `kdeglobals` `[Icons] Theme=`, unthemed/pixmaps; SVG-иконки находятся, но пока не
    декодируются;
  - фон: `plasma-desktop-appletsrc` → `$XDG_DATA_DIRS/mdk/backgrounds/rosa-background.jpg`
    → `assets/background.jpg`;
  - профиль из `/etc/passwd` (GECOS) и аватар: `faces/<login>.png` → `faces/default.png`
    → `assets/default_user_pic.png`; продуктовая иконка из `assets/rosa-icon.png`.
- `r11-ui`: рендер фона с fit-cover и overlay по `background_opacity`; иконки приложений,
  мест, документов и результатов поиска из XDG-тем; аватар и имя пользователя в TopBar;
  текстуры `tab_button.png`/`tab_button_pressed.png` и `search_bar_bg.png` из `assets/`
  с прежним fallback-рендером.
- Крейт `r11-tray`: StatusNotifierItem (`org.kde.StatusNotifierItem-<pid>-1`,
  `/StatusNotifierItem`) на `zbus`: свойства `Category`, `Id`, `Title`, `Status`,
  `IconName`, `IconPixmap` (ARGB32 `AARRGGBB`), `ToolTip`, `ItemIsMenu`; методы
  `Activate` (Toggle), `SecondaryActivate` (Show), `ContextMenu`; регистрация у
  `org.kde.StatusNotifierWatcher` при наличии. Отсутствие D-Bus/вотчера не фатально.
- Интеграция трея в runtime: SNI-иконка с пиксмапом из `assets/rosa-icon.png`,
  не блокирует запуск при отсутствии шины; работает в Plasma5 и в Plasma4 с SNI,
  XEmbed/dock-fallback — в следующих версиях.

### Changed

- Версия workspace и пакета — `0.2.0`; обновлены `packaging/r11-launcher.spec`,
  манифесты `plugins/*/plugin.toml`, документация и тесты.
- В состав пакета (спек) добавлены `r11-icons`/`r11-tray` в рамках единого бинарника;
  новых runtime-зависимостей нет (по-прежнему только glibc/libgcc).

### Known limitations

- Шрифт по-прежнему bitmap 5×7; TTF/OpenType-рендер и SVG-декодирование не реализованы.
- Окно непрозрачное: ARGB-visual/композитинг и попиксельная прозрачность не реализованы.
- Для трея нет XEmbed/dock-fallback и D-Bus-меню (`Menu` указывает на `/NO_MENU`);
  контекстный клик пока переключает окно.
- WASM-хост плагинов, DE-интеграции, медиа/превью-плагины, `.mo`-сборка и RPM-сборка
  остаются на следующие версии.

## [0.1.0] - 2026-12-19

Первый выпуск: фундамент ядра `r11-launcher`.

### Added

- Cargo-workspace из 16 крейтов `r11-*`; `#![forbid(unsafe_code)]`, без `extern "C"`,
  `libloading`, `*-sys`, C/C++/Qt/GTK-зависимостей; чистый Rust-стек (`x11rb`, `zbus`,
  `rustix`, `serde`, `toml`, `quick-xml`).
- CLI `r11-launcher`: `-s/--silent`, `--toggle`, `--show`, `--hide`, `--version`
  (`r11-launcher 0.1.0`), `--help`, `--plugins`, диагностические `--dump-*`, `--lock`,
  `--logout`; одиночный экземпляр через Unix-сокет и D-Bus `org.r11.Launcher`
  (`/org/r11/Launcher`: `Toggle`, `Show`, `Hide`).
- Конфигурация `$XDG_CONFIG_HOME/r11-launcher/config.toml` (TOML): атомарная запись,
  резервная копия `.bak` при повреждении, значения по умолчанию эталона
  (`background_opacity = 0.5`, `hotkey = "Alt+F1"`).
- `r11-layout`: точный порт `SizesCalculator` (`cellWidth`, `cellHeight`,
  `iconTextSize`, `iconSize`, `thumbnailsSize`, константы 16/24/32/7).
- `r11-catalog`: XDG-каталог `.desktop`, фильтрация `NoDisplay`/`Hidden`, дедупликация,
  сортировка, `Exec` с field-codes и кавычками, запуск процессов, `xdg-open`.
- `r11-recent`: недавние приложения (лимит 7, закрепление, `moveIconSkippingPinned`,
  перетаскивание, удаление отсутствующих, сохранение в эталонном порядке).
- `r11-places`: XBEL-закладки (до 14, скрытые/дубликаты, `file://` с percent-decoding).
- `r11-documents`: недавние документы из KDE `RecentDocuments/*.desktop` и
  `recently-used.xbel`, фильтры эталона, очистка.
- `r11-search`: базовые раннеры `shell`, `recentdocuments`, `services`, группировка,
  иконки по caption, `itemUrlDnd` с workaround `kde4-`/`kde5-`, действия запуска.
- `r11-timeline`: собственный индекс файлов (`modified <= now`, Image/Video/Document),
  дни (лимит 500), облако 4 Image + 2 Video + 1 Document, шкала месяцев, фильтры.
- `r11-render`: RGBA-композитор, source-over, антиалиасинговый rounded-rect, Opacity,
  `shadow_blur` (3-проходный box blur, радиус ≤128, SourceIn) и `draw_shadow_to_pixmap`
  по геометрии эталонного `shadowblur.cpp`, преобразование в BGRA для X11.
- `r11-ui`: состояние вкладок Search(0)/Welcome(1)/Applications(2)/TimeFrame(3),
  Escape/popup-логика, потеря фокуса кроме TimeFrame, софтверный рендер каркаса
  (TopBar/BottomBar, колонки Welcome, сетка Applications, поиск, лента) с 5×7 bitmap-шрифтом.
- `r11-platform`: X11 через `x11rb` — окно без рамки на мониторе с курсором (RandR),
  EWMH `SKIP_TASKBAR`/`ABOVE`, `_MOTIF_WM_HINTS`, фокус, закрытие = скрытие,
  клавиатура/мышь/колесо, глобальный `Alt+F1` через `XGrabKey` (Lock/NumLock,
  обработка BadAccess), `PutImage`.
- `r11-dbus`: сервис `org.r11.Launcher`, блокировка сеанса (logind → ScreenSaver/KDE
  screensaver), logout (KSMServer → GNOME SessionManager).
- `r11-i18n`: парсер GNU gettext `.mo`, выбор локали и поиск каталога; в `po/`
  перенесены 13 локалей эталона под домен `r11-launcher`.
- `r11-plugin`: фундамент плагинной системы — манифест `plugin.toml`, API v1, виды
  расширений, права (`read:`/`run:`/`dbus:`/`config:write`/`network`), обнаружение
  и проверка прав; заглушки соцсетей (`VKontakte`, `Facebook`) без сети/OAuth/токенов.
- Документация: `README.md`, `docs/TZ.md`, `docs/OPENSPEC.md`, `openspec/`,
  `packaging/r11-launcher.spec`, `packaging/r11-launcher.desktop`, манифесты плагинов,
  ассеты эталона в `assets/`, лицензия GPL-3.0-or-later.
- Тесты: unit-тесты всех крейтов, интеграционные CLI-тесты, D-Bus round-trip под
  `dbus-run-session`; `cargo clippy --workspace --all-targets -- -D warnings` и
  `cargo fmt --check` проходят.

### Known limitations

- Визуальный паритет с QML 2.1.6 не достигнут: реализован каркас UI и bitmap-шрифт,
  без реального шрифтового рендера, SVG, фонов и 58 QML-компонентов.
- Нет ARGB/прозрачности окна и композитинга; окно 0.1.0 непрозрачное.
- Иконка в панели/трее (SNI/XEmbed/dock) ещё не реализована.
- WASM-хост плагинов (`wasmi`) ещё не реализован; доступны только обнаружение
  манифестов, права и встроенные заглушки соцсетей.
- DE-интеграции (KDE/Plasma5/GNOME), медиа, дополнительные превью и раннеры поиска
  зарезервированы под плагины следующих версий.
- RPM-упаковка и сборка переводов в `.mo` подготовлены как шаблоны и не проверены
  в среде R11.1.
