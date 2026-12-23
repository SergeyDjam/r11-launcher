# Design: init-r11-launcher

Полное проектное описание — `docs/OPENSPEC.md` раздел 2 и `docs/TZ.md` раздел 3.

## 0.47.0 additions

- CI (`.github/workflows/ci.yml`): native `test` job (fmt, workspace
  release build, `dbus-run-session -- cargo test --release --locked`,
  clippy), GNU cross builds (x86_64/i686/aarch64), static musl builds
  via `cross` (x86_64/i686/aarch64/armv7), native Alpine 3.24 build/tests,
  and tag-triggered GitHub Release publishing both `r11-launcher` and
  `r11-mo-compile` binaries per target plus `SHA256SUMS`. Every build/test
  job first runs `plugins-src/extra-plugins` and `plugins-src/social-stub`
  generators to create the embedded `plugins/*/plugin.wasm` files in a
  clean checkout.

## 0.46.0 additions

- XKB layout input: `X11Window` negotiates XKB with
  `xkb_use_extension(1, 0)`; without it `xkb_get_state` fails with
  `BadAccess` and the active group stays 0 (Latin-only input). Key press
  events only query XKB state when enabled; `MappingNotify` reloads the
  core keymap. `keysym_from_keymap` applies group, Shift and Caps Lock and
  is unit-tested with a us+ru mapping.
- Translations: `preferred_locale_candidates_from_env_values` collects
  `LANGUAGE`, `LC_ALL`, `LC_MESSAGES`, `LANG` while skipping C/POSIX
  values, so an explicit `LANGUAGE`/`LC_MESSAGES=ru_RU` works even in
  sessions with `LC_ALL=C.UTF-8`. `load_default` first looks for installed
  `.mo` files in XDG data dirs, then falls back to the bundled reference
  `.po` catalogs for the `r11-launcher` domain.

## 0.45.0 additions

- Popup title editing: `UiState` keeps `popup_title_cursor` and
  `popup_title_sel_anchor` (character indices) alongside
  `popup_title_edit`; `r11-ui` exposes `popup_title_prefix`,
  `popup_title_selection`, `popup_title_selected_text`, insert/backspace/
  delete-forward/delete-selection, cursor movement with optional
  selection extension, select-all and set-cursor. `r11-app` maps
  Left/Right/Home/End (with Shift), Backspace/Delete, Ctrl+A/C/X/V and
  text keys to those operations, and mouse clicks on the popup title set
  the caret via `popup_title_cursor_from_x`. The popup header renders the
  selection highlight and a caret at the current position.
- Page dots are suppressed while the popup is open or closing so the
  darkener covers only the grid, matching `PopupFrame.qml`.

## 0.44.0 additions

- Social stub isolation: `shell::hit_test` returns `HitTarget::None` for
  TimeFrame item area while `social_stub_notice`, and `timeline_hits`
  returns empty (keyboard navigation/flattened hits follow), so hidden
  local activities cannot be clicked/hovered on the social stub page.
- Popup focus and limits: `UiState::popup_restore_selection` stores the
  selected grid index on `open_popup` and restores it in `close_popup` /
  `close_popup_immediate` (tab-switch paths clear it first);
  `move_selection` does not trigger page switching while popup is open or
  closing; `apps_stack_source_into_target` rejects additions beyond 28
  items (reference 4×7 limit).

## 0.43.0 additions

- Locale resolution: `r11-i18n::preferred_locale_candidates_from(locale,
  language)` prepends `LANGUAGE` colon-list candidates (outside C/POSIX)
  before `locale_candidates(locale)`, deduplicating;
  `find_mo_file_for_locales` accepts the ordered candidates and
  `load_default` uses `preferred_locale_candidates()`.

## 0.42.0 additions

- KLook hover: `klook` added to theme icon preload list in runtime; cloud
  renderer draws theme icon when present and a blue rounded "K" badge
  fallback otherwise (24×24 top-right of the hovered tile).

## 0.41.0 additions

- `r11_core::file_url_from_path`: RFC 3986 percent-encoding for local paths
  (unreserved + `/` preserved; spaces/UTF-8/`%` encoded; `file://` prefix
  passthrough). Used by `LauncherItem::file_url`, `Catalog::item_url_dnd`,
  search/recent DnD URL helpers, `Activity::url` and runtime
  `item_drag_url` final fallback.

## 0.40.0 additions

- Stack caption resolution: `r11-catalog::directory_name_for_stack` parses
  `mandriva-<caption-lower>.directory` from `desktop-directories` and
  `apps/desktop-directories` under the launcher data dirs (localized `Name`
  via the `.desktop` parser). `build_apps_with_stacks` takes `data_dirs`
  and uses the resolved name for `{Caption}` stack keys, falling back to
  the literal key body.

## 0.39.0 additions

- Social auth card press animation: `UiState::social_press_scale: [f32; 2]`
  steps toward 0 while `pressed == Some(HoverTarget::SocialAuth(i))` else 1
  at 100ms; render multiplies hover growth by the press factor; reset on
  hide.
- Home/End: runtime `jump_grid_edge` switches first/last page with
  `set_page_animated` on multi-page non-popup grids, otherwise selects the
  first/last item (`selection_len`), preserving search-cursor and TimeFrame
  day behavior.

## 0.38.0 additions

- Inline video robustness: `video::decoder_program` resolves
  `R11_VIDEO_DECODER` (non-empty override) or `ffmpeg`;
  `VideoPlayer::has_exited` via `Child::try_wait`. Runtime detects an exited
  decoder with no received frame (`UiAssets::video_frame` None), stops the
  session and calls `open_video_externally` (media-video plugin with the
  activity MIME, then xdg-open).

## 0.37.0 additions

- Keyboard page switching: `shell::move_selection` detects page-edge
  conditions (Left at sel 0/first group, Right at last item/last group, Up
  at first row/first group, Down at last row/last group) on multi-page tabs
  (not TimeFrame) and calls `UiState::set_page_animated` with wraparound,
  selecting the corresponding item on the adjacent page.

## 0.36.0 additions

- Inertial timeline flick: `release_timeline_scroll(velocity_px_ms,
  day_width, day_count)` adds `flickDeceleration = 5000 px/s²` stopping
  distance `100·v²` px (capped at 4 days), guarantees at least one day when
  `|v| >= 0.30 px/ms`, snaps to nearest when slower, ease-out 200–480 ms.
- Search transition: `after_search_edit` switches Search↔Welcome with
  `set_tab_animated` (240ms slide) when the query becomes non-empty/empty.

## 0.35.0 additions

- i18n completion: 13 `.po` catalogs add 9 msgids (search runners `Shell`,
  `Web Search`, `Plugin`, `Run command`; tray `Application Launcher` and
  DBusMenu `Open / Close`, `Lock Screen`, `Log Out`, `Quit`).
- `r11-tray` depends on `r11-i18n`; `DbusMenu` and
  `StatusNotifierItem::tool_tip` translate labels via the `r11-launcher`
  catalog; runtime translates the shell-result tooltip description
  (`Run command`).

## 0.34.0 additions

- XDND drag icon: `X11Window::xdnd_icon: Option<(Window, Gcontext, u16,
  u16)>`; `create_xdnd_icon` creates an override-redirect 48×48 input/output
  window, uploads the pixmap with `PutImage` and maps it; `move_xdnd_icon`
  repositions it under the pointer on every `xdnd_update`; `destroy_xdnd_icon`
  runs on `xdnd_finish`/`xdnd_cancel`. Runtime builds the tile via
  `xdnd_drag_pixmap` (dark rounded 48×48 + 34×34 item icon) and passes it to
  `xdnd_begin`.
- README refreshed (X11/XDND, UI/TimeFrame, remaining backlog).

## 0.33.0 additions

- Inline video: `r11-app::video::VideoPlayer` spawns external `ffmpeg`
  (`-re -an -vf fps=10,scale=320:-2 -f image2pipe -vcodec mjpeg -`) with no
  FFI; stdout is read in a thread, split into JPEG frames at SOI/EOI,
  decoded via `r11-icons::load_image_bytes`; bounded `sync_channel(1)` gives
  pause backpressure; `Drop` kills the child.
- UI state `video_path`/`video_paused`/`video_control_alpha`,
  `UiAssets::video_frame`; renderer draws the active frame in the tile and
  a 300ms hover-faded play/pause control; runtime starts/toggles playback,
  prunes when hidden/tab/day/filter changes, and falls back to `media-video`
  / external opening when spawn fails.

## 0.32.0 additions

- Social auth hover/visual states: `HitTarget::SocialAuth`,
  `HoverTarget::SocialAuth`, 100ms hover crossfade scales icon 128→134 and
  button 22→24; click toggles on release via the shared pressed/hover path;
  auth page hides gallery button/TimeScale; `render_social_stub` draws
  VK/Facebook post placeholder cards in cloud (above/below TimeScale) and
  gallery (3-card horizontal row) layouts with explanatory pill.
- Dropdown animation: `UiState::timeline_dropdown_prev/blend`,
  `set_timeline_dropdown`, `close_timeline_dropdown`,
  `advance_timeline_dropdown` (100ms height reveal/collapse, rows revealed
  progressively); runtime tick and reset integration.
- Video safe fallback: `media-video` plugin first, external open otherwise
  (inline decoding delegated to external tooling/plugin).

## 0.31.0 additions

- TimeScale: `timeline_months_visible` returns chronological visible window
  (newest at right, anchored at end for newest selection, starting at the
  selected month when older), `timeline_month_rects` maps to
  `timeline_month_scale` indices; `UiState` month-highlight animation
  (`month_scale_current/prev/blend`, `sync_timeline_month_scale`, 300ms).
- Social stub authorization: `UiState::social_authorized`,
  `social_show_auth`, `toggle_social_network`; `social_auth_card_rects`
  and `render_social_auth` draw VKontakte/Facebook cards with icon,
  `login.png`/`logout.png` (embedded assets) and Login/Logout label; runtime
  toggles on click.
- TimeFrame click mapping: `PressState::klook` detects the cloud top-right
  KLook icon; `activate_timeline_klook` launches `de-kde` KLook plugin;
  regular clicks open externally / via `media-video`.

## 0.30.0 additions

- TimeFrame swipe/flick: `TimelineScroll` + `UiState::timeline_scroll`
  (`begin/drag/release/advance_timeline_scroll`, `timeline_position`,
  `animate_timeline_to`), continuous day position drives
  `timeline_cloud_columns_at` and `timeline_gallery_blocks(_current)`;
  runtime `SwipeState` starts day swipe in cloud/gallery region (flick
  0.30 px/ms, ease-out 200–360 ms, rubber-band 0.35, hold ≥200 ms keeps
  item drag/XDND); `timeline_display_index` follows visible day for
  TimeScale; cleared on tab/filter/view change and hide.
- Gallery horizontal strip: `gallery_cell_size`, `gallery_day_width`
  (`ceil(count/3)*cell+2*margin`), `GalleryDayBlock`,
  `timeline_gallery_blocks` centered on selected day (left-aligned when
  wider), `timeline_gallery_area` above `TimeScale`, clipped layer render,
  block-based hit-testing/flattened hits.
- Cloud hover shows `klook` icon top-right of hovered activity
  (`CloudRect.qml`).

## 0.29.0 additions

- Animations: `UiState::pin_alphas` + `advance_ui_animations` (300ms
  opacity for pin icons, initial pinned=1/unpinned=0), `page_dot_prev`/
  `page_dot_blend` (200ms page dot color), `tab_label_prev`/
  `tab_label_blend` (200ms tab label color); reset in `reset_after_hide`.
- Popup geometry: `stack_popup_layout` mirrors `PopupFrame.qml`
  (`groupCellHeight = (tab_h - 75 - tab_h/5 - 10)/4 - 1`, full tab width,
  anchored under the stack cell, rows-based height + 94/+20 padding,
  clamped to tab area); title 18px + pen, arrow above border, `grid_top =
  panel.y + 72`.
- XDND: atoms `XdndActionList`/`XdndActionMove`/`XdndActionLink`,
  `XdndSource::action`, `xdnd_resolve_action`, `XdndActionList` advertised
  on drag start, keyboard grab for Escape, `xdnd_cancel()` and runtime
  Escape cancellation restoring the window.
- i18n: new UI strings added to 13 `.po` catalogs; `localize_places` in
  `r11-app::data` applies `KFile System Bookmarks` context to system places;
  plugin manager strings use `assets.tr`.

## 0.28.0 additions

- TimeFrame UI state: `TimelineDropdown::{Local, Social}`,
  `timeline_dropdown`, `timeline_social_filter`, `timeline_social_label`,
  `timeline_dropdown_items`, `set_timeline_filter`,
  `set_timeline_social_filter`; shell geometry
  `timeline_dropdown_box_rect`, `timeline_dropdown_item_rects`,
  `timeline_month_rects`, `timeline_enable_button_rect`; rendering
  `draw_timeline_dropdown`; runtime `handle_timeline_dropdown_click`,
  `timeline_month_at`, `timeline_select_month`, `timeline_step_month`,
  зональное колесо и `enable_timeline`.
- Stack popup rename: `UiState::popup_title_edit`, `pen.png` (named asset +
  embedded), `stack_popup_title_rect`, клик по заголовку/ввод/Backspace/
  Enter/Escape в runtime, `commit_popup_rename` (`{Имя}` + U+200B при
  коллизии, перенос ключей `stacks`/`icon_positions`, сохранение).
  `build_apps_with_stacks` читает caption из ключа `{...}`; drag-группировка
  создаёт новые стеки с ключом `{Имя}` и caption «<Имя> Group».

## 0.27.0 additions

- `X11Window::available_geometry`: `_NET_WORKAREA`/`_NET_CURRENT_DESKTOP`
  пересекается с `cursor_screen_geometry` (`intersect_work_area`); окно
  создаётся/показывается в рабочей области, поэтому `x11.size()` и все
  раскладки/`SizesCalculator` работают от not panel coverage.
- `keysym_char` + `keysym_for_keycode` (XKB group via `xkb_get_state`,
  Shift/CapsLock, все keysyms keycode, legacy Cyrillic table); ввод
  `PlatformEvent::KeyPress` использует эффективный keysym; X11 CLIPBOARD:
  `set_clipboard`, `request_clipboard`, `ConvertSelection`/`SelectionNotify`,
  `PlatformEvent::PasteText`.
- `UiState`: `search_cursor`, `search_sel_anchor`, `search_*` методы
  (insert/backspace/delete/move/select_all/set_cursor/selection/prefix);
  отрисовка поля поиска в отдельном слое с выбором/кареткой/прокруткой;
  runtime обрабатывает Unicode-ввод, Ctrl+A/C/X/V, Delete, Home/End и клик
  по полю (`search_cursor_from_x`), `after_search_edit`.
- Recent Documents preview: `PreviewTarget`/`PreviewJob`, `collect_preview_jobs`,
  `spawn_preview_jobs` (timeline + docs), `make_document_thumbnail`
  (`round_corners(5)` + `draw_shadow_to_pixmap(5, rgba(0,0,0,80),0,2)`),
  `UiAssets::doc_previews`; отрисовка в `draw_launcher_grid`; клик двигает
  документ в начало.
- Lifecycle: `reset_after_hide` (reset_search, tab Welcome, popup, plugin
  manager, tooltip, drag, TimeFrame state), `refresh_pending` в UiState;
  `AppData::reload_dynamic`/`reload_timeline`; `refresh_dynamic_state`
  пересобирает apps и догружает иконки/превью; вход на TimeFrame пересканирует
  локальный индекс. Tooltip 1000 ms; `format_date` через каталог.

## 0.26.0 additions

- Отзывчивость drag: `needs_redraw` в event-loop — Motion-события всей пачки
  `poll_events()` обновляют состояние без `present`, один кадр рисуется после
  обработки пачки; `follow_drag_visual` устанавливает `anim_from=anim_to=
  follow, progress=1` при движении (lift 100ms только для неподвижного
  захвата); `sleep(1ms)` при активном drag/swipe/анимации, иначе 12ms.
- Менеджер плагинов: `PluginManagerState::expanded` (по умолчанию true),
  `set_expanded(bool)`/`toggle_expanded()`; при сворачивании
  `selected_cap=None`; `plugin_manager_specs` включает capabilities только
  при `pi == selected && expanded`; `move_selection` при `expanded == false`
  пропускает capabilities; клик по заголовку выбранного плагина переключает
  `expanded`, по другому — выбирает и разворачивает; `XK_LEFT` сворачивает,
  `XK_RIGHT` разворачивает; подсказка «Left/Right fold».

## 0.25.0 additions

- `DragVisual { item, grid, anim_from, anim_to, progress, duration_ms, phase
  }` в `UiState::drag_visual`; фазы `Dragging` (lift 100ms из ячейки к
  курсору), `Dropping` (100ms к новой ячейке), `Removing` (scale→0 250ms при
  группировке). `follow_drag_visual` центрирует плитку `tile_w × cell_h` под
  курсором; отрисовка `draw_drag_visual` рендерит ячейку в слой и
  композитит с клипом по области вкладки (`composite_clipped`). Исходная
  ячейка скрыта по `storage_id`.
- `CellMove { from, progress }` в `cell_moves` — 150ms InOutQuad reflow
  ячеек; `set_cell_moves`/`cell_move_rect`/`advance_cell_moves`;
  применяется в `draw_launcher_grid` (Welcome/Applications/Stack popup).
- Runtime drag (`DragState`): `origin_index`, `hover`/`hover_since`
  (dwell 200ms для группировки/reorder в Applications), `edge_dir`/
  `edge_since`/`edge_delay_ms` (края 15 px, 300/800ms — перенос иконки на
  соседнюю страницу), `stack_target`/`stack_target_original` (tentative
  группировка с возможностью разгруппировки при уводе), `live_changed`,
  `recent_changed`. Helpers: `apps_stack_source_into_target`,
  `apps_unstack_current`, `reorder_apps_live`, `reorder_apps_with_drag`,
  `apply_apps_drag_dwell`, `handle_apps_drag_motion`,
  `handle_recent_drag_motion`, `handle_stack_drag_motion`,
  `convert_stack_drag_out`, `switch_drag_page`, `sync_apps_config`,
  `restore_drag_before_xdnd`, `finish_apps_drag`/`finish_recent_drag`/
  `finish_stack_drag`.
- Tick-цикл: `advance_drag_visual`, `advance_cell_moves`,
  `process_active_drag_timers`; удержание `PressState.started_at` ≥200ms
  поднимает drag из tick; короткий горизонтальный сдвиг до 200ms — свайп.
- Plugin manager scroll: `PluginManagerState.scroll`;
  `plugin_manager_scroll_by` (±44 px колесо, ±180 px PageUp/PageDown),
  `plugin_manager_ensure_selected_visible`, `plugin_manager_scroll_metrics`;
  `draw_plugin_manager` рисует строки в clipped-слое и полосу прокрутки.

## 0.24.0 additions

- `PageScroll { origin, position, dragging, anim_from, anim_to, progress,
  duration_ms }` в `UiState::page_scroll`. `position` — дробная координата в
  страницах (`1.25` = 25% от страницы 1 к странице 2).
  `begin_page_scroll` стартует жест; `drag_page_scroll(dx, width, count)`
  вычисляет `raw = origin - dx/width` и применяет резиновое сопротивление
  0.35 за краями; `release_page_scroll(velocity_px_ms, width, count)` выбирает
  цель (`ceil` при флике влево, `floor` при флике вправо, `round` иначе;
  порог 0.3 px/ms) и запускает ease-out cubic на 180–320 мс;
  `advance_page_scroll` двигает анимацию и фиксирует `page`.
- `render_with_assets`: ветка `page_scroll` рендерит страницы `floor(pos)` и
  `floor(pos)+1` со сдвигом `(p - pos) * width`; выделение скрыто, пока
  `page_scroll` активен.
- Runtime: `SwipeState { start_x, start_y, started_at, last_x, last_time,
  velocity, dragging }`; область жеста `in_page_swipe_region` = весь
  `gridsListView` (`x 0..width`, `y topBar+16 .. H-84`) для
  Welcome/Applications/Search с >1 страницей и без popup/plugin manager.
  Горизонтальный сдвиг >8 px до удержания запускает свайп; удержание ≥200 мс
  перед drag на элементе запускает внутренний drag/stack/XDND (как
  `mousePressTimer` эталона). Скорость сглаживается по Motion, ограничена
  ±8 px/ms.

## 0.23.0 additions

- `grid_list_height(height) = height - topBar - BOTTOM_BAR_HEIGHT - 50` =
  высота `GridWithGroupTabListView` (viewport для `createTabsFromGroups`).
- Applications: `cell_h = grid_list_height/5 - 1` и `rows =
  floor(grid_list_height / cell_h)` (5 рядов = 35 плиток на 1280×1024).
- Welcome: `cell_h = (grid_list_height - 3*(16+24) - 2*32)/4` = 165 при
  1280×1024, одна страница (`isForceOnOneScreen`), без сжатия, bottom-aligned.
- Search: `cell_h = SizesCalculator::cell_height()` (170 при 1280×1024).
- `GridGeometry`: `left` (`cellHorizontalSpacing`), `stride` (дробный
  `GridView.cellWidth`), `tile_w` (`constants.cellWidth`), `cell_h`;
  `cell_rect` = `x = left + round(col * stride)`, `w = tile_w`, `h = cell_h`.
  Иконка/подпись центрируются внутри плитки `tile_w` (как `Cell.qml`).
- `group_line.png` рисуется в заголовке группы (`x=3`, `w=width-67`,
  `y=header+23`, `h=3`) и добавлен в `embedded_asset`.
- Stacked-иконки: nine-slice фон `11/16/11/15` в `iconRect` (+5×4) и сетка
  дочерних иконок как в `GeneralIconProvider` (outline 4, margin 3, 3×3 или
  2×2, последние N).

## 0.22.0 additions

- `AppData::load` расширяет список data-каталогов домашними
  `~/.local/share`, `~/.kde/share`, `~/.kde4/share`;
  `Catalog::scan` использует `HashSet` зарезервированных `storage_id`, чтобы
  `Hidden=true`/`NoDisplay=true` из пользовательского каталога подавлял
  системный дубликат.
- `normalize_icon_spec` в `r11-catalog`: `~/`, `$HOME/`, `${HOME}/`,
  `file://`, относительные пути от каталога `.desktop` с канонизацией.
- `r11-icons`: `parse_xpm` (чистый Rust), `IconFormat::Xpm`,
  `icon_format_for_path`/`icon_location` со sniffing, поиск иконок без
  расширения, домашние корни тем первыми, `ScaledDirectories`, ленивый
  `fallback_index: RefCell<Option<HashMap<..>>>` с рекурсивным обходом корней
  (до глубины 7) и выбором по `(root, apps, format, size distance)`.
- Fallback подписей: локализованный `Name` в парсере; `GenericName`/stem в
  `Catalog::scan`; `application-x-executable` для пустого `Icon`; общий
  fallback-значок в `draw_icon`.

## 0.21.0 additions

- Горизонтальные страницы (`page`/`page_transition`, 240ms): `split_pages`
  повторяет `createTabsFromGroups`; Applications — `rowsFit×columns`,
  Search — разбиение групп по строкам, Welcome — `isForceOnOneScreen` с
  подгонкой высоты ячейки; `GroupLayout::item_offset`; `page_dot_hit_rects` +
  `draw_page_dots` (6×6, шаг 20); `HitTarget::PageDot`; колесо и
  `PageUp/PageDown` листают страницы.
- `search_groups` возвращает реальный id раннера (исправлена активация
  результатов поиска).
- Ассеты: `assets_dir()` проверяет sentinel `search_bar_bg.png` и путь
  `../share/r11-launcher/assets`; `embedded_asset`/`load_asset_with_fallback`/
  `load_background_with_fallback` дают fallback из `include_bytes!`.
- Плагины: `paths::plugin_dirs()` включает env `R11_PLUGIN_DIRS`,
  установочные, exe-relative, локальный `plugins` и репозиторий;
  `builtin_plugins`/`discover_with_builtins` встраивают манифесты и WASM всех
  7 плагинов (`PluginDescriptor::embedded_wasm`), `WasmPlugin` умеет грузить
  встроенные байты; `AppData`, CLI-управление и менеджер используют
  `discover_with_builtins`.
- Производительность: кеши `TextRenderer` (measure/wrap/clip/draw-маски),
  `UiAssets::scaled_cached` для иконок, прямое композитирование фона.
- `Catalog::find_entry_flexible` для недавних приложений; KDE4-пути мест.

## 0.20.0 additions

- `ButtonRelease` хранит `activate_press` и активирует элемент по клику;
  локальный `pending_press.take()` больше не теряет нажатие.
- Прокрутка основного окна: `UiState::scroll_y`, `scroll_metrics`,
  `scroll_step`; `welcome_groups`/`applications_layout`/`search_groups`
  смещаются на `scroll_y`, при переполнении выравниваются по верху;
  `render_tab_with_scroll` отсекает контент viewport-слоем; `hit_test`
  учитывает viewport; `draw_scrollbar`; колесо и `PageUp/PageDown`;
  `ensure_selected_visible` в runtime.
- Шрифты: Liberation Sans Regular/Bold (Latin+Greek+Cyrillic) в
  `assets/fonts`, фолбэк-семейства указывают на них; `r11-catalog` выбирает
  локализованные `Name`/`GenericName`/`Comment` по локали окружения.
- `draw_stacked_icon`: последние N иконок, динамическая сетка и центрирование
  неполного ряда; SVG-fallback иконок; `documents_clear_rect` скрыт вне
  viewport.

## 0.19.0 additions

- DE background action: WAT-плагины отвечают на `op=background`
  `dir=/usr/share/backgrounds`; хост проверяет `read:` грант и сканирует
  каталог (png/jpg/jpeg/svg); runtime использует найденный файл раньше
  `r11_icons::load_background`.
- de-kde KLook: `run:klook`, `op=klook` → `argv=klook\narg={path}`; runtime
  пробует KLook для активностей TimeFrame после `media-video` и до `xdg-open`.
- `plugin_manager_rows` при переполнении начинает окно строк с выбранного
  плагина (автопрокрутка).

## 0.18.0 additions

- UI-менеджер плагинов: `PluginEntryView`/`PluginCapabilityView`/
  `PluginManagerState`/`PluginManagerAction` в `r11-ui`; оверлей с тёмным
  backdrop, списком плагинов, кнопкой enabled, раскрытыми возможностями
  выбранного плагина; `plugin_manager_panel`/`plugin_manager_rows`.
- Runtime: `plugin_entries` (снимок enabled/grants), применение действий через
  `set_plugin_enabled_at`/`set_plugin_grant_at` с перечитыванием конфига и
  `discover`; клавиатура (F2/Up/Down/Space/Enter/Esc) и мышь (строки/тумблеры/
  клик вне панели).
- `LauncherCommand::ShowPlugins` в D-Bus/Unix-IPC, CLI `--plugin-manager`,
  `XK_F2`.

## 0.17.0 additions

- `popup_anim` (250ms, InOutQuad) — содержимое попапа рисуется в слой и
  выдаётся по высоте; закрытие ждёт `popup_dim` (200ms) и `popup_anim`;
  стрелка `popup_arrow.png` позиционируется по центру ячейки родительского
  стека.
- `pressed`/`pressed_button` и активация Lock/Logout/Clear/Pin по
  `ButtonRelease`; загружены `*_press`/`clip_pressed`; crossfade наведения
  100ms (`hover_prev`, `hover_blend`, `hover_alpha`).
- Анимация щётки (`clear_anim_active/ms/done`, 800ms, 4 фазы) с поворотом
  иконки `rotate_image_deg`; очистка документов в событийном цикле после
  завершения.

## 0.16.0 additions

- `de-kde`/`de-gnome` (WASM из WAT): запросы `kind=de/op=lock|logout` →
  `service/path/interface/method`; `de-kde` также `op=menu-editor` →
  `argv=kmenuedit`; права `dbus:<service>` проверяет
  `check_dbus_permission`; `r11-dbus::call_desktop_action` принимает только
  известные сигнатуры; runtime Lock/Logout сначала пробует DE-плагин, затем
  `r11-dbus`; CLI `--menu-editor`.
- `search-extra`: запрос `kind=search` → `runner=web` и URL-шаблон; хост
  подставляет percent-encoded запрос и добавляет группу `plugin:web`
  («Web Search») в `SearchResults`; `action_for` открывает URL.
- Фоновая загрузка превью проверяет `Arc<AtomicBool>` между активностями и
  останавливается при `Quit`.

## 0.15.0 additions

- `r11-ui::TextRenderer`: `from_font_system` загружает `include_bytes!` шрифты
  Bitstream Vera Sans (`assets/fonts/Vera.ttf`/`VeraBd.ttf`), назначает
  sans-serif/serif/monospace-фолбэк и использует семейство из `kdeglobals`
  только при наличии в базе `fontdb`; устраняет панику `no default font found`
  на окружениях без системных шрифтов.
- Dev-зависимость `fontdb = 0.16.2` и тест на пустой базе шрифтов.

## 0.14.0 additions

- CLI-управление плагинами (`--plugin-enable/--plugin-disable/
  --plugin-grant/--plugin-revoke`): `set_plugin_enabled_at`,
  `set_plugin_grant_at`, проверка объявленных возможностей и атомарное
  сохранение конфига.
- Импорт `rosa-launcher`: `parse_rosa_launcherrc` (KConfig `[General]`,
  `[Stacks]`, `[Apps positions]`), `RosaLauncherImport`, `Config::apply_rosa_import`,
  `check_read_permission` (`read:<prefix>` + grant), WASM
  `import-rosa-launcher`, `import_rosa_file`/`--import-rosa FILE`.
- Генератор `plugins-src/extra-plugins` пишет текстовые `wat/*.wat` рядом с
  WASM; тесты плагинов собирают временное дерево из WAT, если бинарные
  `plugin.wasm` отсутствуют в сборочном окружении.

## 0.13.0 additions

- ABI v1 structured text без импортов: `r11_request_ptr/cap`,
  `r11_response_ptr/len`, `OP_EXEC_REQUEST=16`; `WasmPlugin::call_request`/
  `exec_request` проверяют границы памяти и лимиты 64/256 KiB; ответ
  `argv=`/`arg=`/`status=skip` разбирается `parse_exec_response`; права на
  процесс — `check_process_permission` (manifest `run:` + grant, basename).
- Плагины действий `media-video` (mpv) и `preview-extra` (pdftoppm/ffmpeg)
  генерируются `plugins-src/extra-plugins`; хост `r11-app/src/plugins.rs`
  подставляет `{path}`/`{out}`, проверяет права, запускает процесс с таймаутом
  10 с и декодирует результат; fallback — `xdg-open`/иконка.
- Фоновый загрузчик превью обрабатывает Image/Video/Document (до 24), для
  видео/PDF использует `preview-extra`; видео в TimeFrame запускается через
  `media-video`.
- `r11-icons`: `load_user_face_from` для герметичного теста faces.

## 0.12.0 additions

- Анимации в `UiState`: `HighlightState` (150ms перенос/размер/opacity,
  `sync_highlight`/`advance_highlight`), `window_fade` (500ms fade из чёрного),
  `popup_dim`/`popup_closing` (200ms затемнение, анимированное закрытие),
  `tooltip_alpha` (300ms, рендер через слой с `with_opacity`), индикатор
  вкладок по прогрессу `TabTransition` (200ms).
- Hover: `HoverTarget`/`hover_item`, runtime обновляет по `MotionNotify` и
  выбирает `*_hover`/`clip_*_hover` ассеты.
- Навигация: `navigation_groups`/`move_selection`/`NavDirection` с переносом
  границ групп (Welcome/Search) и формулой `prev_group_pos`; `timeline_hits`
  добавляет плитки выбранного дня в `flattened_hits`, `Up/Down`/`Enter`
  работают в TimeFrame.
- `present()` принимает `&mut UiState`, синхронизирует подсветку; таймер цикла
  продвигает все анимации с ограничением dt.

## 0.11.0 additions

- Стеки: `LauncherItem.stack` из конфига `stacks` (storage id через запятую,
  ≥2), `StackPopup`/`stack_popup_layout`, `ItemSource::StackItem`; рендер
  стопки на `stacked_icon_bg.png`, попап в стиле `PopupFrame.qml` с тенью
  `popup_group_shadow.png`.
- Внутренний DnD в runtime: порог 8 px, подсветка `grid_selection.png`;
  перестановка Recent (`item_dragged`), стекование Applications (`merge_stack`)
  и порядок `icon_positions`, перестановка/распаковка в попапе.
- XDND-источник в `r11-platform`: владение `XdndSelection`, root pointer grab,
  XdndEnter/Position/Drop/Leave, Status/Finished, ответ `SelectionRequest`
  (`text/uri-list`); runtime стартует drag из Places/Documents/Search/Timeline
  и из Applications/Recent при уходе в верхнюю/нижнюю зону, скрывая окно.
- Фоновая загрузка превью TimeFrame в отдельном потоке с выдачей результатов
  через `mpsc` в событийный цикл.

## 0.10.0 additions

- `TabTransition` (240ms): `set_tab_animated`/`cycle_tab_animated`/
  `advance_transition`; рендер двух слоёв контента с горизонтальным сдвигом и
  композитингом на общий фон/бары.
- Tooltip: `MotionNotify` + `hit_test` + задержка 300ms в runtime-цикле;
  `tooltip_data` (заголовок/описание для всех источников), `draw_tooltip` на
  `tooltip.png` nine-slice; скрытие при движении/клике/клавише.

## 0.9.0 additions

- Выбор элемента `UiState::selected_item`, плоский список `flattened_hits` и
  `selected_hit` для Welcome/Applications/Search; подсветка `grid_selection.png`
  nine-slice поверх выбранной ячейки.
- Клавиатура в runtime: Left/Right ±1, Up/Down ±7, Home/End, PageUp/PageDown
  (вкладки), Enter — активация выбранного; на TimeFrame стрелки/колесо меняют день.
- Сброс выбора при смене вкладки, поиска, фильтра и режима Cloud/Gallery.

## 0.8.0 additions

- TimeFrame Cloud: `timeline_cloud_columns` — три колонки (старый/выбранный/новый),
  облака над/под центрированной шкалой по чётности дня; hit-test по колонкам.
- Recent Apps pin toggle: горячая зона `HitTarget::RecentPin`, иконка `clip_active.png`,
  сохранение в конфиг; Recent Documents clear: кнопка `clear.png`,
  `RecentDocuments::clear_default()`.

## 0.7.0 additions

- `r11-i18n`: парсер `.po`, писатель `.mo`, `compile_directory`, бинарь
  `r11-mo-compile`; тесты компиляции 13 локалей и переводов.
- `r11-ui`: `UiAssets::catalog` + `tr()`; локализация вкладок, групп Welcome,
  фильтров/месяцев TimeFrame, состояния индексатора и кнопки Enable.
- RPM spec: `r11-mo-compile` в `%build`, компиляция 13 `.mo` в `%install`,
  `%find_lang r11-launcher` и `%files -f r11-launcher.lang`.

## 0.6.0 additions

- TimeFrame UI: `DropFilterBox`-подобные фильтры и блок соцзаглушки, кнопка
  Cloud/Gallery, шкала месяцев (`build_time_scale`) с ассетами `tf_*`, облако дня
  по мотивам `CloudOne..Seven.qml`, галерея дня, превью изображений (до 24,
  320×240) и открытие файлов.
- `UiState`: `timeline_days: Vec<DayGroup>`, `timeline_enabled`, `timeline_filter`,
  `timeline_index`, `timeline_view`, `social_stub_notice`; помощники фильтрации
  (`timeline_filtered_days`, `timeline_cloud_activities`, `timeline_gallery_activities`,
  `timeline_display_activities`, `timeline_selected_day`, `timeline_month_scale`).
- Ассеты `assets/timeframe/*` скопированы из эталона и загружаются runtime как `tf_*`.

## 0.5.0 additions

- `r11-tray`: `com.canonical.dbusmenu` на `/MenuBar` (свойства, `GetLayout`,
  `GetGroupProperties`, `GetProperty`, `Event`, `AboutToShow`; пункты Open/Close,
  Lock Screen, Log Out, Quit); `Menu` SNI указывает на `/MenuBar`.
- XEmbed system tray fallback (`_NET_SYSTEM_TRAY_S<screen>`, `_XEMBED_INFO`,
  `SYSTEM_TRAY_REQUEST_DOCK`, рендер BGRA + XShape-маска, клики) в отдельном потоке.
- `LauncherCommand`/D-Bus/IPC: `Lock`, `Logout`, `Quit`; runtime обрабатывает их;
  при отсутствии SNI-регистрации автоматически запускается XEmbed.

## 0.4.0 additions

- `r11-ui::shell`: геометрия/хит-тест оболочки по QML (`TopBar`, `BottomBar`,
  `IconGridView`/`Cell`/`GridWithGroup`, сетка 7 колонок, нижнее выравнивание групп,
  кнопки сеанса, поле поиска, вкладки).
- Фон: `#000` + растянутый wallpaper с `Background opacity` (эталонное поведение).
- Интерактивность: запуск приложений/недавних/мест/документов/результатов поиска,
  Recent Apps + сохранение конфига, lock/logout, поиск (набор → Search, очистка →
  Welcome, Space/колесо).
- `r11-dbus::lock_session`: приоритет `org.kde.screensaver`, затем freedesktop/logind.

## 0.3.0 additions

- Рендер текста `cosmic-text`/`fontdb`/`rustybuzz`/`swash` с выбором семейства из
  `kdeglobals`, измерением/обрезкой и поддержкой кириллицы/сложных письменностей.
- SVG-рендер `resvg`/`usvg`, декодирование SVG-иконок в `IconTheme`.
- WASM-хост `wasmi` без импортов и FFI: ABI v1 (`r11_api_version`, `r11_call`,
  `memory`, сообщение), топливный лимит на вызов, изоляция трейпов; собранный
  `plugins/social-stub/plugin.wasm` и безопасный Rust-генератор на `wat`.

## 0.2.0 additions

- `r11-icons`: чистое Rust-декодирование PNG/JPEG (`image` features `png`/`jpeg`),
  билинейное масштабирование, XDG Icon Theme с наследованием и `kdeglobals`, фон
  (`plasma-desktop-appletsrc` → `rosa-background.jpg` → `assets/background.jpg`),
  профиль/аватар из `/etc/passwd` и XDG faces.
- `r11-ui`: фон fit-cover с overlay по `background_opacity`, реальные иконки,
  аватар/имя пользователя, текстуры кнопок вкладок и поисковой строки.
- `r11-tray`: SNI-сервис `org.kde.StatusNotifierItem-<pid>-1` на `zbus`, свойства и
  методы `Activate`/`SecondaryActivate`/`ContextMenu`, регистрация у watcher,
  `IconPixmap` в ARGB32; интеграция в runtime без обязательной зависимости от трея.

## Architecture summary

- **Ядро:** `r11-app` (CLI/IPC/runtime), `r11-platform` (X11 напрямую через `x11rb`),
  `r11-render` (RGBA-композитор, эффекты), `r11-ui` (состояние/рендер каркаса),
  `r11-layout`, `r11-config`, `r11-i18n`, `r11-plugin` (API-фундамент), `r11-dbus`
  (`zbus`), источники данных `r11-catalog`/`r11-recent`/`r11-places`/`r11-documents`/
  `r11-search`/`r11-timeline`.
- **Без FFI:** запрещены `unsafe`, `extern "C"`, `libloading`, `*-sys`, C/C++/Qt/GTK.
  Разрешённые системные протоколы: X11 wire (`x11rb`), D-Bus (`zbus`), сисколы
  (`rustix` транзитивно), файлы, дочерние процессы.
- **X11:** окно без рамки на мониторе с курсором (RandR), EWMH `SKIP_TASKBAR`/`ABOVE`,
  `_MOTIF_WM_HINTS`, `XGrabKey Alt+F1` (Lock/NumLock, BadAccess), `PutImage`.
- **Эффекты:** `shadow_blur` повторяет `shadowblur.cpp` (радиус ≤128, три шага box blur
  по горизонтали и вертикали, SourceIn), `draw_shadow_to_pixmap` — паддинг
  `blurRadius + (2 + blurRadius/10)`, смещение source и наложение.
- **Плагины:** манифест `plugin.toml`, API v1, capability-строки, обнаружение в
  `/usr/share/r11-launcher/plugins` и `$XDG_DATA_HOME/r11-launcher/plugins`;
  социальные провайдеры — встроенные заглушки без сети.
- **Версионирование:** SemVer 2.0.0; `0.1.0`; `CHANGELOG.md` ведётся по Keep a Changelog.
