Summary:	r11-launcher — pure-Rust application launcher
Name:		r11-launcher
Version:	0.47.0
Release:	1
License:	GPL-3.0-or-later
Group:		Graphical desktop/Other
URL:		https://github.com/r11/r11-launcher
Source0:	%{name}-%{version}.tar.gz
Source1:	r11-launcher.desktop

BuildRequires:	rust >= 1.75
BuildRequires:	cargo

%description
r11-launcher is an independent, pure-Rust application launcher with the visual
language and basic features of the classic R11 launcher. It does not link to
Qt/KDE/GTK libraries and runs on X11 desktops (KDE4/Plasma4, Plasma5, GNOME,
XFCE and others). Non-core features are provided by plugins.

%prep
%setup -q

%build
cargo build --release --offline --bin r11-launcher --bin r11-mo-compile

%install
install -Dm755 target/release/r11-launcher %{buildroot}%{_bindir}/r11-launcher
install -Dm644 %{SOURCE1} %{buildroot}%{_datadir}/applications/r11-launcher.desktop
mkdir -p %{buildroot}%{_datadir}/r11-launcher
cp -a assets %{buildroot}%{_datadir}/r11-launcher/
cp -a plugins %{buildroot}%{_datadir}/r11-launcher/
# Compile the 13 reference locales (po/<lang>/r11-launcher.po) into .mo files.
target/release/r11-mo-compile po %{buildroot}%{_datadir}/locale r11-launcher
%find_lang r11-launcher

%files -f r11-launcher.lang
%{_bindir}/r11-launcher
%{_datadir}/applications/r11-launcher.desktop
%{_datadir}/r11-launcher/assets
%{_datadir}/r11-launcher/plugins

%changelog
* Tue Dec 22 2026 r11-launcher contributors - 0.47.0-1
- 0.47.0: GitHub Actions CI adapted for r11-launcher (fmt/build/clippy, D-Bus tests, GNU and musl cross builds, Alpine build, tag release artifacts).

* Tue Dec 22 2026 r11-launcher contributors - 0.46.0-1
- 0.46.0: initialize XKB (xkb_use_extension) so active keyboard group selects Cyrillic/other layouts; honor LANGUAGE/LC_MESSAGES even with LC_ALL=C.UTF-8 and bundle reference catalogs as .mo fallback.

* Mon Dec 21 2026 r11-launcher contributors - 0.45.0-1
- 0.45.0: full cursor/selection editing of stack group title (arrows, Home/End, Shift, Delete, Ctrl+A/C/X/V, click-to-place caret, rendered caret and selection); hide grid page dots behind stack popup.

* Mon Dec 21 2026 r11-launcher contributors - 0.44.0-1
- 0.44.0: fix social stub ghost clicks into hidden local timeline; restore stack icon selection on popup close; block popup arrow navigation from changing grid pages; cap stacks at 28 items.

* Mon Dec 21 2026 r11-launcher contributors - 0.43.0-1
- 0.43.0: GNU gettext LANGUAGE priority list in locale resolution (ignored in C/POSIX) with ordered .mo lookup.

* Mon Dec 21 2026 r11-launcher contributors - 0.42.0-1
- 0.42.0: KLook hover icon loaded from the icon theme with visible blue K badge fallback when the theme lacks klook.

* Mon Dec 21 2026 r11-launcher contributors - 0.41.0-1
- 0.41.0: percent-encoded file:// URLs for paths with spaces/Unicode/% across DnD, timeline and catalog/search/recent helpers.

* Sun Dec 20 2026 r11-launcher contributors - 0.40.0-1
- 0.40.0: resolve {Caption} stack names via mandriva-<caption>.directory in desktop-directories/apps/desktop-directories (localized Name, reference loadStacks behavior).

* Sun Dec 20 2026 r11-launcher contributors - 0.39.0-1
- 0.39.0: 100ms social auth card press shrink/grow animation; Home/End jump to first/last page with 240ms slide in multi-page grids (first/last item on single page/popup).

* Sun Dec 20 2026 r11-launcher contributors - 0.38.0-1
- 0.38.0: inline video decoder override via R11_VIDEO_DECODER; detect exited decoder without frames and fall back to media-video plugin / external player.

* Sun Dec 20 2026 r11-launcher contributors - 0.37.0-1
- 0.37.0: keyboard arrow navigation switches pages at grid edges with wraparound and 240ms slide (reference IconGridView.processKeyboard).

* Sun Dec 20 2026 r11-launcher contributors - 0.36.0-1
- 0.36.0: inertial TimeFrame flick (100*v^2 px stopping distance, up to 4 days, ease-out 200–480ms) in cloud and gallery; animated 240ms Search/Welcome tab transition on query typing/clearing.

* Sun Dec 20 2026 r11-launcher contributors - 0.35.0-1
- 0.35.0: translations for search runners (Shell/Web Search/Plugin/Run command), tray tooltip and DBusMenu labels in all 13 locales; r11-tray reads the r11-launcher catalog; translated shell tooltip.

* Sun Dec 20 2026 r11-launcher contributors - 0.34.0-1
- 0.34.0: XDND drag icon (override-redirect 48×48 window with dragged item icon following the pointer, cleaned up on drop/cancel); refreshed README.

* Sun Dec 20 2026 r11-launcher contributors - 0.33.0-1
- 0.33.0: inline TimeFrame video via external ffmpeg MJPEG pipe decoded in-process (pure Rust, no FFI), play/pause toggle and 300ms hover control overlay, decoder lifecycle cleanup, safe media-video/external fallback.

* Sun Dec 20 2026 r11-launcher contributors - 0.32.0-1
- 0.32.0: social authorization hover states (icon/button grow over 100ms), hidden gallery/TimeScale on auth page, social cloud/gallery stub cards; 100ms dropdown open/collapse animation; safe media-video/external fallback for video.

* Sun Dec 20 2026 r11-launcher contributors - 0.31.0-1
- 0.31.0: chronological TimeScale month window with 300ms highlight animation; social authorization stub page (VKontakte/Facebook cards with local Login/Logout); TimeFrame clicks open externally/media-video while KLook launches only from the cloud hover icon.

* Sun Dec 20 2026 r11-launcher contributors - 0.30.0-1
- 0.30.0: TimeFrame horizontal day swipe/flick in cloud and gallery, animated day/month transitions, horizontal gallery day strip sized by ceil(count/3)*cell+2*margin above the TimeScale, KLook hover icon on cloud tiles.

* Sun Dec 20 2026 r11-launcher contributors - 0.29.0-1
- 0.29.0: 300ms pin opacity, 200ms page-dot and tab-label ColorAnimations; reference stack popup geometry; XDND Copy/Move/Link actions and Escape cancellation; new UI strings in 13 locales and KFile System Bookmarks places localization.

* Sun Dec 20 2026 r11-launcher contributors - 0.28.0-1
- 0.28.0: TimeFrame filter dropdowns (local and social), clickable month scale and zone-aware wheel, clickable Enable button; stack popup title rename with pen, editing, unique {Name} storage id and config persistence, reference {Name} group ids.

* Sun Dec 20 2026 r11-launcher contributors - 0.27.0-1
- 0.27.0: parity batch: _NET_WORKAREA/availableGeometry layout, Unicode/Cyrillic search input with caret/selection/CLIPBOARD and text layer rendering, Recent Documents preview thumbnails with rounded corners and shadow, hide/show reset and dynamic data/timeline refresh, tooltip 1000ms, localized TimeFrame dates.

* Sun Dec 20 2026 r11-launcher contributors - 0.26.0-1
- 0.26.0: faster responsive drag animations (coalesce Motion batches into one frame, dragged icon follows pointer 1:1, 1ms event-loop poll while busy); plugin manager command list can now be collapsed as well as expanded (click selected plugin header or Left/Right, Up/Down skips hidden commands).

* Sun Dec 20 2026 r11-launcher contributors - 0.25.0-1
- 0.25.0: icon grab/grouping animations and live actions like Cell.qml/GridWithGroupTabMouse.qml: floating dragged cell (100ms lift/drop, 250ms scale removal), 150ms cell reflow, live stack/unstack/reorder in Applications, live recent reorder, cross-page drag at edges, drag-out from stack popup, restore before XDND; restored plugin list scrolling with wheel/PageUp/PageDown, clipped list viewport and scrollbar.

* Sun Dec 20 2026 r11-launcher contributors - 0.24.0-1
- 0.24.0: mouse swipe/flick page navigation like the reference horizontal ListView: pages follow pointer with rubber-band edges, velocity-aware flick/snap (0.3 px/ms) with ease-out 180-320 ms; 200 ms hold keeps item drag/stack/XDND instead of page swipe.

* Sun Dec 20 2026 r11-launcher contributors - 0.23.0-1
- 0.23.0: match reference page grid geometry: exact tab cell heights (Applications 5 rows/35 tiles at 1280x1024, Welcome tabCellHeight without shrink, Search cellHeight), separate GridView cellWidth stride and Cell tile width with left-aligned delegates, group header line decoration, reference stacked icon layout.

* Sun Dec 20 2026 r11-launcher contributors - 0.22.0-1
- 0.22.0: fix empty tiles/icons from the user's home directory: scan ~/.local/share and legacy ~/.kde*/share applications, home icon theme roots with priority, XPM decoding, ~/relative/file icon paths, lazy recursive icon index, caption/icon fallbacks, user Hidden overrides suppressing system duplicates.

* Sun Dec 20 2026 r11-launcher contributors - 0.21.0-1
- 0.21.0: reference horizontal grid pages with clickable dots, page slide animation, search runner id fix, render caches (text/icons/background), embedded asset and built-in plugin fallbacks, flexible recent lookup and KDE4 places paths.

* Sat Dec 19 2026 r11-launcher contributors - 0.20.0-1
- 0.20.0: fix click activation of items, add main-window scrolling (wheel/PageUp/PageDown/auto-scroll/scrollbar), bundle Liberation Sans with Cyrillic, localized .desktop names, fill stacked icon grids.

* Sat Dec 19 2026 r11-launcher contributors - 0.19.0-1
- 0.19.0: DE plugin background read action, de-kde KLook bridge, plugin manager auto-scroll.

* Sat Dec 19 2026 r11-launcher contributors - 0.18.0-1
- 0.18.0: plugin manager UI overlay (F2 / --plugin-manager), enable/disable and capability grant toggles with config persistence, D-Bus ShowPlugins and IPC show-plugins.

* Sat Dec 19 2026 r11-launcher contributors - 0.17.0-1
- 0.17.0: 250ms popup height animation and arrow, pressed button artwork with release activation, 100ms hover crossfade, 800ms clear-broom rotation.

* Sat Dec 19 2026 r11-launcher contributors - 0.16.0-1
- 0.16.0: de-kde/de-gnome lock/logout/menu-editor plugins, search-extra web search runner, preview cancellation.

* Sat Dec 19 2026 r11-launcher contributors - 0.15.0-1
- 0.15.0: bundle Bitstream Vera Sans fallback font; text rendering works without system fonts; hermetic r11-ui font test.

* Sat Dec 19 2026 r11-launcher contributors - 0.14.0-1
- 0.14.0: CLI plugin management (enable/disable/grant/revoke), rosa-launcher config import plugin, text WAT sources and asset-independent plugin tests.

* Sat Dec 19 2026 r11-launcher contributors - 0.13.0-1
- 0.13.0: structured WASM plugin ABI, media-video and preview-extra action plugins, PDF/video thumbnails, hermetic icons test.

* Sat Dec 19 2026 r11-launcher contributors - 0.12.0-1
- 0.12.0: 150ms selection highlight animation, 500ms window fade, 200ms popup/tab indicator animations, 300ms tooltip fade, hover artwork, exact group keyboard navigation and TimeFrame tile selection.

* Sat Dec 19 2026 r11-launcher contributors - 0.11.0-1
- 0.11.0: application stack popups, internal drag-and-drop, XDND source and async timeline previews.

* Sat Dec 19 2026 r11-launcher contributors - 0.10.0-1
- 0.10.0: 240ms animated tab slide transition and 300ms hover tooltips.

* Sat Dec 19 2026 r11-launcher contributors - 0.9.0-1
- 0.9.0: keyboard grid navigation, selection highlight (grid_selection.png), Enter activation.

* Sat Dec 19 2026 r11-launcher contributors - 0.8.0-1
- 0.8.0: 3-column horizontal day timeline, recent app pin toggle, recent documents clear.

* Sat Dec 19 2026 r11-launcher contributors - 0.7.0-1
- 0.7.0: pure-Rust .po→.mo compiler (r11-mo-compile) and localized UI (13 locales).

* Sat Dec 19 2026 r11-launcher contributors - 0.6.0-1
- 0.6.0: local TimeFrame UI (cloud, gallery, filters, time scale, image previews).

* Sat Dec 19 2026 r11-launcher contributors - 0.5.0-1
- 0.5.0: tray DBusMenu (Open/Lock/Logout/Quit) and XEmbed system tray fallback.

* Sat Dec 19 2026 r11-launcher contributors - 0.4.0-1
- 0.4.0: QML shell geometry (background, TopBar, BottomBar, grids), session/search/item interactions.

* Sat Dec 19 2026 r11-launcher contributors - 0.3.0-1
- 0.3.0: TrueType/OpenType text, SVG icons, sandboxed WASM plugin host and social stub.

* Sat Dec 19 2026 r11-launcher contributors - 0.2.0-1
- 0.2.0: PNG/JPEG images, XDG icons/backgrounds/user face, SNI tray icon.

* Sat Dec 19 2026 r11-launcher contributors - 0.1.0-1
- Initial 0.1.0 foundation release.
