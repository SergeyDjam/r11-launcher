# r11-launcher

`r11-launcher` — независимый лаунчер для ROSA R11 / X11-сред (KDE4/Plasma4, Plasma5, GNOME, XFCE и др.), написанный на **чистом Rust без FFI**.
Визуал и базовые функции ориентированы на `rosa-launcher` 2.1.6 (QML-эталон), при этом продукт не является продолжением апстрима.

- Лицензия: GPL-3.0-or-later (`LICENSE`).
- Эталонные материалы: `reference/` (QML/ассеты/переводы `rosa-launcher` 2.1.6 используются только для сверки).
- Техническое задание: [`docs/TZ.md`](docs/TZ.md).
- OpenSpec: [`docs/OPENSPEC.md`](docs/OPENSPEC.md), [`openspec/project.md`](openspec/project.md).
- История изменений: [`CHANGELOG.md`](CHANGELOG.md).

## Текущий статус — 0.47.0 (CI под r11-launcher)

Версия 0.47.0 добавила GitHub Actions CI (`.github/workflows/ci.yml`):
`test` (fmt, сборка, тесты с D-Bus, clippy), `build-gnu`
(x86_64/i686/aarch64), `build-musl-static` (x86_64/i686/aarch64/armv7
через `cross`), `build-alpine` (Alpine 3.24) и публикацию GitHub Release
по тегу `v*` с `SHA256SUMS`; артефакты — `r11-launcher-<target>` и
`r11-mo-compile-<target>`.

Версия 0.46.0 исправила:
- **Ввод в поиске на русской/другой раскладке:** инициализируется XKB
  (`xkb_use_extension`) и активная группа клавиатуры реально учитывается
  при выборе keysym; раньше `xkb_get_state` получал `BadAccess`, группа
  оставалась 0 и вводилась только латиница.
- **Переводы:** явные `LANGUAGE`/`LC_MESSAGES` работают даже при
  `LC_ALL=C.UTF-8`/`LANG=C.UTF-8`; 13 эталонных каталогов встроены в
  бинарник как fallback, если `.mo` не установлены (запуск из дерева
  сборки).

Версия 0.45.0 исправила:
- **Редактирование названия группы значков:** курсор и выделение в поле
  названия, `Left`/`Right`/`Home`/`End`, `Shift`+стрелки, `Delete`,
  `Ctrl+A`/`C`/`X`/`V`, вставка в произвольную позицию и клик по тексту
  для установки каретки; каретка и выделение рисуются в заголовке popup.
- **Popup группы:** под затемнением скрыты точки страниц сетки, как в
  эталоне.

Версия 0.44.0 исправила:
- **Соцзаглушка:** клики и hover на странице заглушек больше не попадают в
  скрытую локальную ленту TimeFrame (не открывается случайный локальный
  файл).
- **Popup группы:** фокус/выделение возвращается на значок группы при
  закрытии popup; стрелки внутри popup не листают страницы сетки; размер
  группы ограничен 28 значками (4×7), как в эталоне.

Версия 0.43.0 добавила:
- **Приоритет `LANGUAGE`:** двоеточие-разделённый `LANGUAGE` проверяется
  раньше `LC_ALL`/`LC_MESSAGES`/`LANG`, кандидаты дедуплицируются;
  загрузка каталога идёт по упорядоченному списку
  (`find_mo_file_for_locales`). В 0.46.0 уточнено: значения `C`/`POSIX`
  пропускаются, если заданы явные `LANGUAGE`/`LC_MESSAGES`, а каталоги
  встроены в бинарник как fallback.

Версия 0.42.0 добавила:
- **KLook-ховер:** иконка `klook` загружается из темы; при её отсутствии
  рисуется синий бейдж «K» 24×24, чтобы ховер-подсказка и клик по KLook
  всегда были видимы.

Версия 0.41.0 добавила:
- **Корректные `file://` URL:** пути с пробелами, кириллицей и `%`
  percent-кодируются (`file_url_from_path`) для XDND-перетаскивания,
  `Activity::url`, приложений/стеков, поиска и недавних приложений; уже
  готовые URL (`file://`, `http://`) не перекодируются.

Версия 0.40.0 добавила:
- **Имена групп из `.directory`:** ключ стека `{Caption}` при загрузке
  разрешается через `mandriva-<caption>.directory` в
  `desktop-directories` / `apps/desktop-directories` (как
  `KDesktopFile("xdgdata-dirs", ...)` в `loadStacks` эталона), с
  локализованным `Name`; при отсутствии файла используется текст из
  фигурных скобок.

Версия 0.39.0 добавила:
- **Home/End в сетках:** в многостраничных сетках переключают на
  первую/последнюю страницу со слайдом 240 ms (как
  `IconGridView.processKeyboard`); на одной странице/popup выбирают
  первый/последний элемент.
- **Соцкарточки:** 100 ms анимация сжатия при нажатии и возврата при
  отпускании (`social_press_scale`).

Версия 0.38.0 добавила:
- **Инлайн-видео:** декодер можно переопределить через
  `R11_VIDEO_DECODER` (по умолчанию `ffmpeg`); определяется завершение
  процесса декодера (`has_exited`), и если кадры не получены — инлайн-сессия
  останавливается и срабатывает безопасный fallback: плагин `media-video` →
  внешнее приложение.

Версия 0.37.0 добавила:
- **Стрелки на границах страниц:** в многостраничных сетках `Left`/`Right`/
  `Up`/`Down` на краю первой/последней группы переключают страницу
  (закольцовывание, слайд 240 ms, обновление точек) как
  `IconGridView.processKeyboard`; выбор переносится на соответствующий
  элемент соседней страницы.

Версия 0.36.0 добавила:
- **Инерционный флик TimeFrame:** тормозной путь `100·v²` px
  (`flickDeceleration = 5000 px/s²`), сильный флик пролетает несколько
  дней (до 4), минимум один день при флике, ease-out 200–480 ms; работает
  в облачной ленте и горизонтальной галерее.
- **Переход вкладки поиска:** набор запроса и его очистка переключают
  Search ↔ Welcome анимированным слайдом 240 ms (`set_tab_animated`).

Версия 0.35.0 добавила:
- **Локализация:** 13 локалей дополнены строками раннеров поиска (`Shell`,
  `Web Search`, `Plugin`, `Run command`), описания трея (`Application
  Launcher`) и пунктов DBusMenu (`Open / Close`, `Lock Screen`, `Log Out`,
  `Quit`); `r11-tray` читает каталог `r11-launcher` и переводит меню и
  tooltip; tooltip shell-результата переводится через `data.tr`.

Версия 0.34.0 добавила:
- **XDND drag-иконка:** при исходящем drag за пределы лаунчера под курсором
  показывается override-redirect окно 48×48 с иконкой перетаскиваемого
  элемента; окно следует за указателем и уничтожается при drop/отмене.
- **Документация:** актуализированы разделы README о X11/XDND, UI/TimeFrame
  и отложенных возможностях.

Версия 0.33.0 добавила:
- **Инлайн-видео в TimeFrame (`Video.qml`):** клик по видео-плитке запускает
  внешний `ffmpeg` (чистый Rust без FFI), кадры MJPEG декодируются через
  `r11-icons` и рисуются прямо в плитке; повторный клик — пауза/play;
  контрол (пауза/треугольник) плавно появляется при наведении за 300 ms.
  Декодер останавливается при скрытии/смене вкладки/дня; если `ffmpeg`
  недоступен — безопасный fallback (`media-video` плагин → внешнее
  приложение).

Версия 0.32.0 добавила:
- **Соцзаглушка:** hover-состояния карточек авторизации (иконка 128→134 px
  и кнопка 22→24 px за 100 ms), клик через общий pressed/hover/release,
  скрытие кнопки галереи и `TimeScale` на странице авторизации;
  social cloud/gallery заглушки с карточками постов цветов VK/Facebook и
  переключением кнопкой галереи (`render_social_stub`).
- **Фильтры TimeFrame:** 100 ms анимация раскрытия/сворачивания выпадающего
  списка (`DropFilterBox.qml`), список при закрытии плавно сжимается.
- **Видео:** безопасный fallback — плагин `media-video`, иначе внешнее
  приложение.

Версия 0.31.0 добавила:
- **TimeScale:** хронологический порядок месяцев (старые слева, новые
  справа), окно видимых месяцев следует за выбранным днём
  (`positionViewAtEnd`/`positionViewAtIndex Beginning`), корректный клик по
  месяцу и 300ms анимация подсветки (`Behavior on x`).
- **Соцзаглушка:** страница авторизации по `SocialAuthorization.qml` — две
  карточки VKontakte/Facebook с иконкой, кнопкой Login/Logout и локальным
  переключением `social_authorized` (без сети/OAuth).
- **Клик по TimeFrame:** изображения/документы открываются внешне, видео —
  через `media-video` плагин; KLook запускается только по клику на иконку
  `klook` в облачной плитке.

Версия 0.30.0 добавила:
- **TimeFrame drag/flick дней:** горизонтальный свайп и флик облачной ленты
  (колонки дней едут вместе с контентом) и галереи; флик ≥300 px/s
  перекидывает на соседний день, ease-out 200–360 ms, резиновый край;
  колесо/клавиши/месяцы/`Enable` анимируют переход, шкала месяцев следует
  за видимым днём.
- **Галерея:** горизонтальная лента дней с шириной блока
  `ceil(count / 3) * cellSize + 2*margin`, выбранный день центрируется,
  рендер клиппится областью над `TimeScale` (как `GalleryDelegate.qml`),
  hit-testing/flattened hits по блокам.
- **KLook-ховер:** иконка `klook` в правом верхнем углу плитки облака при
  наведении.

Версия 0.29.0 добавила:
- **Анимации:** 300ms opacity булавки Recent Applications, 200ms
  ColorAnimation точек страниц и подписей нижних вкладок.
- **Popup группы:** геометрия по `PopupFrame.qml` — во всю ширину, привязка
  под иконкой стека, высота по строкам (`groupCellHeight`), клампинг в
  область вкладки, крупный заголовок с `pen.png`, `grid_top = panel.y + 72`.
- **XDND:** `XdndActionList` Copy/Move/Link и выбор действия из
  `XdndStatus`; отмена исходящего drag по `Escape` (`xdnd_cancel`) с
  возвратом окна.
- **Переводы:** 13 локалей дополнены новыми строками (соцзаглушка,
  менеджер плагинов, подсказки/ошибки); системные Places переводятся
  контекстом `KFile System Bookmarks` как в эталоне.

Версия 0.28.0 добавила:
- **TimeFrame:** выпадающие списки фильтров (`All/Images/Video/Documents`,
  `All/VKontakte/Facebook/Manage Networks`) с выбором и закрытием по клику
  вне/колесу; кликабельную шкалу месяцев (выбор дня месяца); зональное
  колесо (над шкалой — месяцы, над лентой — дни); кликабельную кнопку
  `Enable…` с включением индексатора и пересканированием; разные сообщения
  соцзаглушки для VK/Facebook/Manage Networks.
- **Popup группы:** редактирование названия — перо `pen.png`, клик по
  заголовку, ввод/Backspace/Enter/Escape, сохранение `{Имя}` в storageId,
  stacks и icon_positions с проверкой уникальности (U+200B при коллизии);
  новые группы создаются с ключом `{Имя}` и caption «<Имя> Group», как в
  эталоне.

Версия 0.27.0 закрыла ключевые пробелы ревизии 0.26.0:
- **рабочая область:** читается `_NET_WORKAREA`/`_NET_CURRENT_DESKTOP`,
  окно и `SizesCalculator` используют `availableGeometry` (без панелей), как
  эталонный `root`;
- **поиск:** поддержка Unicode/кириллицы (XKB-группа, Shift/CapsLock),
  каретка, выделение, `Delete/Home/End`, `Ctrl+A/C/X/V` через X11 CLIPBOARD,
  клик по полю ставит каретку, отрисовка с горизонтальной прокруткой;
- **Recent Documents:** фоновые превью с эталонным скруглением 5 px и тенью
  `drawShadowToPixmap(5, rgba(0,0,0,80), 0, 2)` (изображения, PDF/видео при
  `preview-extra`), клик перемещает документ в начало списка;
- **lifecycle:** скрытие сбрасывает поиск/вкладку/popup/TimeFrame как
  `windowHidden`; показ перечитывает каталог/недавние/места/документы,
  догружает иконки и превью; вход на TimeFrame пересканирует локальный индекс;
- задержка tooltip приведена к эталонным 1000 ms, даты TimeFrame переводятся.

Версия 0.26.0 исправила отзывчивость перетаскивания иконок (объединение
`Motion`-пачек в один кадр, следование за курсором 1:1, пауза 1ms во время
drag) и добавила сворачивание списка команд плагина повторным кликом/`Left`.

Версия 0.25.0 реализовала анимацию и действия при захвате иконок и группировках
по мотивам `Cell.qml`/`GridWithGroupTabMouse.qml`:
- удержание ≥200 мс поднимает иконку (плавающая ячейка следует за курсором,
  100ms подъём, 100ms возврат/переезд, 250ms scale→0 при уходе в группу);
- соседние ячейки плавно перестраиваются (150ms InOutQuad reflow);
- в Applications удержание 200 мс над другой плиткой создаёт группу
  («<name> Group», stacked-иконка обновляется сразу), увод разгруппировывает
  и/или переставляет, иконку можно перенести на соседнюю страницу (удержание
  у края 300/800 мс) или вытащить из popup группы как обычную иконку;
- Recent Applications переставляются live; drag за пределы окна запускает
  системный XDND с восстановлением порядка.

В списке плагинов (`F2`/`--plugin-manager`) возвращена прокрутка: колесо
(±44 px), `PageUp`/`PageDown` (±180 px), автопрокрутка к выбранному,
clipped-область списка и полоса прокрутки.

Версия 0.24.0 добавила листание страниц сеток мышью в стиле мобильного
свайпа, как горизонтальный `ListView` эталона: страницы следуют за курсором
1:1, у краёв резиновое сопротивление, при отпускании учитываются расстояние и
скорость флика (0.3 px/ms), снап ease-out 180–320 мс. Колесо, точки и
`PageUp`/`PageDown` работают как раньше.

Версия 0.23.0 привела сетку иконок к точным QML-формулам эталона:
Applications при 1280×1024 — 5 рядов по 7 = 35 значков на страницу
(`cellHeight = gridsListView.height/5 - 1 = 167`), Welcome — фиксированная
`tabCellHeight = 165` без сжатия и с выравниванием по низу, Search —
`constants.cellHeight` (170); `GridView.cellWidth` (дробный шаг слота) отделён
от `Cell.width = constants.cellWidth` (130 px), плитки выровнены по левому
краю слота, подписи центрируются в плитке (ширина 120 px); рисуется
`group_line.png` под заголовками групп; stacked-иконки соответствуют
`GeneralIconProvider` (nine-slice фон + сетка 3×3/2×2, outline 4, margin 3).

Версия 0.22.0 исправила пустые ярлыки/иконки из домашнего каталога:
сканируются `$XDG_DATA_HOME`, `~/.local/share`, `~/.kde/share`,
`~/.kde4/share`; поддерживаются `~/`/`$HOME/`/`file://` и относительные
`Icon=`; добавлен декодер XPM; домашние темы иконок ищутся с приоритетом и
находятся даже без `index.theme`; пустые подписи и иконки получают разумные
fallback-значения; домашний `Hidden=true` скрывает системный дубликат.

Версия 0.21.0 привела прокрутку к эталону: горизонтальные страницы сеток с
кликабельными точками внизу, переключение колесом и `PageUp/PageDown`, слайд
240ms. Устранены проблемы с отсутствующими ассетами (встроенный fallback
фона/иконок/ассетов и проверка каталога ресурсов) и пустым списком плагинов
(локальные/репозиторные каталоги плагинов и встроенные манифесты+WASM всех 7
плагинов), ускорен рендер (кеши текста, масштабированных иконок и быстрое
композитирование фона), исправлена активация результатов поиска (реальный id
раннера), добавлен гибкий поиск недавних приложений и KDE4-пути мест.
Расширения отложены до стабилизации базового функционала.

Реализовано:

- Cargo-workspace из 18 крейтов (`crates/r11-*`), `#![forbid(unsafe_code)]`, без `extern "C"`, `libloading`, `*-sys` и C/C++/Qt/GTK-библиотек.
- X11-слой на `x11rb` (без libX11): окно без рамки на мониторе с курсором (RandR), рабочая область `_NET_WORKAREA`, EWMH `SKIP_TASKBAR`/`ABOVE`, фокус, закрытие = скрытие, клавиатура (XKB/кириллица)/мышь/колесо/CLIPBOARD, `Alt+F1` через `XGrabKey` (BadAccess не роняет приложение), вывод кадра через `PutImage`; XDND-источник (`text/uri-list`, `XdndActionList` Copy/Move/Link, выбор действия из `XdndStatus`, drag-иконка окном override-redirect, отмена по `Escape`, `SelectionRequest`).
- Программный композитор `r11-render`: ARGB-изображение, альфа-смешивание, антиалиасинговый rounded-rect, Opacity, `shadow_blur` (3-проходный box blur, радиус ≤128, SourceIn) и `draw_shadow_to_pixmap` в геометрии эталонного `shadowblur.cpp`.
- UI-каркас `r11-ui` (софтверный рендер): 4 вкладки (Search 0, Welcome 1, Applications 2, TimeFrame 3); смена вкладок/страниц с 240ms слайдом и интерактивным свайпом/фликом, точки страниц с 200ms ColorAnimation; TopBar по `TopBar.qml` (аватар, имя 18pt, поиск 400/250/200 px с Unicode/кириллицей, кареткой, выделением и CLIPBOARD, `search_bar_bg.png` nine-slice, `search_pic.png`, `session_buttons_bg.png`, `lock.png`, `shutdown.png`, `lines_up.png`, высота 60/80); BottomBar по `BottomBar.qml` (50 px, `tab_buttons_bg.png`, три вкладки Welcome/Applications/TimeFrame, `tab_button.png` nine-slice, 200ms цвет подписей); сетки по `IconGridView`/`Cell`/`GridWithGroup` (7 колонок, `cellHorizontalSpacing`, `iconSize/5`, `iconSize/8`, подписи bold pointSize `iconTextSize` с тенью и word-wrap до 3 строк), захват/перетаскивание иконок (100ms lift/drop, 250ms scale→0, 150ms reflow), live-группировка/разгруппировка/reorder, popup группы с редактированием имени (`pen.png`, `{Имя}`, уникальность, сохранение) и геометрией `PopupFrame.qml`, 300ms opacity булавки Recent Applications, закрепление и очистка недавних документов (`clear.png`); локальный TimeFrame: выпадающие фильтры (100ms анимация) `All/Images/Video/Documents` и `All/VKontakte/Facebook/Manage Networks`, соцзаглушка с карточками авторизации VK/Facebook (hover 100ms, локальный Login/Logout) и облаком/галереей заглушки, 3-колоночная горизонтальная лента дней с чередованием облаков над/под шкалой, drag/flick дней и горизонтальная лента галереи с блоками `ceil(count/3)*cell+2*margin`, шкала месяцев в хронологическом порядке с окном по выбранному дню и 300ms анимацией подсветки, инлайн-видео через внешний `ffmpeg` (play/pause, 300ms hover-контрол, безопасный fallback), KLook-иконка при наведении и запуск KLook по ней, превью изображений/документов, переключение Cloud/Gallery; менеджер плагинов (`F2`, scroll/clipped-слой) с переводами; рендер текста (`cosmic-text`/`fontdb`/`rustybuzz`/`swash`, семейство из `kdeglobals`, кириллица/сложные письменности); клики по вкладкам/ячейкам/кнопкам сеанса, запуск приложений/документов/поиска, lock/logout; поведение поиска (набор → Search, очистка → Welcome, Space/колесо как в эталоне).
- `r11-icons` — декодирование PNG/JPEG (`image` с features `png`/`jpeg`), XPM (собственный парсер) и SVG (`resvg`/`usvg`, масштабирование с сохранением пропорций, преобразование premultiplied → straight alpha), билинейное масштабирование exact/fit-within/fit-cover, XDG Icon Theme (`index.theme`, наследование тем, `hicolor`, размеры, `kdeglobals` `[Icons] Theme=`, домашние корни `~/.local/share/icons`, `~/.icons`, `~/.kde*/share/icons` с приоритетом, unthemed/pixmaps с PNG/SVG/XPM, ленивый fallback-индекс по всем корням), фон (`plasma-desktop-appletsrc` → `mdk/backgrounds/rosa-background.jpg` → `assets/background.jpg`), профиль из `/etc/passwd` и аватар (`faces/<login>.png` → `faces/default.png` → `assets/default_user_pic.png`). Текст в `r11-ui` рендерится через `cosmic-text` со встроенным фолбэк-шрифтом Liberation Sans (`assets/fonts/LiberationSans-*.ttf`, Latin/греческий/кириллица), поэтому работает и без системных шрифтов; подписи `.desktop` берутся с учётом локали (`Name[ru]` и т. п.).
- `r11-tray` — StatusNotifierItem через D-Bus (`org.kde.StatusNotifierItem-<pid>-1`, `/StatusNotifierItem`): свойства `Category`, `Id`, `Title`, `Status`, `IconName`, `IconPixmap` (ARGB32 из `assets/rosa-icon.png`), `ToolTip`, `Menu=/MenuBar` и методы `Activate` (Toggle), `SecondaryActivate` (Show), `ContextMenu`; регистрация у `org.kde.StatusNotifierWatcher` при наличии; `com.canonical.dbusmenu` на `/MenuBar` (`GetLayout`/`GetGroupProperties`/`GetProperty`/`Event`/`AboutToShow`, пункты Open/Close, Lock Screen, Log Out, Quit); XEmbed-fallback (`_NET_SYSTEM_TRAY_S<screen>`, `_XEMBED_INFO`, `SYSTEM_TRAY_REQUEST_DOCK`, ARGB32 → BGRA + XShape-маска, клики Toggle/Show/Toggle) в отдельном потоке; отсутствие шины/трея не ломает лаунчер.
- Базовые данные:
  - `r11-catalog` — `.desktop`/XDG-каталог (`~/.local/share/applications`, KDE4 `~/.kde*/share/applications`), фильтры `NoDisplay`/`Hidden` с приоритетом пользовательских переопределений, нормализация `Icon=` (`~/`, `$HOME/`, `file://`, относительные пути), сортировка, дедупликация, `Exec` с field-codes, запуск процессов и `xdg-open`;
  - `r11-recent` — недавние приложения (лимит 7, закрепление, `moveIconSkippingPinned`, drag/click, сохранение в эталонном порядке);
  - `r11-places` — XBEL-закладки (до 14, скрытые/дубли, `file://` → путь);
  - `r11-documents` — недавние документы (KDE `RecentDocuments/*.desktop` + XBEL, фильтры эталона, очистка);
  - `r11-search` — базовые раннеры `shell`, `recentdocuments`, `services`, `itemUrlDnd` с workaround `kde4-`/`kde5-`;
  - `r11-timeline` — собственный индекс файлов (`modified <= now`, Image/Video/Document), дни, облако 4/2/1, шкала месяцев, фильтры.
- `r11-layout` — точный перенос `SizesCalculator` (пороги и константы эталона).
- `r11-config` — TOML-конфиг `$XDG_CONFIG_HOME/r11-launcher/config.toml`, атомарная запись, `.bak` при повреждении.
- `r11-dbus` на `zbus`: сервис `org.r11.Launcher` `/org/r11/Launcher` (`Toggle`, `Show`, `Hide`), `lock_session`, `logout_session`; Unix-socket IPC как fallback без D-Bus.
- `r11-i18n` — чтение GNU gettext `.mo`, выбор локали и поиск каталога, парсер `.po` и писатель `.mo`, `compile_directory`, CLI `r11-mo-compile`; в `po/` перенесены 13 локалей эталона (домен `r11-launcher`), UI переводит основные надписи через загруженный каталог.
- `r11-plugin` — фундамент плагинов и песочница WASM (`wasmi`, без FFI и импортов): `plugin.toml`, API v1, виды расширений, права (`read:`/`run:`/`dbus:`/`config:write`/`network`), обнаружение, проверка прав (`check_permission`, `check_process_permission`, `check_read_permission`); лимит топлива на вызов, проверка `r11_api_version`/`r11_call`/`memory`; структурированный текстовый ABI (`r11_request_ptr/cap`, `r11_response_ptr/len`, `OP_EXEC_REQUEST`, лимиты 64/256 KiB); социальные сети — заглушки (`social_stubs()` в ядре и `plugins/social-stub/plugin.wasm`), без сети/OAuth/токенов; генераторы `plugins-src/social-stub` и `plugins-src/extra-plugins` на `wat` (текстовые исходники в `plugins-src/extra-plugins/wat/`); WASM-плагины `media-video` (mpv), `preview-extra` (PDF/видео-миниатюры), `import-rosa-launcher` (импорт KConfig эталона), `de-kde`/`de-gnome` (lock/logout D-Bus, `kmenuedit`) и `search-extra` (веб-раннер «Web Search»); `check_dbus_permission`, `call_desktop_action` с фиксированными сигнатурами; хост-исполнение, проверка грантов и CLI `--plugin-enable/--plugin-disable/--plugin-grant/--plugin-revoke/--import-rosa/--menu-editor`.

Ещё не реализовано / отложено:

- живой smoke в X11/DE: в окружении сборки нет дисплея, поэтому GUI проверяется
  unit/render-тестами; требуется ручная проверка в реальном R11.1
  (KDE4/Plasma5/GNOME/XFCE), включая XEmbed/SNI-трей, XDND на реальных
  приложениях, инлайн-видео с установленным `ffmpeg` (при отсутствии —
  внешний fallback), 13 локалей и RPM/rpmlint;
- реальные соцсети (VK/Facebook) — только внешние плагины; встроенные состояния
  остаются заглушками без сети/OAuth/токенов;
- расширенные интеграции: мосты KRunner/Baloo, KLook `--embedded`, фоновые
  изображения и `klook <path>` в `de-kde`/`de-gnome` (плагины), расширенные
  раннеры `search-extra` (калькулятор/файлы), переводы имён раннеров и
  DBusMenu;
- превью PDF/видео-кадров зависят от `preview-extra` и `pdftoppm`/`ffmpeg`;
  инлайн-видео требует внешний декодер `ffmpeg` (собственный видеодекодер не
  входит в объём);
- dock-режим иконки (отдельная всегда-видимая иконка без трея);
- импорт `rosa-launcher` покрывает подмножество KConfig; инерционный
  ListView-флик страниц/дней не выделен в отдельную модель затухания.

## Сборка и тесты

Требуется Rust (edition 2021) и Cargo.

```sh
# WASM-плагины встраиваются в r11-plugin при компиляции; в чистом checkout
# бинарники plugins/*/plugin.wasm генерируются из plugins-src:
cargo run --release --locked --manifest-path plugins-src/extra-plugins/Cargo.toml
cargo run --release --locked --manifest-path plugins-src/social-stub/Cargo.toml

cargo build --release --offline
cargo test --workspace --offline
cargo clippy --workspace --all-targets --offline -- -D warnings
cargo fmt --all -- --check
```

Офлайн-сборка использует локальный кэш крейтов; в сборочном окружении R11.1 крейты вендорятся (`cargo vendor`).

CI (`.github/workflows/ci.yml`) проверяет форматирование, сборку, тесты и clippy
на Ubuntu, собирает GNU-бинарники (`x86_64`, `i686`, `aarch64`), статические
musl-бинарники (`x86_64`, `i686`, `aarch64`, `armv7` через `cross`) и
нативную сборку в Alpine, а по тегу `v*` публикует GitHub Release с
`r11-launcher-<target>`, `r11-mo-compile-<target>` и `SHA256SUMS`.

## Использование

```sh
r11-launcher                 # показать окно
r11-launcher -s              # скрытый старт (автозапуск)
r11-launcher --toggle        # переключить запущенный экземпляр (D-Bus / Unix-сокет)
r11-launcher --version       # r11-launcher 0.47.0
r11-launcher --help
r11-launcher --plugins
r11-launcher --plugin-manager  # UI-менеджер плагинов (или F2 в окне)
r11-launcher --plugin-enable media-video
r11-launcher --plugin-grant media-video run:mpv
r11-launcher --plugin-enable import-rosa-launcher
r11-launcher --plugin-grant import-rosa-launcher read:/home
r11-launcher --plugin-grant import-rosa-launcher config:write
r11-launcher --import-rosa ~/.kde/share/config/rosalauncherrc
r11-launcher --menu-editor  # kmenuedit через de-kde (run:kmenuedit)
r11-launcher --dump-apps     # диагностика каталога
r11-launcher --dump-places
r11-launcher --dump-docs
r11-launcher --dump-search fire
r11-launcher --dump-timeline
r11-launcher --dump-config
r11-launcher --lock | --logout
```

Диагностические команды не требуют X11 и удобны для проверки данных в headless-окружении.

## Структура

```
crates/
  r11-core        общие типы, имя/версия, D-Bus-константы
  r11-config      TOML-конфиг, XDG-пути, атомарная запись
  r11-layout      SizesCalculator эталона
  r11-catalog     .desktop/XDG, меню, Exec, запуск
  r11-recent      недавние приложения
  r11-places      XBEL-закладки
  r11-documents   недавние документы
  r11-search      базовые раннеры поиска и DnD URL
  r11-timeline    локальный индекс и модели ленты
  r11-render      композитор и эффекты (тени/blur/скругления)
  r11-icons       PNG/JPEG, XDG-иконки, фон, аватар
  r11-ui          состояние UI и софтверный рендер каркаса
  r11-platform    X11 через x11rb (окно, EWMH, ввод, XGrabKey)
  r11-i18n        .mo-каталоги и локали
  r11-plugin      манифесты/права плагинов, социальные заглушки
  r11-tray        StatusNotifierItem (SNI) иконка в панели/трее
  r11-dbus        D-Bus-сервис и сессионные действия (zbus)
  r11-app         CLI, IPC, runtime
docs/             ТЗ и OpenSpec
openspec/         проектный контекст и change-план
po/               13 локалей эталона (домен r11-launcher)
assets/           ассеты эталона (фон, иконки, текстуры)
packaging/        spec/.desktop для будущей RPM-сборки
plugins/          манифесты будущих плагинов
reference/        эталонные материалы rosa-launcher 2.1.6
```

## Версионирование (SemVer) и CHANGELOG

- Проект следует [Semantic Versioning 2.0.0](https://semver.org/).
- До `1.0.0`: `MAJOR = 0`; `MINOR` повышается при добавлении функциональности или несовместимых изменениях, `PATCH` — при исправлениях без изменения API/поведения. После `1.0.0` действует строгий SemVer (`MAJOR.MINOR.PATCH`).
- Единственный источник версии — `version` в `[workspace.package]` корневого `Cargo.toml`; все крейты наследуют её через `version.workspace = true`.
- Каждое изменение фиксируется в [`CHANGELOG.md`](CHANGELOG.md) в формате Keep a Changelog: незавершённые изменения — в `[Unreleased]`, релиз — отдельным разделом с датой и версией.
- Изменение версии сопровождается обновлением `CHANGELOG.md`, `packaging/r11-launcher.spec`, при необходимости — тестами и документацией.
