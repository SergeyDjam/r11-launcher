# Tasks: init-r11-launcher

## Completed in 0.47.0

- [x] CI `.github/workflows/ci.yml`: `test` (fmt, build, release-тесты
  через `dbus-run-session`, clippy), `build-gnu` (x86_64/i686/aarch64),
  `build-musl-static` (`cross`: x86_64/i686/aarch64/armv7),
  `build-alpine` (Alpine 3.24), `release` по тегу `v*` с `SHA256SUMS`;
  артефакты `r11-launcher-<target>` и `r11-mo-compile-<target>`.
- [x] Удалены rabf-специфичные job'ы (`native-tls-vendored`, self-hosted
  riscv64/loongarch64, экспериментальные musl-цели).
- [x] Все CI-job'ы генерируют `plugins/*/plugin.wasm` из `plugins-src`
  перед сборкой (чистый checkout без бинарников WASM).
- [x] Версия 0.47.0, CHANGELOG/README/openspec/spec/манифесты/планы.

## Completed in 0.46.0

- [x] XKB: `xkb_use_extension(1, 0)` при создании окна, `xkb_get_state`
  только при включённой XKB, `keysym_from_keymap` (группа/Shift/Caps),
  перезагрузка карты по `MappingNotify`; тест.
- [x] Переводы: `preferred_locale_candidates_from_env_values` (пропуск
  C/POSIX значений, приоритет `LANGUAGE`/`LC_MESSAGES`),
  `EMBEDDED_CATALOGS`/`embedded_catalog_for_locales` как fallback в
  `load_default`; тесты.
- [x] Версия 0.46.0, CHANGELOG/README/openspec/spec/манифесты/планы.

## Completed in 0.45.0

- [x] Редактирование названия группы значков: `popup_title_cursor`/
  `popup_title_sel_anchor`, операции курсора/выделения/буфера обмена в
  `r11-ui`, обработка клавиш и клика по заголовку в `r11-app`, отрисовка
  каретки и выделения; тест.
- [x] Точки страниц сетки скрыты под затемнением popup.
- [x] Версия 0.45.0, CHANGELOG/README/openspec/spec/манифесты/планы.

## Completed in 0.44.0

- [x] Соцзаглушка: `hit_test`/`timeline_hits` возвращают пусто при
  `social_stub_notice`, скрытые локальные элементы не кликаются и не
  подсвечиваются; тест.
- [x] Popup группы: `popup_restore_selection` (восстановление выбранного
  стека при `close_popup`/`close_popup_immediate`), запрет переключения
  страниц в `move_selection` при открытом/закрывающемся popup, лимит
  стека 28 элементов; тесты.
- [x] Версия 0.44.0, CHANGELOG/README/openspec/spec/манифесты/планы.

## Completed in 0.43.0

- [x] GNU gettext `LANGUAGE`: `preferred_locale_candidates_from`/
  `preferred_locale_candidates`, `find_mo_file_for_locales`, `load_default`
  по упорядоченному списку кандидатов; тест.
- [x] Версия 0.43.0, CHANGELOG/README/openspec/spec/манифесты/планы.

## Completed in 0.42.0

- [x] KLook-ховер: загрузка иконки `klook` из темы, fallback бейдж «K»
  24×24 в `render_cloud`, тест `cloud_hover_shows_klook_badge`.
- [x] Версия 0.42.0, CHANGELOG/README/openspec/spec/манифесты/планы.

## Completed in 0.41.0

- [x] Percent-кодирование `file://`: `r11_core::file_url_from_path`,
  использование в `LauncherItem::file_url`, каталоге, поиске, recent apps,
  `Activity::url` и runtime `item_drag_url`; тест.
- [x] Версия 0.41.0, CHANGELOG/README/openspec/spec/манифесты/планы.

## Completed in 0.40.0

- [x] Имена стеков из `.directory`: `directory_name_for_stack` в
  `r11-catalog` (XDG desktop-directories + KDE4 apps/desktop-directories,
  локализованное `Name`), `build_apps_with_stacks(..., data_dirs)` в
  runtime, обновлены вызовы; тесты catalog/runtime.
- [x] Версия 0.40.0, CHANGELOG/README/openspec/spec/манифесты/планы.

## Completed in 0.39.0

- [x] Нажатие соцкарточек: `social_press_scale` (100 ms shrink/grow),
  рендер `render_social_auth` с учётом press-фактора, сброс при скрытии;
  тест.
- [x] Home/End в сетках: `jump_grid_edge` — многостраничные переключают
  страницу через `set_page_animated`, одностраничные/popup выбирают
  первый/последний элемент; тест `home_end_jump_grid_pages`.
- [x] Версия 0.39.0, CHANGELOG/README/openspec/spec/манифесты/планы.

## Completed in 0.38.0

- [x] Инлайн-видео: `R11_VIDEO_DECODER` override (`decoder_program`,
  `resolve_decoder_program`), `VideoPlayer::has_exited`, fallback при
  завершении декодера без кадров (`open_video_externally`: media-video →
  xdg-open); тесты.
- [x] Версия 0.38.0, CHANGELOG/README/openspec/spec/манифесты/планы.

## Completed in 0.37.0

- [x] Клавиатурные переходы страниц: `move_selection` переключает
  страницу через `set_page_animated` при достижении края первой/последней
  группы многостраничной сетки (закольцовывание, выбор элемента соседней
  страницы для Left/Right/Up/Down); тест.
- [x] Версия 0.37.0, CHANGELOG/README/openspec/spec/манифесты/планы.

## Completed in 0.36.0

- [x] Инерционный флик TimeFrame: `release_timeline_scroll(velocity,
  day_width, day_count)` с тормозным путём `100·v²` px (5000 px/s²,
  максимум 4 дня, минимум 1 день при флике), ease-out 200–480 ms; вызов из
  runtime с шириной дня; тест многодневного флика.
- [x] Анимированный переход вкладки поиска: `after_search_edit` использует
  `set_tab_animated` при наборе/очистке запроса; тест
  `search_typing_and_clearing_slide_tabs`.
- [x] Версия 0.36.0, CHANGELOG/README/openspec/spec/манифесты/планы.

## Completed in 0.35.0

- [x] Переводы: 13 `.po` дополнены строками `Shell`, `Web Search`, `Plugin`,
  `Run command`, `Application Launcher`, `Open / Close`, `Lock Screen`,
  `Log Out`, `Quit`; `r11-tray` использует `r11-i18n` для DBusMenu и
  tooltip; runtime переводит tooltip «Run command»; тест и компиляция 13
  локалей.
- [x] Версия 0.35.0, CHANGELOG/README/openspec/spec/манифесты/планы.

## Completed in 0.34.0

- [x] XDND drag-иконка: override-redirect окно 48×48 в `X11Window`
  (`create_xdnd_icon`/`move_xdnd_icon`/`destroy_xdnd_icon`), передача
  `Option<&Image>` в `xdnd_begin`, следование за указателем в
  `xdnd_update`, очистка в `xdnd_finish`/`xdnd_cancel`; `xdnd_drag_pixmap`
  в runtime и тест.
- [x] README актуализирован (X11/XDND, UI/TimeFrame, отложенные пункты).
- [x] Версия 0.34.0, CHANGELOG/README/openspec/spec/манифесты/планы.

## Completed in 0.33.0

- [x] Инлайн-видео: модуль `r11-app::video` (внешний `ffmpeg` MJPEG,
  разбиение SOI/EOI, декодирование `r11-icons`, `sync_channel(1)`
  backpressure, kill в `Drop`), `UiState::video_path/video_paused/
  video_control_alpha`, `UiAssets::video_frame`, рендер кадра и
  пауза/play-контрола (300 ms hover fade), клик-запуск/пауза, остановка при
  скрытии/смене вкладки/дня/фильтра, fallback `media-video`/внешнее
  приложение; тесты video/UI.
- [x] Версия 0.33.0, CHANGELOG/README/openspec/spec/манифесты/планы.

## Completed in 0.32.0

- [x] Соцзаглушка hover/визуальные состояния: `HitTarget::SocialAuth`/
  `HoverTarget::SocialAuth`, hover-рост иконки и кнопки (100 ms), клик через
  общий pressed/release, скрытие галереи/шкалы на auth-странице,
  `render_social_stub` (облако и горизонтальная галерея карточек VK/FB).
- [x] `DropFilterBox` 100ms анимация: `timeline_dropdown_prev/blend`,
  `set_timeline_dropdown`, `close_timeline_dropdown`,
  `advance_timeline_dropdown`, построчный рендер высоты; тест.
- [x] Видео safe fallback: `media-video` плагин → внешнее открытие.
- [x] Версия 0.32.0, CHANGELOG/README/openspec/spec/манифесты/планы.

## Completed in 0.31.0

- [x] TimeScale parity: `timeline_months_visible` (хронологический порядок,
  окно следует за выбранным днём), `timeline_month_rects` по индексам
  `timeline_month_scale`, 300ms `month_scale_current/prev/blend` +
  `sync_timeline_month_scale`, рендер подсветки с анимацией; тесты.
- [x] Соцзаглушка/авторизация: `social_authorized`,
  `social_show_auth`, `toggle_social_network`, `social_auth_card_rects`,
  `render_social_auth` (карточки VK/Facebook, Login/Logout, ассеты
  `login.png`/`logout.png` в runtime и embedded), клик в runtime.
- [x] Клик TimeFrame: обычный клик открывает внешне / `media-video`,
  KLook — только по иконке `klook` (`PressState::klook`,
  `activate_timeline_klook`).
- [x] Версия 0.31.0, CHANGELOG/README/openspec/spec/манифесты/планы.

## Completed in 0.30.0

- [x] TimeFrame drag/flick дней: `TimelineScroll`/`timeline_scroll`,
  `timeline_position`, `begin/drag/release/advance_timeline_scroll`,
  `animate_timeline_to`, `timeline_display_index`;
  `timeline_cloud_columns_at` со сдвигом колонок; `SwipeState` в runtime
  запускает день-свайп (флик 300 px/s, ease-out 200–360 ms, резина 0.35),
  удержание ≥200 ms сохраняет drag/XDND; сброс в lifecycle.
- [x] Горизонтальная лента галереи: `gallery_cell_size`, `gallery_day_width`,
  `GalleryDayBlock`, `timeline_gallery_blocks(_current)`,
  `timeline_gallery_area` над `TimeScale`, clipped-рендер, центрирование
  выбранного дня, hit-testing/flattened hits по блокам; тест
  `timeline_swipe_flick_and_gallery_strip`.
- [x] KLook-ховер: иконка `klook` в правом верхнем углу плитки облака.
- [x] Версия 0.30.0, CHANGELOG/README/openspec/spec/манифесты/планы.

## Completed in 0.29.0

- [x] Анимации: `pin_alphas`/`advance_ui_animations` (300ms opacity
  булавки), `page_dot_prev`/`page_dot_blend` (200ms ColorAnimation точек),
  `tab_label_prev`/`tab_label_blend` (200ms цвет подписей вкладок);
  сброс в `reset_after_hide`; тесты.
- [x] Popup-геометрия: `stack_popup_layout` по `PopupFrame.qml` (полная
  ширина, привязка под ячейкой стека, `groupCellHeight` из tabRoot,
  высота по строкам + запас, клампинг), `stack_popup_title_rect`,
  крупный заголовок/перо/стрелка; тесты.
- [x] XDND: `XdndActionList` Copy/Move/Link, `xdnd_resolve_action`/
  `xdnd_action`, ungrab клавиатуры в `xdnd_finish`; `xdnd_cancel` и отмена
  по `Escape` в runtime; тест выбора действия.
- [x] Переводы: 13 `.po` дополнены новыми строками; `localize_places` с
  контекстом `KFile System Bookmarks` в `r11-app::data`; менеджер плагинов
  через `assets.tr`; тест контекстного перевода.
- [x] Версия 0.29.0, CHANGELOG/README/openspec/spec/манифесты/планы.

## Completed in 0.28.0

- [x] TimeFrame dropdowns: `TimelineDropdown`, `timeline_dropdown`,
  `timeline_social_filter`, `timeline_dropdown_box_rect`,
  `timeline_dropdown_item_rects`, `draw_timeline_dropdown`,
  `handle_timeline_dropdown_click`; локальные/социальные пункты, закрытие
  кликом вне/колесом; тесты.
- [x] TimeFrame шкала/колесо/Enable: `timeline_month_rects`,
  `timeline_month_at`, `timeline_select_month`, `timeline_step_month`,
  зональное колесо, `timeline_enable_button_rect` + `enable_timeline`
  (сохранение конфига, reload_timeline, очередь превью).
- [x] Popup rename: `pen.png` (asset+embedded), `popup_title_edit`,
  клик по `stack_popup_title_rect`, ввод/Backspace/Enter/Escape,
  `commit_popup_rename` (`{Имя}`, U+200B уникальность, stacks/icon_positions,
  сохранение), восстановление caption из `{...}` в `build_apps_with_stacks`;
  новые группы с ключом `{Имя}` и caption «<Имя> Group»; тесты.
- [x] Версия 0.28.0, CHANGELOG/README/openspec/spec/манифесты.

## Completed in 0.27.0

- [x] Рабочая область: `_NET_WORKAREA`/`_NET_CURRENT_DESKTOP` в
  `r11-platform::X11Window::available_geometry`, пересечение с монитором
  под курсором (`intersect_work_area`); окно/UI и `SizesCalculator`
  используют availableGeometry; тест workarea.
- [x] Ввод поиска: XKB-группа/Shift/CapsLock (`keysym_for_keycode`),
  `keysym_char` (ASCII/Latin-1/Unicode/кириллица/keypad); состояние
  `search_cursor`/`search_sel_anchor`, методы редактирования/выделения;
  отрисовка каретки/выделения/горизонтальной прокрутки; клик по полю;
  X11 CLIPBOARD (`set_clipboard`/`request_clipboard`, `PasteText`),
  `Ctrl+A/C/X/V`, `Delete/Home/End`; тесты.
- [x] Превью Recent Documents: `PreviewTarget::Document`, фоновые задания
  (изображения, PDF/видео через `preview-extra`), `make_document_thumbnail`
  (скругление 5 + `draw_shadow_to_pixmap(5,rgba(0,0,0,80),0,2)`),
  `UiAssets::doc_previews`, отрисовка в сетке, клик двигает документ в
  начало; тесты.
- [x] Lifecycle: `reset_after_hide` на всех путях скрытия, `refresh_pending`
  + `AppData::reload_dynamic()`/`refresh_dynamic_state` при показе
  (каталог, recent, places, documents, иконки, превью), `reload_timeline`
  при входе на TimeFrame; тест сброса.
- [x] Tooltip 1000 ms (как `mouseHoverTooltipTimer`), локализованные даты
  TimeFrame (`format_date` через каталог).
- [x] Версия 0.27.0, CHANGELOG/README/openspec/spec/манифесты.

## Completed in 0.26.0

- [x] Скорость drag-анимаций: `Motion`-события пачки `poll_events()`
  обрабатываются без промежуточной отрисовки, кадр рисуется один раз после
  for-цикла (`needs_redraw`); `follow_drag_visual` при движении сразу следует
  1:1 (lift 100ms только для удержания без движения); во время drag/анимаций
  пауза цикла 1ms вместо 12ms; убран лишний follow при старте drag из tick.
- [x] Сворачивание списка команд плагинов:
  `PluginManagerState::expanded` + `set_expanded`/`toggle_expanded`;
  `plugin_manager_specs` скрывает capabilities при `expanded == false`;
  повторный клик по заголовку выбранного плагина сворачивает/разворачивает,
  клик по другому плагину выбирает и разворачивает; `Left` сворачивает,
  `Right` разворачивает; `Up/Down` при свёрнутом списке идут по плагинам;
  автопрокрутка и подсказка обновлены; тест сворачивания/разворачивания.
- [x] Версия 0.26.0, CHANGELOG/README/openspec/spec/манифесты.

## Completed in 0.25.0

- [x] Захват иконок с анимацией как в `Cell.qml`:
  `drag_visual: Option<DragVisual>` (`DragVisualPhase::{Dragging, Dropping,
  Removing}`), `start_drag_visual` (подъём 100ms InOutQuad от ячейки к
  курсору), `follow_drag_visual` (центр плитки под курсором), `drop_drag_visual_to`
  (возврат/переезд 100ms), `remove_drag_visual` (scale→0 250ms при уходе в
  группу), `advance_drag_visual`; отрисовка плавающей ячейки с клипом по
  области вкладки (`composite_clipped`), исходная ячейка скрыта.
- [x] Reflow-анимации сетки: `cell_moves: HashMap<String, CellMove>`,
  `set_cell_moves`/`cell_move_rect`/`advance_cell_moves` (150ms InOutQuad по
  `storage_id`), применяются в `draw_launcher_grid` для вкладок и popup;
  тест `drag_visual_animations_and_cell_moves`.
- [x] Live-действия при перетаскивании в Applications: dwell 200ms по
  центральной части плитки — группировка (`apps_stack_source_into_target`,
  caption «<name> Group», live-иконка стека, исходник удаляется из сетки),
  повторный dwell по другому месту — разгруппировка
  (`apps_unstack_current`, восстановление target и source в конце) и
  reorder; drag по промежутку/не центральной части — live-reorder
  (`reorder_apps_live`/`reorder_apps_with_drag`) с анимацией; удержание
  стека не позволяет вложить стек в стек; `sync_apps_config` сохраняет
  stacks/icon_positions на отпускании.
- [x] Recent Applications: мгновенный live-reorder при движении, сохранение
  на отпускании, drop-анимация.
- [x] Popup стека: live-reorder дочерних иконок с 150ms анимацией;
  вытаскивание за пределы popup (`convert_stack_drag_out`) разгруппировывает
  элемент и продолжает перетаскивание как обычную иконку Applications
  (можно перенести в другую группу/на другую страницу).
- [x] Drag между страницами Applications: dwell у левого/правого края
  (15 px, 300ms первый переход, далее 800ms) переносит иконку в конец
  соседней страницы (`switch_drag_page`) с анимированным переключением
  страницы; XDND-выход восстанавливает live-изменения
  (`restore_drag_before_xdnd`) перед стартом системного drag.
- [x] Удержание ≥200ms в tick-цикле поднимает иконку и запускает drag без
  движения; короткий быстрый свайп остаётся листанием страницы; клик после
  удержания/сдвига не активирует элемент.
- [x] Возвращена прокрутка списка плагинов: `PluginManagerState::scroll`,
  `plugin_manager_scroll_by` (колесо ±44 px, `PageUp/PageDown` ±180 px),
  `plugin_manager_ensure_selected_visible` (автопрокрутка к выбранному),
  `plugin_manager_scroll_metrics`, отрисовка списка в clipped-слое с
  полосой прокрутки; клики вне viewport игнорируются; тесты прокрутки.
- [x] Версия 0.25.0, CHANGELOG/README/openspec/spec/манифесты.

## Completed in 0.24.0

- [x] Свайп/флик страниц мышью (`UiState::page_scroll`, `PageScroll`):
  `begin_page_scroll`/`drag_page_scroll`/`release_page_scroll`/
  `advance_page_scroll`, резиновый край, выбор целевой страницы по
  расстоянию/скорости (0.3 px/ms), ease-out cubic 180–320 мс; рендер двух
  соседних страниц в дробной позиции; отмена программными переходами;
  тест `page_swipe_follows_drag_and_snaps_with_flick`.
- [x] Runtime-жест: `SwipeState`, область `gridsListView` (`topBar+16..H-84`),
  порог 8 px + горизонтальное преобладание; удержание ≥200 мс на элементе
  запускает внутренний drag/stack/XDND; скорость сглаживается по Motion;
  колесо игнорируется во время активного drag (как и при открытом popup).
- [x] Версия 0.24.0, CHANGELOG/README/openspec/spec/манифесты.

## Completed in 0.23.0

- [x] Геометрия сеток приведена к эталонным QML-формулам:
  `grid_list_height = height - topBar - 50 (bottom bar) - 50 (list margin)`;
  Applications `cell_h = grid_list_height/5 - 1` (167 при 1280×1024, 5 рядов
  = 35 значков на страницу), Welcome `cell_h = (grid_list_height - 3*40 -
  2*32)/4` (165, без сжатия, одна страница, bottom-aligned), Search —
  `constants.cellHeight`;
  `grid_geometry` разделяет `GridView.cellWidth` (дробный шаг слота,
  `(width - spacing)/columns - 1`) и `Cell.width = constants.cellWidth`
  (130), делегаты выровнены по левому краю слота; `cell_rect` возвращает
  плитку `tile_w × cell_h` (центрирование иконок/подписей шириной
  `tile_w - 10` внутри плитки); тест `grid_geometry_matches_reference_layout`.
- [x] Отрисовка заголовков групп: добавлена `group_line.png` (x=3,
  width=width-67, y=header+23, h=3) и встроенный fallback ассета.
- [x] Stacked-иконки: `stacked_icon_bg` nine-slice (11/16/11/15) в
  `iconRect + 5×4`; дочерние иконки по `GeneralIconProvider.cpp`
  (outline 4, margin 3, 3×3 при iconSize ≥96, иначе 2×2, последние N).
- [x] Версия 0.23.0, CHANGELOG/README/openspec/spec/манифесты.

## Completed in 0.22.0

- [x] Домашние каталоги приложений: `AppData::load` сканирует
  `$XDG_DATA_HOME`, `~/.local/share`, `~/.kde/share`, `~/.kde4/share`;
  `Catalog::scan` закрепляет `storage_id` за первым файлом, поэтому
  `Hidden=true`/`NoDisplay=true` из дома скрывает системный дубликат.
- [x] `Icon=`: нормализация `~/`, `$HOME/`, `${HOME}/`, `file://` и
  относительных путей от каталога `.desktop` (`normalize_icon_spec`).
- [x] `r11-icons`: XPM-декодер (`parse_xpm`), определение формата по
  сигнатуре, иконки без расширения, домашние корни тем с приоритетом,
  `ScaledDirectories`, ленивый fallback-индекс по всем корням (темы без
  `index.theme`/с другим именем); тесты XPM и unindexed-темы.
- [x] Fallback подписей/иконок: локализованный `Name` при пустом базовом,
  `GenericName`/имя файла для пустого `Name` в каталоге,
  `application-x-executable` для пустого/не найденного `Icon`; тесты.
- [x] Версия 0.22.0, CHANGELOG/README/openspec/spec/манифесты.

## Completed in 0.21.0

- [x] Эталонные горизонтальные страницы (`page`/`page_transition`):
  `split_pages`, Applications по `rows×columns`, Search по строкам групп,
  Welcome `isForceOnOneScreen`, точки страниц 6×6 с hit-зоной 26×30, слайд
  240ms, колесо/`PageUp`/`PageDown`, `GroupLayout::item_offset`, drag offset.
- [x] Исправлена активация поиска: `search_groups` возвращает реальный id
  раннера; тест `search_hits_use_actual_runner_ids`.
- [x] Встроенный fallback ассетов (`include_bytes!` для PNG/фона/иконок),
  проверка каталога ресурсов по sentinel-файлу и `../share/...` рядом с
  бинарником.
- [x] Список плагинов: расширенный `plugin_dirs` (env, exe-relative, cwd,
  репозиторий), `builtin_plugins`/`discover_with_builtins` с встроенными
  манифестами и WASM всех 7 плагинов, загрузка `embedded_wasm` в `WasmPlugin`,
  использование в `AppData`, CLI и менеджере плагинов.
- [x] Кеши текста (measure/wrap/clip/draw), масштабированных иконок и быстрое
  фоновое композитирование; тест декодирования всех PNG в `assets/`.
- [x] Гибкий поиск storage id недавних приложений (`find_entry_flexible`) и
  KDE4-пути `kfileplaces/bookmarks.xml`.

## Completed in 0.20.0

- [x] Исправлен запуск элементов по клику (`ButtonRelease` сохраняет press до
  активации; сброс только при drag/XDND).
- [x] Прокрутка основного окна: `scroll_y`/`scroll_metrics`/`scroll_step`,
  полный список приложений, колесо и `PageUp/PageDown`, автопрокрутка к
  выбранному, отсечение viewport, индикатор прокрутки, сброс/кламп.
- [x] Liberation Sans (кириллица) в `assets/fonts`, локализованные поля
  `.desktop` (`Name[ru]`/`Comment[ru]`/`GenericName[ru]`), динамическая сетка
  stacked-иконок, SVG-fallback иконок, скрытие clear-кнопки вне viewport.

## Completed in 0.19.0

- [x] DE background read action: `op=background` в `de-kde`/`de-gnome`,
  `de_background_dir`/`background_from_dir` с проверкой `read:` гранта,
  приоритетный фон в runtime.
- [x] KLook bridge в `de-kde`: `run:klook`, `op=klook`, `de_klook_command`,
  попытка KLook для активностей TimeFrame перед `xdg-open`.
- [x] Автопрокрутка UI-менеджера плагинов к выбранному плагину; тесты.

## Completed in 0.18.0

- [x] UI-оверлей менеджера плагинов (`PluginEntryView`/`PluginManagerState`/
  `PluginManagerAction`, `plugin_manager_panel`/`rows`, `draw_plugin_manager`):
  список, enabled/disabled, возможности и grant, клавиатура/мышь, F2/Esc.
- [x] Runtime: `plugin_entries`, `open_plugin_manager`,
  `apply_plugin_manager_action` (сохранение и перечитывание конфига/плагинов),
  `handle_plugin_manager_click`.
- [x] `LauncherCommand::ShowPlugins` (D-Bus `ShowPlugins`, IPC `show-plugins`),
  CLI `--plugin-manager`, `XK_F2`; тесты оверлея, `plugin_entries`, IPC/D-Bus.

## Completed in 0.17.0

- [x] `popup_anim` 250ms InOutQuad (раскрытие/сворачивание слоя попапа),
  ожидание обоих таймеров закрытия, `popup_arrow.png` над панелью по центру
  иконки-стека.
- [x] `pressed`-состояния (`lock_press`, `shutdown_press`, `clear_pressed`,
  `clip_pressed`), активация Lock/Logout/Clear/Pin на `ButtonRelease`,
  100ms crossfade наведения (`hover_prev`/`hover_blend`/`hover_alpha`).
- [x] Анимация вращения щётки 250+150+250+150ms (`clear_anim_*`,
  `rotate_image_deg`), очистка документов по завершении.

## Completed in 0.16.0

- [x] `de-kde`/`de-gnome` WASM: дескрипторы lock/logout D-Bus и
  `menu-editor`; `check_dbus_permission`, `parse_key_values`,
  `r11-dbus::call_desktop_action` (безопасные сигнатуры), runtime fallback,
  CLI `--menu-editor`.
- [x] `search-extra` WASM: веб-раннер `plugin:web` (`RUNNER_PLUGIN_WEB`,
  `search_extra_group`, percent-encoding, `SearchAction::OpenUrl`).
- [x] Отмена фоновой загрузки превью (`Arc<AtomicBool>` по `Quit`).

## Completed in 0.15.0

- [x] Встроенные шрифты `assets/fonts/Vera.ttf`/`VeraBd.ttf` (Bitstream Vera
  Sans) с загрузкой `include_bytes!` в `FontSystem`; fallback sans-serif/
  serif/monospace и проверка доступности семейства из `kdeglobals`.
- [x] Тест `bundled_font_renders_with_empty_font_database` (пустая база
  `fontdb`) — рендер текста и кириллицы без системных шрифтов.

## Completed in 0.14.0

- [x] CLI-управление плагинами: `--plugin-enable/--plugin-disable/
  --plugin-grant/--plugin-revoke`, валидация плагина и объявленной
  возможности, атомарная запись конфига, справка.
- [x] Импорт `rosa-launcher`: `parse_rosa_launcherrc`/`apply_rosa_import`,
  `check_read_permission`, WASM `import-rosa-launcher`, `--import-rosa FILE` с
  проверкой enabled/read/config:write и сводкой.
- [x] Генератор `extra-plugins` пишет текстовые WAT-исходники
  (`wat/*.wat`) и WASM импортёра; тесты `r11-plugin`/`r11-app` собирают
  временные плагины из WAT при отсутствии бинарных `plugin.wasm`.

## Completed in 0.13.0

- [x] ABI v1 structured text (`r11_request_ptr/cap`, `r11_response_ptr/len`,
  `OP_EXEC_REQUEST`), `call_request`/`exec_request` с лимитами и проверкой
  границ, `encode_request`/`parse_exec_response`/`PluginExec`,
  `check_process_permission` (manifest + grant, basename).
- [x] Генератор `plugins-src/extra-plugins` и WASM-плагины `media-video`
  (mpv) и `preview-extra` (pdftoppm/ffmpeg); хост-исполнение в
  `r11-app/src/plugins.rs` (подстановка `{path}`/`{out}`, права, таймаут,
  очистка), запуск видео и фоновые превью PDF/видео с fallback.
- [x] Герметичный тест `r11-icons`: `load_user_face_from` и проверка приоритета
  faces.

## Completed in 0.12.0

- [x] Анимация подсветки 150ms (`HighlightState`, `sync_highlight`,
  `advance_highlight`, интерполяция rect/alpha), fade-in окна 500ms
  (`window_fade`), затемнение попапа 200ms (`popup_dim`/`popup_closing`),
  fade подсказки 300ms (`tooltip_alpha`), анимация индикатора вкладок 200ms.
- [x] Hover-варианты `lock_hover`/`shutdown_hover`/`clear_hover`/
  `clip_icon_hover`/`clip_button_hover`/`clip_active_hover` через
  `HoverTarget`/`hover_item` и `MotionNotify`.
- [x] `navigation_groups`/`move_selection`/`NavDirection` с переносом между
  группами Welcome/Search и Applications/попапом; `timeline_hits` и выбор
  плиток TimeFrame (`Up/Down`, `Enter`, подсветка, tooltip).

## Completed in 0.11.0

- [x] Стеки приложений: `LauncherItem.stack`, `StackPopup`, `stack_popup_layout`,
  `stacked_icon_bg.png`, `popup_group_shadow.png`, `ItemSource::StackItem`,
  hit-test/выбор/Enter/tooltip в попапе, закрытие по Escape/вне/смене вкладки.
- [x] Внутренний DnD: перестановка Recent (item_dragged), создание/расширение
  стеков Applications (`merge_stack`), перестановка Applications с сохранением
  `icon_positions`, перестановка/распаковка элементов в попапе.
- [x] XDND-источник в `r11-platform`: XdndSelection, root grab, Enter/Position/
  Leave/Drop, Status/Finished, SelectionRequest `text/uri-list`; интеграция в
  runtime с выбором URL и скрытием окна на время drag.
- [x] Фоновая загрузка до 24 превью TimeFrame в отдельном потоке.

## Completed in 0.10.0

- [x] `TabTransition` 240ms и `set_tab_animated`/`cycle_tab_animated`/`advance_transition`:
  рендер двух слоёв со сдвигом ±progress×width; анимированное переключение
  кликом/клавиатурой/колесом.
- [x] Tooltip при наведении: `MotionNotify` + `hit_test`, задержка 300ms,
  `tooltip_data` для всех источников, `draw_tooltip` на `tooltip.png` nine-slice,
  скрытие при уходе/клике/клавише; загрузка `tooltip.png`.

## Completed in 0.9.0

- [x] Выбор элемента (`UiState::selected_item`) и подсветка `grid_selection.png`
  (nine-slice) для Welcome/Applications/Search; помощники `flattened_hits`,
  `selection_len`, `selected_hit`.
- [x] Клавиатура: Left/Right ±1, Up/Down ±7, Home/End, PageUp/PageDown,
  Enter — активация выбранного и скрытие окна; на TimeFrame стрелки/колесо меняют день.
- [x] Сброс выбора при смене вкладки/поиска/фильтра/режима; загрузка `grid_selection.png`.

## Completed in 0.8.0

- [x] TimeFrame Cloud: 3-колоночная горизонтальная лента дней (выбранный в центре,
  старый слева, новый справа), чередование облаков над/под шкалой по чётности,
  кликабельность соседних дней; шкала остаётся центрированной.
- [x] Закрепление недавних приложений: горячая зона `RecentPin(index)`, иконка
  `clip_active.png`, сохранение конфига, обновление UI.
- [x] Очистка недавних документов: кнопка `clear.png` в заголовке группы,
  `RecentDocuments::clear_default()`, очистка списка в UI.

## Completed in 0.7.0

- [x] `r11-i18n`: парсер `.po`, писатель `.mo`, `compile_directory`, CLI
  `r11-mo-compile`; тесты сборки всех 13 локалей и проверки переводов.
- [x] Локализованный UI: каталог в `UiAssets`, перевод вкладок, групп Welcome,
  фильтров TimeFrame, месяцев, состояния индексатора и кнопки Enable.
- [x] RPM spec: сборка `r11-mo-compile`, компиляция 13 `.mo` в `%install`,
  `%find_lang r11-launcher`, `%files -f r11-launcher.lang`.

## Completed in 0.6.0

- [x] TimeFrame UI: фильтры `All/Images/Video/Documents`, блок соцзаглушки,
  кнопка Cloud↔Gallery, шкала месяцев с подсветкой, дата `dd MMM yyyy`.
- [x] Облако дня (до 7 элементов: 4 изображения + 2 видео + 1 документ или до 7
  по фильтру) и галерея дня; превью изображений (до 24, 320×240), play-иконка видео,
  открытие файлов через `xdg-open`.
- [x] Навигация по дням (колесо, Left/Right), состояния отключённого индексатора и
  пустой ленты; ассеты `assets/timeframe/*` и загрузка `tf_*`/превью в runtime.
- [x] Состояние `UiState` для TimeFrame (`timeline_days`, фильтр, индекс, view,
  заглушка соцсетей) и публичные помощники фильтрации/выборки активностей.

## Completed in 0.5.0

- [x] `com.canonical.dbusmenu` на `/MenuBar`: свойства, `GetLayout`,
  `GetGroupProperties`, `GetProperty`, `Event`, `AboutToShow`; пункты Open/Close,
  Lock Screen, Log Out, Quit; SNI `Menu=/MenuBar`.
- [x] XEmbed system tray fallback (`_NET_SYSTEM_TRAY_S<screen>`, `_XEMBED_INFO`,
  `SYSTEM_TRAY_REQUEST_DOCK`, ARGB32→BGRA + XShape-маска, клики Toggle/Show/Toggle).
- [x] Команды `Lock`/`Logout`/`Quit` в D-Bus-сервисе и Unix-socket IPC; runtime
  обрабатывает их; при отсутствии SNI-регистрации автоматически поднимается XEmbed.

## Completed in 0.4.0

- [x] Точный фон эталона (`#000` + растянутый wallpaper с `Background opacity`).
- [x] TopBar/BottomBar по QML: геометрия, ассеты, nine-slice, три вкладки, активная
  подложка, поле поиска, кнопки сеанса (lock/shutdown), декоративная линия.
- [x] Сетки по IconGridView/Cell/GridWithGroup: 7 колонок, cellHorizontalSpacing,
  iconSize/5, iconSize/8, bold-подписи с тенью и переносом до 3 строк, группы Welcome,
  Applications (без заголовка), Search.
- [x] Интерактивность: hit-test, запуск приложений/недавних/мест/документов/поиска,
  Recent Apps, сохранение конфига, скрытие окна, lock/logout из TopBar, логика
  поиска/Backspace/Space/колеса.
- [x] Порядок блокировки сеанса как в KDE4 (`org.kde.screensaver` первым).

## Completed in 0.3.0

- [x] Рендер TrueType/OpenType-текста (`cosmic-text`/`fontdb`/`rustybuzz`/`swash`),
  выбор семейства из `kdeglobals`, измерение/обрезка, кириллица/сложные письменности;
  замена bitmap-шрифта.
- [x] SVG-рендер (`resvg`/`usvg`) и декодирование SVG-иконок в `IconTheme::load_icon`.
- [x] WASM-хост плагинов (`wasmi`, без FFI/импортов), топливный лимит, проверка ABI v1,
  ошибки загрузки/трейпов не роняют хост.
- [x] Собранный `plugins/social-stub/plugin.wasm` (249 байт, без импортов) и безопасный
  Rust-генератор `plugins-src/social-stub` на `wat`; тесты Stub/Ping/Login/Logout.

## Completed in 0.2.0

- [x] `r11-icons`: PNG/JPEG decode, bilinear resize, XDG Icon Theme (`index.theme`,
  наследование, `kdeglobals`), фон Plasma/`rosa-background`/asset, профиль и аватар.
- [x] UI-рендер: фон fit-cover + opacity overlay, иконки приложений/мест/документов/
  поиска, аватар и имя пользователя, текстуры вкладок и поисковой строки.
- [x] `r11-tray`: StatusNotifierItem (`org.kde.StatusNotifierItem-<pid>-1`), свойства,
  `Activate`/`SecondaryActivate`/`ContextMenu`, регистрация у watcher, пиксмап ARGB32.
- [x] Интеграция SNI в runtime; устойчивость к отсутствию D-Bus/вотчера.

## Completed in 0.1.0

- [x] Workspace, 16 крейтов, `#![forbid(unsafe_code)]`, офлайн-сборка.
- [x] `r11-config`: TOML-конфиг, атомарная запись, `.bak`, значения эталона.
- [x] `r11-layout`: `SizesCalculator` 1:1 с эталоном + табличные тесты.
- [x] `r11-catalog`: XDG `.desktop`, фильтры/сортировка/дедупликация, `Exec`, запуск.
- [x] `r11-recent`: лимит 7, pinned, `moveIconSkippingPinned`, drag/click/check.
- [x] `r11-places`: XBEL, до 14, скрытые, `file://` → путь.
- [x] `r11-documents`: KDE RecentDocuments + XBEL, фильтры, очистка, DnD URL.
- [x] `r11-search`: 3 базовых раннера, `itemUrlDnd` + workaround `kde4-`/`kde5-`.
- [x] `r11-timeline`: индекс, дни, облако 4/2/1, шкала месяцев, фильтры.
- [x] `r11-render`: alpha blend, rounded rect, opacity, `shadow_blur`, `draw_shadow_to_pixmap`, BGRA.
- [x] `r11-ui`: состояние вкладок/фокуса/Escape, софтверный рендер каркаса, bitmap-шрифт.
- [x] `r11-platform`: X11-окно, EWMH, ввод, `Alt+F1`, `PutImage`, RandR-геометрия.
- [x] `r11-dbus`: `org.r11.Launcher`, lock/logout; Unix-socket IPC.
- [x] `r11-i18n`: `.mo`-парсер, локали; 13 локалей в `po/`.
- [x] `r11-plugin`: манифесты, права, обнаружение, соцзаглушки.
- [x] CLI, диагностические `--dump-*`, интеграционные тесты, clippy/fmt.
- [x] Документация (`README`, `docs/TZ.md`, `docs/OPENSPEC.md`), `CHANGELOG.md`,
  SemVer-политика, шаблоны `packaging/`, манифесты `plugins/`.

## Next (приоритет — базовый функционал)

- [ ] TimeFrame: проверка инлайн-видео с реальным `ffmpeg`, полировка
  соцзаглушки.
- [ ] Оставшиеся анимации/полировка UI.
- [ ] Ручная проверка локализации/UI/XDND/видео в реальном DE/R11.1.
- [ ] Ручная проверка базовых сценариев в реальном DE/R11.1, визуальные
  регрессии 3 разрешений × 13 локалей, RPM.
- [ ] Расширения (KRunner/Baloo, дополнительные раннеры `search-extra`, KLook
  `--embedded`, реальные соцсети) — низкий приоритет, после базы.
