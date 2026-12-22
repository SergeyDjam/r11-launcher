//! X11 runtime loop for the launcher window.

use std::collections::{BTreeMap, HashSet};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use r11_catalog::Catalog;
use r11_core::LauncherItem;
use r11_dbus::LauncherCommand;
use r11_icons::IconTheme;
use r11_platform::{
    alt_held, ctrl_held, keysym_char, shift_held, wheel_direction, PlatformEvent, WheelDirection,
    X11Window, XK_BACKSPACE, XK_DELETE, XK_DOWN, XK_END, XK_ESCAPE, XK_F2, XK_HOME, XK_LEFT,
    XK_PAGE_DOWN, XK_PAGE_UP, XK_RETURN, XK_RIGHT, XK_SPACE, XK_UP,
};
use r11_plugin::PluginDescriptor;
use r11_render::{Color, Image};
use r11_search::SearchAction;
use r11_ui::{
    applications_layout, applications_page_size, cell_rect, documents_clear_rect, flattened_hits,
    hit_test, is_large_variant, move_selection, page_count, plugin_manager_ensure_selected_visible,
    plugin_manager_panel, plugin_manager_rows, plugin_manager_scroll_by,
    plugin_manager_scroll_metrics, render_with_assets, search_field_rect, selected_hit,
    selection_len, stack_popup_layout, stack_popup_title_rect, timeline_display_activities,
    timeline_dropdown_item_rects, timeline_enable_button_rect, timeline_filter_rects,
    timeline_filtered_days, timeline_gallery_activities, timeline_gallery_button_rect,
    timeline_month_rects, timeline_scale_rect, tooltip_data, top_bar_height, welcome_groups,
    GridGeometry, GroupLayout, HitTarget, HoverTarget, ItemHit, ItemSource, NavDirection,
    PluginManagerAction, Rect, StackPopup, Tab, TimelineDropdown, UiAssets, UiState,
    BOTTOM_BAR_HEIGHT,
};

use crate::data::{assets_dir, AppData};
use crate::ipc::IpcServer;
use crate::video::VideoPlayer;

#[derive(Clone)]
struct PressState {
    hit: ItemHit,
    x: i32,
    y: i32,
    started_at: Instant,
    /// Click on the KLook hover icon of a cloud tile (`CloudRect.qml`).
    klook: bool,
}

#[derive(Clone)]
struct DragHover {
    index: usize,
    inner: bool,
}

struct DragState {
    source: ItemHit,
    active: bool,
    xdnd: bool,
    target: Option<ItemHit>,
    origin_index: usize,
    hover: Option<DragHover>,
    hover_since: Option<Instant>,
    edge_dir: i32,
    edge_since: Option<Instant>,
    edge_delay_ms: f32,
    stack_target: Option<String>,
    stack_target_original: Option<LauncherItem>,
    live_changed: bool,
    recent_changed: bool,
}

impl DragState {
    fn new(source: ItemHit) -> Self {
        let origin_index = source.index;
        Self {
            source,
            active: false,
            xdnd: false,
            target: None,
            origin_index,
            hover: None,
            hover_since: None,
            edge_dir: 0,
            edge_since: None,
            edge_delay_ms: 300.0,
            stack_target: None,
            stack_target_original: None,
            live_changed: false,
            recent_changed: false,
        }
    }
}

/// Candidate or active horizontal page swipe/flick (reference ListView).
#[derive(Clone)]
struct SwipeState {
    start_x: i32,
    start_y: i32,
    started_at: Instant,
    last_x: i32,
    last_time: Instant,
    velocity: f32,
    dragging: bool,
}

fn update_swipe_velocity(swipe: &mut SwipeState, x: i32, now: Instant) {
    let dt_ms = now.duration_since(swipe.last_time).as_secs_f32() * 1000.0;
    if dt_ms > 0.5 {
        let velocity = ((x - swipe.last_x) as f32 / dt_ms).clamp(-8.0, 8.0);
        swipe.velocity = if swipe.velocity.abs() < 0.001 {
            velocity
        } else {
            swipe.velocity * 0.35 + velocity * 0.65
        };
        swipe.last_x = x;
        swipe.last_time = now;
    }
}

/// Reference `GridWithGroupTabListView` covers the tab content viewport:
/// from topBar + 16 down to the bottom of the list (H - 84), full width.
fn in_page_swipe_region(state: &UiState, x: i32, y: i32, w: u16, h: u16) -> bool {
    if state.popup_open
        || state.popup_closing
        || state.active_tab == Tab::TimeFrame
        || state.plugin_manager.is_some()
    {
        return false;
    }
    let top = top_bar_height(h as u32) + 16;
    let bottom = h as i32 - BOTTOM_BAR_HEIGHT - 34;
    x >= 0 && x < w as i32 && y >= top && y < bottom
}

/// TimeFrame cloud/gallery content region where a horizontal drag starts a
/// day swipe/flick (reference `timeLine` / `galleryView` interactive
/// ListViews). Filter boxes, gallery button and TimeScale keep their own
/// click/wheel handlers.
fn in_timeline_swipe_region(state: &UiState, x: i32, y: i32, w: u16, h: u16) -> bool {
    if state.active_tab != Tab::TimeFrame
        || !state.timeline_enabled
        || state.social_stub_notice
        || state.popup_open
        || state.plugin_manager.is_some()
        || state.timeline_dropdown.is_some()
    {
        return false;
    }
    if state.timeline_day_count() <= 1 {
        return false;
    }
    let top = top_bar_height(h as u32) + 50;
    let bottom = h as i32 - BOTTOM_BAR_HEIGHT;
    if x < 0 || x >= w as i32 || y < top || y >= bottom {
        return false;
    }
    let (local, social) = timeline_filter_rects(w as u32, h as u32);
    if local.contains(x, y) || social.contains(x, y) {
        return false;
    }
    if timeline_gallery_button_rect(w as u32, h as u32).contains(x, y) {
        return false;
    }
    if timeline_scale_rect(w as u32, h as u32).contains(x, y) {
        return false;
    }
    true
}

fn can_start_swipe(state: &UiState, x: i32, y: i32, w: u16, h: u16) -> bool {
    in_page_swipe_region(state, x, y, w, h) || in_timeline_swipe_region(state, x, y, w, h)
}

/// Pointer distance (px) of one timeline day: one third of the window for
/// the cloud columns (`TimeLineDelegate.width = timeLine.width / 3`), or the
/// current day block width for the gallery strip.
fn timeline_swipe_day_width(state: &UiState, w: u16, h: u16) -> f32 {
    match state.timeline_view {
        r11_ui::TimelineView::Cloud => (w as i32 / 3).max(120) as f32,
        r11_ui::TimelineView::Gallery => {
            let days = timeline_filtered_days(state);
            let idx = state.timeline_index.min(days.len().saturating_sub(1));
            let count = timeline_gallery_activities(state, idx).len();
            r11_ui::gallery_day_width(h as u32, count).max(120) as f32
        }
    }
}

/// Whether a point lies outside the content area (top bar, bottom tabs or
/// outside the window), where dragging an item starts a system XDND drag.
fn in_external_dnd_zone(x: i32, y: i32, w: u16, h: u16) -> bool {
    let top = top_bar_height(h as u32);
    y < top || y >= h as i32 - BOTTOM_BAR_HEIGHT || x < 0 || x >= w as i32
}

fn same_source(a: &ItemHit, b: &ItemHit) -> bool {
    a.source == b.source && a.index == b.index
}

fn open_plugin_manager(state: &mut UiState, data: &AppData) {
    let entries = crate::plugins::plugin_entries(&data.plugins, &data.config);
    state.open_plugin_manager(entries);
}

fn apply_plugin_manager_action(
    state: &mut UiState,
    data: &mut AppData,
    action: PluginManagerAction,
) {
    let dirs = r11_config::paths::plugin_dirs();
    let result = match &action {
        PluginManagerAction::ToggleEnabled { id, enabled } => {
            crate::plugins::set_plugin_enabled_at(&data.config_path, &dirs, id, *enabled)
        }
        PluginManagerAction::ToggleGrant { id, spec, granted } => {
            crate::plugins::set_plugin_grant_at(&data.config_path, &dirs, id, spec, *granted)
        }
    };
    if let Err(e) = result {
        if std::env::var_os("R11_DEBUG").is_some() {
            eprintln!("r11-launcher: plugin manager: {e}");
        }
    }
    let outcome = r11_config::Config::load_from(&data.config_path);
    data.config = outcome.config;
    let (plugins, errors) = r11_plugin::discover_with_builtins(&dirs, &data.config);
    data.plugins = plugins;
    data.plugin_errors = errors;
    let entries = crate::plugins::plugin_entries(&data.plugins, &data.config);
    if let Some(pm) = state.plugin_manager.as_mut() {
        pm.sync_entries(entries);
    }
}

fn handle_plugin_manager_click(
    state: &mut UiState,
    data: &mut AppData,
    x: i32,
    y: i32,
    w: u16,
    h: u16,
) -> bool {
    let rows = plugin_manager_rows(state, w as u32, h as u32);
    let (viewport, _, _, _) = plugin_manager_scroll_metrics(state, w as u32, h as u32);
    let mut action = None;
    let mut handled = false;
    for row in rows {
        if viewport.contains(x, y) && row.rect.contains(x, y) {
            handled = true;
            if let Some(pm) = state.plugin_manager.as_mut() {
                let same_plugin = pm.selected == row.plugin;
                let on_toggle = row.toggle.map(|t| t.contains(x, y)).unwrap_or(false);
                if let Some(cap) = row.cap {
                    pm.selected = row.plugin;
                    pm.selected_cap = Some(cap);
                    pm.expanded = true;
                    action = pm.activate_selected();
                } else if on_toggle {
                    if !same_plugin {
                        pm.selected = row.plugin;
                        pm.selected_cap = None;
                        pm.expanded = true;
                    }
                    action = pm.activate_selected();
                } else if same_plugin {
                    // Clicking the selected plugin header toggles its command
                    // list, closing it the same way it was opened.
                    pm.toggle_expanded();
                    pm.selected_cap = None;
                } else {
                    pm.selected = row.plugin;
                    pm.selected_cap = None;
                    pm.expanded = true;
                }
            }
            break;
        }
    }
    if !handled {
        let panel = plugin_manager_panel(w as u32, h as u32);
        if !panel.contains(x, y) {
            state.close_plugin_manager();
        }
    }
    if let Some(action) = action {
        apply_plugin_manager_action(state, data, action);
    }
    if state.plugin_manager.is_some() {
        plugin_manager_ensure_selected_visible(state, w as u32, h as u32);
    }
    true
}

fn lock_session_via_plugins(data: &AppData) -> Result<(), String> {
    if let Some(action) =
        crate::plugins::resolve_session_action(&data.plugins, &data.config, "lock")
    {
        match r11_dbus::call_desktop_action(
            &action.service,
            &action.path,
            &action.interface,
            &action.method,
        ) {
            Ok(()) => return Ok(()),
            Err(e) => {
                if std::env::var_os("R11_DEBUG").is_some() {
                    eprintln!("r11-launcher: DE lock plugin failed: {e}");
                }
            }
        }
    }
    r11_dbus::lock_session()
}

fn logout_session_via_plugins(data: &AppData) -> Result<(), String> {
    if let Some(action) =
        crate::plugins::resolve_session_action(&data.plugins, &data.config, "logout")
    {
        match r11_dbus::call_desktop_action(
            &action.service,
            &action.path,
            &action.interface,
            &action.method,
        ) {
            Ok(()) => return Ok(()),
            Err(e) => {
                if std::env::var_os("R11_DEBUG").is_some() {
                    eprintln!("r11-launcher: DE logout plugin failed: {e}");
                }
            }
        }
    }
    r11_dbus::logout_session()
}

pub fn run(
    mut data: AppData,
    ipc: IpcServer,
    tx: Sender<LauncherCommand>,
    rx: Receiver<LauncherCommand>,
    silent: bool,
    show_plugins: bool,
) -> Result<(), String> {
    let mut state = UiState::new(data.config.background_opacity as f32);
    state.apps = build_apps_with_stacks(
        &data.catalog,
        &data.config.stacks,
        &data.config.icon_positions,
        &data.data_dirs,
    );
    state.recent_apps = data.recent.items().to_vec();
    state.places = data.places.items.clone();
    state.documents = data.documents.items.clone();
    state.timeline_enabled = data.config.timeline.enabled;
    state.timeline_days = data.timeline_days.clone();
    state.user_name = r11_icons::user_name();
    if show_plugins {
        open_plugin_manager(&mut state, &data);
    }

    let mut x11 = X11Window::new().map_err(|e| e.to_string())?;
    match x11.grab_alt_f1() {
        Ok(info) if info.conflict => {
            eprintln!("r11-launcher: warning: Alt+F1 is already grabbed by another client");
        }
        Ok(_) => {}
        Err(e) => eprintln!("r11-launcher: warning: cannot grab Alt+F1: {e}"),
    }

    let (mut w, mut h) = x11.size();
    let plugin_background = crate::plugins::de_background_image(&data.plugins, &data.config);
    let mut assets = load_assets(&state, w, h, plugin_background.as_deref());
    let mut frame: Image = render_with_assets(&state, w as u32, h as u32, &assets);

    // StatusNotifierItem tray/panel icon; falls back to XEmbed when no
    // StatusNotifierWatcher registered the item (classic KDE4/XFCE trays).
    let icon = r11_icons::product_icon(&assets_dir())
        .or_else(|| {
            r11_icons::load_image_bytes(include_bytes!("../../../assets/rosa-icon.png")).ok()
        })
        .and_then(|img| r11_tray::IconPixmap::from_rgba(img.width, img.height, &img.pixels));
    let icon_for_xembed = icon.clone();
    let mut tray_registered = false;
    let _tray = match r11_tray::spawn(tx.clone(), "r11-launcher", "r11 Launcher", icon) {
        Ok(handle) => {
            tray_registered = handle.is_registered_with_watcher();
            Some(handle)
        }
        Err(e) => {
            if std::env::var_os("R11_DEBUG").is_some() {
                eprintln!("r11-launcher: tray unavailable: {e}");
            }
            None
        }
    };
    let _xembed = if tray_registered {
        None
    } else {
        match r11_tray::spawn_xembed(tx.clone(), icon_for_xembed) {
            Ok(handle) => Some(handle),
            Err(e) => {
                if std::env::var_os("R11_DEBUG").is_some() {
                    eprintln!("r11-launcher: XEmbed tray unavailable: {e}");
                }
                None
            }
        }
    };

    if !silent {
        state.start_show_animation();
        x11.show().map_err(|e| e.to_string())?;
        present(&x11, &mut state, &mut assets, &mut frame, &mut w, &mut h)?;
    }

    let mut last_tick = Instant::now();
    let mut hover_hit: Option<ItemHit> = None;
    let mut hover_started = Instant::now();
    let mut pending_press: Option<PressState> = None;
    let mut pressed_button: Option<HoverTarget> = None;
    let mut drag: Option<DragState> = None;
    let mut swipe: Option<SwipeState> = None;
    let mut video_player: Option<VideoPlayer> = None;
    let mut pointer = (0i32, 0i32);
    let mut timeline_active = false;

    // Timeline and Recent Documents previews are generated on a background
    // thread so the window stays interactive immediately; images are decoded
    // in-process and video/PDF thumbnails may be produced by preview-extra.
    let thumb_size = r11_layout::SizesCalculator::new(w as i32, h as i32).thumbnails_size();
    let (preview_tx, preview_rx) =
        std::sync::mpsc::channel::<(std::path::PathBuf, PreviewTarget, Image)>();
    let preview_cancel = Arc::new(AtomicBool::new(false));
    let initial_jobs = collect_preview_jobs(&state, &assets, thumb_size);
    if !initial_jobs.is_empty() {
        spawn_preview_jobs(
            initial_jobs,
            &data.plugins,
            &data.config,
            preview_tx.clone(),
            preview_cancel.clone(),
            thumb_size,
        );
    }

    loop {
        // IPC commands from D-Bus and the Unix socket.
        ipc.poll(&tx);
        let mut commands = Vec::new();
        while let Ok(cmd) = rx.try_recv() {
            commands.push(cmd);
        }
        for cmd in commands {
            match cmd {
                LauncherCommand::Toggle => toggle_window(
                    &mut x11,
                    &mut state,
                    &mut assets,
                    &mut frame,
                    &mut w,
                    &mut h,
                )?,
                LauncherCommand::Show => show_window(
                    &mut x11,
                    &mut state,
                    &mut assets,
                    &mut frame,
                    &mut w,
                    &mut h,
                )?,
                LauncherCommand::Hide => {
                    if x11.is_visible() {
                        x11.hide().map_err(|e| e.to_string())?;
                        reset_after_hide(&mut state);
                    }
                    state.hover = None;
                    state.hover_item = None;
                    state.hide_tooltip();
                }
                LauncherCommand::ShowPlugins => {
                    open_plugin_manager(&mut state, &data);
                    if x11.is_visible() {
                        present(&x11, &mut state, &mut assets, &mut frame, &mut w, &mut h)?;
                    } else {
                        show_window(
                            &mut x11,
                            &mut state,
                            &mut assets,
                            &mut frame,
                            &mut w,
                            &mut h,
                        )?;
                    }
                }
                LauncherCommand::Lock => {
                    if let Err(e) = lock_session_via_plugins(&data) {
                        if std::env::var_os("R11_DEBUG").is_some() {
                            eprintln!("r11-launcher: lock failed: {e}");
                        }
                    }
                }
                LauncherCommand::Logout => {
                    if let Err(e) = logout_session_via_plugins(&data) {
                        if std::env::var_os("R11_DEBUG").is_some() {
                            eprintln!("r11-launcher: shutdown failed: {e}");
                        }
                    }
                }
                LauncherCommand::Quit => {
                    preview_cancel.store(true, Ordering::Relaxed);
                    return Ok(());
                }
            }
        }

        let events = x11.poll_events().map_err(|e| e.to_string())?;
        let mut needs_redraw = false;
        for ev in events {
            match ev {
                PlatformEvent::Hotkey => toggle_window(
                    &mut x11,
                    &mut state,
                    &mut assets,
                    &mut frame,
                    &mut w,
                    &mut h,
                )?,
                PlatformEvent::Expose => {
                    present(&x11, &mut state, &mut assets, &mut frame, &mut w, &mut h)?
                }
                PlatformEvent::PasteText(text) => {
                    let single_line: String = text
                        .chars()
                        .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
                        .collect();
                    if state.popup_open && state.popup_title_edit.is_some() {
                        if state.popup_title_insert(&single_line) {
                            present(&x11, &mut state, &mut assets, &mut frame, &mut w, &mut h)?;
                        }
                    } else if state.plugin_manager.is_none()
                        && state.active_tab != Tab::TimeFrame
                        && state.search_insert(&single_line)
                    {
                        after_search_edit(&mut state, &data);
                        present(&x11, &mut state, &mut assets, &mut frame, &mut w, &mut h)?;
                    }
                }
                PlatformEvent::CloseRequested => {
                    if x11.is_visible() {
                        x11.hide().map_err(|e| e.to_string())?;
                        reset_after_hide(&mut state);
                    }
                }
                PlatformEvent::FocusOut => {
                    if x11.is_visible() && state.should_hide_on_focus_out() {
                        x11.hide().map_err(|e| e.to_string())?;
                        reset_after_hide(&mut state);
                    }
                }
                PlatformEvent::Configure { width, height } => {
                    w = width;
                    h = height;
                    present(&x11, &mut state, &mut assets, &mut frame, &mut w, &mut h)?;
                }
                PlatformEvent::KeyPress {
                    keycode,
                    state: key_state,
                } => {
                    let Some(keysym) = x11.keysym_for_keycode(keycode, key_state) else {
                        continue;
                    };
                    if keysym == XK_ESCAPE && x11.xdnd_active() {
                        // Escape cancels an outgoing XDND drag and restores
                        // the launcher window.
                        let _ = x11.xdnd_cancel();
                        drag = None;
                        pending_press = None;
                        if !x11.is_visible() {
                            x11.show().map_err(|e| e.to_string())?;
                        }
                        state.refresh_pending = true;
                        present(&x11, &mut state, &mut assets, &mut frame, &mut w, &mut h)?;
                        continue;
                    }
                    if keysym == XK_F2 {
                        if state.plugin_manager.is_some() {
                            state.close_plugin_manager();
                        } else {
                            open_plugin_manager(&mut state, &data);
                        }
                        present(&x11, &mut state, &mut assets, &mut frame, &mut w, &mut h)?;
                        continue;
                    }
                    if state.plugin_manager.is_some() {
                        let mut changed = false;
                        match keysym {
                            XK_ESCAPE => {
                                state.close_plugin_manager();
                                changed = true;
                            }
                            XK_UP => {
                                if let Some(pm) = state.plugin_manager.as_mut() {
                                    pm.move_selection(true);
                                }
                                plugin_manager_ensure_selected_visible(
                                    &mut state, w as u32, h as u32,
                                );
                                changed = true;
                            }
                            XK_DOWN => {
                                if let Some(pm) = state.plugin_manager.as_mut() {
                                    pm.move_selection(false);
                                }
                                plugin_manager_ensure_selected_visible(
                                    &mut state, w as u32, h as u32,
                                );
                                changed = true;
                            }
                            XK_PAGE_UP | XK_PAGE_DOWN => {
                                let delta = if keysym == XK_PAGE_UP { -180 } else { 180 };
                                plugin_manager_scroll_by(&mut state, delta, w as u32, h as u32);
                                changed = true;
                            }
                            XK_LEFT => {
                                if let Some(pm) = state.plugin_manager.as_mut() {
                                    pm.set_expanded(false);
                                }
                                plugin_manager_ensure_selected_visible(
                                    &mut state, w as u32, h as u32,
                                );
                                changed = true;
                            }
                            XK_RIGHT => {
                                if let Some(pm) = state.plugin_manager.as_mut() {
                                    pm.set_expanded(true);
                                }
                                plugin_manager_ensure_selected_visible(
                                    &mut state, w as u32, h as u32,
                                );
                                changed = true;
                            }
                            XK_SPACE | XK_RETURN => {
                                let action = state
                                    .plugin_manager
                                    .as_mut()
                                    .and_then(|pm| pm.activate_selected());
                                if let Some(action) = action {
                                    apply_plugin_manager_action(&mut state, &mut data, action);
                                }
                                changed = true;
                            }
                            _ => {}
                        }
                        if changed {
                            present(&x11, &mut state, &mut assets, &mut frame, &mut w, &mut h)?;
                        }
                        continue;
                    }
                    if state.popup_open && state.popup_title_edit.is_some() {
                        let mut changed = false;
                        let shift = shift_held(key_state);
                        let ctrl = ctrl_held(key_state);
                        let latin_key = |sym: u32| -> bool {
                            x11.keycode_for(sym) == Some(keycode)
                                || keysym_char(keysym).map(|c| c.to_ascii_lowercase() as u32)
                                    == Some(sym)
                        };
                        if keysym == XK_ESCAPE {
                            state.popup_title_edit = None;
                            state.popup_title_cursor = 0;
                            state.popup_title_sel_anchor = None;
                            changed = true;
                        } else if keysym == XK_RETURN {
                            commit_popup_rename(&mut state, &mut data);
                            state.close_popup();
                            changed = true;
                        } else if ctrl && latin_key(0x61) {
                            // Ctrl+A
                            state.popup_title_select_all();
                            changed = true;
                        } else if ctrl && latin_key(0x63) {
                            // Ctrl+C
                            if let Some(text) = state.popup_title_selected_text() {
                                let _ = x11.set_clipboard(&text);
                            }
                            changed = true;
                        } else if ctrl && latin_key(0x78) {
                            // Ctrl+X
                            if let Some(text) = state.popup_title_selected_text() {
                                let _ = x11.set_clipboard(&text);
                                state.popup_title_delete_selection();
                            }
                            changed = true;
                        } else if ctrl && latin_key(0x76) {
                            // Ctrl+V
                            let _ = x11.request_clipboard();
                            changed = true;
                        } else if keysym == XK_BACKSPACE {
                            if state.popup_title_backspace() {
                                changed = true;
                            }
                        } else if keysym == XK_DELETE {
                            if state.popup_title_delete_forward() {
                                changed = true;
                            }
                        } else if keysym == XK_LEFT {
                            state.popup_title_move_cursor(-1, shift);
                            changed = true;
                        } else if keysym == XK_RIGHT {
                            state.popup_title_move_cursor(1, shift);
                            changed = true;
                        } else if keysym == XK_HOME {
                            state.popup_title_set_cursor(0, shift);
                            changed = true;
                        } else if keysym == XK_END {
                            let count = state.popup_title_char_count();
                            state.popup_title_set_cursor(count, shift);
                            changed = true;
                        } else if let Some(ch) = keysym_char(keysym) {
                            if !alt_held(key_state)
                                && !ctrl
                                && !ch.is_control()
                                && state.popup_title_insert(&ch.to_string())
                            {
                                changed = true;
                            }
                        }
                        if changed {
                            present(&x11, &mut state, &mut assets, &mut frame, &mut w, &mut h)?;
                        }
                        continue;
                    }
                    state.hide_tooltip();
                    let mut changed = false;
                    let mut hide = false;
                    let wi = w as u32;
                    let hi = h as u32;
                    let ctrl = ctrl_held(key_state);
                    let latin_key = |sym: u32| -> bool {
                        x11.keycode_for(sym) == Some(keycode)
                            || keysym_char(keysym).map(|c| c.to_ascii_lowercase() as u32)
                                == Some(sym)
                    };
                    if ctrl && state.active_tab != Tab::TimeFrame {
                        if latin_key(0x61) {
                            // Ctrl+A
                            state.search_select_all();
                            changed = true;
                        } else if latin_key(0x63) {
                            // Ctrl+C
                            if let Some(text) = state.search_selected_text() {
                                let _ = x11.set_clipboard(&text);
                            }
                            changed = true;
                        } else if latin_key(0x78) {
                            // Ctrl+X
                            if let Some(text) = state.search_selected_text() {
                                let _ = x11.set_clipboard(&text);
                                if state.search_delete_selection() {
                                    after_search_edit(&mut state, &data);
                                }
                            }
                            changed = true;
                        } else if latin_key(0x76) {
                            // Ctrl+V
                            let _ = x11.request_clipboard();
                            changed = true;
                        }
                        if changed {
                            present(&x11, &mut state, &mut assets, &mut frame, &mut w, &mut h)?;
                        }
                        continue;
                    }
                    if keysym == XK_ESCAPE {
                        if state.handle_escape() && x11.is_visible() {
                            x11.hide().map_err(|e| e.to_string())?;
                            reset_after_hide(&mut state);
                        } else {
                            changed = true;
                        }
                    } else if keysym == XK_SPACE {
                        if state.search_query.is_empty() {
                            state.cycle_tab_animated(true);
                        } else if state.active_tab != Tab::TimeFrame {
                            state.search_insert(" ");
                            after_search_edit(&mut state, &data);
                        }
                        changed = true;
                    } else if keysym == XK_LEFT {
                        if state.active_tab == Tab::TimeFrame {
                            let count = state.timeline_day_count();
                            if state.timeline_index + 1 < count
                                && state.animate_timeline_to(state.timeline_index + 1, count)
                            {
                                state.selected_item = 0;
                            }
                            changed = true;
                        } else if move_selection(&mut state, wi, hi, NavDirection::Left) {
                            changed = true;
                        }
                    } else if keysym == XK_RIGHT {
                        if state.active_tab == Tab::TimeFrame {
                            let count = state.timeline_day_count();
                            if state.timeline_index > 0
                                && state.animate_timeline_to(state.timeline_index - 1, count)
                            {
                                state.selected_item = 0;
                            }
                            changed = true;
                        } else if move_selection(&mut state, wi, hi, NavDirection::Right) {
                            changed = true;
                        }
                    } else if keysym == XK_UP {
                        if move_selection(&mut state, wi, hi, NavDirection::Up) {
                            changed = true;
                        }
                    } else if keysym == XK_DOWN {
                        if move_selection(&mut state, wi, hi, NavDirection::Down) {
                            changed = true;
                        }
                    } else if keysym == XK_HOME {
                        if state.active_tab != Tab::TimeFrame && !state.search_query.is_empty() {
                            let count = state.search_char_count() as i32;
                            state.search_move_cursor(-count, shift_held(key_state));
                            changed = true;
                        } else if state.active_tab == Tab::TimeFrame {
                            let count = state.timeline_day_count();
                            if state.timeline_index != 0 && state.animate_timeline_to(0, count) {
                                state.selected_item = 0;
                                changed = true;
                            }
                        } else if jump_grid_edge(&mut state, w, h, true) {
                            changed = true;
                        }
                    } else if keysym == XK_END {
                        if state.active_tab != Tab::TimeFrame && !state.search_query.is_empty() {
                            let count = state.search_char_count() as i32;
                            state.search_move_cursor(count, shift_held(key_state));
                            changed = true;
                        } else if state.active_tab == Tab::TimeFrame {
                            let count = state.timeline_day_count();
                            let last = count.saturating_sub(1);
                            if state.timeline_index != last
                                && state.animate_timeline_to(last, count)
                            {
                                state.selected_item = 0;
                                changed = true;
                            }
                        } else if jump_grid_edge(&mut state, w, h, false) {
                            changed = true;
                        }
                    } else if keysym == XK_DELETE {
                        if state.active_tab != Tab::TimeFrame && state.search_delete_forward() {
                            after_search_edit(&mut state, &data);
                            changed = true;
                        }
                    } else if keysym == XK_PAGE_UP {
                        if change_page(&mut state, wi, hi, -1) {
                            state.selected_item = 0;
                            changed = true;
                        }
                    } else if keysym == XK_PAGE_DOWN {
                        if change_page(&mut state, wi, hi, 1) {
                            state.selected_item = 0;
                            changed = true;
                        }
                    } else if keysym == XK_RETURN {
                        if let Some(hit) = selected_hit(&state, wi, hi) {
                            hide = activate_item(&mut state, &mut data, hit.source, hit.index);
                            changed = true;
                        }
                    } else if keysym == XK_BACKSPACE {
                        if state.active_tab != Tab::TimeFrame
                            && !state.search_query.is_empty()
                            && state.search_backspace()
                        {
                            after_search_edit(&mut state, &data);
                            changed = true;
                        }
                    } else if let Some(ch) = keysym_char(keysym) {
                        if !alt_held(key_state)
                            && !ch.is_control()
                            && state.active_tab != Tab::TimeFrame
                        {
                            state.search_insert(&ch.to_string());
                            after_search_edit(&mut state, &data);
                            changed = true;
                        }
                    }
                    if hide && x11.is_visible() {
                        x11.hide().map_err(|e| e.to_string())?;
                        reset_after_hide(&mut state);
                    }
                    if changed {
                        present(&x11, &mut state, &mut assets, &mut frame, &mut w, &mut h)?;
                    }
                }
                PlatformEvent::Motion { x, y } => {
                    if state.plugin_manager.is_some() {
                        continue;
                    }
                    let xi = x as i32;
                    let yi = y as i32;
                    pointer = (xi, yi);
                    let now = Instant::now();
                    if let Some(mut sw) = swipe.take() {
                        let dx = xi - sw.start_x;
                        let dy = yi - sw.start_y;
                        if sw.dragging {
                            update_swipe_velocity(&mut sw, xi, now);
                            if state.active_tab == Tab::TimeFrame {
                                let count = state.timeline_day_count();
                                let day_width = timeline_swipe_day_width(&state, w, h);
                                if state.drag_timeline_scroll(dx as f32, day_width, count) {
                                    present(
                                        &x11,
                                        &mut state,
                                        &mut assets,
                                        &mut frame,
                                        &mut w,
                                        &mut h,
                                    )?;
                                }
                            } else {
                                let count = page_count(&state, w as u32, h as u32);
                                if state.drag_page_scroll(dx as f32, w as f32, count) {
                                    present(
                                        &x11,
                                        &mut state,
                                        &mut assets,
                                        &mut frame,
                                        &mut w,
                                        &mut h,
                                    )?;
                                }
                            }
                            swipe = Some(sw);
                            continue;
                        }
                        let held = now.duration_since(sw.started_at) >= Duration::from_millis(200);
                        let count = page_count(&state, w as u32, h as u32);
                        let horizontal = dx.abs() > 8 && dx.abs() >= dy.abs();
                        if held && pending_press.is_some() && (dx.abs() > 8 || dy.abs() > 8) {
                            // Reference `mousePressTimer` is 200ms: holding an
                            // item then dragging starts internal reorder/stack
                            // or system XDND instead of switching pages.
                            if let Some(press) = pending_press.take() {
                                let mut ds = DragState::new(press.hit);
                                ds.active = true;
                                drag = Some(ds);
                                state.hide_tooltip();
                                state.hover = None;
                                state.hover_item = None;
                                hover_hit = None;
                            }
                        } else if horizontal
                            && state.active_tab == Tab::TimeFrame
                            && !state
                                .timeline_scroll
                                .map(|scroll| scroll.dragging)
                                .unwrap_or(false)
                        {
                            update_swipe_velocity(&mut sw, xi, now);
                            if state.begin_timeline_scroll() {
                                pending_press = None;
                                state.drag_highlight = None;
                                state.hide_tooltip();
                                state.hover = None;
                                state.hover_item = None;
                                hover_hit = None;
                                state.pressed = None;
                                pressed_button = None;
                                sw.dragging = true;
                                let count = state.timeline_day_count();
                                let day_width = timeline_swipe_day_width(&state, w, h);
                                if state.drag_timeline_scroll(dx as f32, day_width, count) {
                                    present(
                                        &x11,
                                        &mut state,
                                        &mut assets,
                                        &mut frame,
                                        &mut w,
                                        &mut h,
                                    )?;
                                }
                                swipe = Some(sw);
                                continue;
                            }
                            swipe = Some(sw);
                        } else if count > 1 && horizontal && state.page_scroll.is_none() {
                            update_swipe_velocity(&mut sw, xi, now);
                            if state.begin_page_scroll(count) {
                                pending_press = None;
                                state.drag_highlight = None;
                                state.hide_tooltip();
                                state.hover = None;
                                state.hover_item = None;
                                hover_hit = None;
                                state.pressed = None;
                                pressed_button = None;
                                sw.dragging = true;
                                if state.drag_page_scroll(dx as f32, w as f32, count) {
                                    present(
                                        &x11,
                                        &mut state,
                                        &mut assets,
                                        &mut frame,
                                        &mut w,
                                        &mut h,
                                    )?;
                                }
                                swipe = Some(sw);
                                continue;
                            }
                        } else {
                            update_swipe_velocity(&mut sw, xi, now);
                            swipe = Some(sw);
                        }
                    }
                    if drag.is_none() && swipe.is_none() {
                        if let Some(press) = &pending_press {
                            if (xi - press.x).abs() > 8 || (yi - press.y).abs() > 8 {
                                let mut ds = DragState::new(press.hit.clone());
                                ds.active = true;
                                drag = Some(ds);
                                state.hide_tooltip();
                                state.hover = None;
                                state.hover_item = None;
                                hover_hit = None;
                            }
                        }
                    }
                    if let Some(mut drag_state) = drag.take() {
                        if drag_state.xdnd {
                            let _ = x11.xdnd_update();
                            drag = Some(drag_state);
                            continue;
                        }
                        if !drag_state.active {
                            if let Some(press) = &pending_press {
                                if (xi - press.x).abs() > 8 || (yi - press.y).abs() > 8 {
                                    drag_state.active = true;
                                    state.hide_tooltip();
                                    hover_hit = None;
                                }
                            }
                        }
                        if drag_state.active {
                            begin_drag_visual_if_needed(&mut state, &drag_state, xi, yi, w, h);
                            if state.drag_visual.is_some() {
                                state.follow_drag_visual(xi, yi);
                            }
                            let external_only = matches!(
                                drag_state.source.source,
                                ItemSource::Places
                                    | ItemSource::Documents
                                    | ItemSource::Search(_)
                                    | ItemSource::Timeline { .. }
                            );
                            let allow_xdnd =
                                !matches!(drag_state.source.source, ItemSource::StackItem { .. });
                            let zone = external_only || in_external_dnd_zone(xi, yi, w, h);
                            if allow_xdnd && zone {
                                let url = if matches!(
                                    drag_state.source.source,
                                    ItemSource::Applications | ItemSource::RecentApps
                                ) {
                                    state.drag_visual.as_ref().and_then(|v| v.item.file_url())
                                } else {
                                    item_drag_url(
                                        &state,
                                        &data,
                                        &drag_state.source.source,
                                        drag_state.source.index,
                                    )
                                };
                                if let Some(url) = url {
                                    let pixmap = state
                                        .drag_visual
                                        .as_ref()
                                        .map(|visual| xdnd_drag_pixmap(&assets, &visual.item));
                                    if x11.xdnd_begin(&url, pixmap.as_ref()).is_ok() {
                                        restore_drag_before_xdnd(
                                            &mut state,
                                            &mut data,
                                            &mut drag_state,
                                        );
                                        drag_state.xdnd = true;
                                        drag_state.target = None;
                                        state.drag_highlight = None;
                                        state.hover = None;
                                        state.hover_item = None;
                                        state.hide_tooltip();
                                        let _ = x11.hide();
                                    }
                                }
                            }
                            if !drag_state.xdnd {
                                let mut live_changed = false;
                                match drag_state.source.source {
                                    ItemSource::Applications => {
                                        live_changed = handle_apps_drag_motion(
                                            &mut state,
                                            &mut drag_state,
                                            xi,
                                            yi,
                                            now,
                                            w,
                                            h,
                                        );
                                    }
                                    ItemSource::RecentApps => {
                                        live_changed = handle_recent_drag_motion(
                                            &mut state,
                                            &mut data,
                                            &mut drag_state,
                                            xi,
                                            yi,
                                            w,
                                            h,
                                        );
                                    }
                                    ItemSource::StackItem { .. } => {
                                        live_changed = handle_stack_drag_motion(
                                            &mut state,
                                            &mut data,
                                            &mut drag_state,
                                            xi,
                                            yi,
                                            w,
                                            h,
                                        );
                                    }
                                    _ => {}
                                }
                                let _ = live_changed;
                                state.drag_highlight = None;
                                drag = Some(drag_state);
                                // Coalesce all queued Motion events into one
                                // frame presented after the event batch so the
                                // dragged icon never falls behind the pointer.
                                needs_redraw = true;
                            } else {
                                drag = Some(drag_state);
                            }
                        } else {
                            drag = Some(drag_state);
                        }
                        continue;
                    }
                    let hit = hit_test(&state, w as u32, h as u32, xi, yi);
                    let mut new_hover = None;
                    match &hit {
                        HitTarget::Lock => new_hover = Some(HoverTarget::Lock),
                        HitTarget::Shutdown => new_hover = Some(HoverTarget::Shutdown),
                        HitTarget::RecentPin(i) => new_hover = Some(HoverTarget::Pin(*i)),
                        HitTarget::SocialAuth(i) => new_hover = Some(HoverTarget::SocialAuth(*i)),
                        _ => {}
                    }
                    if state.active_tab == Tab::Welcome
                        && !state.popup_open
                        && documents_clear_rect(&assets, &state, w as u32, h as u32)
                            .map(|r| r.contains(xi, yi))
                            .unwrap_or(false)
                    {
                        new_hover = Some(HoverTarget::Clear);
                    }
                    let mut new_hover_item = None;
                    if let HitTarget::RecentPin(i) = &hit {
                        new_hover_item = Some((ItemSource::RecentApps, *i));
                    }
                    match hit {
                        HitTarget::Item(item) => {
                            let same = hover_hit
                                .as_ref()
                                .map(|h| h.source == item.source && h.index == item.index)
                                .unwrap_or(false);
                            if !same {
                                hover_hit = Some(item.clone());
                                hover_started = Instant::now();
                                state.hide_tooltip();
                            }
                            new_hover_item = Some((item.source.clone(), item.index));
                        }
                        _ => {
                            if hover_hit.take().is_some() {
                                state.hide_tooltip();
                            }
                        }
                    }
                    let mut need_present = false;
                    if state.hover != new_hover {
                        state.hover_prev = state.hover;
                        state.hover = new_hover;
                        state.hover_blend = 0.0;
                        need_present = true;
                        if let Some(p) = pressed_button {
                            state.pressed = if new_hover == Some(p) { Some(p) } else { None };
                        }
                    }
                    if state.hover_item != new_hover_item {
                        state.hover_item = new_hover_item;
                        need_present = true;
                    }
                    if need_present {
                        present(&x11, &mut state, &mut assets, &mut frame, &mut w, &mut h)?;
                    }
                }
                PlatformEvent::ButtonRelease { button, x, y } => {
                    if button != 1 || state.plugin_manager.is_some() {
                        continue;
                    }
                    if let Some(mut sw) = swipe.take() {
                        if sw.dragging {
                            update_swipe_velocity(&mut sw, x as i32, Instant::now());
                            if state.active_tab == Tab::TimeFrame {
                                let count = state.timeline_day_count();
                                let day_width = timeline_swipe_day_width(&state, w, h);
                                state.release_timeline_scroll(sw.velocity, day_width, count);
                            } else {
                                let origin = state.page;
                                let count = page_count(&state, w as u32, h as u32);
                                if let Some(target) =
                                    state.release_page_scroll(sw.velocity, w as f32, count)
                                {
                                    if target != origin {
                                        state.selected_item = 0;
                                    }
                                }
                            }
                            pending_press = None;
                            state.drag_highlight = None;
                            state.hide_tooltip();
                            state.hover = None;
                            state.hover_item = None;
                            hover_hit = None;
                            present(&x11, &mut state, &mut assets, &mut frame, &mut w, &mut h)?;
                            continue;
                        } else {
                            let moved = (x as i32 - sw.start_x).abs() > 8
                                || (y as i32 - sw.start_y).abs() > 8;
                            let held = Instant::now().duration_since(sw.started_at)
                                >= Duration::from_millis(200);
                            if moved || held {
                                pending_press = None;
                            }
                        }
                    }
                    let mut release_changed = false;
                    if let Some(pressed) = pressed_button.take() {
                        state.pressed = None;
                        release_changed = true;
                        if state.hover == Some(pressed) {
                            match pressed {
                                HoverTarget::Lock => {
                                    if let Err(e) = lock_session_via_plugins(&data) {
                                        if std::env::var_os("R11_DEBUG").is_some() {
                                            eprintln!("r11-launcher: lock failed: {e}");
                                        }
                                    }
                                }
                                HoverTarget::Shutdown => {
                                    if let Err(e) = logout_session_via_plugins(&data) {
                                        if std::env::var_os("R11_DEBUG").is_some() {
                                            eprintln!("r11-launcher: shutdown failed: {e}");
                                        }
                                    }
                                }
                                HoverTarget::Clear => {
                                    state.start_clear_animation();
                                }
                                HoverTarget::Pin(index) => {
                                    if data.recent.item_pinned_toggle(index).is_some() {
                                        let _ =
                                            data.recent.save(&mut data.config, &data.config_path);
                                        state.recent_apps = data.recent.items().to_vec();
                                    }
                                }
                                HoverTarget::SocialAuth(index) => {
                                    state.toggle_social_network(index);
                                }
                            }
                        }
                    }
                    let press = pending_press.take();
                    let mut activate_press = press;
                    let xi = x as i32;
                    let yi = y as i32;
                    if let Some(mut drag_state) = drag.take() {
                        state.drag_highlight = None;
                        if drag_state.xdnd {
                            activate_press = None;
                            let dropped = x11.xdnd_finish().unwrap_or(false);
                            if !dropped {
                                if !x11.is_visible() {
                                    x11.show().map_err(|e| e.to_string())?;
                                }
                                state.refresh_pending = true;
                                present(&x11, &mut state, &mut assets, &mut frame, &mut w, &mut h)?;
                            } else {
                                reset_after_hide(&mut state);
                            }
                        } else if drag_state.active {
                            activate_press = None;
                            match drag_state.source.source {
                                ItemSource::Applications => {
                                    finish_apps_drag(&mut state, &mut data, &mut drag_state, w, h);
                                }
                                ItemSource::RecentApps => {
                                    finish_recent_drag(
                                        &mut state,
                                        &mut data,
                                        &mut drag_state,
                                        w,
                                        h,
                                    );
                                }
                                ItemSource::StackItem { .. } => {
                                    finish_stack_drag(
                                        &mut state,
                                        &mut data,
                                        &mut drag_state,
                                        xi,
                                        yi,
                                        w,
                                        h,
                                    );
                                }
                                _ => state.cancel_drag_visual(),
                            }
                            state.hide_tooltip();
                            state.hover = None;
                            state.hover_item = None;
                            hover_hit = None;
                            present(&x11, &mut state, &mut assets, &mut frame, &mut w, &mut h)?;
                        }
                    }
                    if let Some(press) = activate_press {
                        let hit = hit_test(&state, w as u32, h as u32, xi, yi);
                        if let HitTarget::Item(item) = hit {
                            if same_source(&item, &press.hit) {
                                let hide = if press.klook {
                                    activate_timeline_klook(&state, &data, &item.source);
                                    false
                                } else {
                                    let source = item.source.clone();
                                    let inline = if matches!(source, ItemSource::Timeline { .. }) {
                                        activate_timeline_video(
                                            &mut state,
                                            &mut assets,
                                            &mut video_player,
                                            &source,
                                        )
                                    } else {
                                        false
                                    };
                                    if inline {
                                        false
                                    } else {
                                        activate_item(&mut state, &mut data, source, item.index)
                                    }
                                };
                                if hide && x11.is_visible() {
                                    x11.hide().map_err(|e| e.to_string())?;
                                    reset_after_hide(&mut state);
                                }
                                present(&x11, &mut state, &mut assets, &mut frame, &mut w, &mut h)?;
                            }
                        }
                    }
                    if release_changed {
                        present(&x11, &mut state, &mut assets, &mut frame, &mut w, &mut h)?;
                    }
                }
                PlatformEvent::ButtonPress {
                    button,
                    x,
                    y,
                    state: btn_state,
                } => {
                    pointer = (x as i32, y as i32);
                    if state.plugin_manager.is_some() {
                        if let Some(dir) = wheel_direction(button) {
                            let delta = if matches!(dir, WheelDirection::Up | WheelDirection::Left)
                            {
                                -44
                            } else {
                                44
                            };
                            if plugin_manager_scroll_by(&mut state, delta, w as u32, h as u32) {
                                present(&x11, &mut state, &mut assets, &mut frame, &mut w, &mut h)?;
                            }
                        } else if button == 1 {
                            let changed = handle_plugin_manager_click(
                                &mut state, &mut data, x as i32, y as i32, w, h,
                            );
                            if changed {
                                present(&x11, &mut state, &mut assets, &mut frame, &mut w, &mut h)?;
                            }
                        }
                        continue;
                    }
                    state.hide_tooltip();
                    hover_hit = None;
                    state.pressed = None;
                    pressed_button = None;
                    if button == 1 {
                        pending_press = None;
                        swipe = None;
                    }
                    let mut changed = false;
                    if let Some(dir) = wheel_direction(button) {
                        if state.popup_open {
                            // Reference wheel handler ignores scrolling while
                            // the stack popup is open.
                        } else if state.timeline_dropdown.is_some() {
                            state.set_timeline_dropdown(None);
                            changed = true;
                        } else if (y as i32) >= h as i32 - BOTTOM_BAR_HEIGHT {
                            let idx = state.active_tab.index();
                            if matches!(dir, WheelDirection::Up | WheelDirection::Left) {
                                if idx > 1 && state.set_tab_animated(idx - 1) {
                                    changed = true;
                                }
                            } else if idx < 3 && state.set_tab_animated(idx + 1) {
                                changed = true;
                            }
                        } else if state.active_tab == Tab::TimeFrame {
                            let down = matches!(dir, WheelDirection::Down | WheelDirection::Right);
                            let (wx, wy) = (x as i32, y as i32);
                            if timeline_scale_rect(w as u32, h as u32).contains(wx, wy) {
                                if timeline_step_month(&mut state, if down { 1 } else { -1 }) {
                                    state.selected_item = 0;
                                    changed = true;
                                }
                            } else {
                                let count = state.timeline_day_count();
                                let target = if down {
                                    (state.timeline_index + 1).min(count.saturating_sub(1))
                                } else {
                                    state.timeline_index.saturating_sub(1)
                                };
                                if target != state.timeline_index
                                    && state.animate_timeline_to(target, count)
                                {
                                    state.selected_item = 0;
                                    changed = true;
                                }
                            }
                        } else if !state
                            .page_scroll
                            .map(|scroll| scroll.dragging)
                            .unwrap_or(false)
                        {
                            let delta = if matches!(dir, WheelDirection::Up | WheelDirection::Left)
                            {
                                -1
                            } else {
                                1
                            };
                            if change_page(&mut state, w as u32, h as u32, delta) {
                                state.selected_item = 0;
                                changed = true;
                            }
                        }
                    } else if button == 1 {
                        let xi = x as i32;
                        let yi = y as i32;
                        let mut special = false;
                        if state.popup_open {
                            if let Some(title_rect) =
                                stack_popup_title_rect(&state, w as u32, h as u32)
                            {
                                if title_rect.contains(xi, yi) {
                                    if state.popup_title_edit.is_none() {
                                        state.begin_popup_title_edit();
                                    }
                                    let pos = popup_title_cursor_from_x(
                                        &assets, &state, w as u32, h as u32, xi,
                                    );
                                    state.popup_title_set_cursor(pos, shift_held(btn_state));
                                    changed = true;
                                    special = true;
                                } else if state.popup_title_edit.is_some()
                                    && commit_popup_rename(&mut state, &mut data)
                                {
                                    changed = true;
                                }
                            }
                        }
                        if !special
                            && state.active_tab == Tab::TimeFrame
                            && state.timeline_dropdown.is_some()
                        {
                            handle_timeline_dropdown_click(&mut state, xi, yi, w, h);
                            changed = true;
                            special = true;
                        }
                        if !special
                            && state.active_tab == Tab::TimeFrame
                            && state.timeline_dropdown.is_none()
                            && !state.popup_open
                            && !state.social_stub_notice
                        {
                            if !state.timeline_enabled
                                && timeline_enable_button_rect(w as u32, h as u32).contains(xi, yi)
                            {
                                enable_timeline(
                                    &mut state,
                                    &mut data,
                                    &mut assets,
                                    &preview_tx,
                                    &preview_cancel,
                                    w,
                                    h,
                                );
                                changed = true;
                                special = true;
                            } else if let Some((year, month)) =
                                timeline_month_at(&state, w as u32, h as u32, xi, yi)
                            {
                                if timeline_select_month(&mut state, year, month) {
                                    changed = true;
                                }
                                special = true;
                            }
                        }
                        if special {
                            if changed {
                                present(&x11, &mut state, &mut assets, &mut frame, &mut w, &mut h)?;
                            }
                            continue;
                        }
                        // Clear button in the Recent Documents group header.
                        if state.active_tab == Tab::Welcome
                            && !state.popup_open
                            && documents_clear_rect(&assets, &state, w as u32, h as u32)
                                .map(|r| r.contains(x as i32, y as i32))
                                .unwrap_or(false)
                        {
                            state.hover = Some(HoverTarget::Clear);
                            state.pressed = Some(HoverTarget::Clear);
                            pressed_button = Some(HoverTarget::Clear);
                            changed = true;
                        } else {
                            match hit_test(&state, w as u32, h as u32, x as i32, y as i32) {
                                HitTarget::RecentPin(index) => {
                                    state.hover = Some(HoverTarget::Pin(index));
                                    state.pressed = Some(HoverTarget::Pin(index));
                                    pressed_button = Some(HoverTarget::Pin(index));
                                    changed = true;
                                }
                                HitTarget::TimelineFilter => {
                                    let next = if state.timeline_dropdown
                                        == Some(TimelineDropdown::Local)
                                    {
                                        None
                                    } else {
                                        Some(TimelineDropdown::Local)
                                    };
                                    state.set_timeline_dropdown(next);
                                    changed = true;
                                }
                                HitTarget::TimelineSocial => {
                                    let next = if state.timeline_dropdown
                                        == Some(TimelineDropdown::Social)
                                    {
                                        None
                                    } else {
                                        Some(TimelineDropdown::Social)
                                    };
                                    state.set_timeline_dropdown(next);
                                    changed = true;
                                }
                                HitTarget::TimelineGallery => {
                                    state.toggle_timeline_view();
                                    changed = true;
                                }
                                HitTarget::SocialAuth(index) => {
                                    state.hover = Some(HoverTarget::SocialAuth(index));
                                    state.pressed = Some(HoverTarget::SocialAuth(index));
                                    pressed_button = Some(HoverTarget::SocialAuth(index));
                                    changed = true;
                                }
                                HitTarget::Tab(i) => {
                                    if state.set_tab_animated(i) {
                                        changed = true;
                                    }
                                }
                                HitTarget::PageDot(i) => {
                                    if state.set_page_animated(i) {
                                        state.selected_item = 0;
                                        changed = true;
                                    }
                                }
                                HitTarget::Lock => {
                                    state.hover = Some(HoverTarget::Lock);
                                    state.pressed = Some(HoverTarget::Lock);
                                    pressed_button = Some(HoverTarget::Lock);
                                    changed = true;
                                }
                                HitTarget::Shutdown => {
                                    state.hover = Some(HoverTarget::Shutdown);
                                    state.pressed = Some(HoverTarget::Shutdown);
                                    pressed_button = Some(HoverTarget::Shutdown);
                                    changed = true;
                                }
                                HitTarget::SearchField => {
                                    let pos = search_cursor_from_x(
                                        &assets, &state, w as u32, h as u32, x as i32,
                                    );
                                    state.search_set_cursor(pos, shift_held(btn_state));
                                    changed = true;
                                }
                                HitTarget::Item(hit) => {
                                    if let Some(pos) = flattened_hits(&state, w as u32, h as u32)
                                        .iter()
                                        .position(|h| same_source(h, &hit))
                                    {
                                        state.selected_item = pos;
                                    }
                                    let klook = state.active_tab == Tab::TimeFrame
                                        && state.timeline_view == r11_ui::TimelineView::Cloud
                                        && matches!(hit.source, ItemSource::Timeline { .. })
                                        && Rect {
                                            x: hit.rect.x + hit.rect.w - 28,
                                            y: hit.rect.y + 4,
                                            w: 24,
                                            h: 24,
                                        }
                                        .contains(x as i32, y as i32);
                                    pending_press = Some(PressState {
                                        hit,
                                        x: x as i32,
                                        y: y as i32,
                                        started_at: Instant::now(),
                                        klook,
                                    });
                                    if can_start_swipe(&state, x as i32, y as i32, w, h) {
                                        let now = Instant::now();
                                        swipe = Some(SwipeState {
                                            start_x: x as i32,
                                            start_y: y as i32,
                                            started_at: now,
                                            last_x: x as i32,
                                            last_time: now,
                                            velocity: 0.0,
                                            dragging: false,
                                        });
                                    }
                                }
                                HitTarget::None => {
                                    if state.popup_open {
                                        let inside = stack_popup_layout(&state, w as u32, h as u32)
                                            .map(|(panel, _)| panel.contains(x as i32, y as i32))
                                            .unwrap_or(false);
                                        if !inside {
                                            state.close_popup();
                                            changed = true;
                                        }
                                    } else if can_start_swipe(&state, x as i32, y as i32, w, h) {
                                        let now = Instant::now();
                                        swipe = Some(SwipeState {
                                            start_x: x as i32,
                                            start_y: y as i32,
                                            started_at: now,
                                            last_x: x as i32,
                                            last_time: now,
                                            velocity: 0.0,
                                            dragging: false,
                                        });
                                    }
                                }
                            }
                        }
                    }
                    if changed {
                        present(&x11, &mut state, &mut assets, &mut frame, &mut w, &mut h)?;
                    }
                }
                _ => {}
            }
        }

        // Drain decoded timeline previews from the background loader.
        let mut got_preview = false;
        while let Ok((path, target, thumb)) = preview_rx.try_recv() {
            match target {
                PreviewTarget::Timeline => {
                    assets.previews.insert(path, thumb);
                }
                PreviewTarget::Document(dest) => {
                    assets.doc_previews.insert(dest, thumb);
                }
            }
            got_preview = true;
        }
        if got_preview && x11.is_visible() {
            present(&x11, &mut state, &mut assets, &mut frame, &mut w, &mut h)?;
        }

        // Inline video playback: drain the latest decoded frame and stop the
        // decoder when the tile is no longer visible.
        if state.video_path.is_none() && video_player.is_some() {
            video_player = None;
            assets.video_frame = None;
        } else if state.video_path.is_some() {
            let still_visible = x11.is_visible()
                && state.active_tab == Tab::TimeFrame
                && !state.social_stub_notice
                && {
                    let days = timeline_filtered_days(&state);
                    let idx = r11_ui::timeline_display_index(&state, days.len());
                    timeline_display_activities(&state, idx)
                        .iter()
                        .any(|a| Some(&a.path) == state.video_path.as_ref())
                };
            if !still_visible {
                stop_video(&mut state, &mut video_player, &mut assets);
                present(&x11, &mut state, &mut assets, &mut frame, &mut w, &mut h)?;
            } else {
                let mut latest = None;
                let mut decoder_exited = false;
                if let Some(player) = video_player.as_mut() {
                    if !state.video_paused {
                        while let Some(frame) = player.try_next_frame() {
                            latest = Some(frame);
                        }
                    }
                    decoder_exited = player.has_exited();
                }
                if let Some(video_frame) = latest {
                    if let Some(path) = state.video_path.clone() {
                        assets.video_frame = Some((path, video_frame));
                        present(&x11, &mut state, &mut assets, &mut frame, &mut w, &mut h)?;
                    }
                }
                // Decoder started but produced no frames (unsupported codec or
                // broken ffmpeg): fall back to media-video / external player.
                if decoder_exited && assets.video_frame.is_none() {
                    let failed_path = state.video_path.clone();
                    stop_video(&mut state, &mut video_player, &mut assets);
                    present(&x11, &mut state, &mut assets, &mut frame, &mut w, &mut h)?;
                    if let Some(path) = failed_path {
                        let mime = timeline_filtered_days(&state)
                            .into_iter()
                            .flat_map(|d| d.activities)
                            .find(|a| a.path == path)
                            .map(|a| a.mime)
                            .unwrap_or_else(|| "video/*".to_string());
                        open_video_externally(&data, &path, &mime);
                    }
                }
            }
        }

        // Animation ticks: tab slide (240ms), highlight (150ms), window fade
        // (500ms), popup darkener (200ms), tooltip fade (300ms) and tooltip
        // delay (300ms).
        let now = Instant::now();
        let dt_ms = (now.duration_since(last_tick).as_secs_f32() * 1000.0).min(100.0);
        last_tick = now;
        let mut animated = false;
        if state.refresh_pending && x11.is_visible() {
            state.refresh_pending = false;
            refresh_dynamic_state(
                &mut state,
                &mut data,
                &mut assets,
                &preview_tx,
                &preview_cancel,
                w,
                h,
            );
            animated = true;
        }
        let on_timeline = x11.is_visible() && state.active_tab == Tab::TimeFrame;
        if on_timeline != timeline_active {
            timeline_active = on_timeline;
            if on_timeline {
                data.reload_timeline();
                state.timeline_enabled = data.config.timeline.enabled;
                state.timeline_days = data.timeline_days.clone();
                let thumb_size =
                    r11_layout::SizesCalculator::new(w as i32, h as i32).thumbnails_size();
                let jobs = collect_preview_jobs(&state, &assets, thumb_size);
                spawn_preview_jobs(
                    jobs,
                    &data.plugins,
                    &data.config,
                    preview_tx.clone(),
                    preview_cancel.clone(),
                    thumb_size,
                );
                animated = true;
            }
        }
        if drag.is_none() {
            let ready = pending_press.as_ref().map(|press| {
                let swipe_ok = swipe.as_ref().map(|sw| !sw.dragging).unwrap_or(true);
                swipe_ok && now.duration_since(press.started_at) >= Duration::from_millis(200)
            });
            if ready == Some(true) {
                if let Some(press) = pending_press.take() {
                    let mut ds = DragState::new(press.hit);
                    ds.active = true;
                    swipe = None;
                    begin_drag_visual_if_needed(&mut state, &ds, pointer.0, pointer.1, w, h);
                    state.hide_tooltip();
                    state.hover = None;
                    state.hover_item = None;
                    hover_hit = None;
                    state.pressed = None;
                    pressed_button = None;
                    drag = Some(ds);
                    animated = true;
                }
            }
        }
        if let Some(drag_state) = drag.as_mut() {
            if process_active_drag_timers(&mut state, &mut data, drag_state, now, w, h) {
                animated = true;
            }
        }
        animated |= state.advance_transition(dt_ms);
        animated |= state.advance_page_transition(dt_ms);
        animated |= state.advance_page_scroll(dt_ms);
        animated |= state.advance_timeline_scroll(dt_ms);
        animated |= state.advance_timeline_dropdown(dt_ms);
        if state.active_tab == Tab::TimeFrame {
            animated |= state.sync_timeline_month_scale(dt_ms);
        }
        animated |= state.advance_ui_animations(dt_ms);
        animated |= state.advance_drag_visual(dt_ms);
        animated |= state.advance_cell_moves(dt_ms);
        animated |= state.advance_highlight(dt_ms);
        animated |= state.advance_window_fade(dt_ms);
        animated |= state.advance_popup_dim(dt_ms);
        animated |= state.advance_popup_anim(dt_ms);
        animated |= state.advance_hover(dt_ms);
        animated |= state.advance_clear_animation(dt_ms);
        animated |= state.advance_tooltip(dt_ms);
        if state.clear_anim_done {
            state.clear_anim_done = false;
            let _ = r11_documents::RecentDocuments::clear_default();
            data.documents.items.clear();
            state.documents.clear();
            state.selected_item = 0;
            animated = true;
        }
        if !state.popup_open && !state.popup_closing && state.tooltip.is_none() {
            if let Some(hit) = &hover_hit {
                if hover_started.elapsed() >= Duration::from_millis(1000)
                    && hover_hit
                        .as_ref()
                        .map(|h| h.source == hit.source && h.index == hit.index)
                        .unwrap_or(false)
                {
                    if let Some(mut tip) = tooltip_data(&state, hit) {
                        if matches!(&hit.source, ItemSource::Search(_))
                            && tip.content == "Run command"
                        {
                            tip.content = data.tr("Run command");
                        }
                        state.show_tooltip(tip);
                        animated = true;
                    }
                }
            }
        }
        if animated || needs_redraw {
            present(&x11, &mut state, &mut assets, &mut frame, &mut w, &mut h)?;
        }

        let busy = needs_redraw
            || animated
            || drag.is_some()
            || swipe.as_ref().map(|sw| sw.dragging).unwrap_or(false);
        std::thread::sleep(Duration::from_millis(if busy { 1 } else { 12 }));
    }
}

fn toggle_window(
    x11: &mut X11Window,
    state: &mut UiState,
    assets: &mut UiAssets,
    frame: &mut Image,
    w: &mut u16,
    h: &mut u16,
) -> Result<(), String> {
    let visible = x11.toggle().map_err(|e| e.to_string())?;
    if visible {
        let (nw, nh) = x11.size();
        *w = nw;
        *h = nh;
        state.refresh_pending = true;
        state.start_show_animation();
        present(x11, state, assets, frame, w, h)?;
    } else {
        reset_after_hide(state);
        state.hover = None;
        state.hover_item = None;
        state.pressed = None;
        state.hide_tooltip();
    }
    Ok(())
}

fn show_window(
    x11: &mut X11Window,
    state: &mut UiState,
    assets: &mut UiAssets,
    frame: &mut Image,
    w: &mut u16,
    h: &mut u16,
) -> Result<(), String> {
    x11.show().map_err(|e| e.to_string())?;
    let (nw, nh) = x11.size();
    *w = nw;
    *h = nh;
    state.refresh_pending = true;
    state.start_show_animation();
    present(x11, state, assets, frame, w, h)
}

fn present(
    x11: &X11Window,
    state: &mut UiState,
    assets: &mut UiAssets,
    frame: &mut Image,
    w: &mut u16,
    h: &mut u16,
) -> Result<(), String> {
    let (cw, ch) = x11.size();
    *w = cw;
    *h = ch;
    let count = page_count(state, cw as u32, ch as u32);
    state.clamp_page(count);
    state.sync_highlight(cw as u32, ch as u32);
    assets.ensure_background_size(cw as u32, ch as u32);
    *frame = render_with_assets(state, cw as u32, ch as u32, assets);
    if x11.is_visible() {
        x11.put_image(frame).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn change_page(state: &mut UiState, width: u32, height: u32, delta: i32) -> bool {
    let count = page_count(state, width, height);
    if count <= 1 {
        return false;
    }
    state.clamp_page(count);
    let current = state.page as i32;
    let target = (current + delta).clamp(0, (count - 1) as i32) as usize;
    if target != state.page {
        state.set_page_animated(target)
    } else {
        false
    }
}

fn embedded_asset(file: &str) -> Option<&'static [u8]> {
    Some(match file {
        "tab_button.png" => include_bytes!("../../../assets/tab_button.png"),
        "tab_buttons_bg.png" => include_bytes!("../../../assets/tab_buttons_bg.png"),
        "search_bar_bg.png" => include_bytes!("../../../assets/search_bar_bg.png"),
        "search_pic.png" => include_bytes!("../../../assets/search_pic.png"),
        "session_buttons_bg.png" => include_bytes!("../../../assets/session_buttons_bg.png"),
        "lock.png" => include_bytes!("../../../assets/lock.png"),
        "lock_hover.png" => include_bytes!("../../../assets/lock_hover.png"),
        "lock_press.png" => include_bytes!("../../../assets/lock_press.png"),
        "shutdown.png" => include_bytes!("../../../assets/shutdown.png"),
        "shutdown_hover.png" => include_bytes!("../../../assets/shutdown_hover.png"),
        "shutdown_press.png" => include_bytes!("../../../assets/shutdown_press.png"),
        "lines_up.png" => include_bytes!("../../../assets/lines_up.png"),
        "clip_active.png" => include_bytes!("../../../assets/clip_active.png"),
        "clip_active_hover.png" => include_bytes!("../../../assets/clip_active_hover.png"),
        "clip_icon_hover.png" => include_bytes!("../../../assets/clip_icon_hover.png"),
        "clip_button_hover.png" => include_bytes!("../../../assets/clip_button_hover.png"),
        "clip_pressed.png" => include_bytes!("../../../assets/clip_pressed.png"),
        "clear.png" => include_bytes!("../../../assets/clear.png"),
        "clear_hover.png" => include_bytes!("../../../assets/clear_hover.png"),
        "clear_pressed.png" => include_bytes!("../../../assets/clear_pressed.png"),
        "grid_selection.png" => include_bytes!("../../../assets/grid_selection.png"),
        "group_line.png" => include_bytes!("../../../assets/group_line.png"),
        "pen.png" => include_bytes!("../../../assets/pen.png"),
        "tooltip.png" => include_bytes!("../../../assets/tooltip.png"),
        "stacked_icon_bg.png" => include_bytes!("../../../assets/stacked_icon_bg.png"),
        "popup_arrow.png" => include_bytes!("../../../assets/popup_arrow.png"),
        "popup_group_shadow.png" => include_bytes!("../../../assets/popup_group_shadow.png"),
        "timeframe/login.png" => include_bytes!("../../../assets/timeframe/login.png"),
        "timeframe/logout.png" => include_bytes!("../../../assets/timeframe/logout.png"),
        "timeframe/drop-down.png" => include_bytes!("../../../assets/timeframe/drop-down.png"),
        "timeframe/gallery.png" => include_bytes!("../../../assets/timeframe/gallery.png"),
        "timeframe/back.png" => include_bytes!("../../../assets/timeframe/back.png"),
        "timeframe/month1.png" => include_bytes!("../../../assets/timeframe/month1.png"),
        "timeframe/scale-left.png" => include_bytes!("../../../assets/timeframe/scale-left.png"),
        "timeframe/scale-center.png" => {
            include_bytes!("../../../assets/timeframe/scale-center.png")
        }
        "timeframe/scale-right.png" => {
            include_bytes!("../../../assets/timeframe/scale-right.png")
        }
        "timeframe/active-left.png" => {
            include_bytes!("../../../assets/timeframe/active-left.png")
        }
        "timeframe/active-center.png" => {
            include_bytes!("../../../assets/timeframe/active-center.png")
        }
        "timeframe/active-right.png" => {
            include_bytes!("../../../assets/timeframe/active-right.png")
        }
        "timeframe/play-empty.png" => {
            include_bytes!("../../../assets/timeframe/play-empty.png")
        }
        _ => return None,
    })
}

#[derive(Clone)]
enum PreviewTarget {
    Timeline,
    Document(String),
}

struct PreviewJob {
    path: std::path::PathBuf,
    kind: r11_timeline::ActivityKind,
    mime: String,
    target: PreviewTarget,
}

fn make_document_thumbnail(src: &Image, tw: i32, th: i32) -> Image {
    let tw = tw.max(8);
    let th = th.max(8);
    let mut canvas = Image::new(tw as u32, th as u32);
    let fitted = r11_icons::resize_fit_within(src, tw as u32, th as u32);
    let x = (tw - fitted.width as i32) / 2;
    let y = (th - fitted.height as i32) / 2;
    canvas.composite(&fitted, x, y);
    // Reference datasource_documents.cpp: radius 5 rounded preview and
    // drawShadowToPixmap(pix, 5, rgba(0, 0, 0, 80), 0, 2).
    r11_render::round_corners(&mut canvas, 5.0);
    r11_render::draw_shadow_to_pixmap(&canvas, 5, r11_render::Color::rgba(0, 0, 0, 80), 0, 2)
}

fn collect_preview_jobs(
    state: &UiState,
    assets: &UiAssets,
    _thumb_size: (i32, i32),
) -> Vec<PreviewJob> {
    let mut jobs = Vec::new();
    let mut seen_paths = HashSet::new();
    for day in &state.timeline_days {
        for act in &day.activities {
            if jobs.len() >= 24 {
                break;
            }
            if assets.previews.contains_key(&act.path) || !seen_paths.insert(act.path.clone()) {
                continue;
            }
            jobs.push(PreviewJob {
                path: act.path.clone(),
                kind: act.kind,
                mime: act.mime.clone(),
                target: PreviewTarget::Timeline,
            });
        }
        if jobs.len() >= 24 {
            break;
        }
    }
    for item in &state.documents {
        let dest = &item.destination;
        if dest.is_empty() || assets.doc_previews.contains_key(dest) {
            continue;
        }
        let Some(local) = r11_places::url_to_local_path(dest) else {
            continue;
        };
        let path = std::path::PathBuf::from(local);
        let Some((kind, mime)) = r11_timeline::classify_path(&path) else {
            continue;
        };
        if kind == r11_timeline::ActivityKind::Document && mime != "application/pdf" {
            continue;
        }
        jobs.push(PreviewJob {
            path,
            kind,
            mime: mime.to_string(),
            target: PreviewTarget::Document(dest.clone()),
        });
    }
    jobs
}

fn spawn_preview_jobs(
    jobs: Vec<PreviewJob>,
    plugins: &[PluginDescriptor],
    config: &r11_config::Config,
    tx: Sender<(std::path::PathBuf, PreviewTarget, Image)>,
    cancel: Arc<AtomicBool>,
    thumb_size: (i32, i32),
) {
    if jobs.is_empty() {
        return;
    }
    let preview_plugin = crate::plugins::load_enabled_plugin(plugins, config, "preview-extra");
    let preview_config = config.clone();
    std::thread::spawn(move || {
        let mut preview_plugin = preview_plugin;
        for (idx, job) in jobs.into_iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let is_doc = matches!(job.target, PreviewTarget::Document(_));
            let raw = match job.kind {
                r11_timeline::ActivityKind::Image => r11_icons::load_image(&job.path).ok(),
                r11_timeline::ActivityKind::Video | r11_timeline::ActivityKind::Document => {
                    let kind_str = if job.kind == r11_timeline::ActivityKind::Video {
                        "video"
                    } else {
                        "pdf"
                    };
                    let is_pdf = job.mime == "application/pdf"
                        || job
                            .path
                            .extension()
                            .and_then(|e| e.to_str())
                            .map(|e| e.eq_ignore_ascii_case("pdf"))
                            .unwrap_or(false);
                    if job.kind == r11_timeline::ActivityKind::Document && !is_pdf {
                        None
                    } else {
                        preview_plugin.as_mut().and_then(|(plugin, wasm)| {
                            let nonce = std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map(|d| d.as_nanos())
                                .unwrap_or(0);
                            let out_base = std::env::temp_dir().join(format!(
                                "r11-preview-{}-{}-{}",
                                std::process::id(),
                                idx,
                                nonce
                            ));
                            let path_str = job.path.to_string_lossy();
                            let argv = crate::plugins::preview_command(
                                plugin,
                                wasm,
                                &preview_config,
                                kind_str,
                                &path_str,
                                &job.mime,
                                &out_base,
                            )?;
                            crate::plugins::run_preview_command(
                                &argv,
                                &out_base,
                                Duration::from_secs(10),
                            )
                            .ok()
                        })
                    }
                }
            };
            let thumb = raw.map(|img| {
                if is_doc {
                    make_document_thumbnail(&img, thumb_size.0, thumb_size.1)
                } else {
                    r11_icons::resize_fit_within(&img, 320, 240)
                }
            });
            if let Some(thumb) = thumb {
                if tx.send((job.path, job.target, thumb)).is_err() {
                    break;
                }
            }
        }
    });
}

fn refresh_missing_icons(state: &UiState, assets: &mut UiAssets) {
    let theme = IconTheme::load_default();
    let mut names = std::collections::BTreeSet::new();
    for item in state
        .apps
        .iter()
        .chain(state.recent_apps.iter())
        .chain(state.places.iter())
        .chain(state.documents.iter())
    {
        collect_icon_names(item, &mut names);
    }
    for name in [
        "utilities-terminal",
        "application-pdf",
        "application-octet-stream",
        "text-plain",
        "folder",
        "image-x-generic",
        "video-x-generic",
        "applications-internet",
        "application-x-executable",
        "application-default-icon",
    ] {
        names.insert(name.to_string());
    }
    for name in names {
        if let std::collections::btree_map::Entry::Vacant(slot) = assets.icons.entry(name) {
            if let Some(img) = theme.load_icon(slot.key(), 96) {
                slot.insert(img);
            }
        }
    }
    if !assets.icons.contains_key("application-x-executable") {
        let fallback = assets
            .icons
            .get("application-default-icon")
            .or_else(|| assets.icons.get("r11-launcher"))
            .cloned();
        if let Some(img) = fallback {
            assets
                .icons
                .insert("application-x-executable".to_string(), img);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn refresh_dynamic_state(
    state: &mut UiState,
    data: &mut AppData,
    assets: &mut UiAssets,
    preview_tx: &Sender<(std::path::PathBuf, PreviewTarget, Image)>,
    preview_cancel: &Arc<AtomicBool>,
    w: u16,
    h: u16,
) {
    data.reload_dynamic();
    state.recent_apps = data.recent.items().to_vec();
    state.places = data.places.items.clone();
    state.documents = data.documents.items.clone();
    state.apps = build_apps_with_stacks(
        &data.catalog,
        &data.config.stacks,
        &data.config.icon_positions,
        &data.data_dirs,
    );
    refresh_missing_icons(state, assets);
    let thumb_size = r11_layout::SizesCalculator::new(w as i32, h as i32).thumbnails_size();
    let jobs = collect_preview_jobs(state, assets, thumb_size);
    spawn_preview_jobs(
        jobs,
        &data.plugins,
        &data.config,
        preview_tx.clone(),
        preview_cancel.clone(),
        thumb_size,
    );
}

fn load_asset_with_fallback(dir: &std::path::Path, file: &str) -> Option<Image> {
    r11_icons::load_image(&dir.join(file))
        .ok()
        .or_else(|| embedded_asset(file).and_then(|bytes| r11_icons::load_image_bytes(bytes).ok()))
}

fn load_background_with_fallback(dir: &std::path::Path) -> Option<Image> {
    r11_icons::load_background(dir).or_else(|| {
        r11_icons::load_image_bytes(include_bytes!("../../../assets/background.jpg")).ok()
    })
}

fn load_assets(
    state: &UiState,
    width: u16,
    height: u16,
    background_override: Option<&std::path::Path>,
) -> UiAssets {
    let dir = assets_dir();
    let mut assets = UiAssets::default();
    if let Some(cat) = r11_i18n::load_default(r11_core::I18N_DOMAIN) {
        assets.catalog = cat;
    }
    let background = background_override
        .and_then(|path| r11_icons::load_image(path).ok())
        .or_else(|| load_background_with_fallback(&dir));
    if let Some(bg) = background {
        assets.background_source = Some(bg);
        assets.ensure_background_size(width as u32, height as u32);
    }
    for (key, file) in [
        ("tab_button", "tab_button.png"),
        ("tab_buttons_bg", "tab_buttons_bg.png"),
        ("search_bar_bg", "search_bar_bg.png"),
        ("search_pic", "search_pic.png"),
        ("session_buttons_bg", "session_buttons_bg.png"),
        ("lock", "lock.png"),
        ("lock_hover", "lock_hover.png"),
        ("lock_press", "lock_press.png"),
        ("shutdown", "shutdown.png"),
        ("shutdown_hover", "shutdown_hover.png"),
        ("shutdown_press", "shutdown_press.png"),
        ("lines_up", "lines_up.png"),
    ] {
        if let Some(img) = load_asset_with_fallback(&dir, file) {
            assets.named.insert(key.to_string(), img);
        }
    }
    if let Some(face) = r11_icons::load_user_face(&dir).or_else(|| {
        r11_icons::load_image_bytes(include_bytes!("../../../assets/default_user_pic.png")).ok()
    }) {
        assets.named.insert("user_face".to_string(), face);
    }
    for (key, file) in [
        ("tf_drop_down", "drop-down.png"),
        ("tf_gallery", "gallery.png"),
        ("tf_back", "back.png"),
        ("tf_month1", "month1.png"),
        ("tf_scale_left", "scale-left.png"),
        ("tf_scale_center", "scale-center.png"),
        ("tf_scale_right", "scale-right.png"),
        ("tf_active_left", "active-left.png"),
        ("tf_active_center", "active-center.png"),
        ("tf_active_right", "active-right.png"),
        ("tf_play", "play-empty.png"),
        ("tf_login", "login.png"),
        ("tf_logout", "logout.png"),
    ] {
        if let Some(img) = load_asset_with_fallback(&dir, &format!("timeframe/{file}")) {
            assets.named.insert(key.to_string(), img);
        }
    }
    for (key, file) in [
        ("clip_active", "clip_active.png"),
        ("clip_active_hover", "clip_active_hover.png"),
        ("clip_icon_hover", "clip_icon_hover.png"),
        ("clip_button_hover", "clip_button_hover.png"),
        ("clip_pressed", "clip_pressed.png"),
        ("clear", "clear.png"),
        ("clear_hover", "clear_hover.png"),
        ("clear_pressed", "clear_pressed.png"),
        ("grid_selection", "grid_selection.png"),
        ("group_line", "group_line.png"),
        ("pen", "pen.png"),
        ("tooltip", "tooltip.png"),
        ("stacked_icon_bg", "stacked_icon_bg.png"),
        ("popup_arrow", "popup_arrow.png"),
        ("popup_group_shadow", "popup_group_shadow.png"),
    ] {
        if let Some(img) = load_asset_with_fallback(&dir, file) {
            assets.named.insert(key.to_string(), img);
        }
    }
    let theme = IconTheme::load_default();
    let mut names = std::collections::BTreeSet::new();
    for item in state
        .apps
        .iter()
        .chain(state.recent_apps.iter())
        .chain(state.places.iter())
        .chain(state.documents.iter())
    {
        collect_icon_names(item, &mut names);
    }
    for name in [
        "utilities-terminal",
        "application-pdf",
        "application-octet-stream",
        "text-plain",
        "folder",
        "image-x-generic",
        "video-x-generic",
        "applications-internet",
        "application-x-executable",
        "application-default-icon",
        "application-x-ms-dos-executable",
        "unknown",
        "klook",
    ] {
        names.insert(name.to_string());
    }
    for name in names {
        if let Some(img) = theme.load_icon(&name, 96) {
            assets.icons.insert(name, img);
        }
    }
    // Product icon (for future tray/panel integration).
    assets.icons.extend(
        theme
            .load_icon("r11-launcher", 96)
            .map(|i| ("r11-launcher".to_string(), i)),
    );
    // Ensure missing app icons still render a generic app glyph rather than
    // a blank square, even when no generic icon exists in the icon theme.
    if !assets.icons.contains_key("application-x-executable") {
        let fallback = assets
            .icons
            .get("application-default-icon")
            .or_else(|| assets.icons.get("unknown"))
            .or_else(|| assets.icons.get("r11-launcher"))
            .cloned();
        if let Some(img) = fallback {
            assets
                .icons
                .insert("application-x-executable".to_string(), img);
        }
    }
    assets
}

fn collect_icon_names(item: &LauncherItem, names: &mut std::collections::BTreeSet<String>) {
    if !item.icon.is_empty() {
        names.insert(item.icon.clone());
    }
    for child in &item.stack {
        collect_icon_names(child, names);
    }
}

/// Build Applications grid items from the catalog and configured stacks.
/// Stack values are comma-separated storage ids; the key is the stack storage
/// id (the caption/icons are taken from the first child).
pub fn build_apps_with_stacks(
    catalog: &Catalog,
    stacks: &BTreeMap<String, String>,
    icon_positions: &BTreeMap<String, i64>,
    data_dirs: &[std::path::PathBuf],
) -> Vec<LauncherItem> {
    let mut parents = Vec::new();
    let mut consumed: HashSet<String> = HashSet::new();
    let mut stack_keys: HashSet<String> = HashSet::new();
    for (key, value) in stacks {
        let mut children = Vec::new();
        for child_id in value.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            if let Some(entry) = catalog.find_by_storage_id(child_id) {
                children.push(entry.to_launcher_item(0));
            }
        }
        if children.len() < 2 {
            // A stack needs at least two applications; otherwise the lone
            // child is shown as a normal icon.
            continue;
        }
        for child in &children {
            consumed.insert(child.storage_id.clone());
        }
        stack_keys.insert(key.clone());
        let mut parent = children[0].clone();
        parent.storage_id = key.clone();
        if let Some(caption) = key.strip_prefix('{').and_then(|k| k.strip_suffix('}')) {
            if !caption.trim().is_empty() {
                parent.caption = r11_catalog::directory_name_for_stack(key, data_dirs)
                    .unwrap_or_else(|| caption.to_string());
            }
        }
        parent.image_path = format!(
            "image://generalicon/stacked/{}",
            children
                .iter()
                .map(|c| c.icon.clone())
                .collect::<Vec<_>>()
                .join("|")
        );
        parent.stack = children;
        parents.push(parent);
    }
    let mut items: Vec<LauncherItem> = catalog
        .flat_list()
        .into_iter()
        .filter(|it| !stack_keys.contains(&it.storage_id) && !consumed.contains(&it.storage_id))
        .collect();
    items.extend(parents);
    items.sort_by(|a, b| {
        let pa = icon_positions
            .get(&a.storage_id)
            .copied()
            .unwrap_or(i64::MAX);
        let pb = icon_positions
            .get(&b.storage_id)
            .copied()
            .unwrap_or(i64::MAX);
        pa.cmp(&pb)
            .then_with(|| a.caption.to_lowercase().cmp(&b.caption.to_lowercase()))
            .then_with(|| a.storage_id.cmp(&b.storage_id))
    });
    for (i, item) in items.iter_mut().enumerate() {
        item.id = i;
    }
    items
}

fn rebuild_apps(state: &mut UiState, data: &AppData) {
    state.apps = build_apps_with_stacks(
        &data.catalog,
        &data.config.stacks,
        &data.config.icon_positions,
        &data.data_dirs,
    );
}

fn item_drag_url(
    state: &UiState,
    data: &AppData,
    source: &ItemSource,
    index: usize,
) -> Option<String> {
    let url = match source {
        ItemSource::RecentApps => data.recent.item_url_dnd(index as i32),
        ItemSource::Places => data.places.item_url_dnd(index as i32),
        ItemSource::Documents => data.documents.item_url_dnd(index as i32),
        ItemSource::Applications => state
            .apps
            .get(index)
            .filter(|i| i.stack.is_empty())
            .and_then(|i| i.file_url())
            .unwrap_or_default(),
        ItemSource::StackItem { .. } => state
            .stack_popup
            .as_ref()
            .and_then(|p| p.items.get(index))
            .filter(|i| i.stack.is_empty())
            .and_then(|i| i.file_url())
            .unwrap_or_default(),
        ItemSource::Search(runner) => {
            let item = state.search.get(runner, index)?;
            let mut dirs = vec![r11_config::paths::xdg_data_home()];
            dirs.extend(r11_config::paths::xdg_data_dirs());
            r11_search::item_url_dnd(&item.data, runner, &dirs)
        }
        ItemSource::Timeline {
            day_index,
            activity_index,
        } => timeline_display_activities(state, *day_index)
            .get(*activity_index)
            .map(|a| a.url())
            .unwrap_or_default(),
    };
    if url.is_empty() {
        None
    } else if url.contains("://") {
        Some(url)
    } else if matches!(source, ItemSource::Search(_)) && !url.starts_with('/') {
        None
    } else {
        Some(r11_core::file_url_from_path(&url))
    }
}

fn update_stack_children(
    items: &mut [LauncherItem],
    parent_id: &str,
    new_children: &[LauncherItem],
) -> bool {
    for item in items.iter_mut() {
        if item.storage_id == parent_id {
            item.stack = new_children.to_vec();
            item.image_path = format!(
                "image://generalicon/stacked/{}",
                new_children
                    .iter()
                    .map(|c| c.icon.clone())
                    .collect::<Vec<_>>()
                    .join("|")
            );
            return true;
        }
        if update_stack_children(&mut item.stack, parent_id, new_children) {
            return true;
        }
    }
    false
}

fn reorder_stack_item(state: &mut UiState, data: &mut AppData, from: usize, to: usize) -> bool {
    let Some(popup) = state.stack_popup.as_mut() else {
        return false;
    };
    if from >= popup.items.len() || to >= popup.items.len() || from == to {
        return false;
    }
    let item = popup.items.remove(from);
    let dest = to.min(popup.items.len());
    popup.items.insert(dest, item);
    let parent_id = popup.parent_storage_id.clone();
    let new_items = popup.items.clone();
    let ids: Vec<String> = new_items.iter().map(|c| c.storage_id.clone()).collect();
    let _ = update_stack_children(&mut state.apps, &parent_id, &new_items);
    data.config.stacks.insert(parent_id, ids.join(","));
    let _ = data.config.save_to(&data.config_path);
    state.selected_item = dest;
    true
}

fn unstack_from_popup(state: &mut UiState, data: &mut AppData, index: usize) -> bool {
    let Some(popup) = state.stack_popup.clone() else {
        return false;
    };
    if index >= popup.items.len() {
        return false;
    }
    let parent_id = popup.parent_storage_id.clone();
    let removed_id = popup.items[index].storage_id.clone();
    let ids: Vec<String> = popup
        .items
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != index)
        .map(|(_, c)| c.storage_id.clone())
        .collect();
    if ids.len() >= 2 {
        data.config.stacks.insert(parent_id, ids.join(","));
    } else {
        data.config.stacks.remove(&parent_id);
    }
    data.config.icon_positions.remove(&removed_id);
    state.close_popup_immediate();
    rebuild_apps(state, data);
    state.selected_item = 0;
    let _ = data.config.save_to(&data.config_path);
    true
}

fn recent_apps_layout(state: &UiState, width: u32, height: u32) -> Option<GroupLayout> {
    welcome_groups(state, width, height)
        .into_iter()
        .find(|group| group.title == "Recent Applications")
}

fn item_for_drag(state: &UiState, source: &ItemSource, index: usize) -> Option<LauncherItem> {
    match source {
        ItemSource::Applications => state.apps.get(index).cloned(),
        ItemSource::RecentApps => state.recent_apps.get(index).cloned(),
        ItemSource::StackItem { .. } => state
            .stack_popup
            .as_ref()
            .and_then(|p| p.items.get(index))
            .cloned(),
        _ => None,
    }
}

fn drag_seed(
    state: &UiState,
    source: &ItemSource,
    index: usize,
    width: u32,
    height: u32,
) -> Option<(GridGeometry, Rect)> {
    match source {
        ItemSource::Applications => {
            let layout = applications_layout(state, width, height)?;
            let local = index.checked_sub(layout.item_offset)?;
            if local >= layout.item_count {
                return None;
            }
            Some((layout.grid, cell_rect(&layout.grid, layout.grid_top, local)))
        }
        ItemSource::RecentApps => {
            let layout = recent_apps_layout(state, width, height)?;
            let local = index.checked_sub(layout.item_offset)?;
            if local >= layout.item_count {
                return None;
            }
            Some((layout.grid, cell_rect(&layout.grid, layout.grid_top, local)))
        }
        ItemSource::StackItem { .. } => {
            let (_, layout) = stack_popup_layout(state, width, height)?;
            if index >= layout.item_count {
                return None;
            }
            Some((layout.grid, cell_rect(&layout.grid, layout.grid_top, index)))
        }
        _ => None,
    }
}

fn begin_drag_visual_if_needed(
    state: &mut UiState,
    drag: &DragState,
    x: i32,
    y: i32,
    w: u16,
    h: u16,
) {
    if state.drag_visual.is_some() {
        return;
    }
    let Some(item) = item_for_drag(state, &drag.source.source, drag.source.index) else {
        return;
    };
    let Some((grid, origin)) = drag_seed(
        state,
        &drag.source.source,
        drag.source.index,
        w as u32,
        h as u32,
    ) else {
        return;
    };
    let follow = Rect {
        x: x - grid.tile_w / 2,
        y: y - grid.cell_h / 2,
        w: grid.tile_w,
        h: grid.cell_h,
    };
    state.start_drag_visual(item, grid, origin, follow);
}

fn app_cell_rects(state: &UiState, width: u32, height: u32) -> Vec<(String, Rect)> {
    let Some(layout) = applications_layout(state, width, height) else {
        return Vec::new();
    };
    let offset = layout.item_offset;
    let count = layout
        .item_count
        .min(state.apps.len().saturating_sub(offset));
    (0..count)
        .filter_map(|idx| {
            state.apps.get(offset + idx).map(|item| {
                (
                    item.storage_id.clone(),
                    cell_rect(&layout.grid, layout.grid_top, idx),
                )
            })
        })
        .collect()
}

fn recent_cell_rects(state: &UiState, width: u32, height: u32) -> Vec<(String, Rect)> {
    let Some(layout) = recent_apps_layout(state, width, height) else {
        return Vec::new();
    };
    let offset = layout.item_offset;
    let count = layout
        .item_count
        .min(state.recent_apps.len().saturating_sub(offset));
    (0..count)
        .filter_map(|idx| {
            state.recent_apps.get(offset + idx).map(|item| {
                (
                    item.storage_id.clone(),
                    cell_rect(&layout.grid, layout.grid_top, idx),
                )
            })
        })
        .collect()
}

fn cell_moves_between(old: &[(String, Rect)], new: &[(String, Rect)]) -> Vec<(String, Rect, Rect)> {
    let mut moves = Vec::new();
    for (id, from) in old {
        if let Some((_, to)) = new.iter().find(|(new_id, _)| new_id == id) {
            if from != to {
                moves.push((id.clone(), *from, *to));
            }
        }
    }
    moves
}

fn grid_hover_candidate(
    grid: &GridGeometry,
    grid_top: i32,
    offset: usize,
    count: usize,
    x: i32,
    y: i32,
) -> Option<DragHover> {
    if count == 0 || grid.columns <= 0 {
        return None;
    }
    let cols = grid.columns;
    let rel_x = (x - grid.left) as f32;
    let rel_y = (y - grid_top) as f32;
    let col = ((rel_x - grid.tile_w as f32 / 2.0) / grid.stride)
        .round()
        .clamp(0.0, (cols - 1) as f32) as i32;
    let row = ((rel_y - grid.cell_h as f32 / 2.0) / grid.cell_h as f32)
        .round()
        .max(0.0) as i32;
    let local = ((row * cols + col).max(0) as usize).min(count - 1);
    let rect = cell_rect(grid, grid_top, local);
    let inner = x > rect.x && x < rect.x + rect.w && y > rect.y && y < rect.y + rect.h;
    Some(DragHover {
        index: offset + local,
        inner,
    })
}

fn app_drag_hover(state: &UiState, x: i32, y: i32, w: u16, h: u16) -> Option<DragHover> {
    let layout = applications_layout(state, w as u32, h as u32)?;
    let count = layout
        .item_count
        .min(state.apps.len().saturating_sub(layout.item_offset));
    grid_hover_candidate(
        &layout.grid,
        layout.grid_top,
        layout.item_offset,
        count,
        x,
        y,
    )
}

fn recent_drag_hover(state: &UiState, x: i32, y: i32, w: u16, h: u16) -> Option<DragHover> {
    let layout = recent_apps_layout(state, w as u32, h as u32)?;
    let count = layout
        .item_count
        .min(state.recent_apps.len().saturating_sub(layout.item_offset));
    grid_hover_candidate(
        &layout.grid,
        layout.grid_top,
        layout.item_offset,
        count,
        x,
        y,
    )
}

fn sync_apps_config(state: &UiState, data: &mut AppData) {
    let mut stacks = BTreeMap::new();
    let mut positions = BTreeMap::new();
    for (idx, item) in state.apps.iter().enumerate() {
        positions.insert(item.storage_id.clone(), idx as i64);
        if item.stack.len() >= 2 {
            stacks.insert(
                item.storage_id.clone(),
                item.stack
                    .iter()
                    .map(|c| c.storage_id.clone())
                    .collect::<Vec<_>>()
                    .join(","),
            );
        }
    }
    data.config.stacks = stacks;
    data.config.icon_positions = positions;
    let _ = data.config.save_to(&data.config_path);
}

fn refresh_app_ids(state: &mut UiState) {
    for (idx, item) in state.apps.iter_mut().enumerate() {
        item.id = idx;
    }
}

fn reorder_apps_live(state: &mut UiState, from: usize, to: usize) -> Option<usize> {
    if from >= state.apps.len() || to >= state.apps.len() || from == to {
        return None;
    }
    let item = state.apps.remove(from);
    let dest = to.min(state.apps.len());
    state.apps.insert(dest, item);
    refresh_app_ids(state);
    Some(dest)
}

fn apps_stack_source_into_target(
    state: &mut UiState,
    drag: &mut DragState,
    source_idx: usize,
    target_idx: usize,
) -> bool {
    let Some(source_item) = state.apps.get(source_idx).cloned() else {
        return false;
    };
    let Some(target_item) = state.apps.get(target_idx).cloned() else {
        return false;
    };
    if !source_item.stack.is_empty() {
        return false;
    }
    let original_target = target_item.clone();
    let mut children = if target_item.stack.is_empty() {
        vec![target_item.clone()]
    } else {
        target_item.stack.clone()
    };
    if children
        .iter()
        .any(|c| c.storage_id == source_item.storage_id)
    {
        return false;
    }
    children.push(source_item);
    let target_lookup_id = target_item.storage_id.clone();
    let mut updated = target_item;
    if !updated.stack.is_empty() && updated.stack.len() >= 28 {
        // Reference IconGridView.stackItemInItem limits stacks to 4*7 icons.
        return false;
    }
    if updated.stack.is_empty() {
        let original_caption = updated.caption.clone();
        updated.caption = format!("{original_caption} Group");
        let mut stack_name = original_caption;
        let new_id = loop {
            let candidate = format!("{{{stack_name}}}");
            if !state
                .apps
                .iter()
                .any(|item| item.storage_id == candidate && item.storage_id != target_lookup_id)
            {
                break candidate;
            }
            stack_name.push('\u{200b}');
        };
        updated.storage_id = new_id;
    }
    let target_id = updated.storage_id.clone();
    updated.stack = children;
    updated.image_path = format!(
        "image://generalicon/stacked/{}",
        updated
            .stack
            .iter()
            .map(|c| c.icon.clone())
            .collect::<Vec<_>>()
            .join("|")
    );
    state.apps.remove(source_idx);
    let Some(new_target_idx) = state
        .apps
        .iter()
        .position(|i| i.storage_id == target_lookup_id)
    else {
        return false;
    };
    state.apps[new_target_idx] = updated;
    refresh_app_ids(state);
    drag.stack_target = Some(target_id);
    drag.stack_target_original = Some(original_target);
    drag.source.index = new_target_idx;
    state.selected_item = new_target_idx;
    true
}

fn apps_unstack_current(state: &mut UiState, drag: &mut DragState) {
    let Some(target_id) = drag.stack_target.take() else {
        return;
    };
    if let Some(original) = drag.stack_target_original.take() {
        if let Some(idx) = state.apps.iter().position(|i| i.storage_id == target_id) {
            state.apps[idx] = original;
        }
    }
    if let Some(source_item) = state.drag_visual.as_ref().map(|v| v.item.clone()) {
        state.apps.push(source_item);
        refresh_app_ids(state);
        let end = state.apps.len() - 1;
        drag.source.index = end;
        state.selected_item = end;
    }
}

fn reorder_apps_with_drag(
    state: &mut UiState,
    drag: &mut DragState,
    source_idx: usize,
    target_idx: usize,
) -> bool {
    if drag.stack_target.is_some() {
        apps_unstack_current(state, drag);
    }
    let source_idx = if drag.source.index < state.apps.len() {
        drag.source.index
    } else {
        source_idx
    };
    let Some(dest) = reorder_apps_live(state, source_idx, target_idx) else {
        return false;
    };
    drag.source.index = dest;
    state.selected_item = dest;
    true
}

fn apply_apps_drag_dwell(
    state: &mut UiState,
    data: &mut AppData,
    drag: &mut DragState,
    hover: &DragHover,
    w: u16,
    h: u16,
) -> bool {
    let _ = data;
    let old = app_cell_rects(state, w as u32, h as u32);
    let mut changed = false;
    if drag.stack_target.is_some() {
        let same_target = state
            .apps
            .get(hover.index)
            .map(|it| drag.stack_target.as_deref() == Some(it.storage_id.as_str()))
            .unwrap_or(false);
        if same_target && hover.inner {
            return false;
        }
        apps_unstack_current(state, drag);
        changed = true;
    }
    let source_idx = drag.source.index;
    if source_idx >= state.apps.len() {
        return changed;
    }
    let target_idx = hover.index.min(state.apps.len() - 1);
    if target_idx == source_idx {
        if changed {
            let new = app_cell_rects(state, w as u32, h as u32);
            let moves = cell_moves_between(&old, &new);
            state.set_cell_moves(moves);
        }
        return changed;
    }
    let source_is_stack = !state.apps[source_idx].stack.is_empty();
    let applied = if hover.inner && !source_is_stack {
        apps_stack_source_into_target(state, drag, source_idx, target_idx)
    } else {
        reorder_apps_with_drag(state, drag, source_idx, target_idx)
    };
    if applied {
        changed = true;
        drag.live_changed = true;
        let new = app_cell_rects(state, w as u32, h as u32);
        let moves = cell_moves_between(&old, &new);
        state.set_cell_moves(moves);
        if let Some(layout) = applications_layout(state, w as u32, h as u32) {
            if drag.source.index >= layout.item_offset
                && drag.source.index < layout.item_offset + layout.item_count
            {
                let local = drag.source.index - layout.item_offset;
                drag.source.rect = cell_rect(&layout.grid, layout.grid_top, local);
            }
        }
    }
    changed
}

fn handle_apps_drag_motion(
    state: &mut UiState,
    drag: &mut DragState,
    x: i32,
    y: i32,
    now: Instant,
    w: u16,
    h: u16,
) -> bool {
    let count = page_count(state, w as u32, h as u32);
    let edge = if count > 1 && x <= 15 && state.page > 0 {
        -1
    } else if count > 1 && x >= w as i32 - 15 && state.page + 1 < count {
        1
    } else {
        0
    };
    if edge != drag.edge_dir {
        drag.edge_dir = edge;
        drag.edge_since = (edge != 0).then_some(now);
        if edge != 0 {
            drag.edge_delay_ms = 300.0;
        }
    }
    if edge != 0 {
        let had = drag.hover.take().is_some() || drag.hover_since.take().is_some();
        return had;
    }
    let hover = app_drag_hover(state, x, y, w, h);
    let same = match (&drag.hover, &hover) {
        (Some(a), Some(b)) => a.index == b.index && a.inner == b.inner,
        (None, None) => true,
        _ => false,
    };
    drag.hover = hover;
    drag.hover_since = drag.hover.as_ref().map(|_| now);
    !same
}

fn handle_recent_drag_motion(
    state: &mut UiState,
    data: &mut AppData,
    drag: &mut DragState,
    x: i32,
    y: i32,
    w: u16,
    h: u16,
) -> bool {
    let Some(hover) = recent_drag_hover(state, x, y, w, h) else {
        return false;
    };
    if hover.index == drag.source.index || hover.index >= state.recent_apps.len() {
        return false;
    }
    let old = recent_cell_rects(state, w as u32, h as u32);
    if data.recent.item_dragged(drag.source.index, hover.index) {
        state.recent_apps = data.recent.items().to_vec();
        drag.source.index = hover.index;
        drag.recent_changed = true;
        drag.live_changed = true;
        state.selected_item = hover.index;
        let new = recent_cell_rects(state, w as u32, h as u32);
        let moves = cell_moves_between(&old, &new);
        state.set_cell_moves(moves);
        return true;
    }
    false
}

fn convert_stack_drag_out(
    state: &mut UiState,
    data: &mut AppData,
    drag: &mut DragState,
    x: i32,
    y: i32,
    w: u16,
    h: u16,
) -> bool {
    let ItemSource::StackItem { index } = drag.source.source else {
        return false;
    };
    let Some(popup) = state.stack_popup.clone() else {
        return false;
    };
    let Some(child) = popup.items.get(index).cloned() else {
        return false;
    };
    let parent_id = popup.parent_storage_id.clone();
    let removed_id = child.storage_id.clone();
    let ids: Vec<String> = popup
        .items
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != index)
        .map(|(_, c)| c.storage_id.clone())
        .collect();
    if ids.len() >= 2 {
        data.config.stacks.insert(parent_id.clone(), ids.join(","));
    } else {
        data.config.stacks.remove(&parent_id);
    }
    data.config.icon_positions.remove(&removed_id);
    let max_pos = data
        .config
        .icon_positions
        .values()
        .copied()
        .max()
        .unwrap_or(-1);
    data.config
        .icon_positions
        .insert(removed_id.clone(), max_pos + 1);
    let _ = data.config.save_to(&data.config_path);
    state.close_popup_immediate();
    rebuild_apps(state, data);
    let Some(mut idx) = state.apps.iter().position(|i| i.storage_id == removed_id) else {
        state.cancel_drag_visual();
        return true;
    };
    if let Some(layout) = applications_layout(state, w as u32, h as u32) {
        let start = layout.item_offset;
        let end = start + layout.item_count;
        if idx < start || idx >= end {
            let item = state.apps.remove(idx);
            let dest = end.min(state.apps.len());
            state.apps.insert(dest, item);
            refresh_app_ids(state);
            idx = dest;
        }
        let local = idx.saturating_sub(layout.item_offset);
        drag.source = ItemHit {
            source: ItemSource::Applications,
            index: idx,
            rect: cell_rect(&layout.grid, layout.grid_top, local),
        };
        drag.origin_index = idx;
        let grid = layout.grid;
        state.set_drag_visual_grid(grid);
    }
    drag.active = true;
    drag.xdnd = false;
    drag.target = None;
    drag.hover = None;
    drag.hover_since = None;
    drag.stack_target = None;
    drag.stack_target_original = None;
    drag.live_changed = true;
    drag.recent_changed = false;
    state.selected_item = idx;
    state.follow_drag_visual(x, y);
    state.cell_moves.clear();
    true
}

fn stack_popup_cell_rects(state: &UiState, width: u32, height: u32) -> Vec<(String, Rect)> {
    let Some(popup) = state.stack_popup.as_ref() else {
        return Vec::new();
    };
    let Some((panel, layout)) = stack_popup_layout(state, width, height) else {
        return Vec::new();
    };
    let local_grid = GridGeometry {
        left: layout.grid.left - panel.x,
        ..layout.grid
    };
    let local_top = layout.grid_top - panel.y;
    popup
        .items
        .iter()
        .enumerate()
        .map(|(idx, item)| {
            (
                item.storage_id.clone(),
                cell_rect(&local_grid, local_top, idx),
            )
        })
        .collect()
}

fn handle_stack_drag_motion(
    state: &mut UiState,
    data: &mut AppData,
    drag: &mut DragState,
    x: i32,
    y: i32,
    w: u16,
    h: u16,
) -> bool {
    let ItemSource::StackItem { .. } = drag.source.source else {
        return false;
    };
    let Some((panel, layout)) = stack_popup_layout(state, w as u32, h as u32) else {
        return false;
    };
    if !panel.contains(x, y) {
        return convert_stack_drag_out(state, data, drag, x, y, w, h);
    }
    let Some(count) = state.stack_popup.as_ref().map(|p| p.items.len()) else {
        return false;
    };
    let Some(hover) = grid_hover_candidate(&layout.grid, layout.grid_top, 0, count, x, y) else {
        return false;
    };
    if hover.index == drag.source.index || hover.index >= count {
        return false;
    }
    let old = stack_popup_cell_rects(state, w as u32, h as u32);
    if reorder_stack_item(state, data, drag.source.index, hover.index) {
        drag.source.index = hover.index;
        drag.live_changed = true;
        state.selected_item = hover.index;
        let new = stack_popup_cell_rects(state, w as u32, h as u32);
        let moves = cell_moves_between(&old, &new);
        state.set_cell_moves(moves);
        return true;
    }
    false
}

fn switch_drag_page(
    state: &mut UiState,
    drag: &mut DragState,
    dest_page: usize,
    w: u16,
    h: u16,
) -> bool {
    let from = state.page;
    let count = page_count(state, w as u32, h as u32);
    if dest_page >= count || dest_page == from {
        return false;
    }
    if drag.stack_target.is_some() {
        apps_unstack_current(state, drag);
    }
    let source_idx = drag.source.index;
    if source_idx >= state.apps.len() {
        return false;
    }
    let per = applications_page_size(w as u32, h as u32).max(1);
    let item = state.apps.remove(source_idx);
    let boundary = ((dest_page + 1) * per)
        .saturating_sub(1)
        .min(state.apps.len());
    state.apps.insert(boundary, item);
    refresh_app_ids(state);
    drag.source.index = boundary;
    drag.live_changed = true;
    drag.hover = None;
    drag.hover_since = None;
    state.selected_item = 0;
    state.cell_moves.clear();
    state.set_page_animated(dest_page)
}

fn process_active_drag_timers(
    state: &mut UiState,
    data: &mut AppData,
    drag: &mut DragState,
    now: Instant,
    w: u16,
    h: u16,
) -> bool {
    if drag.xdnd || !drag.active {
        return false;
    }
    if matches!(drag.source.source, ItemSource::Applications) {
        let count = page_count(state, w as u32, h as u32);
        if drag.edge_dir != 0 {
            if let Some(since) = drag.edge_since {
                let elapsed = now.duration_since(since).as_secs_f32() * 1000.0;
                if elapsed >= drag.edge_delay_ms {
                    let dest = (state.page as i32 + drag.edge_dir)
                        .clamp(0, (count.saturating_sub(1)) as i32)
                        as usize;
                    if dest != state.page {
                        drag.edge_since = Some(now);
                        drag.edge_delay_ms = 800.0;
                        return switch_drag_page(state, drag, dest, w, h);
                    }
                }
            }
            return false;
        }
        if let (Some(hover), Some(since)) = (drag.hover.clone(), drag.hover_since) {
            let elapsed = now.duration_since(since).as_secs_f32() * 1000.0;
            if elapsed >= 200.0 {
                drag.hover = None;
                drag.hover_since = None;
                return apply_apps_drag_dwell(state, data, drag, &hover, w, h);
            }
        }
    }
    false
}

fn restore_drag_before_xdnd(state: &mut UiState, data: &mut AppData, drag: &mut DragState) {
    match drag.source.source {
        ItemSource::Applications => {
            if drag.stack_target.is_some() {
                apps_unstack_current(state, drag);
            }
            if drag.source.index < state.apps.len() && drag.source.index != drag.origin_index {
                let item = state.apps.remove(drag.source.index);
                let dest = drag.origin_index.min(state.apps.len());
                state.apps.insert(dest, item);
                refresh_app_ids(state);
                drag.source.index = dest;
            }
            state.cell_moves.clear();
        }
        ItemSource::RecentApps => {
            if drag.recent_changed
                && drag.source.index < data.recent.len()
                && drag.origin_index < data.recent.len()
                && data
                    .recent
                    .item_dragged(drag.source.index, drag.origin_index)
            {
                state.recent_apps = data.recent.items().to_vec();
            }
            drag.recent_changed = false;
            drag.live_changed = false;
            state.cell_moves.clear();
        }
        _ => {}
    }
    state.cancel_drag_visual();
}

fn finish_apps_drag(state: &mut UiState, data: &mut AppData, drag: &mut DragState, w: u16, h: u16) {
    if drag.stack_target.is_some() {
        sync_apps_config(state, data);
        if let Some(target_id) = drag.stack_target.as_deref() {
            if let Some(idx) = state.apps.iter().position(|i| i.storage_id == target_id) {
                state.selected_item = idx;
            }
        }
        state.remove_drag_visual();
        return;
    }
    if drag.live_changed {
        sync_apps_config(state, data);
    }
    if let Some(layout) = applications_layout(state, w as u32, h as u32) {
        let idx = drag.source.index;
        if idx >= layout.item_offset && idx < layout.item_offset + layout.item_count {
            let local = idx - layout.item_offset;
            let rect = cell_rect(&layout.grid, layout.grid_top, local);
            state.drop_drag_visual_to(rect);
            state.selected_item = idx;
        } else {
            state.cancel_drag_visual();
        }
    } else {
        state.cancel_drag_visual();
    }
}

fn finish_recent_drag(
    state: &mut UiState,
    data: &mut AppData,
    drag: &mut DragState,
    w: u16,
    h: u16,
) {
    if drag.recent_changed {
        let _ = data.recent.save(&mut data.config, &data.config_path);
    }
    if let Some(layout) = recent_apps_layout(state, w as u32, h as u32) {
        let idx = drag.source.index;
        if idx >= layout.item_offset && idx < layout.item_offset + layout.item_count {
            let local = idx - layout.item_offset;
            let rect = cell_rect(&layout.grid, layout.grid_top, local);
            state.drop_drag_visual_to(rect);
            state.selected_item = idx;
        } else {
            state.cancel_drag_visual();
        }
    } else {
        state.cancel_drag_visual();
    }
}

fn finish_stack_drag(
    state: &mut UiState,
    data: &mut AppData,
    drag: &mut DragState,
    x: i32,
    y: i32,
    w: u16,
    h: u16,
) {
    let ItemSource::StackItem { index } = drag.source.source else {
        state.cancel_drag_visual();
        return;
    };
    if let Some((panel, layout)) = stack_popup_layout(state, w as u32, h as u32) {
        if panel.contains(x, y) {
            let count = state
                .stack_popup
                .as_ref()
                .map(|p| p.items.len())
                .unwrap_or(0);
            if count > 0 {
                let idx = drag.source.index.min(count - 1);
                let rect = cell_rect(&layout.grid, layout.grid_top, idx);
                state.drop_drag_visual_to(rect);
                state.selected_item = idx;
                return;
            }
        }
    }
    unstack_from_popup(state, data, index);
    state.cancel_drag_visual();
}

fn update_search(state: &mut UiState, data: &AppData) {
    let mut results = r11_search::search(&state.search_query, &data.catalog, &data.documents.items);
    if let Some(group) =
        crate::plugins::search_extra_group(&data.plugins, &data.config, &state.search_query)
    {
        results.groups.push(group);
    }
    state.search = results;
    state.selected_item = 0;
    state.page = 0;
    state.page_transition = None;
    state.page_scroll = None;
}

/// Small drag icon shown under the pointer during an outgoing XDND drag
/// (48×48 translucent-dark tile with the dragged item's icon).
fn xdnd_drag_pixmap(assets: &UiAssets, item: &r11_core::LauncherItem) -> Image {
    let mut canvas = Image::new(48, 48);
    canvas.draw_rounded_rect(0, 0, 48, 48, 7.0, Color::rgba(18, 26, 36, 235));
    canvas.draw_rounded_rect(0, 0, 48, 48, 7.0, Color::rgba(255, 255, 255, 40));
    if let Some(icon) = assets.icon(&item.icon) {
        let fitted = r11_icons::resize_fit_within(icon, 34, 34);
        let x = (48 - fitted.width as i32) / 2;
        let y = (48 - fitted.height as i32) / 2;
        canvas.composite(&fitted, x, y);
    }
    canvas
}

/// Fallback when inline decoding fails: try the `media-video` plugin, then
/// open the file with the desktop default application.
fn open_video_externally(data: &AppData, path: &std::path::Path, mime: &str) {
    let path_str = path.to_string_lossy();
    if let Some(argv) =
        crate::plugins::media_video_command(&data.plugins, &data.config, &path_str, mime)
    {
        if crate::plugins::spawn_detached(&argv).is_ok() {
            return;
        }
    }
    let _ = r11_catalog::open_url(&path_str);
}

fn stop_video(state: &mut UiState, player: &mut Option<VideoPlayer>, assets: &mut UiAssets) {
    *player = None;
    assets.video_frame = None;
    state.video_path = None;
    state.video_paused = false;
    state.video_control_alpha = 0.0;
}

/// Start/toggle inline video playback through the external decoder process
/// (`Video.qml` fills the tile with the player and toggles play/pause on
/// click). Returns false when no decoder process is available so the caller
/// falls back to `media-video` / external opening.
fn activate_timeline_video(
    state: &mut UiState,
    assets: &mut UiAssets,
    player: &mut Option<VideoPlayer>,
    source: &ItemSource,
) -> bool {
    let ItemSource::Timeline {
        day_index,
        activity_index,
    } = *source
    else {
        return false;
    };
    let activities = timeline_display_activities(state, day_index);
    let Some(activity) = activities.get(activity_index) else {
        return false;
    };
    if activity.kind != r11_timeline::ActivityKind::Video {
        return false;
    }
    if state.video_path.as_ref() == Some(&activity.path) {
        state.video_paused = !state.video_paused;
        return true;
    }
    match VideoPlayer::spawn(&activity.path) {
        Ok(player_handle) => {
            stop_video(state, player, assets);
            state.video_path = Some(activity.path.clone());
            *player = Some(player_handle);
            true
        }
        Err(e) => {
            if std::env::var_os("R11_DEBUG").is_some() {
                eprintln!("r11-launcher: inline video decoder unavailable: {e}");
            }
            false
        }
    }
}

fn activate_item(
    state: &mut UiState,
    data: &mut AppData,
    source: ItemSource,
    index: usize,
) -> bool {
    match source {
        ItemSource::Applications => {
            let Some(item) = state.apps.get(index).cloned() else {
                return false;
            };
            if !item.stack.is_empty() {
                state.open_popup(StackPopup {
                    title: item.caption.clone(),
                    parent_storage_id: item.storage_id.clone(),
                    items: item.stack.clone(),
                });
                return false;
            }
            let Some(entry) = data.catalog.find_by_storage_id(&item.storage_id) else {
                return false;
            };
            let storage_id = entry.storage_id.clone();
            let _ = r11_catalog::launch_entry(entry);
            data.recent
                .add_recent_app(&storage_id, false, false, &data.catalog);
            let _ = data.recent.save(&mut data.config, &data.config_path);
            state.recent_apps = data.recent.items().to_vec();
        }
        ItemSource::StackItem { index } => {
            if let Some(popup) = state.stack_popup.clone() {
                if let Some(item) = popup.items.get(index).cloned() {
                    if !item.stack.is_empty() {
                        state.open_popup(StackPopup {
                            title: item.caption.clone(),
                            parent_storage_id: item.storage_id.clone(),
                            items: item.stack.clone(),
                        });
                        return false;
                    }
                    if let Some(entry) = data.catalog.find_by_storage_id(&item.storage_id) {
                        let storage_id = entry.storage_id.clone();
                        let _ = r11_catalog::launch_entry(entry);
                        data.recent
                            .add_recent_app(&storage_id, false, false, &data.catalog);
                        let _ = data.recent.save(&mut data.config, &data.config_path);
                        state.recent_apps = data.recent.items().to_vec();
                    }
                }
            }
            state.close_popup_immediate();
            return true;
        }
        ItemSource::RecentApps => {
            if let Some(entry_path) = data.recent.item_clicked(index) {
                if let Some(entry) = data
                    .catalog
                    .entries
                    .iter()
                    .find(|e| e.path == std::path::Path::new(&entry_path))
                {
                    let _ = r11_catalog::launch_entry(entry);
                }
                let _ = data.recent.save(&mut data.config, &data.config_path);
                state.recent_apps = data.recent.items().to_vec();
            }
        }
        ItemSource::Places => {
            if let Some(item) = data.places.items.get(index) {
                let _ = r11_catalog::open_url(&item.desktop_entry);
            }
        }
        ItemSource::Documents => {
            if let Some(item) = data.documents.items.get(index).cloned() {
                let url = if item.destination.is_empty() {
                    item.desktop_entry.clone()
                } else {
                    item.destination.clone()
                };
                let _ = r11_catalog::open_url(&url);
                // Reference datasource_documents.cpp moves the clicked
                // recent document to the front of the list.
                if index > 0 && index < data.documents.items.len() {
                    let moved = data.documents.items.remove(index);
                    data.documents.items.insert(0, moved);
                    for (i, doc) in data.documents.items.iter_mut().enumerate() {
                        doc.id = i;
                    }
                    state.documents = data.documents.items.clone();
                    state.selected_item = 0;
                }
            }
        }
        ItemSource::Timeline {
            day_index,
            activity_index,
        } => {
            let activities = timeline_display_activities(state, day_index);
            if let Some(activity) = activities.get(activity_index) {
                let mut launched = false;
                // Video items try the media-video plugin; other items and
                // fallbacks open externally (`Qt.openUrlExternally` in
                // GalleryDelegate/CloudRect). KLook is launched from the
                // hover icon only.
                if activity.kind == r11_timeline::ActivityKind::Video {
                    let path_str = activity.path.to_string_lossy();
                    if let Some(argv) = crate::plugins::media_video_command(
                        &data.plugins,
                        &data.config,
                        &path_str,
                        &activity.mime,
                    ) {
                        match crate::plugins::spawn_detached(&argv) {
                            Ok(()) => launched = true,
                            Err(e) => {
                                if std::env::var_os("R11_DEBUG").is_some() {
                                    eprintln!("r11-launcher: media-video plugin: {e}");
                                }
                            }
                        }
                    }
                }
                if !launched {
                    let _ = r11_catalog::open_url(&activity.url());
                }
            }
        }
        ItemSource::Search(runner) => {
            let Some(result) = state.search.get(&runner, index) else {
                return false;
            };
            match r11_search::action_for(result, &data.catalog) {
                SearchAction::LaunchDesktop(path) => {
                    if let Some(entry) = data
                        .catalog
                        .entries
                        .iter()
                        .find(|e| e.path == std::path::Path::new(&path))
                    {
                        let _ = r11_catalog::launch_entry(entry);
                    }
                }
                SearchAction::RunCommand(argv) => {
                    if let Some((program, args)) = argv.split_first() {
                        let _ = std::process::Command::new(program)
                            .args(args)
                            .stdin(Stdio::null())
                            .stdout(Stdio::null())
                            .stderr(Stdio::null())
                            .spawn();
                    }
                }
                SearchAction::OpenUrl(url) => {
                    let _ = r11_catalog::open_url(&url);
                }
                SearchAction::None => {}
            }
            if runner == r11_search::RUNNER_SERVICES {
                let path = result.data.clone();
                if let Some(entry) = data
                    .catalog
                    .entries
                    .iter()
                    .find(|e| e.path == std::path::Path::new(&path))
                {
                    let storage_id = entry.storage_id.clone();
                    data.recent
                        .add_recent_app(&storage_id, false, false, &data.catalog);
                    let _ = data.recent.save(&mut data.config, &data.config_path);
                    state.recent_apps = data.recent.items().to_vec();
                }
            }
        }
    }
    true
}

fn popup_title_cursor_from_x(
    assets: &UiAssets,
    state: &UiState,
    width: u32,
    height: u32,
    click_x: i32,
) -> usize {
    let Some(rect) = stack_popup_title_rect(state, width, height) else {
        return 0;
    };
    let count = state.popup_title_char_count();
    let mut best = 0usize;
    let mut best_dist = i32::MAX;
    for idx in 0..=count {
        let caret_x = rect.x + assets.text_width_px(state.popup_title_prefix(idx), 18.0, true);
        let dist = (click_x - caret_x).abs();
        if dist < best_dist {
            best_dist = dist;
            best = idx;
        }
    }
    best
}

fn search_cursor_from_x(
    assets: &UiAssets,
    state: &UiState,
    width: u32,
    height: u32,
    click_x: i32,
) -> usize {
    let rect = search_field_rect(width, height);
    let fs = if is_large_variant(height) { 16.0 } else { 14.0 };
    let tx = rect.x + 10;
    let count = state.search_char_count();
    let mut best = 0usize;
    let mut best_dist = i32::MAX;
    for idx in 0..=count {
        let caret_x = tx + assets.text_width_px(state.search_prefix(idx), fs, false);
        let dist = (click_x - caret_x).abs();
        if dist < best_dist {
            best_dist = dist;
            best = idx;
        }
    }
    best
}

/// Launch the KLook plugin for the clicked cloud tile (reference klook
/// MouseArea in `CloudRect.qml`), falling back to opening the file.
fn activate_timeline_klook(state: &UiState, data: &AppData, source: &ItemSource) {
    let ItemSource::Timeline {
        day_index,
        activity_index,
    } = *source
    else {
        return;
    };
    let activities = timeline_display_activities(state, day_index);
    let Some(activity) = activities.get(activity_index) else {
        return;
    };
    let path_str = activity.path.to_string_lossy();
    if let Some(argv) = crate::plugins::de_klook_command(&data.plugins, &data.config, &path_str) {
        match crate::plugins::spawn_detached(&argv) {
            Ok(()) => return,
            Err(e) => {
                if std::env::var_os("R11_DEBUG").is_some() {
                    eprintln!("r11-launcher: de-kde klook: {e}");
                }
            }
        }
    }
    let _ = r11_catalog::open_url(&activity.url());
}

/// `IconGridView.processKeyboard` Home/End: multi-page grids jump to the
/// first/last page (`gridsListView.currentIndex`), single-page grids / popup
/// select the first/last item.
fn jump_grid_edge(state: &mut UiState, w: u16, h: u16, home: bool) -> bool {
    let pages = page_count(state, w as u32, h as u32);
    if !state.popup_open && state.active_tab != Tab::TimeFrame && pages > 1 {
        let target = if home { 0 } else { pages - 1 };
        if state.page != target && state.set_page_animated(target) {
            state.selected_item = 0;
            return true;
        }
        return false;
    }
    let len = selection_len(state, w as u32, h as u32);
    if len == 0 {
        return false;
    }
    let target = if home { 0 } else { len - 1 };
    if state.selected_item == target {
        return false;
    }
    state.selected_item = target;
    true
}

fn timeline_month_at(
    state: &UiState,
    width: u32,
    height: u32,
    x: i32,
    y: i32,
) -> Option<(i32, u32)> {
    let months = r11_ui::timeline_month_scale(state);
    timeline_month_rects(state, width, height)
        .into_iter()
        .find(|(_, rect)| rect.contains(x, y))
        .and_then(|(idx, _)| months.get(idx).copied())
}

fn timeline_select_month(state: &mut UiState, year: i32, month: u32) -> bool {
    let days = timeline_filtered_days(state);
    let Some(idx) = days
        .iter()
        .position(|d| d.date.0 == year && d.date.1 == month)
    else {
        return false;
    };
    if state.timeline_index == idx {
        return false;
    }
    state.animate_timeline_to(idx, days.len())
}

fn timeline_step_month(state: &mut UiState, delta: i32) -> bool {
    let months = r11_ui::timeline_month_scale(state);
    if months.is_empty() {
        return false;
    }
    let days = timeline_filtered_days(state);
    let Some(day) = days.get(state.timeline_index.min(days.len().saturating_sub(1))) else {
        return false;
    };
    let current = months
        .iter()
        .position(|&(y, m)| y == day.date.0 && m == day.date.1)
        .unwrap_or(0);
    let next = (current as i32 + delta).clamp(0, months.len() as i32 - 1) as usize;
    let (year, month) = months[next];
    timeline_select_month(state, year, month)
}

fn handle_timeline_dropdown_click(state: &mut UiState, x: i32, y: i32, w: u16, h: u16) -> bool {
    let Some(dropdown) = state.timeline_dropdown else {
        return false;
    };
    let items = timeline_dropdown_item_rects(state, w as u32, h as u32);
    for (idx, rect) in items {
        if rect.contains(x, y) {
            match dropdown {
                TimelineDropdown::Local => {
                    let filter = match idx {
                        0 => r11_ui::TimelineFilter::Local,
                        1 => r11_ui::TimelineFilter::Images,
                        2 => r11_ui::TimelineFilter::Video,
                        _ => r11_ui::TimelineFilter::Documents,
                    };
                    state.set_timeline_filter(filter);
                }
                TimelineDropdown::Social => state.set_timeline_social_filter(idx),
            }
            return true;
        }
    }
    state.close_timeline_dropdown();
    true
}

fn enable_timeline(
    state: &mut UiState,
    data: &mut AppData,
    assets: &mut UiAssets,
    preview_tx: &Sender<(std::path::PathBuf, PreviewTarget, Image)>,
    preview_cancel: &Arc<AtomicBool>,
    w: u16,
    h: u16,
) {
    data.config.timeline.enabled = true;
    let _ = data.config.save_to(&data.config_path);
    data.reload_timeline();
    state.timeline_enabled = true;
    state.timeline_days = data.timeline_days.clone();
    state.timeline_index = 0;
    state.timeline_filter = r11_ui::TimelineFilter::Local;
    state.timeline_dropdown = None;
    state.timeline_dropdown_prev = None;
    state.timeline_dropdown_blend = 1.0;
    state.social_stub_notice = false;
    let thumb_size = r11_layout::SizesCalculator::new(w as i32, h as i32).thumbnails_size();
    let jobs = collect_preview_jobs(state, assets, thumb_size);
    spawn_preview_jobs(
        jobs,
        &data.plugins,
        &data.config,
        preview_tx.clone(),
        preview_cancel.clone(),
        thumb_size,
    );
}

/// Rename the open stack popup from `UiState::popup_title_edit`, matching
/// the reference editable group title (`{Caption}` storage id, persisted
/// stack key/icon position, unique caption with zero-width suffix).
fn commit_popup_rename(state: &mut UiState, data: &mut AppData) -> bool {
    let Some(draft) = state.popup_title_edit.take() else {
        return false;
    };
    state.popup_title_cursor = 0;
    state.popup_title_sel_anchor = None;
    let Some(popup) = state.stack_popup.clone() else {
        return false;
    };
    let mut name = draft.trim().to_string();
    if name.is_empty() {
        return false;
    }
    let old_key = popup.parent_storage_id.clone();
    loop {
        let candidate = format!("{{{name}}}");
        if !state
            .apps
            .iter()
            .any(|item| item.storage_id == candidate && item.storage_id != old_key)
        {
            break;
        }
        name.push('\u{200b}');
    }
    let new_key = format!("{{{name}}}");
    let mut children = data
        .config
        .stacks
        .get(&old_key)
        .cloned()
        .unwrap_or_default();
    let old_position = data.config.icon_positions.remove(&old_key);
    if let Some(app) = state
        .apps
        .iter_mut()
        .find(|item| item.storage_id == old_key)
    {
        if children.is_empty() && app.stack.len() >= 2 {
            children = app
                .stack
                .iter()
                .map(|c| c.storage_id.clone())
                .collect::<Vec<_>>()
                .join(",");
        }
        app.caption = name.clone();
        app.storage_id = new_key.clone();
    }
    data.config.stacks.remove(&old_key);
    if !children.is_empty() {
        data.config.stacks.insert(new_key.clone(), children);
    }
    if let Some(position) = old_position {
        data.config.icon_positions.insert(new_key.clone(), position);
    }
    let _ = data.config.save_to(&data.config_path);
    if let Some(popup) = state.stack_popup.as_mut() {
        popup.title = name;
        popup.parent_storage_id = new_key;
    }
    true
}

fn after_search_edit(state: &mut UiState, data: &AppData) {
    if state.search_query.is_empty() {
        if state.active_tab == Tab::Search {
            // Reference tabListView slides with highlightMoveDuration=240ms
            // when leaving Search on an empty query.
            state.set_tab_animated(1);
        }
        update_search(state, data);
    } else {
        if state.active_tab != Tab::Search {
            state.set_tab_animated(0);
        }
        update_search(state, data);
    }
}

fn reset_after_hide(state: &mut UiState) {
    state.reset_search();
    state.set_tab(1);
    state.active_tab = Tab::Welcome;
    state.selected_item = 0;
    state.page = 0;
    state.page_transition = None;
    state.page_scroll = None;
    state.timeline_scroll = None;
    state.drag_visual = None;
    state.cell_moves.clear();
    state.close_popup_immediate();
    state.plugin_manager = None;
    state.hide_tooltip();
    state.tooltip = None;
    state.hover = None;
    state.hover_item = None;
    state.pressed = None;
    state.drag_highlight = None;
    state.social_stub_notice = false;
    state.social_press_scale = [1.0, 1.0];
    state.popup_restore_selection = None;
    state.timeline_filter = r11_ui::TimelineFilter::Local;
    state.timeline_view = r11_ui::TimelineView::Cloud;
    state.timeline_index = 0;
    state.timeline_dropdown = None;
    state.timeline_dropdown_prev = None;
    state.timeline_dropdown_blend = 1.0;
    state.timeline_social_filter = 0;
    state.popup_title_edit = None;
    state.popup_title_cursor = 0;
    state.popup_title_sel_anchor = None;
    state.pin_alphas.clear();
    state.page_dot_prev = 0;
    state.page_dot_blend = 1.0;
    state.tab_label_prev = 1;
    state.tab_label_blend = 1.0;
    state.month_scale_current = None;
    state.month_scale_prev = None;
    state.month_scale_blend = 1.0;
    state.video_path = None;
    state.video_paused = false;
    state.video_control_alpha = 0.0;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn catalog_with_apps() -> (tempfile::TempDir, Catalog) {
        let dir = tempfile::tempdir().unwrap();
        let apps = dir.path().join("applications");
        std::fs::create_dir_all(&apps).unwrap();
        for (id, name) in [("a", "Alpha"), ("b", "Beta"), ("c", "Gamma")] {
            std::fs::write(
                apps.join(format!("{id}.desktop")),
                format!("[Desktop Entry]\nType=Application\nName={name}\nExec={id}\nIcon={id}\n"),
            )
            .unwrap();
        }
        let catalog = Catalog::scan(&[dir.path().to_path_buf()]);
        (dir, catalog)
    }

    #[test]
    fn build_apps_honours_stacks_and_positions() {
        let (_dir, catalog) = catalog_with_apps();
        let mut stacks = BTreeMap::new();
        stacks.insert("b".to_string(), "b,c".to_string());
        // A stack with a single child is ignored.
        stacks.insert("a".to_string(), "a".to_string());
        let mut positions = BTreeMap::new();
        positions.insert("b".to_string(), 0);
        positions.insert("a".to_string(), 2);
        let items = build_apps_with_stacks(&catalog, &stacks, &positions, &[]);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].storage_id, "b");
        assert_eq!(items[0].stack.len(), 2);
        assert_eq!(items[0].stack[0].storage_id, "b");
        assert_eq!(items[0].stack[1].storage_id, "c");
        assert!(items[0]
            .image_path
            .starts_with("image://generalicon/stacked/"));
        assert_eq!(items[1].storage_id, "a");
        assert!(items[1].stack.is_empty());
        assert_eq!(items[0].id, 0);
        assert_eq!(items[1].id, 1);
    }

    #[test]
    fn document_thumbnail_rounds_and_adds_reference_shadow() {
        let mut src = Image::new(80, 60);
        src.fill(r11_render::Color::rgba(200, 100, 50, 255));
        let thumb = make_document_thumbnail(&src, 106, 100);
        // draw_shadow_to_pixmap(blur=5, offset=(0,2)): pad=5+2=7,
        // width + 14, height + 14 + 2.
        assert_eq!((thumb.width, thumb.height), (120, 116));
        // Rounded corner is transparent while the center is opaque.
        assert_eq!(thumb.pixel(7, 7).a, 0);
        let center = thumb.pixel(60, 50);
        assert!(center.a > 240 && center.r > 180);
        // Shadow around/below the source is partially transparent black.
        let has_shadow = (0..thumb.height).any(|y| {
            (0..thumb.width).any(|x| {
                let c = thumb.pixel(x, y);
                c.a > 0 && c.r < 80
            })
        });
        assert!(has_shadow);
    }

    fn empty_app_data(config_path: std::path::PathBuf) -> AppData {
        AppData {
            config_path,
            config: r11_config::Config::default(),
            config_warning: None,
            data_dirs: Vec::new(),
            catalog: Catalog::default(),
            recent: r11_recent::RecentApps::new(),
            places: r11_places::Places::default(),
            documents: r11_documents::RecentDocuments::default(),
            timeline_activities: Vec::new(),
            timeline_days: Vec::new(),
            plugins: Vec::new(),
            plugin_errors: Vec::new(),
            i18n: None,
        }
    }

    #[test]
    fn popup_group_rename_updates_storage_positions_and_config() {
        let dir = tempfile::tempdir().unwrap();
        let config_path = dir.path().join("config.toml");
        let mut data = empty_app_data(config_path.clone());
        let child_c = LauncherItem::app(
            0,
            "C",
            "c",
            "/usr/share/applications/c.desktop",
            "c",
            "",
            "",
            "",
        );
        let child_a = LauncherItem::app(
            0,
            "A",
            "a",
            "/usr/share/applications/a.desktop",
            "a",
            "",
            "",
            "",
        );
        let mut stack = child_c.clone();
        stack.storage_id = "c".into();
        stack.caption = "C Group".into();
        stack.stack = vec![child_c.clone(), child_a.clone()];
        let mut state = UiState::new(0.5);
        state.apps = vec![stack.clone()];
        data.config.stacks.insert("c".into(), "c,a".into());
        data.config.icon_positions.insert("c".into(), 2);
        state.open_popup(StackPopup {
            title: stack.caption.clone(),
            parent_storage_id: "c".into(),
            items: stack.stack.clone(),
        });
        state.popup_title_edit = Some("Работа".into());
        assert!(commit_popup_rename(&mut state, &mut data));
        assert_eq!(state.apps[0].caption, "Работа");
        assert_eq!(state.apps[0].storage_id, "{Работа}");
        assert_eq!(
            data.config.stacks.get("{Работа}").map(String::as_str),
            Some("c,a")
        );
        assert!(!data.config.stacks.contains_key("c"));
        assert_eq!(data.config.icon_positions.get("{Работа}"), Some(&2));
        assert_eq!(
            state.stack_popup.as_ref().map(|p| p.title.as_str()),
            Some("Работа")
        );
        // Persisted caption round-trips through build_apps_with_stacks.
        let (_catalog_dir, catalog) = catalog_with_apps();
        let items = build_apps_with_stacks(
            &catalog,
            &data.config.stacks,
            &data.config.icon_positions,
            &data.data_dirs,
        );
        assert!(items
            .iter()
            .any(|item| item.storage_id == "{Работа}" && item.caption == "Работа"));
        let saved = std::fs::read_to_string(&config_path).unwrap();
        assert!(saved.contains("Работа"));
    }

    #[test]
    fn timeline_dropdown_selection_and_month_navigation() {
        let mut state = UiState::new(0.5);
        state.set_tab(3);
        state.timeline_dropdown = Some(TimelineDropdown::Local);
        let rects = timeline_dropdown_item_rects(&state, 1280, 1024);
        assert_eq!(rects.len(), 4);
        let (_, rect) = rects[1];
        assert!(handle_timeline_dropdown_click(
            &mut state,
            rect.x + 5,
            rect.y + 5,
            1280,
            1024
        ));
        assert_eq!(state.timeline_filter, r11_ui::TimelineFilter::Images);
        assert!(state.timeline_dropdown.is_none());
        // Social dropdown item selects the stub provider label and notice.
        state.timeline_dropdown = Some(TimelineDropdown::Social);
        let rects = timeline_dropdown_item_rects(&state, 1280, 1024);
        let (_, vk) = rects[1];
        assert!(handle_timeline_dropdown_click(
            &mut state,
            vk.x + 5,
            vk.y + 5,
            1280,
            1024
        ));
        assert_eq!(state.timeline_social_label(), "VKontakte");
        assert!(state.social_stub_notice);
        // Month scale cell selects the first day of that month.
        let activity = |path: &str, modified_secs: u64| r11_timeline::Activity {
            path: std::path::PathBuf::from(path),
            kind: r11_timeline::ActivityKind::Image,
            modified_secs,
            mime: "image/jpeg".into(),
            width: 100,
            height: 100,
            size: 1024,
        };
        state.timeline_days = vec![
            r11_timeline::DayGroup {
                date: (2026, 12, 20),
                activities: vec![activity("/tmp/dec.jpg", 1_797_724_800)],
            },
            r11_timeline::DayGroup {
                date: (2026, 11, 3),
                activities: vec![activity("/tmp/nov.jpg", 1_793_664_000)],
            },
        ];
        state.timeline_filter = r11_ui::TimelineFilter::Local;
        // TimeScale shows visible months chronologically (oldest left).
        let visible = r11_ui::timeline_months_visible(&state, 800, 600);
        assert_eq!(visible.len(), 2);
        assert_eq!(visible[0].0, (2026, 11));
        assert_eq!(visible[1].0, (2026, 12));
        // Clicking a visible month cell maps to the right (year, month).
        let slot = visible[0].1;
        assert_eq!(
            timeline_month_at(&state, 800, 600, slot.x + 5, slot.y + 5),
            Some((2026, 11))
        );
        assert!(timeline_select_month(&mut state, 2026, 11));
        assert_eq!(state.timeline_index, 1);
        assert!(timeline_step_month(&mut state, -1));
        assert_eq!(state.timeline_index, 0);
    }

    #[test]
    fn search_typing_and_clearing_slide_tabs() {
        let dir = tempfile::tempdir().unwrap();
        let data = empty_app_data(dir.path().join("config.toml"));
        let mut state = UiState::new(0.5);
        assert_eq!(state.active_tab, Tab::Welcome);
        assert!(state.search_insert("fire"));
        after_search_edit(&mut state, &data);
        assert_eq!(state.active_tab, Tab::Search);
        assert!(state.tab_transition.is_some());
        state.search_query.clear();
        state.search_cursor = 0;
        after_search_edit(&mut state, &data);
        assert_eq!(state.active_tab, Tab::Welcome);
        assert!(state.tab_transition.is_some());
    }

    #[test]
    fn stack_grouping_is_limited_to_28_items() {
        let mut state = UiState::new(0.5);
        state.set_tab(2);
        let make = |i: usize| {
            LauncherItem::app(
                i,
                format!("App {i}"),
                "firefox",
                format!("/usr/share/applications/a{i}.desktop"),
                format!("a{i}"),
                "",
                "",
                "",
            )
        };
        let mut target = make(0);
        target.stack = (0..28).map(|i| make(i + 10)).collect();
        let source = make(999);
        state.apps = vec![target, source];
        let mut drag = DragState::new(ItemHit {
            source: ItemSource::Applications,
            index: 1,
            rect: Rect {
                x: 0,
                y: 0,
                w: 10,
                h: 10,
            },
        });
        assert!(!apps_stack_source_into_target(&mut state, &mut drag, 1, 0));
        assert_eq!(state.apps.len(), 2);
        assert_eq!(state.apps[0].stack.len(), 28);
    }

    #[test]
    fn home_end_jump_grid_pages() {
        let dir = tempfile::tempdir().unwrap();
        let _data = empty_app_data(dir.path().join("config.toml"));
        let mut state = UiState::new(0.5);
        state.set_tab(2);
        state.apps = (0..80)
            .map(|i| {
                LauncherItem::app(
                    i,
                    format!("App {i}"),
                    "firefox",
                    format!("/usr/share/applications/app{i}.desktop"),
                    format!("app{i}"),
                    "",
                    "",
                    "",
                )
            })
            .collect();
        let pages = page_count(&state, 800, 600);
        assert!(pages > 1);
        assert!(jump_grid_edge(&mut state, 800, 600, false));
        assert_eq!(state.page, pages - 1);
        assert_eq!(state.selected_item, 0);
        assert!(jump_grid_edge(&mut state, 800, 600, true));
        assert_eq!(state.page, 0);
        // Single page: Home/End select first/last item instead.
        state.apps.truncate(5);
        state.page = 0;
        state.selected_item = 2;
        assert!(jump_grid_edge(&mut state, 800, 600, false));
        assert_eq!(state.selected_item, 4);
        assert!(jump_grid_edge(&mut state, 800, 600, true));
        assert_eq!(state.selected_item, 0);
    }

    #[test]
    fn xdnd_drag_pixmap_is_48px_tile_with_icon() {
        let mut assets = UiAssets::default();
        let mut icon = Image::new(32, 32);
        icon.fill(Color::rgba(240, 120, 40, 255));
        assets.icons.insert("firefox".into(), icon);
        let item = LauncherItem::app(
            0,
            "Firefox",
            "firefox",
            "/usr/share/applications/firefox.desktop",
            "firefox",
            "",
            "",
            "",
        );
        let pixmap = xdnd_drag_pixmap(&assets, &item);
        assert_eq!((pixmap.width, pixmap.height), (48, 48));
        // Center pixel comes from the icon; corners from the dark tile.
        let center = pixmap.pixel(24, 24);
        assert!(center.r > 180 && center.g > 80 && center.b < 80);
        assert!(pixmap.pixel(1, 1).r < 80);
        assert!(pixmap.pixels.iter().any(|&b| b != 0));
    }

    #[test]
    fn reset_after_hide_returns_to_clean_welcome() {
        let mut state = UiState::new(0.5);
        state.set_tab(2);
        state.search_query = "fire".into();
        state.search_cursor = 4;
        state.search_sel_anchor = Some(1);
        state.page = 1;
        state.popup_open = true;
        state.open_plugin_manager(Vec::new());
        reset_after_hide(&mut state);
        assert_eq!(state.active_tab, Tab::Welcome);
        assert!(state.search_query.is_empty());
        assert_eq!(state.search_cursor, 0);
        assert_eq!(state.search_sel_anchor, None);
        assert_eq!(state.page, 0);
        assert!(!state.popup_open);
        assert!(state.plugin_manager.is_none());
        assert!(state.drag_visual.is_none());
    }

    #[test]
    fn live_grouping_stacks_and_unstack_restores_order() {
        let mut state = UiState::new(0.5);
        state.set_tab(2);
        state.apps = ["A", "B", "C"]
            .into_iter()
            .enumerate()
            .map(|(i, name)| {
                LauncherItem::app(
                    i,
                    name.to_string(),
                    name.to_lowercase(),
                    format!("/usr/share/applications/{}.desktop", name.to_lowercase()),
                    name.to_lowercase(),
                    "",
                    "Description",
                    "",
                )
            })
            .collect();
        let layout = applications_layout(&state, 1280, 1024).unwrap();
        let rect = cell_rect(&layout.grid, layout.grid_top, 0);
        let item = state.apps[0].clone();
        state.start_drag_visual(item, layout.grid, rect, rect);
        let hit = ItemHit {
            source: ItemSource::Applications,
            index: 0,
            rect,
        };
        let mut drag = DragState::new(hit);
        drag.active = true;
        // Drag A onto C: creates a live group attached to C.
        assert!(apps_stack_source_into_target(&mut state, &mut drag, 0, 2));
        let ids: Vec<&str> = state.apps.iter().map(|i| i.storage_id.as_str()).collect();
        assert_eq!(ids, vec!["b", "{C}"]);
        let target = state.apps.iter().find(|i| i.storage_id == "{C}").unwrap();
        assert_eq!(target.stack.len(), 2);
        assert_eq!(target.caption, "C Group");
        assert_eq!(drag.stack_target.as_deref(), Some("{C}"));
        // Dragging away unstacked A is appended at the end, C restored.
        apps_unstack_current(&mut state, &mut drag);
        let ids: Vec<&str> = state.apps.iter().map(|i| i.storage_id.as_str()).collect();
        assert_eq!(ids, vec!["b", "c", "a"]);
        let target = state.apps.iter().find(|i| i.storage_id == "c").unwrap();
        assert!(target.stack.is_empty());
        assert_eq!(target.caption, "C");
        assert_eq!(drag.source.index, 2);
        assert!(drag.stack_target.is_none());
        // Reordering the dragged item live moves it into the target slot.
        assert!(reorder_apps_with_drag(&mut state, &mut drag, 2, 0));
        let ids: Vec<&str> = state.apps.iter().map(|i| i.storage_id.as_str()).collect();
        assert_eq!(ids, vec!["a", "b", "c"]);
        assert_eq!(drag.source.index, 0);
    }

    #[test]
    fn build_apps_resolves_stack_caption_from_directory() {
        let dir = tempfile::tempdir().unwrap();
        let dd = dir.path().join("desktop-directories");
        std::fs::create_dir_all(&dd).unwrap();
        std::fs::write(
            dd.join("mandriva-office.directory"),
            "[Desktop Entry]\nType=Directory\nName=Office\n",
        )
        .unwrap();
        let (_catalog_dir, catalog) = catalog_with_apps();
        let mut stacks = BTreeMap::new();
        stacks.insert("{Office}".to_string(), "a,b".to_string());
        let items = build_apps_with_stacks(
            &catalog,
            &stacks,
            &BTreeMap::new(),
            &[dir.path().to_path_buf()],
        );
        let office = items
            .iter()
            .find(|item| item.storage_id == "{Office}")
            .expect("stack item");
        assert_eq!(office.caption, "Office");
    }

    #[test]
    fn build_apps_default_order_is_alphabetical() {
        let (_dir, catalog) = catalog_with_apps();
        let items = build_apps_with_stacks(&catalog, &BTreeMap::new(), &BTreeMap::new(), &[]);
        let ids: Vec<&str> = items.iter().map(|i| i.storage_id.as_str()).collect();
        assert_eq!(ids, ["a", "b", "c"]);
    }
}
