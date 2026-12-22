//! UI state and the 0.1.0 software-rendered launcher shell.
//!
//! This is the foundation of the QML-parity port: tab semantics, focus
//! behavior, reference sizes and a software-rendered frame using the
//! effect primitives from `r11-render`. Full component parity follows in
//! subsequent releases.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use r11_core::LauncherItem;
use r11_icons::{resize_exact, resize_fit_within};
use r11_layout::SizesCalculator;
use r11_render::{Color, Image};
use r11_search::SearchResults;
pub use r11_timeline::TimelineFilter;
use r11_timeline::{build_time_scale, cloud_for_day, Activity, ActivityKind, DayGroup};

mod shell;
pub use shell::{
    applications_layout, applications_page_size, bottom_tab_rects, cell_rect, cloud_rects,
    flattened_hits, gallery_cell_rects, gallery_cell_size, gallery_day_width, grid_geometry,
    hit_test, is_large_variant, move_selection, navigation_groups, page_count, page_dot_hit_rects,
    plugin_manager_ensure_selected_visible, plugin_manager_panel, plugin_manager_rows,
    plugin_manager_scroll_by, plugin_manager_scroll_metrics, search_field_rect, search_groups,
    selected_hit, selection_len, session_button_rects, social_auth_card_rects, stack_popup_layout,
    stack_popup_title_rect, timeline_cloud_area, timeline_cloud_columns, timeline_cloud_columns_at,
    timeline_dropdown_box_rect, timeline_dropdown_item_rects, timeline_enable_button_rect,
    timeline_filter_rects, timeline_gallery_area, timeline_gallery_blocks,
    timeline_gallery_blocks_current, timeline_gallery_button_rect, timeline_hits,
    timeline_month_rects, timeline_months_visible, timeline_scale_rect, top_bar_height,
    welcome_groups, GalleryDayBlock, GridGeometry, GroupLayout, HitTarget, ItemHit, ItemSource,
    NavDirection, PluginRowLayout, Rect, TimelineColumn, BOTTOM_BAR_HEIGHT, GALLERY_LABEL_HEIGHT,
    GALLERY_MARGIN, GRID_LIST_BOTTOM_GAP, GRID_LIST_TOP_MARGIN,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Search = 0,
    Welcome = 1,
    Applications = 2,
    TimeFrame = 3,
}

impl Tab {
    pub const ALL: [Tab; 4] = [Tab::Search, Tab::Welcome, Tab::Applications, Tab::TimeFrame];

    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn label(self) -> &'static str {
        match self {
            Tab::Search => "SEARCH",
            Tab::Welcome => "WELCOME",
            Tab::Applications => "APPLICATIONS",
            Tab::TimeFrame => "TIMEFRAME",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimelineView {
    Cloud,
    Gallery,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimelineDropdown {
    Local,
    Social,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TabTransition {
    pub from: Tab,
    pub to: Tab,
    pub progress: f32,
    pub direction: i32,
}

/// Horizontal page slide transition inside a tab (240ms).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageTransition {
    pub from: usize,
    pub to: usize,
    pub progress: f32,
    pub direction: i32,
}

/// Interactive horizontal page swipe (reference `ListView` flick): the
/// continuous `position` is in page units (`0.0` = first page aligned,
/// `1.25` = 25% dragged from page 1 toward page 2). While `dragging` is
/// true the pages follow the pointer; after release an ease-out snap
/// animation runs from `anim_from` to `anim_to`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageScroll {
    pub origin: f32,
    pub position: f32,
    pub dragging: bool,
    pub anim_from: f32,
    pub anim_to: f32,
    pub progress: f32,
    pub duration_ms: f32,
}

/// Interactive horizontal day swipe/flick of the TimeFrame cloud timeline /
/// gallery strip. `position` is a continuous day index (day 0 = newest,
/// increasing toward older days); while `dragging` is true the days follow
/// the pointer, after release an ease-out snap runs to `anim_to`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimelineScroll {
    pub origin: f32,
    pub position: f32,
    pub dragging: bool,
    pub anim_from: f32,
    pub anim_to: f32,
    pub progress: f32,
    pub duration_ms: f32,
}

/// Phase of the floating icon shown while an item is being grabbed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragVisualPhase {
    /// Following the cursor; initial 100ms lift from the grid cell.
    Dragging,
    /// Released onto a new grid slot; 100ms glide back to the cell.
    Dropping,
    /// Removed into a stack; 250ms scale-to-zero.
    Removing,
}

/// Floating cell visual for the item being dragged (reference Cell.qml
/// `cellInDrag`/`REMOVING` states and ParentAnimation transitions).
#[derive(Debug, Clone, PartialEq)]
pub struct DragVisual {
    pub item: LauncherItem,
    pub grid: GridGeometry,
    pub anim_from: Rect,
    pub anim_to: Rect,
    pub progress: f32,
    pub duration_ms: f32,
    pub phase: DragVisualPhase,
}

/// 150ms InOutQuad reflow animation for a grid cell (reference
/// `Behavior on x/y { enabled: gridInDrag; 150ms InOutQuad }`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CellMove {
    pub from: Rect,
    pub progress: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TooltipData {
    pub title: String,
    pub content: String,
    pub anchor: Rect,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackPopup {
    pub title: String,
    pub items: Vec<LauncherItem>,
    /// Storage id of the application item that owns this stack.
    pub parent_storage_id: String,
}

/// One capability row in the plugin manager.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginCapabilityView {
    pub spec: String,
    pub granted: bool,
}

/// One plugin row in the plugin manager overlay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginEntryView {
    pub id: String,
    pub name: String,
    pub version: String,
    pub kind: String,
    pub enabled: bool,
    pub has_wasm: bool,
    pub capabilities: Vec<PluginCapabilityView>,
}

/// Modal plugin manager state (enabled/grant toggles).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginManagerState {
    pub entries: Vec<PluginEntryView>,
    pub selected: usize,
    pub selected_cap: Option<usize>,
    /// Whether the selected plugin's capability list is expanded.
    pub expanded: bool,
    /// Vertical scroll offset (pixels) of the plugin list viewport.
    pub scroll: i32,
}

/// Action emitted by plugin manager toggles; applied by the runtime.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginManagerAction {
    ToggleEnabled {
        id: String,
        enabled: bool,
    },
    ToggleGrant {
        id: String,
        spec: String,
        granted: bool,
    },
}

impl PluginManagerState {
    pub fn new(entries: Vec<PluginEntryView>) -> Self {
        Self {
            entries,
            selected: 0,
            selected_cap: None,
            expanded: true,
            scroll: 0,
        }
    }

    /// Expand or collapse the selected plugin's command (capability) list.
    pub fn set_expanded(&mut self, expanded: bool) -> bool {
        if self.expanded == expanded {
            return false;
        }
        self.expanded = expanded;
        if !expanded {
            self.selected_cap = None;
        }
        true
    }

    pub fn toggle_expanded(&mut self) -> bool {
        self.set_expanded(!self.expanded)
    }

    pub fn sync_entries(&mut self, entries: Vec<PluginEntryView>) {
        self.entries = entries;
        if self.entries.is_empty() {
            self.selected = 0;
            self.selected_cap = None;
            self.expanded = true;
            self.scroll = 0;
            return;
        }
        self.selected = self.selected.min(self.entries.len() - 1);
        let caps = self.entries[self.selected].capabilities.len();
        self.selected_cap = self.selected_cap.filter(|c| *c < caps);
    }

    pub fn move_selection(&mut self, up: bool) -> bool {
        let Some(entry) = self.entries.get(self.selected) else {
            return false;
        };
        let caps_len = entry.capabilities.len();
        let old_plugin = self.selected;
        let old_cap = self.selected_cap;
        let old_expanded = self.expanded;
        if up {
            match self.selected_cap {
                Some(0) => self.selected_cap = None,
                Some(cap) => self.selected_cap = Some(cap - 1),
                None => {
                    if self.selected > 0 {
                        self.selected -= 1;
                        let prev_caps = self.entries[self.selected].capabilities.len();
                        self.selected_cap = if prev_caps > 0 {
                            Some(prev_caps - 1)
                        } else {
                            None
                        };
                    } else {
                        self.selected = self.entries.len().saturating_sub(1);
                        let last_caps = self.entries[self.selected].capabilities.len();
                        self.selected_cap = if last_caps > 0 {
                            Some(last_caps - 1)
                        } else {
                            None
                        };
                    }
                    self.expanded = true;
                }
            }
        } else {
            match self.selected_cap {
                Some(cap) if cap + 1 < caps_len => self.selected_cap = Some(cap + 1),
                None if caps_len > 0 && self.expanded => self.selected_cap = Some(0),
                _ => {
                    if self.selected + 1 < self.entries.len() {
                        self.selected += 1;
                        self.selected_cap = None;
                    } else {
                        self.selected = 0;
                        self.selected_cap = None;
                    }
                    self.expanded = true;
                }
            }
        }
        old_plugin != self.selected || old_cap != self.selected_cap || old_expanded != self.expanded
    }

    pub fn activate_selected(&mut self) -> Option<PluginManagerAction> {
        let entry = self.entries.get_mut(self.selected)?;
        let id = entry.id.clone();
        if let Some(cap_idx) = self.selected_cap {
            let cap = entry.capabilities.get_mut(cap_idx)?;
            cap.granted = !cap.granted;
            Some(PluginManagerAction::ToggleGrant {
                id,
                spec: cap.spec.clone(),
                granted: cap.granted,
            })
        } else {
            entry.enabled = !entry.enabled;
            let enabled = entry.enabled;
            Some(PluginManagerAction::ToggleEnabled { id, enabled })
        }
    }
}

/// Animated selection highlight (150ms, GridWithGroup.qml Behavior).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HighlightState {
    pub from: Rect,
    pub to: Rect,
    pub alpha_from: f32,
    pub alpha_to: f32,
    pub progress: f32,
}

/// Hoverable buttons with alternate reference artwork.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoverTarget {
    Lock,
    Shutdown,
    Clear,
    Pin(usize),
    SocialAuth(usize),
}

/// Application state shared between the platform event loop and renderer.
#[derive(Debug, Clone)]
pub struct UiState {
    pub active_tab: Tab,
    pub popup_open: bool,
    pub search_query: String,
    /// Caret position in `search_query` (character index).
    pub search_cursor: usize,
    /// Selection anchor in `search_query` when a range is selected.
    pub search_sel_anchor: Option<usize>,
    pub background_opacity: f32,
    pub apps: Vec<LauncherItem>,
    pub recent_apps: Vec<LauncherItem>,
    pub places: Vec<LauncherItem>,
    pub documents: Vec<LauncherItem>,
    pub search: SearchResults,
    pub timeline_days: Vec<DayGroup>,
    pub timeline_enabled: bool,
    pub timeline_filter: TimelineFilter,
    pub timeline_index: usize,
    pub timeline_view: TimelineView,
    pub timeline_dropdown: Option<TimelineDropdown>,
    /// Previous dropdown while its 100ms height collapse animates
    /// (`DropFilterBox.qml` transitions from "open" to "current").
    pub timeline_dropdown_prev: Option<TimelineDropdown>,
    pub timeline_dropdown_blend: f32,
    pub timeline_social_filter: usize,
    pub social_stub_notice: bool,
    /// Local-only stub authorization state for VKontakte / Facebook (no
    /// network or OAuth; toggled by the Login/Logout buttons).
    pub social_authorized: [bool; 2],
    /// 100ms press shrink factor of the authorization cards (1 = normal,
    /// 0 = pressed; `SocialAuthorization.qml` state transition on press).
    pub social_press_scale: [f32; 2],
    /// Draft title while renaming the open stack popup (None = not editing).
    pub popup_title_edit: Option<String>,
    /// Caret position (character index) and selection anchor for the popup
    /// title TextInput.
    pub popup_title_cursor: usize,
    pub popup_title_sel_anchor: Option<usize>,
    /// Current keyboard-selected item in the active grid (flattened index).
    pub selected_item: usize,
    pub tab_transition: Option<TabTransition>,
    pub tooltip: Option<TooltipData>,
    pub stack_popup: Option<StackPopup>,
    /// Grid selection to restore when the stack popup closes (the stack icon
    /// that was activated), matching the reference grid focus behaviour.
    pub popup_restore_selection: Option<usize>,
    pub drag_highlight: Option<Rect>,
    pub user_name: String,
    /// Selection highlight animation and last known target rect.
    pub highlight: Option<HighlightState>,
    pub highlight_target: Option<Rect>,
    /// Window fade-in (500ms) and popup darkener fade (200ms).
    pub window_fade: f32,
    pub popup_dim: f32,
    pub popup_closing: bool,
    /// Tooltip fade (300ms).
    pub tooltip_alpha: f32,
    pub tooltip_closing: bool,
    /// Hovered/pressed buttons and hovered grid item.
    pub hover: Option<HoverTarget>,
    pub hover_prev: Option<HoverTarget>,
    pub hover_blend: f32,
    pub hover_item: Option<(ItemSource, usize)>,
    pub pressed: Option<HoverTarget>,
    /// Popup panel height reveal animation (0..1, 250ms InOutQuad).
    pub popup_anim: f32,
    /// Recent Documents broom rotation animation (800ms total).
    pub clear_anim_active: bool,
    pub clear_anim_ms: f32,
    pub clear_anim_done: bool,
    /// Plugin manager modal overlay.
    pub plugin_manager: Option<PluginManagerState>,
    /// Current horizontal grid page of the active tab (reference ListView pages).
    pub page: usize,
    pub page_transition: Option<PageTransition>,
    /// Interactive mouse swipe/flick between pages (active while dragging or
    /// while snapping after release).
    pub page_scroll: Option<PageScroll>,
    /// Interactive mouse swipe/flick of TimeFrame days (cloud/gallery).
    pub timeline_scroll: Option<TimelineScroll>,
    /// Floating dragged icon and its lift/drop/removal animations.
    pub drag_visual: Option<DragVisual>,
    /// Reflow animations of grid cells keyed by `storage_id`.
    pub cell_moves: HashMap<String, CellMove>,
    /// Set on window show so the runtime reloads dynamic data sources.
    pub refresh_pending: bool,
    /// 300ms opacity animation values for Recent Applications pin icons.
    pub pin_alphas: HashMap<String, f32>,
    /// 200ms ColorAnimation state for page dots.
    pub page_dot_prev: usize,
    pub page_dot_blend: f32,
    /// 200ms color transition state for bottom tab labels.
    pub tab_label_prev: usize,
    pub tab_label_blend: f32,
    /// 300ms slide animation of the TimeScale month highlight.
    pub month_scale_current: Option<(i32, u32)>,
    pub month_scale_prev: Option<(i32, u32)>,
    pub month_scale_blend: f32,
    /// Inline video playback state (`Video.qml`): active tile path, paused
    /// flag and the 300ms control-icon hover opacity.
    pub video_path: Option<PathBuf>,
    pub video_paused: bool,
    pub video_control_alpha: f32,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            active_tab: Tab::Welcome,
            popup_open: false,
            search_query: String::new(),
            search_cursor: 0,
            search_sel_anchor: None,
            background_opacity: 0.5,
            apps: Vec::new(),
            recent_apps: Vec::new(),
            places: Vec::new(),
            documents: Vec::new(),
            search: SearchResults::default(),
            timeline_days: Vec::new(),
            timeline_enabled: true,
            timeline_filter: TimelineFilter::Local,
            timeline_index: 0,
            timeline_view: TimelineView::Cloud,
            timeline_dropdown: None,
            timeline_dropdown_prev: None,
            timeline_dropdown_blend: 1.0,
            timeline_social_filter: 0,
            social_stub_notice: false,
            social_authorized: [false, false],
            social_press_scale: [1.0, 1.0],
            popup_title_edit: None,
            popup_title_cursor: 0,
            popup_title_sel_anchor: None,
            selected_item: 0,
            tab_transition: None,
            tooltip: None,
            stack_popup: None,
            popup_restore_selection: None,
            drag_highlight: None,
            user_name: String::new(),
            highlight: None,
            highlight_target: None,
            window_fade: 1.0,
            popup_dim: 0.0,
            popup_closing: false,
            tooltip_alpha: 0.0,
            tooltip_closing: false,
            hover: None,
            hover_prev: None,
            hover_blend: 1.0,
            hover_item: None,
            pressed: None,
            popup_anim: 0.0,
            clear_anim_active: false,
            clear_anim_ms: 0.0,
            clear_anim_done: false,
            plugin_manager: None,
            page: 0,
            page_transition: None,
            page_scroll: None,
            timeline_scroll: None,
            drag_visual: None,
            cell_moves: HashMap::new(),
            refresh_pending: false,
            pin_alphas: HashMap::new(),
            page_dot_prev: 0,
            page_dot_blend: 1.0,
            tab_label_prev: 1,
            tab_label_blend: 1.0,
            month_scale_current: None,
            month_scale_prev: None,
            month_scale_blend: 1.0,
            video_path: None,
            video_paused: false,
            video_control_alpha: 0.0,
        }
    }
}

/// Decoded images and text layout state used by the software renderer.
#[derive(Default)]
pub struct UiAssets {
    /// Background image already scaled to the window size.
    pub background: Option<Image>,
    /// Original background image; scaled on demand by `ensure_background_size`.
    pub background_source: Option<Image>,
    /// Decoded application icons keyed by icon name.
    pub icons: BTreeMap<String, Image>,
    /// Named reference assets (`user_face`, `tab_button.png`, ...).
    pub named: BTreeMap<String, Image>,
    /// Decoded timeline previews keyed by activity path.
    pub previews: BTreeMap<std::path::PathBuf, Image>,
    /// Recent-document thumbnails keyed by destination URL.
    pub doc_previews: BTreeMap<String, Image>,
    /// Latest decoded inline-video frame and the path it belongs to.
    pub video_frame: Option<(PathBuf, Image)>,
    /// Translation catalog for the current locale (`r11-launcher` domain).
    pub catalog: r11_i18n::Catalog,
    text: Mutex<Option<TextRenderer>>,
    scaled_cache: Mutex<HashMap<(String, u32, u32), Arc<Image>>>,
}

struct CachedText {
    mask: Image,
    margin: i32,
    width: i32,
}

type MeasureKey = (String, u32, Option<i32>, bool);
type WrapKey = (String, u32, i32, usize, bool);

struct TextRenderer {
    font_system: cosmic_text::FontSystem,
    swash_cache: cosmic_text::SwashCache,
    family: Option<String>,
    measure_cache: HashMap<MeasureKey, (i32, i32)>,
    wrap_cache: HashMap<WrapKey, Vec<String>>,
    clip_cache: HashMap<(String, u32, i32, bool), String>,
    draw_cache: HashMap<(String, u32, bool), CachedText>,
}

fn text_key(text: &str, font_size: f32, bold: bool) -> (String, u32, bool) {
    (text.to_string(), (font_size * 100.0).round() as u32, bold)
}

impl TextRenderer {
    fn new() -> Self {
        Self::from_font_system(cosmic_text::FontSystem::new())
    }

    fn from_font_system(mut font_system: cosmic_text::FontSystem) -> Self {
        // Bundle Liberation Sans (Latin/Greek/Cyrillic) so text rendering
        // works deterministically even without system fonts and never leaves
        // Cyrillic labels blank.
        {
            let db = font_system.db_mut();
            db.load_font_data(
                include_bytes!("../../../assets/fonts/LiberationSans-Regular.ttf").to_vec(),
            );
            db.load_font_data(
                include_bytes!("../../../assets/fonts/LiberationSans-Bold.ttf").to_vec(),
            );
            db.set_sans_serif_family("Liberation Sans");
            db.set_serif_family("Liberation Sans");
            db.set_monospace_family("Liberation Sans");
        }
        let available = |name: &str| {
            font_system.db().faces().any(|face| {
                face.families
                    .iter()
                    .any(|(fam, _)| fam.eq_ignore_ascii_case(name))
            })
        };
        let family = r11_icons::kde_font_family().filter(|name| available(name));
        Self {
            font_system,
            swash_cache: cosmic_text::SwashCache::new(),
            family,
            measure_cache: HashMap::new(),
            wrap_cache: HashMap::new(),
            clip_cache: HashMap::new(),
            draw_cache: HashMap::new(),
        }
    }

    fn buffer(
        &mut self,
        text: &str,
        font_size: f32,
        width: Option<f32>,
        bold: bool,
    ) -> cosmic_text::Buffer {
        let metrics = cosmic_text::Metrics::new(font_size, (font_size * 1.3).ceil());
        let mut buffer = cosmic_text::Buffer::new(&mut self.font_system, metrics);
        buffer.set_size(&mut self.font_system, width, None);
        let family = self.family.clone();
        let attrs = match family.as_deref() {
            Some(name) if !name.is_empty() => {
                cosmic_text::Attrs::new().family(cosmic_text::Family::Name(name))
            }
            _ => cosmic_text::Attrs::new().family(cosmic_text::Family::SansSerif),
        };
        let attrs = if bold {
            attrs.weight(cosmic_text::Weight::BOLD)
        } else {
            attrs.weight(cosmic_text::Weight::NORMAL)
        };
        buffer.set_text(
            &mut self.font_system,
            text,
            &attrs,
            cosmic_text::Shaping::Advanced,
        );
        buffer.shape_until_scroll(&mut self.font_system, false);
        buffer
    }

    fn measure(
        &mut self,
        text: &str,
        font_size: f32,
        max_width: Option<f32>,
        bold: bool,
    ) -> (i32, i32) {
        if text.is_empty() {
            return (0, 0);
        }
        let key = (
            text.to_string(),
            (font_size * 100.0).round() as u32,
            max_width.map(|w| w.round() as i32),
            bold,
        );
        if let Some(hit) = self.measure_cache.get(&key) {
            return *hit;
        }
        let buffer = self.buffer(text, font_size, max_width, bold);
        let mut width: f32 = 0.0;
        let mut height: f32 = 0.0;
        for run in buffer.layout_runs() {
            width = width.max(run.line_w);
            height = height.max(run.line_top + run.line_height);
        }
        let result = (width.ceil() as i32, height.ceil() as i32);
        if self.measure_cache.len() > 4096 {
            self.measure_cache.clear();
        }
        self.measure_cache.insert(key, result);
        result
    }

    fn clip(&mut self, text: &str, font_size: f32, max_width: i32, bold: bool) -> String {
        let key = (
            text.to_string(),
            (font_size * 100.0).round() as u32,
            max_width,
            bold,
        );
        if let Some(hit) = self.clip_cache.get(&key) {
            return hit.clone();
        }
        let mut clipped = text.to_string();
        while !clipped.is_empty() && self.measure(&clipped, font_size, None, bold).0 > max_width {
            clipped.pop();
        }
        if self.clip_cache.len() > 2048 {
            self.clip_cache.clear();
        }
        self.clip_cache.insert(key, clipped.clone());
        clipped
    }

    fn wrap(
        &mut self,
        text: &str,
        font_size: f32,
        max_width: i32,
        max_lines: usize,
        bold: bool,
    ) -> Vec<String> {
        if max_width <= 0 || max_lines == 0 {
            return Vec::new();
        }
        let key = (
            text.to_string(),
            (font_size * 100.0).round() as u32,
            max_width,
            max_lines,
            bold,
        );
        if let Some(hit) = self.wrap_cache.get(&key) {
            return hit.clone();
        }
        let mut lines = Vec::new();
        let mut current = String::new();
        for word in text.split_whitespace() {
            let candidate = if current.is_empty() {
                word.to_string()
            } else {
                format!("{current} {word}")
            };
            if self.measure(&candidate, font_size, None, bold).0 <= max_width {
                current = candidate;
            } else {
                if !current.is_empty() {
                    lines.push(std::mem::take(&mut current));
                    if lines.len() >= max_lines {
                        break;
                    }
                }
                current = self.clip(word, font_size, max_width, bold);
            }
        }
        if !current.is_empty() && lines.len() < max_lines {
            lines.push(current);
        }
        if self.wrap_cache.len() > 2048 {
            self.wrap_cache.clear();
        }
        self.wrap_cache.insert(key, lines.clone());
        lines
    }

    #[allow(clippy::too_many_arguments)]
    fn draw(
        &mut self,
        img: &mut Image,
        x: i32,
        y: i32,
        text: &str,
        font_size: f32,
        color: Color,
        bold: bool,
    ) -> i32 {
        if text.is_empty() {
            return 0;
        }
        let key = text_key(text, font_size, bold);
        if !self.draw_cache.contains_key(&key) {
            let buffer = self.buffer(text, font_size, None, bold);
            let mut max_w: f32 = 0.0;
            let mut max_h: f32 = 0.0;
            for run in buffer.layout_runs() {
                max_w = max_w.max(run.line_w);
                max_h = max_h.max(run.line_top + run.line_height);
            }
            let margin = 4i32;
            let w = (max_w.ceil() as i32 + margin * 2).max(1);
            let h = (max_h.ceil() as i32 + margin * 2).max(1);
            let mut mask = Image::new(w as u32, h as u32);
            {
                let font_system = &mut self.font_system;
                let cache = &mut self.swash_cache;
                let white = cosmic_text::Color::rgba(255, 255, 255, 255);
                buffer.draw(font_system, cache, white, |gx, gy, gw, gh, c| {
                    let (_, _, _, a) = c.as_rgba_tuple();
                    if a == 0 {
                        return;
                    }
                    for dy in 0..gh as i32 {
                        for dx in 0..gw as i32 {
                            let px = gx + dx + margin;
                            let py = gy + dy + margin;
                            if px >= 0 && py >= 0 && px < w && py < h {
                                let idx = ((py as u32 * w as u32 + px as u32) * 4) as usize;
                                if a > mask.pixels[idx + 3] {
                                    mask.pixels[idx] = 255;
                                    mask.pixels[idx + 1] = 255;
                                    mask.pixels[idx + 2] = 255;
                                    mask.pixels[idx + 3] = a;
                                }
                            }
                        }
                    }
                });
            }
            let width = max_w.ceil() as i32;
            if self.draw_cache.len() > 2048 {
                self.draw_cache.clear();
            }
            self.draw_cache.insert(
                key.clone(),
                CachedText {
                    mask,
                    margin,
                    width,
                },
            );
        }
        let Some(cached) = self.draw_cache.get(&key) else {
            return 0;
        };
        let w = cached.mask.width as i32;
        let h = cached.mask.height as i32;
        let dx0 = x - cached.margin;
        let dy0 = y - cached.margin;
        let color_a = color.a as u32;
        for sy in 0..h {
            let ty = dy0 + sy;
            if ty < 0 || ty >= img.height as i32 {
                continue;
            }
            for sx in 0..w {
                let tx = dx0 + sx;
                if tx < 0 || tx >= img.width as i32 {
                    continue;
                }
                let a = cached.mask.pixels[((sy * w + sx) * 4 + 3) as usize] as u32;
                if a == 0 {
                    continue;
                }
                let a = (a * color_a / 255) as u8;
                img.blend_pixel(
                    tx as u32,
                    ty as u32,
                    Color {
                        r: color.r,
                        g: color.g,
                        b: color.b,
                        a,
                    },
                );
            }
        }
        cached.width
    }
}

fn scale_to_px(scale: i32) -> f32 {
    match scale {
        1 => 13.0,
        2 => 20.0,
        other => 8.0 + 6.0 * other as f32,
    }
}

impl UiAssets {
    fn with_text<R>(&self, f: impl FnOnce(&mut TextRenderer) -> R) -> R {
        let mut guard = self.text.lock().unwrap_or_else(|e| e.into_inner());
        let renderer = guard.get_or_insert_with(TextRenderer::new);
        f(renderer)
    }

    pub fn text_width_px(&self, text: &str, font_size: f32, bold: bool) -> i32 {
        self.with_text(|t| t.measure(text, font_size, None, bold).0)
    }

    pub fn text_width(&self, text: &str, scale: i32) -> i32 {
        self.text_width_px(text, scale_to_px(scale), false)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_text_px(
        &self,
        img: &mut Image,
        x: i32,
        y: i32,
        text: &str,
        font_size: f32,
        color: Color,
        bold: bool,
    ) -> i32 {
        self.with_text(|t| t.draw(img, x, y, text, font_size, color, bold))
    }

    pub fn draw_text(
        &self,
        img: &mut Image,
        x: i32,
        y: i32,
        text: &str,
        scale: i32,
        color: Color,
    ) -> i32 {
        self.draw_text_px(img, x, y, text, scale_to_px(scale), color, false)
    }

    pub fn clip_text(&self, text: &str, font_size: f32, max_width: i32, bold: bool) -> String {
        self.with_text(|t| t.clip(text, font_size, max_width, bold))
    }

    /// Word-wrap text into at most `max_lines` lines of `max_width` pixels.
    pub fn wrap_text(
        &self,
        text: &str,
        font_size: f32,
        max_width: i32,
        max_lines: usize,
        bold: bool,
    ) -> Vec<String> {
        self.with_text(|t| t.wrap(text, font_size, max_width, max_lines, bold))
    }

    /// Cache a scaled copy of an image by key/size to avoid per-frame resizes.
    pub fn scaled_cached(&self, key: &str, src: &Image, width: u32, height: u32) -> Arc<Image> {
        let cache_key = (key.to_string(), width.max(1), height.max(1));
        let mut guard = self.scaled_cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(hit) = guard.get(&cache_key) {
            return hit.clone();
        }
        let scaled = if src.width == cache_key.1 && src.height == cache_key.2 {
            src.clone()
        } else {
            resize_exact(src, cache_key.1, cache_key.2)
        };
        let arc = Arc::new(scaled);
        if guard.len() > 4096 {
            guard.clear();
        }
        guard.insert(cache_key, arc.clone());
        arc
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_text_clipped_px(
        &self,
        img: &mut Image,
        x: i32,
        y: i32,
        text: &str,
        font_size: f32,
        color: Color,
        max_width: i32,
        bold: bool,
    ) -> i32 {
        if max_width <= 0 {
            return 0;
        }
        let clipped = self.clip_text(text, font_size, max_width, bold);
        self.draw_text_px(img, x, y, &clipped, font_size, color, bold)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_text_clipped(
        &self,
        img: &mut Image,
        x: i32,
        y: i32,
        text: &str,
        scale: i32,
        color: Color,
        max_width: i32,
    ) -> i32 {
        self.draw_text_clipped_px(img, x, y, text, scale_to_px(scale), color, max_width, false)
    }

    /// Scale `background_source` to the window size when needed.
    pub fn ensure_background_size(&mut self, width: u32, height: u32) {
        let Some(src) = &self.background_source else {
            return;
        };
        let matches = self
            .background
            .as_ref()
            .map(|b| b.width == width && b.height == height)
            .unwrap_or(false);
        if !matches {
            self.background = Some(resize_exact(src, width.max(1), height.max(1)));
        }
    }

    pub fn icon(&self, name: &str) -> Option<&Image> {
        if name.is_empty() {
            None
        } else {
            self.icons.get(name)
        }
    }

    pub fn preview(&self, path: &std::path::Path) -> Option<&Image> {
        self.previews.get(path)
    }

    pub fn doc_preview(&self, destination: &str) -> Option<&Image> {
        self.doc_previews.get(destination)
    }

    /// Translate a message id using the loaded catalog (falls back to msgid).
    pub fn tr(&self, msgid: &str) -> String {
        self.catalog.gettext(msgid).to_string()
    }
}

impl UiState {
    pub fn new(background_opacity: f32) -> Self {
        Self {
            background_opacity: background_opacity.clamp(0.0, 1.0),
            ..Self::default()
        }
    }

    pub fn set_tab(&mut self, index: usize) -> bool {
        if let Some(tab) = Tab::from_index(index) {
            if self.active_tab != tab {
                self.tab_label_prev = self.active_tab.index();
                self.tab_label_blend = 0.0;
                self.active_tab = tab;
                self.selected_item = 0;
                self.page = 0;
                self.page_transition = None;
                self.page_scroll = None;
                self.timeline_scroll = None;
                self.drag_visual = None;
                self.cell_moves.clear();
                self.popup_restore_selection = None;
                self.close_popup_immediate();
                return true;
            }
        }
        false
    }

    /// Track the month of the currently centered TimeFrame day and advance
    /// the 300ms highlight slide (`TimeScale.qml` Behavior on x).
    pub fn sync_timeline_month_scale(&mut self, dt_ms: f32) -> bool {
        let days = timeline_filtered_days(self);
        let visible = timeline_display_index(self, days.len());
        let month = days.get(visible).map(|d| (d.date.0, d.date.1));
        let mut changed = false;
        if month != self.month_scale_current {
            self.month_scale_prev = self.month_scale_current;
            self.month_scale_current = month;
            self.month_scale_blend = 0.0;
            changed = true;
        } else if self.month_scale_blend < 1.0 {
            self.month_scale_blend = (self.month_scale_blend + dt_ms.max(0.0) / 300.0).min(1.0);
            changed = true;
        }
        changed
    }

    /// Advance the 300ms pin opacity and 200ms page-dot/tab-label color
    /// animations. Returns `true` while values changed.
    pub fn advance_ui_animations(&mut self, dt_ms: f32) -> bool {
        let mut changed = false;
        let step = dt_ms.max(0.0) / 300.0;
        let mut desired: Vec<(String, f32)> = Vec::new();
        for (idx, item) in self.recent_apps.iter().enumerate() {
            let hovered = self.hover_item == Some((ItemSource::RecentApps, idx));
            let target = if item.pinned == Some(true) || hovered {
                1.0
            } else {
                0.0
            };
            desired.push((item.storage_id.clone(), target));
        }
        for (id, target) in desired {
            let initial = self
                .recent_apps
                .iter()
                .find(|item| item.storage_id == id)
                .map(|item| if item.pinned == Some(true) { 1.0 } else { 0.0 })
                .unwrap_or(0.0);
            let current = self.pin_alphas.get(&id).copied().unwrap_or(initial);
            let next = if current < target {
                (current + step).min(target)
            } else if current > target {
                (current - step).max(target)
            } else {
                current
            };
            if (next - current).abs() > 0.0001 {
                changed = true;
            }
            self.pin_alphas.insert(id, next);
        }
        let valid: std::collections::HashSet<String> = self
            .recent_apps
            .iter()
            .map(|i| i.storage_id.clone())
            .collect();
        let before = self.pin_alphas.len();
        self.pin_alphas.retain(|k, _| valid.contains(k));
        if self.pin_alphas.len() != before {
            changed = true;
        }
        if self.page_dot_blend < 1.0 {
            self.page_dot_blend = (self.page_dot_blend + dt_ms.max(0.0) / 200.0).min(1.0);
            changed = true;
        }
        if self.tab_label_blend < 1.0 {
            self.tab_label_blend = (self.tab_label_blend + dt_ms.max(0.0) / 200.0).min(1.0);
            changed = true;
        }
        // 100ms press shrink/grow of the social authorization cards.
        for i in 0..self.social_press_scale.len() {
            let target = if self.pressed == Some(HoverTarget::SocialAuth(i)) {
                0.0
            } else {
                1.0
            };
            let current = self.social_press_scale[i];
            let step = dt_ms.max(0.0) / 100.0;
            let next = if current < target {
                (current + step).min(target)
            } else if current > target {
                (current - step).max(target)
            } else {
                current
            };
            if (next - current).abs() > 0.0001 {
                self.social_press_scale[i] = next;
                changed = true;
            }
        }
        // 300ms control-icon hover fade for the active inline video tile.
        if self.video_path.is_some() {
            let hovered = match &self.hover_item {
                Some((
                    ItemSource::Timeline {
                        day_index,
                        activity_index,
                    },
                    _,
                )) => {
                    let days = timeline_filtered_days(self);
                    days.get(*day_index)
                        .and_then(|d| d.activities.get(*activity_index))
                        .map(|a| Some(&a.path) == self.video_path.as_ref())
                        .unwrap_or(false)
                }
                _ => false,
            };
            let target = if hovered { 1.0 } else { 0.0 };
            let current = self.video_control_alpha;
            let step = dt_ms.max(0.0) / 300.0;
            let next = if current < target {
                (current + step).min(target)
            } else if current > target {
                (current - step).max(target)
            } else {
                current
            };
            if (next - current).abs() > 0.0001 {
                self.video_control_alpha = next;
                changed = true;
            }
        }
        changed
    }

    // ---------------- Search text editing (TextInput parity) ----------------

    pub fn search_char_count(&self) -> usize {
        self.search_query.chars().count()
    }

    fn search_byte_index(&self, char_idx: usize) -> usize {
        self.search_query
            .char_indices()
            .nth(char_idx)
            .map(|(i, _)| i)
            .unwrap_or(self.search_query.len())
    }

    pub fn search_prefix(&self, char_idx: usize) -> &str {
        let byte = self.search_byte_index(char_idx.min(self.search_char_count()));
        &self.search_query[..byte]
    }

    pub fn search_clamp_cursor(&mut self) {
        let count = self.search_char_count();
        self.search_cursor = self.search_cursor.min(count);
        if let Some(anchor) = self.search_sel_anchor {
            let anchor = anchor.min(count);
            self.search_sel_anchor = if anchor == self.search_cursor {
                None
            } else {
                Some(anchor)
            };
        }
    }

    /// Selected character range `(start, end)` when non-empty.
    pub fn search_selection(&self) -> Option<(usize, usize)> {
        let anchor = self.search_sel_anchor?;
        let count = self.search_char_count();
        let cursor = self.search_cursor.min(count);
        let anchor = anchor.min(count);
        if anchor == cursor {
            None
        } else if anchor < cursor {
            Some((anchor, cursor))
        } else {
            Some((cursor, anchor))
        }
    }

    pub fn search_selected_text(&self) -> Option<String> {
        let (start, end) = self.search_selection()?;
        let bs = self.search_byte_index(start);
        let be = self.search_byte_index(end);
        Some(self.search_query[bs..be].to_string())
    }

    pub fn search_delete_selection(&mut self) -> bool {
        let Some((start, end)) = self.search_selection() else {
            return false;
        };
        let bs = self.search_byte_index(start);
        let be = self.search_byte_index(end);
        self.search_query.replace_range(bs..be, "");
        self.search_cursor = start;
        self.search_sel_anchor = None;
        true
    }

    pub fn search_insert(&mut self, text: &str) -> bool {
        if text.is_empty() {
            return false;
        }
        self.search_delete_selection();
        let at = self.search_byte_index(self.search_cursor);
        self.search_query.insert_str(at, text);
        self.search_cursor += text.chars().count();
        self.search_sel_anchor = None;
        true
    }

    pub fn search_backspace(&mut self) -> bool {
        if self.search_delete_selection() {
            return true;
        }
        if self.search_cursor == 0 {
            return false;
        }
        let end = self.search_byte_index(self.search_cursor);
        let start = self.search_byte_index(self.search_cursor - 1);
        self.search_query.replace_range(start..end, "");
        self.search_cursor -= 1;
        true
    }

    pub fn search_delete_forward(&mut self) -> bool {
        if self.search_delete_selection() {
            return true;
        }
        let count = self.search_char_count();
        if self.search_cursor >= count {
            return false;
        }
        let start = self.search_byte_index(self.search_cursor);
        let end = self.search_byte_index(self.search_cursor + 1);
        self.search_query.replace_range(start..end, "");
        true
    }

    pub fn search_move_cursor(&mut self, delta: i32, extend: bool) {
        let count = self.search_char_count() as i32;
        let old = self.search_cursor.min(count as usize);
        if extend && self.search_sel_anchor.is_none() {
            self.search_sel_anchor = Some(old);
        }
        let next = (old as i32 + delta).clamp(0, count) as usize;
        self.search_cursor = next;
        if !extend || self.search_sel_anchor == Some(next) {
            self.search_sel_anchor = None;
        }
    }

    pub fn search_select_all(&mut self) {
        let count = self.search_char_count();
        if count == 0 {
            self.search_sel_anchor = None;
            self.search_cursor = 0;
        } else {
            self.search_sel_anchor = Some(0);
            self.search_cursor = count;
        }
    }

    pub fn search_set_cursor(&mut self, pos: usize, extend: bool) {
        let count = self.search_char_count();
        let pos = pos.min(count);
        if extend && self.search_sel_anchor.is_none() {
            self.search_sel_anchor = Some(self.search_cursor.min(count));
        } else if !extend {
            self.search_sel_anchor = None;
        }
        self.search_cursor = pos;
        if self.search_sel_anchor == Some(pos) {
            self.search_sel_anchor = None;
        }
    }

    pub fn reset_search(&mut self) {
        self.search_query.clear();
        self.search_cursor = 0;
        self.search_sel_anchor = None;
        self.search = SearchResults::default();
    }

    // ---------------- Popup group title editing ----------------

    pub fn begin_popup_title_edit(&mut self) {
        if let Some(popup) = &self.stack_popup {
            let title = popup.title.clone();
            self.popup_title_cursor = title.chars().count();
            self.popup_title_sel_anchor = None;
            self.popup_title_edit = Some(title);
        }
    }

    pub fn popup_title_char_count(&self) -> usize {
        self.popup_title_edit
            .as_deref()
            .map(|s| s.chars().count())
            .unwrap_or(0)
    }

    fn popup_title_byte_index(&self, char_idx: usize) -> usize {
        self.popup_title_edit
            .as_deref()
            .and_then(|text| text.char_indices().nth(char_idx).map(|(i, _)| i))
            .unwrap_or_else(|| self.popup_title_edit.as_deref().map(str::len).unwrap_or(0))
    }

    pub fn popup_title_prefix(&self, char_idx: usize) -> &str {
        let count = self.popup_title_char_count();
        let byte = self.popup_title_byte_index(char_idx.min(count));
        self.popup_title_edit
            .as_deref()
            .map(|text| &text[..byte])
            .unwrap_or("")
    }

    pub fn popup_title_selection(&self) -> Option<(usize, usize)> {
        let anchor = self.popup_title_sel_anchor?;
        let count = self.popup_title_char_count();
        let cursor = self.popup_title_cursor.min(count);
        let anchor = anchor.min(count);
        if anchor == cursor {
            None
        } else if anchor < cursor {
            Some((anchor, cursor))
        } else {
            Some((cursor, anchor))
        }
    }

    pub fn popup_title_selected_text(&self) -> Option<String> {
        let (start, end) = self.popup_title_selection()?;
        let bs = self.popup_title_byte_index(start);
        let be = self.popup_title_byte_index(end);
        self.popup_title_edit
            .as_deref()
            .map(|text| text[bs..be].to_string())
    }

    pub fn popup_title_delete_selection(&mut self) -> bool {
        let Some((start, end)) = self.popup_title_selection() else {
            return false;
        };
        let bs = self.popup_title_byte_index(start);
        let be = self.popup_title_byte_index(end);
        if let Some(text) = self.popup_title_edit.as_mut() {
            text.replace_range(bs..be, "");
        }
        self.popup_title_cursor = start;
        self.popup_title_sel_anchor = None;
        true
    }

    pub fn popup_title_insert(&mut self, text: &str) -> bool {
        if text.is_empty() || self.popup_title_edit.is_none() {
            return false;
        }
        self.popup_title_delete_selection();
        let at = self.popup_title_byte_index(self.popup_title_cursor);
        if let Some(draft) = self.popup_title_edit.as_mut() {
            draft.insert_str(at, text);
        }
        self.popup_title_cursor += text.chars().count();
        self.popup_title_sel_anchor = None;
        true
    }

    pub fn popup_title_backspace(&mut self) -> bool {
        if self.popup_title_delete_selection() {
            return true;
        }
        if self.popup_title_cursor == 0 || self.popup_title_edit.is_none() {
            return false;
        }
        let end = self.popup_title_byte_index(self.popup_title_cursor);
        let start = self.popup_title_byte_index(self.popup_title_cursor - 1);
        if let Some(draft) = self.popup_title_edit.as_mut() {
            draft.replace_range(start..end, "");
        }
        self.popup_title_cursor -= 1;
        true
    }

    pub fn popup_title_delete_forward(&mut self) -> bool {
        if self.popup_title_delete_selection() {
            return true;
        }
        let count = self.popup_title_char_count();
        if self.popup_title_cursor >= count || self.popup_title_edit.is_none() {
            return false;
        }
        let start = self.popup_title_byte_index(self.popup_title_cursor);
        let end = self.popup_title_byte_index(self.popup_title_cursor + 1);
        if let Some(draft) = self.popup_title_edit.as_mut() {
            draft.replace_range(start..end, "");
        }
        true
    }

    pub fn popup_title_move_cursor(&mut self, delta: i32, extend: bool) {
        let count = self.popup_title_char_count() as i32;
        let old = self.popup_title_cursor.min(count as usize);
        if extend && self.popup_title_sel_anchor.is_none() {
            self.popup_title_sel_anchor = Some(old);
        }
        let next = (old as i32 + delta).clamp(0, count) as usize;
        self.popup_title_cursor = next;
        if !extend || self.popup_title_sel_anchor == Some(next) {
            self.popup_title_sel_anchor = None;
        }
    }

    pub fn popup_title_select_all(&mut self) {
        let count = self.popup_title_char_count();
        if count == 0 {
            self.popup_title_sel_anchor = None;
            self.popup_title_cursor = 0;
        } else {
            self.popup_title_sel_anchor = Some(0);
            self.popup_title_cursor = count;
        }
    }

    pub fn popup_title_set_cursor(&mut self, pos: usize, extend: bool) {
        let count = self.popup_title_char_count();
        let old = self.popup_title_cursor.min(count);
        let pos = pos.min(count);
        if extend && self.popup_title_sel_anchor.is_none() {
            self.popup_title_sel_anchor = Some(old);
        } else if !extend {
            self.popup_title_sel_anchor = None;
        }
        self.popup_title_cursor = pos;
        if self.popup_title_sel_anchor == Some(pos) {
            self.popup_title_sel_anchor = None;
        }
    }

    /// Close the application-stack popup immediately and clear any drag highlight.
    pub fn close_popup_immediate(&mut self) {
        self.popup_open = false;
        self.stack_popup = None;
        self.popup_title_edit = None;
        self.popup_title_cursor = 0;
        self.popup_title_sel_anchor = None;
        self.popup_closing = false;
        self.popup_dim = 0.0;
        self.popup_anim = 0.0;
        self.drag_highlight = None;
        if let Some(selection) = self.popup_restore_selection.take() {
            self.selected_item = selection;
        }
    }

    /// Open the stack popup and start its 200ms darkener fade-in.
    pub fn open_popup(&mut self, popup: StackPopup) {
        if self.popup_restore_selection.is_none() {
            self.popup_restore_selection = Some(self.selected_item);
        }
        self.stack_popup = Some(popup);
        self.popup_title_edit = None;
        self.popup_title_cursor = 0;
        self.popup_title_sel_anchor = None;
        self.popup_open = true;
        self.popup_closing = false;
        self.popup_dim = 0.0;
        self.popup_anim = 0.0;
        self.selected_item = 0;
        self.drag_highlight = None;
        self.hover = None;
        self.hover_prev = None;
        self.hover_blend = 1.0;
        self.hover_item = None;
        self.pressed = None;
        self.tooltip = None;
        self.tooltip_alpha = 0.0;
        self.tooltip_closing = false;
    }

    /// Close the stack popup with a 200ms darkener fade-out and 250ms height
    /// collapse.
    pub fn close_popup(&mut self) {
        self.drag_highlight = None;
        if self.popup_open || self.stack_popup.is_some() {
            if let Some(selection) = self.popup_restore_selection.take() {
                self.selected_item = selection;
            }
            self.popup_open = false;
            self.popup_closing = true;
            self.popup_dim = self.popup_dim.clamp(0.0, 1.0);
            self.popup_anim = self.popup_anim.clamp(0.0, 1.0);
        }
    }

    fn cleanup_popup_close(&mut self) {
        if self.popup_closing && self.popup_dim <= 0.0 && self.popup_anim <= 0.0 {
            self.popup_closing = false;
            self.stack_popup = None;
        }
    }

    /// Advance the popup darkener animation by `dt_ms` (200ms).
    pub fn advance_popup_dim(&mut self, dt_ms: f32) -> bool {
        if self.popup_open {
            if self.popup_dim < 1.0 {
                self.popup_dim = (self.popup_dim + dt_ms.max(0.0) / 200.0).min(1.0);
                return true;
            }
            false
        } else if self.popup_closing {
            self.popup_dim = (self.popup_dim - dt_ms.max(0.0) / 200.0).max(0.0);
            self.cleanup_popup_close();
            true
        } else {
            false
        }
    }

    /// Advance the popup panel height reveal/collapse by `dt_ms` (250ms).
    pub fn advance_popup_anim(&mut self, dt_ms: f32) -> bool {
        if self.popup_open {
            if self.popup_anim < 1.0 {
                self.popup_anim = (self.popup_anim + dt_ms.max(0.0) / 250.0).min(1.0);
                return true;
            }
            false
        } else if self.popup_closing {
            if self.popup_anim > 0.0 {
                self.popup_anim = (self.popup_anim - dt_ms.max(0.0) / 250.0).max(0.0);
                self.cleanup_popup_close();
                return true;
            }
            self.cleanup_popup_close();
            false
        } else {
            false
        }
    }

    /// Advance hover crossfade (100ms) between previous and current targets.
    pub fn advance_hover(&mut self, dt_ms: f32) -> bool {
        if self.hover_blend < 1.0 {
            self.hover_blend = (self.hover_blend + dt_ms.max(0.0) / 100.0).min(1.0);
            true
        } else {
            false
        }
    }

    /// Opacity (0..1) of a hover image for the current/previous hover target.
    pub fn hover_alpha(&self, target: HoverTarget) -> f32 {
        let blend = self.hover_blend.clamp(0.0, 1.0);
        if self.hover == Some(target) {
            blend
        } else if self.hover_prev == Some(target) {
            (1.0 - blend).max(0.0)
        } else {
            0.0
        }
    }

    /// Start the broom rotation animation before clearing recent documents.
    pub fn start_clear_animation(&mut self) {
        self.clear_anim_active = true;
        self.clear_anim_ms = 0.0;
        self.clear_anim_done = false;
    }

    /// Advance the broom rotation animation (250+150+250+150 ms).
    pub fn advance_clear_animation(&mut self, dt_ms: f32) -> bool {
        if !self.clear_anim_active {
            return false;
        }
        self.clear_anim_ms += dt_ms.max(0.0);
        if self.clear_anim_ms >= 800.0 {
            self.clear_anim_ms = 800.0;
            self.clear_anim_active = false;
            self.clear_anim_done = true;
        }
        true
    }

    /// Current broom rotation angle in degrees.
    pub fn clear_rotation_deg(&self) -> f32 {
        if !self.clear_anim_active {
            return 0.0;
        }
        let t = self.clear_anim_ms;
        if t < 250.0 {
            -90.0 * ease_in_out_quad(t / 250.0)
        } else if t < 400.0 {
            -90.0 + 90.0 * ease_in_out_quad((t - 250.0) / 150.0)
        } else if t < 650.0 {
            -90.0 * ease_in_out_quad((t - 400.0) / 250.0)
        } else {
            -90.0 + 90.0 * ease_in_out_quad((t - 650.0) / 150.0)
        }
    }

    /// Recompute the selection-highlight target and start a 150ms transition
    /// when it moved, appeared or disappeared.
    pub fn sync_highlight(&mut self, width: u32, height: u32) -> bool {
        if self.popup_closing {
            return false;
        }
        let target = selected_hit(self, width, height).map(|h| Rect {
            x: h.rect.x,
            y: h.rect.y,
            w: h.rect.w + 2,
            h: h.rect.h + 2,
        });
        if target == self.highlight_target {
            return false;
        }
        let current_rect = self.highlight_rect();
        let current_alpha = self.highlight_alpha();
        self.highlight_target = target;
        match (current_rect, target) {
            (Some(from), Some(to)) => {
                self.highlight = Some(HighlightState {
                    from,
                    to,
                    alpha_from: current_alpha,
                    alpha_to: 1.0,
                    progress: 0.0,
                });
                true
            }
            (Some(from), None) => {
                self.highlight = Some(HighlightState {
                    from,
                    to: from,
                    alpha_from: current_alpha,
                    alpha_to: 0.0,
                    progress: 0.0,
                });
                true
            }
            (None, Some(to)) => {
                self.highlight = Some(HighlightState {
                    from: to,
                    to,
                    alpha_from: 0.0,
                    alpha_to: 1.0,
                    progress: 0.0,
                });
                true
            }
            (None, None) => {
                self.highlight = None;
                false
            }
        }
    }

    /// Advance the highlight animation by `dt_ms` (150ms).
    pub fn advance_highlight(&mut self, dt_ms: f32) -> bool {
        let Some(h) = self.highlight.as_mut() else {
            return false;
        };
        h.progress += dt_ms.max(0.0) / 150.0;
        if h.progress >= 1.0 {
            let to = h.to;
            let alpha_to = h.alpha_to;
            self.highlight_target = if alpha_to > 0.0 { Some(to) } else { None };
            self.highlight = None;
        }
        true
    }

    /// Current interpolated selection highlight rect.
    pub fn highlight_rect(&self) -> Option<Rect> {
        if let Some(h) = &self.highlight {
            let t = h.progress.clamp(0.0, 1.0);
            Some(lerp_rect(h.from, h.to, t))
        } else {
            self.highlight_target
        }
    }

    /// Current interpolated selection highlight opacity.
    pub fn highlight_alpha(&self) -> f32 {
        if let Some(h) = &self.highlight {
            let t = h.progress.clamp(0.0, 1.0);
            h.alpha_from + (h.alpha_to - h.alpha_from) * t
        } else if self.highlight_target.is_some() {
            1.0
        } else {
            0.0
        }
    }

    /// Start the 500ms window fade-in.
    pub fn start_show_animation(&mut self) {
        self.window_fade = 0.0;
    }

    /// Advance the window fade-in by `dt_ms` (500ms).
    pub fn advance_window_fade(&mut self, dt_ms: f32) -> bool {
        if self.window_fade < 1.0 {
            self.window_fade = (self.window_fade + dt_ms.max(0.0) / 500.0).min(1.0);
            true
        } else {
            false
        }
    }

    /// Show a tooltip and start its 300ms fade-in.
    pub fn show_tooltip(&mut self, tip: TooltipData) {
        self.tooltip = Some(tip);
        self.tooltip_alpha = 0.0;
        self.tooltip_closing = false;
    }

    /// Start fading out the current tooltip (300ms).
    pub fn hide_tooltip(&mut self) {
        if self.tooltip.is_some() {
            self.tooltip_closing = true;
        }
    }

    /// Advance the tooltip fade by `dt_ms` (300ms).
    pub fn advance_tooltip(&mut self, dt_ms: f32) -> bool {
        if self.tooltip.is_none() {
            return false;
        }
        if self.tooltip_closing {
            self.tooltip_alpha = (self.tooltip_alpha - dt_ms.max(0.0) / 300.0).max(0.0);
            if self.tooltip_alpha <= 0.0 {
                self.tooltip_alpha = 0.0;
                self.tooltip_closing = false;
                self.tooltip = None;
            }
            true
        } else if self.tooltip_alpha < 1.0 {
            self.tooltip_alpha = (self.tooltip_alpha + dt_ms.max(0.0) / 300.0).min(1.0);
            true
        } else {
            false
        }
    }

    pub fn cycle_tab(&mut self, forward: bool) -> bool {
        let n = Tab::ALL.len();
        let idx = self.active_tab.index();
        let next = if forward {
            (idx + 1) % n
        } else {
            (idx + n - 1) % n
        };
        self.tab_label_prev = self.active_tab.index();
        self.tab_label_blend = 0.0;
        self.active_tab = Tab::ALL[next];
        self.selected_item = 0;
        self.page = 0;
        self.page_transition = None;
        self.page_scroll = None;
        self.timeline_scroll = None;
        self.pin_alphas.clear();
        self.drag_visual = None;
        self.cell_moves.clear();
        self.popup_restore_selection = None;
        self.close_popup_immediate();
        true
    }

    /// Switch tab with the reference 240ms horizontal slide transition.
    pub fn set_tab_animated(&mut self, index: usize) -> bool {
        if let Some(tab) = Tab::from_index(index) {
            if self.active_tab != tab {
                let from = self.active_tab;
                self.tab_label_prev = from.index();
                self.tab_label_blend = 0.0;
                self.active_tab = tab;
                self.selected_item = 0;
                self.page = 0;
                self.page_transition = None;
                self.page_scroll = None;
                self.timeline_scroll = None;
                self.drag_visual = None;
                self.cell_moves.clear();
                self.popup_restore_selection = None;
                self.close_popup_immediate();
                self.tab_transition = Some(TabTransition {
                    from,
                    to: tab,
                    progress: 0.0,
                    direction: if tab.index() as i32 > from.index() as i32 {
                        1
                    } else {
                        -1
                    },
                });
                return true;
            }
        }
        false
    }

    pub fn cycle_tab_animated(&mut self, forward: bool) -> bool {
        let n = Tab::ALL.len();
        let idx = self.active_tab.index();
        let next = if forward {
            (idx + 1) % n
        } else {
            (idx + n - 1) % n
        };
        self.set_tab_animated(next)
    }

    /// Advance the tab transition by `dt_ms`; returns `true` while animating
    /// (including the frame where the transition completes).
    pub fn advance_transition(&mut self, dt_ms: f32) -> bool {
        let Some(tr) = self.tab_transition.as_mut() else {
            return false;
        };
        tr.progress += dt_ms.max(0.0) / 240.0;
        if tr.progress >= 1.0 {
            self.tab_transition = None;
        }
        true
    }

    /// Switch the active tab page with the reference horizontal slide.
    pub fn set_page_animated(&mut self, page: usize) -> bool {
        if page == self.page {
            return false;
        }
        let from = self.page;
        self.page_dot_prev = from;
        self.page_dot_blend = 0.0;
        self.page = page;
        self.page_scroll = None;
        if self.drag_visual.is_none() {
            self.cell_moves.clear();
        }
        self.page_transition = Some(PageTransition {
            from,
            to: page,
            progress: 0.0,
            direction: if page > from { 1 } else { -1 },
        });
        true
    }

    /// Start an interactive horizontal page swipe from the current page.
    pub fn begin_page_scroll(&mut self, page_count: usize) -> bool {
        if page_count <= 1 || self.popup_open || self.popup_closing || self.page_scroll.is_some() {
            return false;
        }
        if self.page >= page_count {
            self.page = page_count - 1;
        }
        self.page_transition = None;
        let p = self.page as f32;
        self.page_scroll = Some(PageScroll {
            origin: p,
            position: p,
            dragging: true,
            anim_from: p,
            anim_to: p,
            progress: 0.0,
            duration_ms: 0.0,
        });
        true
    }

    /// Update the continuous page position while the pointer is dragging.
    /// `dx_px` is the pointer displacement from the press position (positive
    /// = dragging right, revealing the previous page). Dragging past the first
    /// or last page applies rubber-band resistance.
    pub fn drag_page_scroll(&mut self, dx_px: f32, width: f32, page_count: usize) -> bool {
        if width <= 0.0 {
            return false;
        }
        let Some(scroll) = self.page_scroll.as_mut() else {
            return false;
        };
        if !scroll.dragging {
            return false;
        }
        let max = page_count.saturating_sub(1) as f32;
        let raw = scroll.origin - dx_px / width;
        let position = if raw < 0.0 {
            raw * 0.35
        } else if raw > max {
            max + (raw - max) * 0.35
        } else {
            raw
        };
        if (position - scroll.position).abs() < 0.0001 {
            return false;
        }
        scroll.position = position;
        true
    }

    /// Release an interactive swipe: choose the target page from distance and
    /// flick velocity (`velocity_px_ms` positive = pointer moving right) and
    /// start an ease-out snap animation. Returns the chosen page.
    pub fn release_page_scroll(
        &mut self,
        velocity_px_ms: f32,
        width: f32,
        page_count: usize,
    ) -> Option<usize> {
        if width <= 0.0 {
            return None;
        }
        let scroll = self.page_scroll?;
        if !scroll.dragging {
            return None;
        }
        let max = page_count.max(1).saturating_sub(1) as i32;
        let flick = 0.30; // px/ms ≈ 300 px/s
        let target = if velocity_px_ms <= -flick {
            scroll.position.ceil() as i32
        } else if velocity_px_ms >= flick {
            scroll.position.floor() as i32
        } else {
            scroll.position.round() as i32
        }
        .clamp(0, max);
        let anim_from = scroll.position;
        let anim_to = target as f32;
        let distance = (anim_to - anim_from).abs();
        if distance < 0.001 {
            self.page_dot_prev = self.page;
            self.page_dot_blend = 0.0;
            self.page = target as usize;
            self.page_scroll = None;
            return Some(target as usize);
        }
        let duration_ms = (180.0 + 90.0 * distance).clamp(180.0, 320.0);
        if let Some(scroll) = self.page_scroll.as_mut() {
            scroll.dragging = false;
            scroll.anim_from = anim_from;
            scroll.anim_to = anim_to;
            scroll.progress = 0.0;
            scroll.duration_ms = duration_ms;
        }
        self.page_dot_prev = self.page;
        self.page_dot_blend = 0.0;
        self.page = target as usize;
        Some(target as usize)
    }

    /// Advance the release snap animation ease-out cubic.
    pub fn advance_page_scroll(&mut self, dt_ms: f32) -> bool {
        let Some(scroll) = self.page_scroll.as_mut() else {
            return false;
        };
        if scroll.dragging {
            return false;
        }
        if scroll.duration_ms <= 0.0 {
            self.page = scroll.anim_to.round().max(0.0) as usize;
            self.page_scroll = None;
            return true;
        }
        scroll.progress += dt_ms.max(0.0) / scroll.duration_ms;
        let t = scroll.progress.clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t);
        scroll.position = scroll.anim_from + (scroll.anim_to - scroll.anim_from) * eased;
        if scroll.progress >= 1.0 {
            self.page = scroll.anim_to.round().max(0.0) as usize;
            self.page_scroll = None;
        }
        true
    }

    /// Advance the page slide transition by `dt_ms` (240ms).
    pub fn advance_page_transition(&mut self, dt_ms: f32) -> bool {
        let Some(tr) = self.page_transition.as_mut() else {
            return false;
        };
        tr.progress += dt_ms.max(0.0) / 240.0;
        if tr.progress >= 1.0 {
            self.page_transition = None;
        }
        true
    }

    /// Start the floating drag visual with the reference 100ms lift from the
    /// original cell rect to the cursor-centered `follow` rect.
    pub fn start_drag_visual(
        &mut self,
        item: LauncherItem,
        grid: GridGeometry,
        origin: Rect,
        follow: Rect,
    ) {
        self.cell_moves.clear();
        self.drag_visual = Some(DragVisual {
            item,
            grid,
            anim_from: origin,
            anim_to: follow,
            progress: 0.0,
            duration_ms: 100.0,
            phase: DragVisualPhase::Dragging,
        });
    }

    /// Update the floating icon to stay centered on the cursor.
    pub fn follow_drag_visual(&mut self, x: i32, y: i32) {
        let Some(v) = self.drag_visual.as_mut() else {
            return;
        };
        if v.phase != DragVisualPhase::Dragging {
            return;
        }
        let follow = Rect {
            x: x - v.grid.tile_w / 2,
            y: y - v.grid.cell_h / 2,
            w: v.grid.tile_w,
            h: v.grid.cell_h,
        };
        // Once the pointer moves, follow it 1:1 immediately: the 100ms lift
        // transition only applies to the initial grab while stationary.
        v.anim_from = follow;
        v.anim_to = follow;
        v.progress = 1.0;
    }

    pub fn set_drag_visual_grid(&mut self, grid: GridGeometry) {
        if let Some(v) = self.drag_visual.as_mut() {
            v.grid = grid;
        }
    }

    /// Current on-screen rect of a drag visual (before removal scaling).
    pub fn drag_visual_rect(&self) -> Option<Rect> {
        let v = self.drag_visual.as_ref()?;
        Some(lerp_rect(
            v.anim_from,
            v.anim_to,
            ease_in_out_quad(v.progress.clamp(0.0, 1.0)),
        ))
    }

    /// Released onto `dest`: 100ms glide from the cursor back to the new cell.
    pub fn drop_drag_visual_to(&mut self, dest: Rect) {
        let Some(current) = self.drag_visual_rect() else {
            return;
        };
        if let Some(v) = self.drag_visual.as_mut() {
            v.phase = DragVisualPhase::Dropping;
            v.anim_from = current;
            v.anim_to = dest;
            v.progress = 0.0;
            v.duration_ms = 100.0;
        }
    }

    /// Removed into a stack: 250ms scale-to-zero at the current position.
    pub fn remove_drag_visual(&mut self) {
        let Some(current) = self.drag_visual_rect() else {
            return;
        };
        if let Some(v) = self.drag_visual.as_mut() {
            v.phase = DragVisualPhase::Removing;
            v.anim_from = current;
            v.anim_to = current;
            v.progress = 0.0;
            v.duration_ms = 250.0;
        }
    }

    pub fn cancel_drag_visual(&mut self) {
        self.drag_visual = None;
    }

    /// Advance lift/drop/remove drag animations. Returns `true` while the
    /// visual changed and a redraw is needed.
    pub fn advance_drag_visual(&mut self, dt_ms: f32) -> bool {
        let Some(v) = self.drag_visual.as_mut() else {
            return false;
        };
        if v.phase == DragVisualPhase::Dragging && v.progress >= 1.0 {
            return false;
        }
        v.progress += dt_ms.max(0.0) / v.duration_ms.max(1.0);
        let finished = v.progress >= 1.0;
        match v.phase {
            DragVisualPhase::Dragging => {
                if finished {
                    let to = v.anim_to;
                    v.anim_from = to;
                    v.progress = 1.0;
                }
                true
            }
            DragVisualPhase::Dropping | DragVisualPhase::Removing => {
                if finished {
                    self.drag_visual = None;
                }
                true
            }
        }
    }

    /// Register 150ms cell reflow animations from old to new rects.
    pub fn set_cell_moves(&mut self, moves: Vec<(String, Rect, Rect)>) {
        for (id, from, to) in moves {
            if from != to {
                self.cell_moves.insert(
                    id,
                    CellMove {
                        from,
                        progress: 0.0,
                    },
                );
            }
        }
    }

    pub fn cell_move_rect(&self, storage_id: &str, current: Rect) -> Rect {
        let Some(m) = self.cell_moves.get(storage_id) else {
            return current;
        };
        let t = ease_in_out_quad(m.progress.clamp(0.0, 1.0));
        let x = (m.from.x as f32 + (current.x - m.from.x) as f32 * t).round() as i32;
        let y = (m.from.y as f32 + (current.y - m.from.y) as f32 * t).round() as i32;
        Rect { x, y, ..current }
    }

    pub fn advance_cell_moves(&mut self, dt_ms: f32) -> bool {
        if self.cell_moves.is_empty() {
            return false;
        }
        let step = dt_ms.max(0.0) / 150.0;
        let mut any = false;
        self.cell_moves.retain(|_, m| {
            m.progress += step;
            if m.progress >= 1.0 {
                any = true;
                false
            } else {
                any = true;
                true
            }
        });
        any
    }

    /// Clamp `page` to the available page count and drop stale transitions.
    pub fn clamp_page(&mut self, page_count: usize) -> usize {
        let count = page_count.max(1);
        if self.page >= count {
            self.page = count - 1;
        }
        if let Some(tr) = self.page_transition {
            if tr.from >= count || tr.to >= count {
                self.page_transition = None;
            }
        }
        if count <= 1 {
            self.page_scroll = None;
        } else if let Some(scroll) = self.page_scroll {
            if scroll.origin >= count as f32
                || (!scroll.dragging
                    && (scroll.anim_from >= count as f32 || scroll.anim_to >= count as f32))
            {
                self.page_scroll = None;
            }
        }
        self.page
    }

    /// Handle Escape: close popup first, otherwise request hiding the window.
    /// Returns `true` if the window should be hidden.
    pub fn handle_escape(&mut self) -> bool {
        if self.popup_open {
            self.close_popup();
            false
        } else {
            true
        }
    }

    /// Focus loss hides the window except on the TimeFrame tab (index 3).
    pub fn should_hide_on_focus_out(&self) -> bool {
        self.active_tab != Tab::TimeFrame
    }

    /// Search results by runner for the UI.
    pub fn search_groups(&self) -> &[r11_search::SearchGroup] {
        &self.search.groups
    }

    pub fn set_timeline_filter(&mut self, filter: TimelineFilter) {
        if self.timeline_filter != filter {
            self.timeline_filter = filter;
            self.timeline_index = 0;
            self.selected_item = 0;
        }
        self.close_timeline_dropdown();
        self.social_stub_notice = false;
        self.page = 0;
        self.page_transition = None;
        self.page_scroll = None;
        self.timeline_scroll = None;
        self.month_scale_current = None;
        self.month_scale_prev = None;
        self.month_scale_blend = 1.0;
        self.drag_visual = None;
        self.cell_moves.clear();
    }

    pub fn timeline_local_filter_index(&self) -> usize {
        match self.timeline_filter {
            TimelineFilter::Local => 0,
            TimelineFilter::Images => 1,
            TimelineFilter::Video => 2,
            TimelineFilter::Documents => 3,
        }
    }

    pub fn set_timeline_social_filter(&mut self, index: usize) {
        self.timeline_social_filter = index.min(3);
        self.close_timeline_dropdown();
        self.social_stub_notice = true;
    }

    /// Open/switch the TimeFrame filter dropdown with a 100ms height reveal.
    pub fn set_timeline_dropdown(&mut self, dropdown: Option<TimelineDropdown>) {
        if self.timeline_dropdown == dropdown {
            return;
        }
        match dropdown {
            Some(dd) => {
                self.timeline_dropdown = Some(dd);
                self.timeline_dropdown_prev = None;
                self.timeline_dropdown_blend = 0.0;
            }
            None => self.close_timeline_dropdown(),
        }
    }

    /// Collapse the open dropdown with the reference 100ms height transition.
    pub fn close_timeline_dropdown(&mut self) {
        if self.timeline_dropdown.is_some() {
            self.timeline_dropdown_prev = self.timeline_dropdown;
            self.timeline_dropdown = None;
            self.timeline_dropdown_blend = 0.0;
        }
    }

    /// Advance the 100ms dropdown reveal/collapse transition.
    pub fn advance_timeline_dropdown(&mut self, dt_ms: f32) -> bool {
        if self.timeline_dropdown.is_none() && self.timeline_dropdown_prev.is_none() {
            return false;
        }
        if self.timeline_dropdown_blend < 1.0 {
            self.timeline_dropdown_blend =
                (self.timeline_dropdown_blend + dt_ms.max(0.0) / 100.0).min(1.0);
            if self.timeline_dropdown_blend >= 1.0 && self.timeline_dropdown.is_none() {
                self.timeline_dropdown_prev = None;
            }
            return true;
        }
        false
    }

    /// Whether the selected social filter shows the authorization page
    /// (`SocialAuthorization.qml`): Manage Networks always does, All shows it
    /// while no network is authorized, a concrete network while logged out.
    pub fn social_show_auth(&self) -> bool {
        if !self.social_stub_notice {
            return false;
        }
        match self.timeline_social_filter {
            0 => !self.social_authorized.iter().any(|a| *a),
            1 => !self.social_authorized[0],
            2 => !self.social_authorized[1],
            _ => true,
        }
    }

    /// Toggle a stub social network login/logout (local state only).
    pub fn toggle_social_network(&mut self, index: usize) -> bool {
        let Some(slot) = self.social_authorized.get_mut(index) else {
            return false;
        };
        *slot = !*slot;
        true
    }

    pub fn timeline_social_label(&self) -> &'static str {
        match self.timeline_social_filter {
            0 => "Social Networking Sites",
            1 => "VKontakte",
            2 => "Facebook",
            _ => "Manage Networks",
        }
    }

    pub fn timeline_dropdown_items(&self) -> &'static [&'static str] {
        match self.timeline_dropdown {
            Some(TimelineDropdown::Local) => &["All", "Images", "Video", "Documents"],
            Some(TimelineDropdown::Social) => &["All", "VKontakte", "Facebook", "Manage Networks"],
            None => &[],
        }
    }

    pub fn cycle_timeline_filter(&mut self) {
        let next = match self.timeline_filter {
            TimelineFilter::Local => TimelineFilter::Images,
            TimelineFilter::Images => TimelineFilter::Video,
            TimelineFilter::Video => TimelineFilter::Documents,
            TimelineFilter::Documents => TimelineFilter::Local,
        };
        self.set_timeline_filter(next);
    }

    pub fn timeline_filter_label(&self) -> &'static str {
        match self.timeline_filter {
            TimelineFilter::Local => "All",
            TimelineFilter::Images => "Images",
            TimelineFilter::Video => "Video",
            TimelineFilter::Documents => "Documents",
        }
    }

    pub fn toggle_timeline_view(&mut self) {
        self.timeline_view = match self.timeline_view {
            TimelineView::Cloud => TimelineView::Gallery,
            TimelineView::Gallery => TimelineView::Cloud,
        };
        self.selected_item = 0;
        self.page = 0;
        self.page_transition = None;
        self.page_scroll = None;
        self.timeline_scroll = None;
        self.month_scale_current = None;
        self.month_scale_prev = None;
        self.month_scale_blend = 1.0;
        self.close_timeline_dropdown();
        self.drag_visual = None;
        self.cell_moves.clear();
    }

    pub fn timeline_day_count(&self) -> usize {
        timeline_filtered_days(self).len()
    }

    /// Continuous day position of the timeline (`timeline_index` when no
    /// swipe/snap animation is active).
    pub fn timeline_position(&self, day_count: usize) -> f32 {
        if day_count == 0 {
            return 0.0;
        }
        let max = day_count.saturating_sub(1) as f32;
        match self.timeline_scroll {
            Some(scroll) => scroll.position.clamp(0.0, max),
            None => self.timeline_index.min(day_count - 1) as f32,
        }
    }

    /// Start an interactive horizontal day swipe of the TimeFrame view.
    pub fn begin_timeline_scroll(&mut self) -> bool {
        let count = self.timeline_day_count();
        if count <= 1
            || !self.timeline_enabled
            || self.timeline_dropdown.is_some()
            || self.social_stub_notice
        {
            return false;
        }
        let pos = match self.timeline_scroll {
            Some(scroll) if scroll.dragging => return false,
            Some(scroll) => scroll.position.clamp(0.0, (count - 1) as f32),
            None => self.timeline_index.min(count - 1) as f32,
        };
        self.timeline_scroll = Some(TimelineScroll {
            origin: pos,
            position: pos,
            dragging: true,
            anim_from: pos,
            anim_to: pos,
            progress: 0.0,
            duration_ms: 0.0,
        });
        true
    }

    /// Update the continuous day position while dragging. Positive `dx_px`
    /// (pointer moving right) reveals the older day on the left, matching the
    /// reference horizontal `timeLine` / `galleryView` ListViews. Rubber-band
    /// resistance applies at the newest/oldest ends.
    pub fn drag_timeline_scroll(&mut self, dx_px: f32, day_width: f32, day_count: usize) -> bool {
        if day_width <= 0.0 || day_count <= 1 {
            return false;
        }
        let Some(scroll) = self.timeline_scroll.as_mut() else {
            return false;
        };
        if !scroll.dragging {
            return false;
        }
        let max = (day_count - 1) as f32;
        let raw = scroll.origin + dx_px / day_width;
        let position = if raw < 0.0 {
            raw * 0.35
        } else if raw > max {
            max + (raw - max) * 0.35
        } else {
            raw
        };
        if (position - scroll.position).abs() < 0.0001 {
            return false;
        }
        scroll.position = position;
        true
    }

    /// Release a day swipe: choose target day from distance and flick
    /// velocity (`velocity_px_ms` positive = pointer moving right toward older
    /// days) and start an ease-out snap. Returns the chosen day index.
    pub fn release_timeline_scroll(
        &mut self,
        velocity_px_ms: f32,
        day_width: f32,
        day_count: usize,
    ) -> Option<usize> {
        let scroll = self.timeline_scroll?;
        if !scroll.dragging {
            return None;
        }
        let max = day_count.max(1).saturating_sub(1) as i32;
        let flick = 0.30; // px/ms ≈ 300 px/s
                          // Reference ListView flickDeceleration = 5000 px/s²: stopping
                          // distance = v² / (2·a) = 100·v² pixels for v in px/ms. Long flicks
                          // coast over several days, capped to keep navigation predictable.
        let inertial_days = if day_width > 0.0 && velocity_px_ms.abs() >= flick {
            (velocity_px_ms * velocity_px_ms * 100.0 / day_width).min(4.0)
        } else {
            0.0
        };
        let projected = scroll.position + velocity_px_ms.signum() * inertial_days;
        let target = if velocity_px_ms >= flick {
            let rounded = projected.round() as i32;
            rounded.max(scroll.position.floor() as i32 + 1)
        } else if velocity_px_ms <= -flick {
            let rounded = projected.round() as i32;
            rounded.min(scroll.position.ceil() as i32 - 1)
        } else {
            scroll.position.round() as i32
        }
        .clamp(0, max);
        let anim_from = scroll.position;
        let anim_to = target as f32;
        let distance = (anim_to - anim_from).abs();
        if distance < 0.001 {
            self.timeline_scroll = None;
            if self.timeline_index != target as usize {
                self.timeline_index = target as usize;
                self.selected_item = 0;
            }
            return Some(target as usize);
        }
        let duration_ms = (200.0 + 90.0 * distance).clamp(200.0, 480.0);
        if let Some(scroll) = self.timeline_scroll.as_mut() {
            scroll.dragging = false;
            scroll.anim_from = anim_from;
            scroll.anim_to = anim_to;
            scroll.progress = 0.0;
            scroll.duration_ms = duration_ms;
        }
        if self.timeline_index != target as usize {
            self.timeline_index = target as usize;
            self.selected_item = 0;
        }
        Some(target as usize)
    }

    /// Advance the Timeline swipe snap animation (ease-out cubic).
    pub fn advance_timeline_scroll(&mut self, dt_ms: f32) -> bool {
        let Some(scroll) = self.timeline_scroll.as_mut() else {
            return false;
        };
        if scroll.dragging {
            return false;
        }
        if scroll.duration_ms <= 0.0 {
            let target = scroll.anim_to.round().max(0.0) as usize;
            self.timeline_scroll = None;
            self.timeline_index = target;
            return true;
        }
        scroll.progress += dt_ms.max(0.0) / scroll.duration_ms;
        let t = scroll.progress.clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t);
        scroll.position = scroll.anim_from + (scroll.anim_to - scroll.anim_from) * eased;
        if scroll.progress >= 1.0 {
            let target = scroll.anim_to.round().max(0.0) as usize;
            self.timeline_scroll = None;
            self.timeline_index = target;
        }
        true
    }

    /// Animate to a day index (wheel, keyboard, month scale). The selected
    /// index updates immediately; the visual position eases to it.
    pub fn animate_timeline_to(&mut self, target: usize, day_count: usize) -> bool {
        if day_count == 0 {
            return false;
        }
        let target = target.min(day_count - 1);
        let from = self.timeline_position(day_count);
        let to = target as f32;
        if (to - from).abs() < 0.001 {
            let changed = self.timeline_index != target || self.timeline_scroll.is_some();
            self.timeline_index = target;
            self.timeline_scroll = None;
            return changed;
        }
        let distance = (to - from).abs();
        let duration_ms = (180.0 + 60.0 * distance).clamp(180.0, 360.0);
        self.timeline_scroll = Some(TimelineScroll {
            origin: from,
            position: from,
            dragging: false,
            anim_from: from,
            anim_to: to,
            progress: 0.0,
            duration_ms,
        });
        self.timeline_index = target;
        self.selected_item = 0;
        true
    }

    /// Open the modal plugin manager overlay.
    pub fn open_plugin_manager(&mut self, entries: Vec<PluginEntryView>) {
        self.close_popup_immediate();
        self.tooltip = None;
        self.tooltip_alpha = 0.0;
        self.tooltip_closing = false;
        self.hover = None;
        self.hover_prev = None;
        self.hover_blend = 1.0;
        self.hover_item = None;
        self.pressed = None;
        self.drag_highlight = None;
        self.plugin_manager = Some(PluginManagerState::new(entries));
        self.page_scroll = None;
        self.page_transition = None;
        self.drag_visual = None;
        self.cell_moves.clear();
    }

    pub fn close_plugin_manager(&mut self) {
        self.plugin_manager = None;
    }
}

/// Days of the local timeline with activities matching the active filter.
pub fn timeline_filtered_days(state: &UiState) -> Vec<DayGroup> {
    state
        .timeline_days
        .iter()
        .filter_map(|day| {
            let activities: Vec<Activity> = day
                .activities
                .iter()
                .filter(|a| state.timeline_filter.matches(a.kind))
                .cloned()
                .collect();
            if activities.is_empty() {
                None
            } else {
                Some(DayGroup {
                    date: day.date,
                    activities,
                })
            }
        })
        .collect()
}

/// Up to seven activities shown in the day cloud.
pub fn timeline_cloud_activities(state: &UiState, day_index: usize) -> Vec<Activity> {
    let days = timeline_filtered_days(state);
    let Some(day) = days.get(day_index) else {
        return Vec::new();
    };
    if state.timeline_filter == TimelineFilter::Local {
        let c = cloud_for_day(day);
        c.images
            .into_iter()
            .chain(c.videos)
            .chain(c.documents)
            .collect()
    } else {
        let mut items = day.activities.clone();
        if state.timeline_filter == TimelineFilter::Images {
            items.sort_by(|a, b| {
                b.size
                    .cmp(&a.size)
                    .then_with(|| b.modified_secs.cmp(&a.modified_secs))
            });
        }
        items.truncate(7);
        items
    }
}

/// Activities shown in the gallery view of a day.
pub fn timeline_gallery_activities(state: &UiState, day_index: usize) -> Vec<Activity> {
    timeline_filtered_days(state)
        .get(day_index)
        .map(|d| d.activities.clone())
        .unwrap_or_default()
}

/// Activities displayed for the selected timeline view.
pub fn timeline_display_activities(state: &UiState, day_index: usize) -> Vec<Activity> {
    match state.timeline_view {
        TimelineView::Cloud => timeline_cloud_activities(state, day_index),
        TimelineView::Gallery => timeline_gallery_activities(state, day_index),
    }
}

pub fn timeline_selected_day(state: &UiState) -> Option<DayGroup> {
    let days = timeline_filtered_days(state);
    if days.is_empty() {
        None
    } else {
        days.get(state.timeline_index.min(days.len() - 1)).cloned()
    }
}

/// Index whose day is currently centered in the TimeFrame view (follows the
/// drag position while swiping/flicking).
pub fn timeline_display_index(state: &UiState, day_count: usize) -> usize {
    if day_count == 0 {
        return 0;
    }
    let max = (day_count - 1) as f32;
    state.timeline_position(day_count).round().clamp(0.0, max) as usize
}

pub fn timeline_month_scale(state: &UiState) -> Vec<(i32, u32)> {
    let days = timeline_filtered_days(state);
    let activities: Vec<Activity> = days
        .iter()
        .flat_map(|d| d.activities.iter().cloned())
        .collect();
    build_time_scale(&activities)
        .into_iter()
        .map(|m| (m.year, m.month))
        .collect()
}

pub fn activity_kind_str(kind: ActivityKind) -> &'static str {
    kind.as_str()
}

// ---------------------------------------------------------------------------
// Rendering

/// Render the current state into an RGBA image of the given size.
pub fn render(state: &UiState, width: u32, height: u32) -> Image {
    let assets = UiAssets::default();
    render_with_assets(state, width, height, &assets)
}

fn composite_scaled(img: &mut Image, src: &Image, rect: Rect) {
    if rect.w <= 0 || rect.h <= 0 {
        return;
    }
    let scaled = if src.width == rect.w as u32 && src.height == rect.h as u32 {
        src.clone()
    } else {
        resize_exact(src, rect.w as u32, rect.h as u32)
    };
    img.composite(&scaled, rect.x, rect.y);
}

fn crop_image(src: &Image, sx: i32, sy: i32, sw: i32, sh: i32) -> Option<Image> {
    if sw <= 0 || sh <= 0 || sx < 0 || sy < 0 {
        return None;
    }
    let sx = sx as u32;
    let sy = sy as u32;
    let sw = sw as u32;
    let sh = sh as u32;
    if sx + sw > src.width || sy + sh > src.height {
        return None;
    }
    let mut out = Image::new(sw, sh);
    for y in 0..sh {
        for x in 0..sw {
            out.set_pixel(x, y, src.pixel(sx + x, sy + y));
        }
    }
    Some(out)
}

#[allow(clippy::too_many_arguments)]
fn composite_region(
    img: &mut Image,
    src: &Image,
    sx: i32,
    sy: i32,
    sw: i32,
    sh: i32,
    dx: i32,
    dy: i32,
    dw: i32,
    dh: i32,
) {
    if dw <= 0 || dh <= 0 {
        return;
    }
    if let Some(crop) = crop_image(src, sx, sy, sw, sh) {
        composite_scaled(
            img,
            &crop,
            Rect {
                x: dx,
                y: dy,
                w: dw,
                h: dh,
            },
        );
    }
}

/// Nine-slice scaling for BorderImage assets.
#[allow(clippy::too_many_arguments)]
fn composite_nine_slice(
    img: &mut Image,
    src: &Image,
    left: i32,
    right: i32,
    top: i32,
    bottom: i32,
    rect: Rect,
) {
    if rect.w <= 0 || rect.h <= 0 {
        return;
    }
    let sw = src.width as i32;
    let sh = src.height as i32;
    if sw <= left + right || sh <= top + bottom || rect.w <= left + right || rect.h <= top + bottom
    {
        composite_scaled(img, src, rect);
        return;
    }
    let mid_src_w = sw - left - right;
    let mid_src_h = sh - top - bottom;
    let mid_dst_w = rect.w - left - right;
    let mid_dst_h = rect.h - top - bottom;

    // Corners.
    composite_region(img, src, 0, 0, left, top, rect.x, rect.y, left, top);
    composite_region(
        img,
        src,
        sw - right,
        0,
        right,
        top,
        rect.x + left + mid_dst_w,
        rect.y,
        right,
        top,
    );
    composite_region(
        img,
        src,
        0,
        sh - bottom,
        left,
        bottom,
        rect.x,
        rect.y + top + mid_dst_h,
        left,
        bottom,
    );
    composite_region(
        img,
        src,
        sw - right,
        sh - bottom,
        right,
        bottom,
        rect.x + left + mid_dst_w,
        rect.y + top + mid_dst_h,
        right,
        bottom,
    );
    // Edges.
    composite_region(
        img,
        src,
        left,
        0,
        mid_src_w,
        top,
        rect.x + left,
        rect.y,
        mid_dst_w,
        top,
    );
    composite_region(
        img,
        src,
        left,
        sh - bottom,
        mid_src_w,
        bottom,
        rect.x + left,
        rect.y + top + mid_dst_h,
        mid_dst_w,
        bottom,
    );
    composite_region(
        img,
        src,
        0,
        top,
        left,
        mid_src_h,
        rect.x,
        rect.y + top,
        left,
        mid_dst_h,
    );
    composite_region(
        img,
        src,
        sw - right,
        top,
        right,
        mid_src_h,
        rect.x + left + mid_dst_w,
        rect.y + top,
        right,
        mid_dst_h,
    );
    // Center.
    composite_region(
        img,
        src,
        left,
        top,
        mid_src_w,
        mid_src_h,
        rect.x + left,
        rect.y + top,
        mid_dst_w,
        mid_dst_h,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_raised_text(
    assets: &UiAssets,
    img: &mut Image,
    x: i32,
    y: i32,
    text: &str,
    font_size: f32,
    color: Color,
    max_width: i32,
    bold: bool,
) {
    assets.draw_text_clipped_px(
        img,
        x + 1,
        y + 1,
        text,
        font_size,
        Color::BLACK,
        max_width,
        bold,
    );
    assets.draw_text_clipped_px(img, x, y, text, font_size, color, max_width, bold);
}

#[allow(clippy::too_many_arguments)]
fn draw_wrapped_centered(
    assets: &UiAssets,
    img: &mut Image,
    cx: i32,
    y: i32,
    text: &str,
    font_size: f32,
    color: Color,
    max_width: i32,
    max_lines: usize,
    bold: bool,
) {
    let lines = assets.wrap_text(text, font_size, max_width, max_lines, bold);
    let line_height = (font_size * 1.3).ceil() as i32;
    for (i, line) in lines.iter().enumerate() {
        let w = assets.text_width_px(line, font_size, bold);
        let x = cx - w / 2;
        let ly = y + i as i32 * line_height;
        assets.draw_text_px(img, x + 1, ly + 1, line, font_size, Color::BLACK, bold);
        assets.draw_text_px(img, x, ly, line, font_size, color, bold);
    }
}

fn draw_icon(assets: &UiAssets, img: &mut Image, icon_name: &str, rect: Rect) {
    if rect.w <= 0 || rect.h <= 0 {
        return;
    }
    let resolved = assets
        .icon(icon_name)
        .map(|src| (icon_name.to_string(), src))
        .or_else(|| {
            ["application-x-executable", "application-default-icon"]
                .into_iter()
                .find_map(|fallback| assets.icon(fallback).map(|src| (fallback.to_string(), src)))
        });
    if let Some((name, src)) = resolved {
        let key = format!("icon:{name}");
        let scaled = assets.scaled_cached(&key, src, rect.w as u32, rect.h as u32);
        img.composite(&scaled, rect.x, rect.y);
    } else {
        img.draw_rounded_rect(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            6.0,
            Color::rgba(96, 158, 214, 210),
        );
    }
}

fn draw_group_header(assets: &UiAssets, img: &mut Image, title: &str, y: i32) {
    draw_raised_text(
        assets,
        img,
        39,
        y + 3,
        title,
        14.0,
        Color::rgba(0xee, 0xee, 0xee, 255),
        (img.width as i32 - 78).max(100),
        true,
    );
    // GridWithGroup.qml lineDecoration: x=3, width=width-3-42-22,
    // height=3, bottom = parent.bottom - (-2) => top = y + 24 - 1.
    if let Some(line) = assets.named.get("group_line") {
        composite_scaled(
            img,
            line,
            Rect {
                x: 3,
                y: y + 23,
                w: (img.width as i32 - 3 - 42 - 22).max(1),
                h: 3,
            },
        );
    }
}

fn draw_stacked_icon(
    assets: &UiAssets,
    img: &mut Image,
    item: &LauncherItem,
    rect: Rect,
    icon_size: i32,
) {
    // Cell.qml stackedIconBg: BorderImage anchored at cellIcon left/top,
    // width = iconSize + 5, height = iconSize + 4, borders 11/11/16/15.
    if let Some(bg) = assets.named.get("stacked_icon_bg") {
        composite_nine_slice(
            img,
            bg,
            11,
            16,
            11,
            15,
            Rect {
                x: rect.x,
                y: rect.y,
                w: rect.w + 5,
                h: rect.h + 4,
            },
        );
    }
    let icons_in_row = if icon_size >= 96 { 3usize } else { 2usize };
    let display_count = item.stack.len().min(icons_in_row * icons_in_row);
    if display_count == 0 {
        return;
    }
    // GeneralIconProvider.cpp "stacked" provider: last N icons, 4px outline
    // inset doubled (8px), 3px sub-icon margin, square sub-icon cells.
    let children = &item.stack[item.stack.len() - display_count..];
    let outline_width = 4i32;
    let sub_margin = 3i32;
    let inner = icon_size - outline_width * 4 - sub_margin * (icons_in_row as i32 - 1);
    let sub_size = (inner / icons_in_row as i32).max(2);
    for (i, child) in children.iter().enumerate() {
        let row = (i % icons_in_row) as i32;
        let col = (i / icons_in_row) as i32;
        let x = rect.x + outline_width * 2 + row * (sub_size + sub_margin);
        let y = rect.y + outline_width * 2 + col * (sub_size + sub_margin);
        draw_icon(
            assets,
            img,
            &child.icon,
            Rect {
                x,
                y,
                w: sub_size,
                h: sub_size,
            },
        );
    }
}

fn draw_item_cell(
    assets: &UiAssets,
    img: &mut Image,
    item: &LauncherItem,
    rect: Rect,
    grid: &GridGeometry,
    caption_pt: f32,
) {
    let icon_size = grid.icon_size;
    let icon_x = rect.x + (rect.w - icon_size) / 2;
    let icon_y = rect.y + grid.icon_top;
    let icon_rect = Rect {
        x: icon_x,
        y: icon_y,
        w: icon_size,
        h: icon_size,
    };
    if item.stack.is_empty() {
        draw_icon(assets, img, &item.icon, icon_rect);
    } else {
        draw_stacked_icon(assets, img, item, icon_rect, icon_size);
    }
    let caption_y = icon_y + icon_size + grid.caption_gap;
    draw_wrapped_centered(
        assets,
        img,
        rect.x + rect.w / 2,
        caption_y,
        &item.caption,
        caption_pt,
        Color::rgba(0xee, 0xee, 0xee, 255),
        rect.w - 10,
        3,
        true,
    );
}

fn draw_launcher_grid(
    assets: &UiAssets,
    img: &mut Image,
    layout: &GroupLayout,
    items: &[LauncherItem],
    caption_pt: f32,
    moves: Option<&HashMap<String, CellMove>>,
    hidden_storage: Option<&str>,
) {
    for (idx, item) in items.iter().take(layout.item_count).enumerate() {
        if hidden_storage == Some(item.storage_id.as_str()) {
            continue;
        }
        let rect = cell_rect(&layout.grid, layout.grid_top, idx);
        let rect = if let Some(mv) = moves.and_then(|m| m.get(&item.storage_id)) {
            let t = ease_in_out_quad(mv.progress.clamp(0.0, 1.0));
            Rect {
                x: (mv.from.x as f32 + (rect.x - mv.from.x) as f32 * t).round() as i32,
                y: (mv.from.y as f32 + (rect.y - mv.from.y) as f32 * t).round() as i32,
                ..rect
            }
        } else {
            rect
        };
        if let Some(preview) = assets.doc_preview(&item.destination) {
            let grid = &layout.grid;
            let icon_size = grid.icon_size;
            let icon_x = rect.x + (rect.w - icon_size) / 2;
            let icon_y = rect.y + grid.icon_top;
            let max_w = (rect.w - 10).max(8);
            let max_h = (icon_size + 8).max(8);
            let fitted = resize_fit_within(preview, max_w as u32, max_h as u32);
            let px = icon_x + (icon_size - fitted.width as i32) / 2;
            let py = icon_y + (icon_size + 8 - fitted.height as i32) / 2 - 2;
            img.composite(&fitted, px, py);
            let caption_y = icon_y + icon_size + grid.caption_gap;
            draw_wrapped_centered(
                assets,
                img,
                rect.x + rect.w / 2,
                caption_y,
                &item.caption,
                caption_pt,
                Color::rgba(0xee, 0xee, 0xee, 255),
                rect.w - 10,
                3,
                true,
            );
        } else {
            draw_item_cell(assets, img, item, rect, &layout.grid, caption_pt);
        }
    }
}

/// Draw the floating dragged icon (Cell.qml `cellInDrag`/`REMOVING`),
/// clipped to the tab content area (GridWithGroupTab `clip: true`).
fn draw_drag_visual(
    img: &mut Image,
    state: &UiState,
    assets: &UiAssets,
    width: u32,
    height: u32,
    caption_pt: f32,
) {
    let Some(v) = &state.drag_visual else {
        return;
    };
    let rect = if v.phase == DragVisualPhase::Removing {
        v.anim_to
    } else {
        lerp_rect(
            v.anim_from,
            v.anim_to,
            ease_in_out_quad(v.progress.clamp(0.0, 1.0)),
        )
    };
    if rect.w <= 0 || rect.h <= 0 {
        return;
    }
    let scale = if v.phase == DragVisualPhase::Removing {
        (1.0 - ease_in_out_quad(v.progress.clamp(0.0, 1.0))).max(0.0)
    } else {
        1.0
    };
    if scale <= 0.01 {
        return;
    }
    let mut layer = Image::new(rect.w as u32, rect.h as u32);
    draw_item_cell(
        assets,
        &mut layer,
        &v.item,
        Rect {
            x: 0,
            y: 0,
            w: rect.w,
            h: rect.h,
        },
        &v.grid,
        caption_pt,
    );
    let layer = if scale < 0.999 {
        let sw = ((rect.w as f32 * scale).round() as i32).max(1);
        let sh = ((rect.h as f32 * scale).round() as i32).max(1);
        let scaled = resize_exact(&layer, sw as u32, sh as u32);
        let ox = rect.x + (rect.w - sw) / 2;
        let oy = rect.y + (rect.h - sh) / 2;
        return composite_clipped(img, &scaled, ox, oy, width, height);
    } else {
        layer
    };
    composite_clipped(img, &layer, rect.x, rect.y, width, height);
}

/// Composite `src` at `(x, y)` clipped to the tab viewport (between TopBar
/// and BottomBar).
fn composite_clipped(img: &mut Image, src: &Image, x: i32, y: i32, width: u32, height: u32) {
    let clip_top = top_bar_height(height);
    let clip_bottom = height as i32 - BOTTOM_BAR_HEIGHT;
    let sx0 = x.max(0);
    let sy0 = y.max(clip_top);
    let sx1 = (x + src.width as i32).min(width as i32);
    let sy1 = (y + src.height as i32).min(clip_bottom);
    if sx1 <= sx0 || sy1 <= sy0 {
        return;
    }
    composite_region(
        img,
        src,
        sx0 - x,
        sy0 - y,
        sx1 - sx0,
        sy1 - sy0,
        sx0,
        sy0,
        sx1 - sx0,
        sy1 - sy0,
    );
}

fn lerp_rect(a: Rect, b: Rect, t: f32) -> Rect {
    let lerp_i = |x: i32, y: i32| -> i32 { x + ((y - x) as f32 * t).round() as i32 };
    Rect {
        x: lerp_i(a.x, b.x),
        y: lerp_i(a.y, b.y),
        w: lerp_i(a.w, b.w).max(1),
        h: lerp_i(a.h, b.h).max(1),
    }
}

fn ease_in_out_quad(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        2.0 * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(2) / 2.0
    }
}

fn composite_scaled_alpha(img: &mut Image, src: &Image, rect: Rect, alpha: f32) {
    if rect.w <= 0 || rect.h <= 0 || alpha <= 0.01 {
        return;
    }
    let scaled = if src.width == rect.w as u32 && src.height == rect.h as u32 {
        src.clone()
    } else {
        resize_exact(src, rect.w as u32, rect.h as u32)
    };
    let faded = if alpha < 0.999 {
        scaled.with_opacity(alpha)
    } else {
        scaled
    };
    img.composite(&faded, rect.x, rect.y);
}

fn rotate_image_deg(src: &Image, angle_deg: f32, origin: (f32, f32)) -> Image {
    if angle_deg.abs() < 0.01 {
        return src.clone();
    }
    let rad = angle_deg.to_radians();
    let (sin, cos) = rad.sin_cos();
    let w = src.width as i32;
    let h = src.height as i32;
    let mut out = Image::new(src.width, src.height);
    for y in 0..h {
        for x in 0..w {
            let dx = x as f32 - origin.0;
            let dy = y as f32 - origin.1;
            let sx = origin.0 + dx * cos + dy * sin;
            let sy = origin.1 - dx * sin + dy * cos;
            let ix = sx.round() as i32;
            let iy = sy.round() as i32;
            if ix >= 0 && iy >= 0 && ix < w && iy < h {
                let c = src.pixel(ix as u32, iy as u32);
                if c.a > 0 {
                    out.set_pixel(x as u32, y as u32, c);
                }
            }
        }
    }
    out
}

/// Render the launcher with decoded reference assets (background, icons,
/// user face, textures).
pub fn render_with_assets(state: &UiState, width: u32, height: u32, assets: &UiAssets) -> Image {
    let mut img = Image::new(width, height);
    let opacity = state.background_opacity.clamp(0.0, 1.0);
    // Reference: opaque black background rectangle + stretched wallpaper with
    // the configured opacity composited over black.
    img.fill(Color::BLACK);
    if let Some(bg) = assets
        .background
        .as_ref()
        .filter(|b| b.width == width && b.height == height)
    {
        let src = &bg.pixels;
        let dst = &mut img.pixels;
        for i in (0..dst.len()).step_by(4) {
            let ca = src[i + 3];
            if ca == 0 {
                continue;
            }
            let a = (ca as f32 * opacity).round().clamp(0.0, 255.0) as u32;
            if a == 255 {
                dst[i] = src[i];
                dst[i + 1] = src[i + 1];
                dst[i + 2] = src[i + 2];
                dst[i + 3] = 255;
            } else if a > 0 {
                dst[i] = ((src[i] as u32 * a + 127) / 255) as u8;
                dst[i + 1] = ((src[i + 1] as u32 * a + 127) / 255) as u8;
                dst[i + 2] = ((src[i + 2] as u32 * a + 127) / 255) as u8;
                dst[i + 3] = 255;
            }
        }
    }

    let top_h = top_bar_height(height);
    let large = is_large_variant(height);
    let sizes = SizesCalculator::new(width as i32, height as i32);

    // ---------------- TopBar ----------------
    let user_icon_size = top_h - 16;
    if let Some(face) = assets.named.get("user_face") {
        composite_scaled(
            &mut img,
            face,
            Rect {
                x: 16,
                y: (top_h - user_icon_size) / 2,
                w: user_icon_size,
                h: user_icon_size,
            },
        );
    }
    let search = search_field_rect(width, height);
    if !state.user_name.trim().is_empty() {
        let ux = 16 + user_icon_size + 12;
        let max_w = (search.x - 12 - ux).max(0);
        draw_raised_text(
            assets,
            &mut img,
            ux,
            top_h / 2 - 15,
            &state.user_name,
            24.0,
            Color::rgba(0xee, 0xee, 0xee, 255),
            max_w,
            false,
        );
    }
    if state.active_tab != Tab::TimeFrame {
        if let Some(bg) = assets.named.get("search_bar_bg") {
            composite_nine_slice(&mut img, bg, 6, 6, 6, 6, search);
        } else {
            img.draw_rounded_rect(
                search.x,
                search.y,
                search.w,
                search.h,
                6.0,
                Color::rgba(24, 38, 54, 210),
            );
        }
        if let Some(pic) = assets.named.get("search_pic") {
            let dw = pic.width as i32;
            let dh = pic.height as i32;
            composite_scaled(
                &mut img,
                pic,
                Rect {
                    x: search.x + search.w - 11 - dw,
                    y: search.y + (search.h - dh) / 2 - 2,
                    w: dw,
                    h: dh,
                },
            );
        }
        {
            // Search TextInput: clipped horizontally in a small layer so the
            // caret, selection and long queries scroll like QML TextInput.
            let fs = if large { 16.0 } else { 14.0 };
            let max_w = (search.w - 20).max(1);
            let tx = search.x + 10;
            let ty = search.y + ((search.h as f32 - fs * 1.3) / 2.0).round() as i32 - 2;
            let cursor = state.search_cursor.min(state.search_char_count());
            let cursor_x = assets.text_width_px(state.search_prefix(cursor), fs, false);
            let scroll = if cursor_x > max_w - 2 {
                cursor_x - (max_w - 2)
            } else {
                0
            };
            let mut layer = Image::new(max_w as u32, search.h.max(1) as u32);
            let text_x = -scroll;
            let text_y = ty - search.y;
            let sel_bounds = state.search_selection();
            if let Some((start, end)) = sel_bounds {
                let x1 = assets.text_width_px(state.search_prefix(start), fs, false);
                let x2 = assets.text_width_px(state.search_prefix(end), fs, false);
                layer.fill_rect(
                    text_x + x1,
                    text_y - 2,
                    (x2 - x1).max(1),
                    (fs * 1.3).ceil() as i32 + 4,
                    Color::rgba(70, 130, 200, 150),
                );
            }
            if !state.search_query.is_empty() {
                assets.draw_text_px(
                    &mut layer,
                    text_x,
                    text_y,
                    &state.search_query,
                    fs,
                    Color::WHITE,
                    false,
                );
            }
            if sel_bounds.is_none() {
                layer.fill_rect(
                    text_x + cursor_x,
                    text_y - 2,
                    2,
                    (fs * 1.3).ceil() as i32 + 4,
                    Color::WHITE,
                );
            }
            composite_scaled(
                &mut img,
                &layer,
                Rect {
                    x: tx,
                    y: search.y,
                    w: max_w,
                    h: search.h.max(1),
                },
            );
        }
    }
    let (session_bg, lock_rect, shutdown_rect) = session_button_rects(width, height);
    if let Some(bg) = assets.named.get("session_buttons_bg") {
        composite_scaled(&mut img, bg, session_bg);
    } else {
        img.draw_rounded_rect(
            session_bg.x,
            session_bg.y,
            session_bg.w,
            session_bg.h,
            5.0,
            Color::rgba(18, 30, 44, 210),
        );
    }
    let draw_button = |img: &mut Image,
                       normal: &str,
                       hover: &str,
                       press: &str,
                       target: HoverTarget,
                       rect: Rect| {
        if state.pressed == Some(target) {
            if let Some(asset) = assets.named.get(press).or_else(|| assets.named.get(normal)) {
                composite_scaled(img, asset, rect);
            }
        } else if let Some(asset) = assets.named.get(normal) {
            composite_scaled(img, asset, rect);
            let alpha = state.hover_alpha(target);
            if alpha > 0.01 {
                if let Some(hover_asset) = assets.named.get(hover) {
                    composite_scaled_alpha(img, hover_asset, rect, alpha);
                }
            }
        }
    };
    draw_button(
        &mut img,
        "lock",
        "lock_hover",
        "lock_press",
        HoverTarget::Lock,
        lock_rect,
    );
    draw_button(
        &mut img,
        "shutdown",
        "shutdown_hover",
        "shutdown_press",
        HoverTarget::Shutdown,
        shutdown_rect,
    );
    if let Some(lines) = assets.named.get("lines_up") {
        composite_scaled(
            &mut img,
            lines,
            Rect {
                x: 0,
                y: top_h - 1,
                w: width as i32,
                h: 8,
            },
        );
    }

    // ---------------- BottomBar ----------------
    let tab_w = width as i32 - 39;
    let tab_x = (width as i32 - tab_w) / 2 - 1;
    let tab_y = height as i32 - 60;
    let tab_rect = Rect {
        x: tab_x,
        y: tab_y,
        w: tab_w,
        h: 49,
    };
    if let Some(bg) = assets.named.get("tab_buttons_bg") {
        composite_scaled(&mut img, bg, tab_rect);
    } else {
        img.draw_rounded_rect(tab_x, tab_y, tab_w, 49, 5.0, Color::rgba(18, 30, 44, 210));
    }
    let btn_w = tab_w / 3;
    let active_index = state.active_tab.index();
    let indicator = |idx: usize| -> (i32, i32) {
        let base_x = tab_x + (idx as i32 - 1) * btn_w;
        let x = base_x + if idx == 1 { 2 } else { 0 };
        let bw = ((tab_w - 4) / 3 - 1).max(1);
        (x, bw + 3)
    };
    if (1..=3).contains(&active_index) {
        let (mut x, mut w) = indicator(active_index);
        if let Some(tr) = state.tab_transition {
            let from = tr.from.index();
            let to = tr.to.index();
            if (1..=3).contains(&from) && (1..=3).contains(&to) {
                // Reference: BottomBar active button has Behavior on x, 200ms.
                let p = (tr.progress / (200.0 / 240.0)).clamp(0.0, 1.0);
                let (fx, fw) = indicator(from);
                let (tx, tw) = indicator(to);
                x = (fx as f32 + (tx - fx) as f32 * p).round() as i32;
                w = (fw as f32 + (tw - fw) as f32 * p).round() as i32;
            }
        }
        let dst = Rect {
            x,
            y: height as i32 - 43,
            w,
            h: 29,
        };
        if let Some(btn) = assets.named.get("tab_button") {
            composite_nine_slice(&mut img, btn, 6, 7, 0, 0, dst);
        } else {
            img.draw_rounded_rect(
                dst.x,
                dst.y,
                dst.w,
                dst.h,
                5.0,
                Color::rgba(76, 140, 200, 255),
            );
        }
    }
    let labels = [
        assets.tr("Welcome"),
        assets.tr("Applications"),
        assets.tr("TimeFrame"),
    ];
    let row_y = height as i32 - 42;
    let tab_blend = state.tab_label_blend.clamp(0.0, 1.0);
    for (i, label) in labels.iter().enumerate() {
        let cx = tab_x + i as i32 * btn_w + btn_w / 2;
        let active = active_index == i + 1;
        let prev_active = state.tab_label_prev == i + 1;
        let black_amount = if active == prev_active {
            if active {
                1.0
            } else {
                0.0
            }
        } else if active {
            tab_blend
        } else {
            1.0 - tab_blend
        };
        let v = (255.0 + (0.0 - 255.0) * black_amount)
            .round()
            .clamp(0.0, 255.0) as u8;
        let color = Color::rgba(v, v, v, 255);
        let w = assets.text_width_px(label, 13.0, false);
        let ty = row_y + ((27.0f32 - 13.0f32 * 1.3) / 2.0).round() as i32;
        assets.draw_text_px(&mut img, cx - w / 2, ty, label, 13.0, color, false);
    }

    // ---------------- Tab content ----------------
    let caption_pt = sizes.icon_text_size() as f32 * 4.0 / 3.0;
    if let Some(tr) = state.tab_transition {
        let mut from_layer = Image::new(width, height);
        let mut to_layer = Image::new(width, height);
        render_tab_content(
            tr.from,
            &mut from_layer,
            state,
            assets,
            width,
            height,
            caption_pt,
        );
        render_tab_content(
            tr.to,
            &mut to_layer,
            state,
            assets,
            width,
            height,
            caption_pt,
        );
        let progress = tr.progress.clamp(0.0, 1.0);
        let offset = (width as f32 * progress) as i32;
        let dir = if tr.direction >= 0 { 1 } else { -1 };
        img.composite(&from_layer, -dir * offset, 0);
        img.composite(&to_layer, dir * (width as i32 - offset), 0);
    } else if let Some(scroll) = state.page_scroll {
        // Interactive swipe/flick: continuous page position, draw the two
        // pages adjacent to the current position at their pixel offsets.
        let count = page_count(state, width, height) as i32;
        let pos = scroll.position;
        let base = pos.floor() as i32;
        let mut drawn = false;
        for p in [base, base + 1] {
            if p < 0 || p >= count {
                continue;
            }
            let x = ((p as f32 - pos) * width as f32).round() as i32;
            if x <= -(width as i32) || x >= width as i32 {
                continue;
            }
            let mut page_state = state.clone();
            page_state.page = p as usize;
            page_state.page_transition = None;
            page_state.page_scroll = None;
            let mut layer = Image::new(width, height);
            render_tab_content(
                state.active_tab,
                &mut layer,
                &page_state,
                assets,
                width,
                height,
                caption_pt,
            );
            img.composite(&layer, x, 0);
            drawn = true;
        }
        if !drawn {
            render_tab_content(
                state.active_tab,
                &mut img,
                state,
                assets,
                width,
                height,
                caption_pt,
            );
        }
    } else if let Some(pt) = state.page_transition {
        if let Some(count) = {
            let c = page_count(state, width, height);
            (c > 1).then_some(c)
        } {
            let _ = count;
            let mut from_state = state.clone();
            from_state.page = pt.from;
            from_state.page_transition = None;
            let mut to_state = state.clone();
            to_state.page = pt.to;
            to_state.page_transition = None;
            let mut from_layer = Image::new(width, height);
            let mut to_layer = Image::new(width, height);
            render_tab_content(
                state.active_tab,
                &mut from_layer,
                &from_state,
                assets,
                width,
                height,
                caption_pt,
            );
            render_tab_content(
                state.active_tab,
                &mut to_layer,
                &to_state,
                assets,
                width,
                height,
                caption_pt,
            );
            let progress = pt.progress.clamp(0.0, 1.0);
            let offset = (width as f32 * progress) as i32;
            let dir = if pt.direction >= 0 { 1 } else { -1 };
            img.composite(&from_layer, -dir * offset, 0);
            img.composite(&to_layer, dir * (width as i32 - offset), 0);
        } else {
            render_tab_content(
                state.active_tab,
                &mut img,
                state,
                assets,
                width,
                height,
                caption_pt,
            );
        }
    } else {
        render_tab_content(
            state.active_tab,
            &mut img,
            state,
            assets,
            width,
            height,
            caption_pt,
        );
    }

    if state.tab_transition.is_none() {
        if state.stack_popup.is_some() && (state.popup_open || state.popup_closing) {
            draw_stack_popup(&mut img, state, assets, width, height, caption_pt);
        }
        // Keyboard selection highlight with 150ms move/fade animation.
        if !state.popup_closing
            && state.page_transition.is_none()
            && state.page_scroll.is_none()
            && state.drag_visual.is_none()
        {
            if let (Some(rect), alpha) = (state.highlight_rect(), state.highlight_alpha()) {
                if alpha > 0.01 {
                    if let Some(sel) = assets.named.get("grid_selection") {
                        let faded;
                        let sel_ref = if alpha < 0.999 {
                            faded = sel.with_opacity(alpha);
                            &faded
                        } else {
                            sel
                        };
                        composite_nine_slice(&mut img, sel_ref, 5, 7, 5, 7, rect);
                    }
                }
            }
        }
        if state.drag_visual.is_none() {
            if let Some(rect) = state.drag_highlight {
                if let Some(sel) = assets.named.get("grid_selection") {
                    composite_nine_slice(
                        &mut img,
                        sel,
                        5,
                        7,
                        5,
                        7,
                        Rect {
                            x: rect.x,
                            y: rect.y,
                            w: rect.w + 2,
                            h: rect.h + 2,
                        },
                    );
                }
            }
        }
        draw_drag_visual(&mut img, state, assets, width, height, caption_pt);
    }

    if state.plugin_manager.is_some() {
        draw_plugin_manager(&mut img, state, assets, width, height);
    } else if !state.popup_open && !state.popup_closing {
        if let Some(tooltip) = &state.tooltip {
            draw_tooltip(
                &mut img,
                assets,
                tooltip,
                width,
                height,
                state.tooltip_alpha.clamp(0.0, 1.0),
            );
        }
    }

    if state.plugin_manager.is_none()
        && state.tab_transition.is_none()
        && state.active_tab != Tab::TimeFrame
        && !state.popup_open
        && !state.popup_closing
    {
        draw_page_dots(&mut img, state, width, height);
    }

    if state.window_fade < 1.0 {
        let overlay = ((1.0 - state.window_fade.clamp(0.0, 1.0)) * 255.0).round() as u8;
        if overlay > 0 {
            img.fill_rect(
                0,
                0,
                width as i32,
                height as i32,
                Color::rgba(0, 0, 0, overlay),
            );
        }
    }

    img
}

fn draw_stack_popup(
    img: &mut Image,
    state: &UiState,
    assets: &UiAssets,
    width: u32,
    height: u32,
    caption_pt: f32,
) {
    let Some((panel, layout)) = stack_popup_layout(state, width, height) else {
        return;
    };
    let Some(popup) = &state.stack_popup else {
        return;
    };
    // 0.6 alpha darkener animated over 200ms while the popup opens/closes.
    let dim = state.popup_dim.clamp(0.0, 1.0);
    let dark = (153.0 * dim).round().clamp(0.0, 255.0) as u8;
    if dark > 0 {
        img.fill_rect(
            0,
            0,
            width as i32,
            height as i32,
            Color::rgba(0, 0, 0, dark),
        );
    }
    let eased = ease_in_out_quad(state.popup_anim.clamp(0.0, 1.0));
    // Arrow above the panel, anchored to the stack icon column.
    if eased > 0.05 {
        if let Some(arrow) = assets.named.get("popup_arrow") {
            let arrow_x = state
                .apps
                .iter()
                .position(|a| a.storage_id == popup.parent_storage_id)
                .and_then(|idx| {
                    applications_layout(state, width, height).and_then(|alayout| {
                        if idx >= alayout.item_offset
                            && idx < alayout.item_offset + alayout.item_count
                        {
                            let local = idx - alayout.item_offset;
                            let cell = cell_rect(&alayout.grid, alayout.grid_top, local);
                            Some(cell.x + cell.w / 2)
                        } else {
                            None
                        }
                    })
                })
                .unwrap_or(panel.x + panel.w / 4);
            let ax = (arrow_x - arrow.width as i32 / 2)
                .clamp(0, (width as i32 - arrow.width as i32).max(0));
            let ay = (panel.y - arrow.height as i32 - 1).max(0);
            composite_scaled_alpha(
                img,
                arrow,
                Rect {
                    x: ax,
                    y: ay,
                    w: arrow.width as i32,
                    h: arrow.height as i32,
                },
                eased,
            );
        }
    }
    let shadow_h = assets
        .named
        .get("popup_group_shadow")
        .map(|s| s.height as i32)
        .unwrap_or(0);
    let layer_w = panel.w.max(1);
    let layer_h = (panel.h + shadow_h).max(1);
    let mut layer = Image::new(layer_w as u32, layer_h as u32);
    layer.draw_rounded_rect(0, 0, panel.w, panel.h, 4.0, Color::rgba(255, 255, 255, 79));
    layer.draw_rounded_rect(
        1,
        1,
        panel.w - 2,
        panel.h - 2,
        3.0,
        Color::rgba(20, 32, 44, 247),
    );
    if let Some(shadow) = assets.named.get("popup_group_shadow") {
        composite_scaled(
            &mut layer,
            shadow,
            Rect {
                x: 0,
                y: panel.h,
                w: panel.w,
                h: shadow_h,
            },
        );
    }
    let editing = state.popup_title_edit.is_some();
    let title = state
        .popup_title_edit
        .clone()
        .unwrap_or_else(|| assets.tr(&popup.title));
    let title_max_w = panel.w - 100;
    if editing {
        if let Some((start, end)) = state.popup_title_selection() {
            let x1 = (39 + assets.text_width_px(state.popup_title_prefix(start), 18.0, true))
                .min(39 + title_max_w);
            let x2 = (39 + assets.text_width_px(state.popup_title_prefix(end), 18.0, true))
                .min(39 + title_max_w);
            if x2 > x1 {
                layer.fill_rect(x1, 30, x2 - x1, 22, Color::rgba(70, 130, 200, 170));
            }
        }
    }
    draw_raised_text(
        assets,
        &mut layer,
        39,
        28,
        &title,
        18.0,
        Color::rgba(0xee, 0xee, 0xee, 255),
        title_max_w,
        true,
    );
    if editing {
        let caret_x = (39
            + assets.text_width_px(
                state.popup_title_prefix(state.popup_title_cursor),
                18.0,
                true,
            ))
        .min(39 + title_max_w);
        layer.fill_rect(caret_x, 27, 2, 24, Color::WHITE);
    }
    if let Some(pen) = assets.named.get("pen") {
        let tw = assets.text_width_px(&title, 18.0, true).min(title_max_w);
        composite_scaled(
            &mut layer,
            pen,
            Rect {
                x: (39 + tw + 12).min(panel.w - 30),
                y: 26,
                w: 20,
                h: 20,
            },
        );
    }
    let local_layout = GroupLayout {
        title: popup.title.clone(),
        header_y: None,
        grid_top: layout.grid_top - panel.y,
        grid: GridGeometry {
            left: layout.grid.left - panel.x,
            ..layout.grid
        },
        item_offset: 0,
        item_count: layout.item_count,
    };
    draw_launcher_grid(
        assets,
        &mut layer,
        &local_layout,
        &popup.items,
        caption_pt,
        Some(&state.cell_moves),
        state
            .drag_visual
            .as_ref()
            .map(|v| v.item.storage_id.as_str()),
    );
    let reveal_h = ((layer_h as f32 * eased).round() as i32).clamp(0, layer_h);
    if reveal_h > 0 {
        composite_region(
            img, &layer, 0, 0, layer_w, reveal_h, panel.x, panel.y, layer_w, reveal_h,
        );
    }
}

fn draw_plugin_manager(
    img: &mut Image,
    state: &UiState,
    assets: &UiAssets,
    width: u32,
    height: u32,
) {
    let Some(pm) = &state.plugin_manager else {
        return;
    };
    let panel = plugin_manager_panel(width, height);
    img.fill_rect(0, 0, width as i32, height as i32, Color::rgba(0, 0, 0, 178));
    img.draw_rounded_rect(
        panel.x,
        panel.y,
        panel.w,
        panel.h,
        6.0,
        Color::rgba(255, 255, 255, 79),
    );
    img.draw_rounded_rect(
        panel.x + 1,
        panel.y + 1,
        panel.w - 2,
        panel.h - 2,
        5.0,
        Color::rgba(18, 28, 40, 250),
    );
    let title = assets.tr("Plugins");
    assets.draw_text_px(
        img,
        panel.x + 20,
        panel.y + 16,
        &title,
        18.0,
        Color::WHITE,
        true,
    );
    assets.draw_text_px(
        img,
        panel.x + panel.w - 58,
        panel.y + 21,
        "Esc",
        12.0,
        Color::rgba(180, 190, 200, 255),
        false,
    );
    if pm.entries.is_empty() {
        let empty = assets.tr("No plugins discovered");
        assets.draw_text_px(
            img,
            panel.x + 24,
            panel.y + 74,
            &empty,
            14.0,
            Color::rgba(200, 205, 210, 255),
            false,
        );
        return;
    }
    let (viewport, _total, scroll, max_scroll) =
        plugin_manager_scroll_metrics(state, width, height);
    let list_h = viewport.h.max(1);
    let mut list_layer = Image::new(panel.w.max(1) as u32, list_h as u32);
    for row in plugin_manager_rows(state, width, height) {
        let Some(entry) = pm.entries.get(row.plugin) else {
            continue;
        };
        let row = PluginRowLayout {
            rect: Rect {
                x: row.rect.x - panel.x,
                y: row.rect.y - viewport.y,
                w: row.rect.w,
                h: row.rect.h,
            },
            plugin: row.plugin,
            cap: row.cap,
            toggle: row.toggle.map(|t| Rect {
                x: t.x - panel.x,
                y: t.y - viewport.y,
                w: t.w,
                h: t.h,
            }),
        };
        let img = &mut list_layer;
        match row.cap {
            None => {
                if row.plugin == pm.selected {
                    img.draw_rounded_rect(
                        row.rect.x,
                        row.rect.y,
                        row.rect.w,
                        row.rect.h,
                        4.0,
                        Color::rgba(60, 90, 130, 180),
                    );
                }
                let name = format!("{}  ({})", entry.name, entry.kind);
                assets.draw_text_px(
                    img,
                    row.rect.x + 12,
                    row.rect.y + 5,
                    &name,
                    14.0,
                    Color::WHITE,
                    true,
                );
                let sub = format!(
                    "{} · v{}{}",
                    entry.id,
                    entry.version,
                    if entry.has_wasm {
                        String::new()
                    } else {
                        format!(" · {}", assets.tr("no wasm"))
                    }
                );
                assets.draw_text_px(
                    img,
                    row.rect.x + 12,
                    row.rect.y + 22,
                    &sub,
                    10.5,
                    Color::rgba(180, 190, 200, 255),
                    false,
                );
                if let Some(toggle) = row.toggle {
                    let bg = if entry.enabled {
                        Color::rgba(52, 140, 86, 240)
                    } else {
                        Color::rgba(70, 80, 92, 240)
                    };
                    img.draw_rounded_rect(toggle.x, toggle.y, toggle.w, toggle.h, 4.0, bg);
                    let label = if entry.enabled {
                        assets.tr("enabled")
                    } else {
                        assets.tr("disabled")
                    };
                    let lw = assets.text_width_px(&label, 11.0, false);
                    assets.draw_text_px(
                        img,
                        toggle.x + (toggle.w - lw) / 2,
                        toggle.y + 4,
                        &label,
                        11.0,
                        Color::WHITE,
                        false,
                    );
                }
            }
            Some(ci) => {
                let Some(cap) = entry.capabilities.get(ci) else {
                    continue;
                };
                if pm.selected_cap == Some(ci) && row.plugin == pm.selected {
                    img.draw_rounded_rect(
                        row.rect.x - 2,
                        row.rect.y,
                        row.rect.w + 4,
                        row.rect.h,
                        3.0,
                        Color::rgba(54, 78, 110, 180),
                    );
                }
                if let Some(toggle) = row.toggle {
                    img.draw_rounded_rect(
                        toggle.x,
                        toggle.y,
                        toggle.w,
                        toggle.h,
                        3.0,
                        Color::rgba(30, 42, 56, 255),
                    );
                    if cap.granted {
                        img.fill_rect(
                            toggle.x + 3,
                            toggle.y + 3,
                            toggle.w - 6,
                            toggle.h - 6,
                            Color::rgba(70, 160, 205, 255),
                        );
                    }
                }
                assets.draw_text_px(
                    img,
                    row.rect.x + 30,
                    row.rect.y + 4,
                    &cap.spec,
                    12.0,
                    if cap.granted {
                        Color::WHITE
                    } else {
                        Color::rgba(190, 195, 200, 255)
                    },
                    false,
                );
            }
        }
    }
    composite_region(
        img,
        &list_layer,
        0,
        0,
        panel.w.max(1),
        list_h,
        panel.x,
        viewport.y,
        panel.w.max(1),
        list_h,
    );
    if max_scroll > 0 {
        let track_x = panel.x + panel.w - 9;
        let track_w = 4;
        img.draw_rounded_rect(
            track_x,
            viewport.y + 2,
            track_w,
            (list_h - 4).max(1),
            2.0,
            Color::rgba(255, 255, 255, 28),
        );
        let total = list_h + max_scroll;
        let thumb_h = ((list_h as f32 * list_h as f32) / total.max(1) as f32)
            .round()
            .clamp(24.0, list_h as f32) as i32;
        let thumb_y = viewport.y
            + (((list_h - thumb_h) as f32 * scroll as f32 / max_scroll as f32).round() as i32);
        img.draw_rounded_rect(
            track_x,
            thumb_y,
            track_w,
            thumb_h,
            2.0,
            Color::rgba(255, 255, 255, 115),
        );
    }
    let hint = assets.tr("Up/Down select · Left/Right fold · Space toggle · Esc close");
    assets.draw_text_px(
        img,
        panel.x + 20,
        panel.y + panel.h - 24,
        &hint,
        11.0,
        Color::rgba(170, 180, 190, 255),
        false,
    );
}

fn draw_page_dots(img: &mut Image, state: &UiState, width: u32, height: u32) {
    let count = page_count(state, width, height);
    if count <= 1 {
        return;
    }
    let active = state.page.min(count - 1);
    let prev = state.page_dot_prev;
    let blend = state.page_dot_blend.clamp(0.0, 1.0);
    for (i, rect) in page_dot_hit_rects(state, width, height)
        .into_iter()
        .enumerate()
    {
        let cx = rect.x + rect.w / 2;
        let cy = rect.y + rect.h / 2;
        let is_active = i == active;
        let was_active = i == prev;
        let white_amount = if is_active && was_active {
            1.0
        } else if is_active {
            blend
        } else if was_active {
            1.0 - blend
        } else {
            0.0
        };
        let v = (128.0 + (255.0 - 128.0) * white_amount)
            .round()
            .clamp(0.0, 255.0) as u8;
        img.draw_rounded_rect(cx - 3, cy - 3, 6, 6, 3.0, Color::rgba(v, v, v, 255));
    }
}

fn render_tab_content(
    tab: Tab,
    img: &mut Image,
    state: &UiState,
    assets: &UiAssets,
    width: u32,
    height: u32,
    caption_pt: f32,
) {
    match tab {
        Tab::Welcome => {
            let groups = welcome_groups(state, width, height);
            for layout in &groups {
                let items: &[LauncherItem] = match layout.title.as_str() {
                    "Recent Applications" => &state.recent_apps,
                    "Places" => &state.places,
                    _ => &state.documents,
                };
                let offset = layout.item_offset.min(items.len());
                let end = (offset + layout.item_count).min(items.len());
                let visible = &items[offset..end];
                if let Some(y) = layout.header_y {
                    let title = assets.tr(&layout.title);
                    draw_group_header(assets, img, &title, y);
                    if layout.title == "Recent Documents" {
                        let tw = assets.text_width_px(&title, 14.0, true);
                        let rect = Rect {
                            x: 39 + tw + 10,
                            y: y + 2,
                            w: 24,
                            h: 24,
                        };
                        let pressed_clear = state.pressed == Some(HoverTarget::Clear);
                        let clear_key = if pressed_clear {
                            "clear_pressed"
                        } else {
                            "clear"
                        };
                        if let Some(clear) = assets
                            .named
                            .get(clear_key)
                            .or_else(|| assets.named.get("clear"))
                        {
                            let angle = state.clear_rotation_deg();
                            if angle.abs() > 0.01 {
                                let rotated = rotate_image_deg(clear, angle, (17.0, 5.0));
                                composite_scaled(img, &rotated, rect);
                            } else {
                                composite_scaled(img, clear, rect);
                            }
                            if !pressed_clear && !state.clear_anim_active {
                                let alpha = state.hover_alpha(HoverTarget::Clear);
                                if alpha > 0.01 {
                                    if let Some(hover) = assets.named.get("clear_hover") {
                                        composite_scaled_alpha(img, hover, rect, alpha);
                                    }
                                }
                            }
                        }
                    }
                }
                draw_launcher_grid(
                    assets,
                    img,
                    layout,
                    visible,
                    caption_pt,
                    Some(&state.cell_moves),
                    state
                        .drag_visual
                        .as_ref()
                        .map(|v| v.item.storage_id.as_str()),
                );
                if layout.title == "Recent Applications" {
                    for (idx, item) in visible.iter().enumerate() {
                        let global_idx = offset + idx;
                        let pinned = item.pinned == Some(true);
                        let item_hover =
                            state.hover_item == Some((ItemSource::RecentApps, global_idx));
                        let pin_hover = matches!(state.hover, Some(HoverTarget::Pin(i)) if i == global_idx)
                            && item_hover;
                        let pressed_pin = state.pressed == Some(HoverTarget::Pin(global_idx));
                        let asset_key = if pinned {
                            if pin_hover {
                                "clip_active_hover"
                            } else {
                                "clip_active"
                            }
                        } else if item_hover {
                            if pin_hover {
                                if pressed_pin {
                                    "clip_pressed"
                                } else {
                                    "clip_button_hover"
                                }
                            } else {
                                "clip_icon_hover"
                            }
                        } else {
                            ""
                        };
                        let alpha = state
                            .pin_alphas
                            .get(&item.storage_id)
                            .copied()
                            .unwrap_or(if pinned { 1.0 } else { 0.0 });
                        if alpha <= 0.01 {
                            continue;
                        }
                        let chosen = if asset_key.is_empty() {
                            if pinned {
                                "clip_active"
                            } else {
                                "clip_icon_hover"
                            }
                        } else {
                            asset_key
                        };
                        if let Some(pin_asset) = assets
                            .named
                            .get(chosen)
                            .or_else(|| assets.named.get("clip_active"))
                        {
                            let cell = cell_rect(&layout.grid, layout.grid_top, idx);
                            composite_scaled_alpha(
                                img,
                                pin_asset,
                                Rect {
                                    x: cell.x + cell.w - 6 - 24,
                                    y: (cell.y - 9).max(0),
                                    w: 24,
                                    h: 24,
                                },
                                alpha,
                            );
                        }
                    }
                }
            }
        }
        Tab::Applications => {
            if let Some(layout) = applications_layout(state, width, height) {
                let offset = layout.item_offset.min(state.apps.len());
                let end = (offset + layout.item_count).min(state.apps.len());
                draw_launcher_grid(
                    assets,
                    img,
                    &layout,
                    &state.apps[offset..end],
                    caption_pt,
                    Some(&state.cell_moves),
                    state
                        .drag_visual
                        .as_ref()
                        .map(|v| v.item.storage_id.as_str()),
                );
            }
        }
        Tab::Search => {
            let groups = search_groups(state, width, height);
            for (runner, _count, layout) in &groups {
                let header_y = layout.header_y.unwrap_or(layout.grid_top - 40);
                let title = assets.tr(&layout.title);
                draw_group_header(assets, img, &title, header_y);
                let Some(group) = state.search.groups.iter().find(|g| &g.runner == runner) else {
                    continue;
                };
                let offset = layout.item_offset.min(group.items.len());
                let end = (offset + layout.item_count).min(group.items.len());
                for (idx, item) in group.items[offset..end].iter().enumerate() {
                    let rect = cell_rect(&layout.grid, layout.grid_top, idx);
                    let icon_size = layout.grid.icon_size;
                    let icon_x = rect.x + (rect.w - icon_size) / 2;
                    let icon_y = rect.y + layout.grid.icon_top;
                    draw_icon(
                        assets,
                        img,
                        &item.icon,
                        Rect {
                            x: icon_x,
                            y: icon_y,
                            w: icon_size,
                            h: icon_size,
                        },
                    );
                    let cap_y = icon_y + icon_size + layout.grid.caption_gap;
                    draw_wrapped_centered(
                        assets,
                        img,
                        rect.x + rect.w / 2,
                        cap_y,
                        &item.caption,
                        caption_pt,
                        Color::rgba(0xee, 0xee, 0xee, 255),
                        rect.w - 10,
                        3,
                        true,
                    );
                }
            }
        }
        Tab::TimeFrame => render_timeframe(img, state, assets, width, height),
    }
}

/// Tooltip text/anchor for a hovered item.
pub fn tooltip_data(state: &UiState, hit: &ItemHit) -> Option<TooltipData> {
    let (title, content) = match &hit.source {
        ItemSource::RecentApps => {
            let item = state.recent_apps.get(hit.index)?;
            (item.caption.clone(), item.description.clone())
        }
        ItemSource::Places => {
            let item = state.places.get(hit.index)?;
            (item.caption.clone(), item.description.clone())
        }
        ItemSource::Documents => {
            let item = state.documents.get(hit.index)?;
            (item.caption.clone(), item.description.clone())
        }
        ItemSource::Applications => {
            let item = state.apps.get(hit.index)?;
            (item.caption.clone(), item.description.clone())
        }
        ItemSource::Search(runner) => {
            let item = state.search.get(runner, hit.index)?;
            (item.caption.clone(), item.description.clone())
        }
        ItemSource::Timeline {
            day_index,
            activity_index,
        } => {
            let activities = timeline_display_activities(state, *day_index);
            let activity = activities.get(*activity_index)?;
            let title = file_name(&activity.path);
            (
                title,
                format!("{} · {}", activity.kind.as_str(), activity.mime),
            )
        }
        ItemSource::StackItem { index } => {
            let item = state.stack_popup.as_ref()?.items.get(*index)?;
            (item.caption.clone(), item.description.clone())
        }
    };
    Some(TooltipData {
        title,
        content,
        anchor: hit.rect,
    })
}

fn draw_tooltip(
    img: &mut Image,
    assets: &UiAssets,
    tip: &TooltipData,
    width: u32,
    height: u32,
    alpha: f32,
) {
    if alpha <= 0.01 {
        return;
    }
    let panel_w = 200;
    let inner_w = panel_w - 20;
    let title_lines = assets.wrap_text(&tip.title, 13.0, inner_w, 3, true);
    let content_lines = assets.wrap_text(&tip.content, 12.0, inner_w, 6, false);
    let title_h = title_lines.len() as i32 * 17;
    let content_h = content_lines.len() as i32 * 16;
    let panel_h = 24 + title_h + if content_h > 0 { 6 + content_h } else { 0 } + 12;
    let x = (tip.anchor.x + tip.anchor.w / 2 - panel_w / 2)
        .clamp(1, (width as i32 - panel_w - 1).max(1));
    let mut y = tip.anchor.y + tip.anchor.h + 4;
    if y + panel_h > height as i32 - 8 {
        y = (tip.anchor.y - panel_h - 4).max(2);
    }
    let margin = 4i32;
    let mut layer = Image::new(
        (panel_w + 9 + margin).max(1) as u32,
        (panel_h + margin * 2).max(1) as u32,
    );
    let panel = Rect {
        x: margin,
        y: margin,
        w: panel_w + 5,
        h: panel_h,
    };
    if let Some(bg) = assets.named.get("tooltip") {
        composite_nine_slice(&mut layer, bg, 12, 10, 11, 11, panel);
    } else {
        layer.draw_rounded_rect(
            panel.x,
            panel.y,
            panel_w,
            panel_h,
            6.0,
            Color::rgba(18, 24, 32, 235),
        );
    }
    let mut ty = margin + 12;
    for line in &title_lines {
        let w = assets.text_width_px(line, 13.0, true);
        assets.draw_text_px(
            &mut layer,
            margin + (panel_w - w) / 2,
            ty,
            line,
            13.0,
            Color::WHITE,
            true,
        );
        ty += 17;
    }
    if !content_lines.is_empty() {
        ty += 6;
        for line in &content_lines {
            let w = assets.text_width_px(line, 12.0, false);
            assets.draw_text_px(
                &mut layer,
                margin + (panel_w - w) / 2,
                ty,
                line,
                12.0,
                Color::rgba(0xee, 0xee, 0xee, 255),
                false,
            );
            ty += 16;
        }
    }
    let faded;
    let layer_ref = if alpha < 0.999 {
        faded = layer.with_opacity(alpha);
        &faded
    } else {
        &layer
    };
    img.composite(layer_ref, x - margin, y - margin);
}
/// Clickable rect of the clear button in the Recent Documents group header.
pub fn documents_clear_rect(
    assets: &UiAssets,
    state: &UiState,
    width: u32,
    height: u32,
) -> Option<Rect> {
    let groups = welcome_groups(state, width, height);
    let layout = groups.iter().find(|g| g.title == "Recent Documents")?;
    let header_y = layout.header_y?;
    let title = assets.tr("Recent Documents");
    let tw = assets.text_width_px(&title, 14.0, true);
    let rect = Rect {
        x: 39 + tw + 10,
        y: header_y + 2,
        w: 24,
        h: 24,
    };
    let top = top_bar_height(height);
    let bottom = height as i32 - BOTTOM_BAR_HEIGHT - 34;
    if rect.y < top || rect.y + rect.h > bottom {
        return None;
    }
    Some(rect)
}

fn format_date((year, month, day): (i32, u32, u32), assets: &UiAssets) -> String {
    const MONTHS: [&str; 12] = [
        "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
    ];
    let raw = MONTHS
        .get(month.saturating_sub(1) as usize)
        .copied()
        .unwrap_or("UND");
    let m = assets.tr(raw);
    format!("{day:02} {m} {year}")
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

fn draw_filter_box(assets: &UiAssets, img: &mut Image, rect: Rect, label: &str) {
    img.draw_rounded_rect(
        rect.x,
        rect.y,
        rect.w,
        rect.h - 2,
        4.0,
        Color::rgba(20, 26, 34, 190),
    );
    img.draw_rounded_rect(
        rect.x,
        rect.y,
        rect.w,
        rect.h - 2,
        4.0,
        Color::rgba(150, 160, 175, 130),
    );
    let inner = Rect {
        x: rect.x,
        y: rect.y,
        w: rect.w - 24,
        h: rect.h - 2,
    };
    let w = assets.text_width_px(label, 20.0, false);
    assets.draw_text_clipped_px(
        img,
        inner.x + (inner.w - w) / 2,
        rect.y + ((rect.h as f32 - 20.0 * 1.3) / 2.0).round() as i32,
        label,
        20.0,
        Color::WHITE,
        inner.w - 8,
        false,
    );
    if let Some(arrow) = assets.named.get("tf_drop_down") {
        composite_scaled(
            img,
            arrow,
            Rect {
                x: rect.x + rect.w - 24,
                y: rect.y,
                w: 24,
                h: rect.h - 2,
            },
        );
    }
}

fn render_time_scale(img: &mut Image, state: &UiState, assets: &UiAssets, width: u32, height: u32) {
    let rect = timeline_scale_rect(width, height);
    let visible_months = timeline_months_visible(state, width, height);
    let day_count = timeline_filtered_days(state).len();
    let visible = timeline_display_index(state, day_count);
    let day = timeline_filtered_days(state).get(visible).cloned();
    let selected_year = day.as_ref().map(|d| d.date.0);
    let selected_month = day.as_ref().map(|d| (d.date.0, d.date.1));
    if let Some(first) = visible_months.first() {
        let list_x = first.1.x;
        let list_w = visible_months.len() as i32 * 110;
        if let Some(left) = assets.named.get("tf_scale_left") {
            composite_scaled(
                img,
                left,
                Rect {
                    x: list_x,
                    y: rect.y + 20,
                    w: 20,
                    h: 40,
                },
            );
        }
        if let Some(right) = assets.named.get("tf_scale_right") {
            composite_scaled(
                img,
                right,
                Rect {
                    x: list_x + list_w - 20,
                    y: rect.y + 20,
                    w: 20,
                    h: 40,
                },
            );
        }
        if let Some(center) = assets.named.get("tf_scale_center") {
            composite_scaled(
                img,
                center,
                Rect {
                    x: list_x + 20,
                    y: rect.y + 20,
                    w: (list_w - 40).max(1),
                    h: 40,
                },
            );
        } else {
            img.draw_rounded_rect(
                list_x,
                rect.y + 28,
                list_w,
                24,
                4.0,
                Color::rgba(40, 50, 64, 190),
            );
        }
        let mut active_x: Option<i32> = None;
        let mut prev_x: Option<i32> = None;
        for ((year, month), slot) in &visible_months {
            let mx = slot.x;
            if let Some(month_img) = assets.named.get("tf_month1") {
                composite_scaled(
                    img,
                    month_img,
                    Rect {
                        x: mx + 10,
                        y: rect.y + 8,
                        w: 90,
                        h: 30,
                    },
                );
            }
            let m_msg = [
                "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
            ]
            .get(month.saturating_sub(1) as usize)
            .copied()
            .unwrap_or("UND");
            let m_name = assets.tr(m_msg);
            let tw = assets.text_width_px(&m_name, 20.0, false);
            assets.draw_text_px(
                img,
                mx + (110 - tw) / 2,
                rect.y + 58,
                &m_name,
                20.0,
                Color::WHITE,
                false,
            );
            if selected_month == Some((*year, *month)) {
                active_x = Some(mx);
            }
            if state.month_scale_prev == Some((*year, *month)) {
                prev_x = Some(mx);
            }
        }
        // 300ms Behavior on x of the reference highlight item.
        let duration = state.month_scale_blend.clamp(0.0, 1.0);
        let hx = match (prev_x, active_x) {
            (Some(px), Some(ax)) if duration < 1.0 && px != ax => {
                px + ((ax - px) as f32 * duration).round() as i32
            }
            (_, Some(ax)) => ax,
            _ => list_x,
        };
        if let Some(left) = assets.named.get("tf_active_left") {
            composite_scaled(
                img,
                left,
                Rect {
                    x: hx,
                    y: rect.y + 24,
                    w: 12,
                    h: 32,
                },
            );
        }
        if let Some(right) = assets.named.get("tf_active_right") {
            composite_scaled(
                img,
                right,
                Rect {
                    x: hx + 100,
                    y: rect.y + 24,
                    w: 12,
                    h: 32,
                },
            );
        }
        if let Some(center) = assets.named.get("tf_active_center") {
            composite_scaled(
                img,
                center,
                Rect {
                    x: hx + 12,
                    y: rect.y + 24,
                    w: 88,
                    h: 32,
                },
            );
        }
    }
    // Year label on the left.
    if let Some(year) = selected_year {
        let y_text = year.to_string();
        assets.draw_text_px(img, rect.x, rect.y + 28, &y_text, 20.0, Color::WHITE, false);
    }
}

fn draw_activity_tile(
    assets: &UiAssets,
    img: &mut Image,
    rect: Rect,
    activity: &Activity,
    compact: bool,
    state: &UiState,
) {
    let label_h = if compact { 26 } else { 20 };
    let inner = Rect {
        x: rect.x + 4,
        y: rect.y + 4,
        w: (rect.w - 8).max(8),
        h: (rect.h - 8 - label_h).max(8),
    };
    let active_video = state.video_path.as_ref() == Some(&activity.path);
    let video_frame = if active_video {
        assets
            .video_frame
            .as_ref()
            .filter(|(path, _)| path == &activity.path)
            .map(|(_, frame)| frame)
    } else {
        None
    };
    if let Some(frame) = video_frame {
        let fitted = resize_fit_within(frame, inner.w as u32, inner.h as u32);
        let px = inner.x + (inner.w - fitted.width as i32) / 2;
        let py = inner.y + (inner.h - fitted.height as i32) / 2;
        img.composite(&fitted, px, py);
    } else if let Some(preview) = assets.preview(&activity.path) {
        let fitted = resize_fit_within(preview, inner.w as u32, inner.h as u32);
        let px = inner.x + (inner.w - fitted.width as i32) / 2;
        let py = inner.y + (inner.h - fitted.height as i32) / 2;
        img.composite(&fitted, px, py);
    } else {
        let icon_name = match activity.kind {
            ActivityKind::Video => "video-x-generic",
            ActivityKind::Document => "application-pdf",
            ActivityKind::Image => "image-x-generic",
        };
        let size = ((inner.w.min(inner.h) * 2) / 3).max(24) as u32;
        let ix = inner.x + (inner.w - size as i32) / 2;
        let iy = inner.y + (inner.h - size as i32) / 2;
        draw_icon(
            assets,
            img,
            icon_name,
            Rect {
                x: ix,
                y: iy,
                w: size as i32,
                h: size as i32,
            },
        );
    }
    if activity.kind == ActivityKind::Video && !active_video {
        if let Some(play) = assets.named.get("tf_play") {
            let size = 32.min(inner.w).min(inner.h).max(16) as u32;
            composite_scaled(
                img,
                play,
                Rect {
                    x: inner.x + (inner.w - size as i32) / 2,
                    y: inner.y + (inner.h - size as i32) / 2,
                    w: size as i32,
                    h: size as i32,
                },
            );
        }
    }
    if active_video && state.video_control_alpha > 0.01 {
        let alpha = state.video_control_alpha.clamp(0.0, 1.0);
        let cx = inner.x + inner.w / 2;
        let cy = inner.y + inner.h / 2;
        let dim = (170.0 * alpha).round().clamp(0.0, 255.0) as u8;
        img.draw_rounded_rect(cx - 20, cy - 20, 40, 40, 20.0, Color::rgba(0, 0, 0, dim));
        let ink = (245.0 * alpha).round().clamp(0.0, 255.0) as u8;
        let color = Color::rgba(255, 255, 255, ink);
        if state.video_paused {
            for dy in -8i32..=8 {
                let half = 8 - dy.abs();
                if half > 0 {
                    img.fill_rect(cx - 4, cy + dy, half, 1, color);
                }
            }
        } else {
            img.fill_rect(cx - 8, cy - 8, 5, 16, color);
            img.fill_rect(cx + 3, cy - 8, 5, 16, color);
        }
    }
    let name = file_name(&activity.path);
    let font_px = if compact { 12.0 } else { 11.0 };
    let lines = assets.wrap_text(
        &name,
        font_px,
        rect.w - 6,
        if compact { 2 } else { 1 },
        false,
    );
    let lh = (font_px * 1.3).ceil() as i32;
    for (i, line) in lines.iter().enumerate() {
        let w = assets.text_width_px(line, font_px, false);
        let x = rect.x + (rect.w - w) / 2;
        let y = rect.y + rect.h - label_h + i as i32 * lh;
        assets.draw_text_px(img, x + 1, y + 1, line, font_px, Color::BLACK, false);
        assets.draw_text_px(img, x, y, line, font_px, Color::WHITE, false);
    }
}

fn render_cloud(img: &mut Image, state: &UiState, assets: &UiAssets, width: u32, height: u32) {
    let days = timeline_filtered_days(state);
    let position = state.timeline_position(days.len());
    for column in timeline_cloud_columns_at(state, width, height, position) {
        let Some(day) = days.get(column.day_index) else {
            continue;
        };
        let activities = timeline_cloud_activities(state, column.day_index);
        for (i, act) in activities.iter().enumerate() {
            if let Some(rect) = column.rects.get(i) {
                draw_activity_tile(assets, img, *rect, act, false, state);
                // Reference CloudRect.qml shows the KLook icon at the
                // top-right while the image is hovered.
                let hovered = state.hover_item.as_ref().map(|(source, _)| {
                    *source
                        == ItemSource::Timeline {
                            day_index: column.day_index,
                            activity_index: i,
                        }
                }) == Some(true);
                if hovered {
                    let klook_rect = Rect {
                        x: rect.x + rect.w - 28,
                        y: rect.y + 4,
                        w: 24,
                        h: 24,
                    };
                    if let Some(klook) = assets.icon("klook") {
                        composite_scaled(img, klook, klook_rect);
                    } else {
                        // Fallback when the icon theme has no `klook` icon:
                        // a compact blue "K" badge so the hover affordance is
                        // still visible.
                        img.draw_rounded_rect(
                            klook_rect.x,
                            klook_rect.y,
                            klook_rect.w,
                            klook_rect.h,
                            6.0,
                            Color::rgba(38, 132, 214, 235),
                        );
                        let tw = assets.text_width_px("K", 12.0, true);
                        assets.draw_text_px(
                            img,
                            klook_rect.x + (klook_rect.w - tw) / 2,
                            klook_rect.y + 5,
                            "K",
                            12.0,
                            Color::WHITE,
                            true,
                        );
                    }
                }
            }
        }
        draw_raised_text(
            assets,
            img,
            column.area.x + 10,
            column.area.y + 4,
            &format_date(day.date, assets),
            13.0,
            Color::WHITE,
            column.area.w - 20,
            true,
        );
    }
    let _ = height;
}

/// Horizontal day strip of `galleryView` (GalleryDelegate.qml): every day is
/// a block sized to its columns (`ceil(count / 3)`), slid by the continuous
/// timeline position and clipped to the gallery viewport above TimeScale.
fn render_gallery(img: &mut Image, state: &UiState, assets: &UiAssets, width: u32, height: u32) {
    let days = timeline_filtered_days(state);
    let area = timeline_gallery_area(width, height);
    if days.is_empty() || area.w <= 0 || area.h <= 0 {
        return;
    }
    let mut layer = Image::new(area.w as u32, area.h as u32);
    for block in timeline_gallery_blocks_current(state, width, height) {
        let Some(day) = days.get(block.day_index) else {
            continue;
        };
        let local_x = block.block.x - area.x;
        let label = format_date(day.date, assets);
        draw_raised_text(
            assets,
            &mut layer,
            local_x + 4,
            0,
            &label,
            13.0,
            Color::WHITE,
            (block.block.w - 8).max(60),
            true,
        );
        for (i, act) in day.activities.iter().enumerate() {
            if let Some(rect) = block.cells.get(i) {
                let local = Rect {
                    x: rect.x - area.x,
                    y: rect.y - area.y,
                    w: rect.w,
                    h: rect.h,
                };
                draw_activity_tile(assets, &mut layer, local, act, true, state);
            }
        }
    }
    composite_region(
        img, &layer, 0, 0, area.w, area.h, area.x, area.y, area.w, area.h,
    );
}

/// Reference `SocialAuthorization.qml` stub: two plugin cards with a 128px
/// icon and a Login/Logout button. Authorization is purely local (no network
/// or OAuth is performed).
fn render_social_auth(
    img: &mut Image,
    state: &UiState,
    assets: &UiAssets,
    width: u32,
    height: u32,
) {
    let networks = [
        ("VK", Color::rgba(76, 117, 163, 255)),
        ("f", Color::rgba(59, 89, 152, 255)),
    ];
    for (index, card) in social_auth_card_rects(width, height) {
        let Some((letter, color)) = networks.get(index).copied() else {
            continue;
        };
        // Reference hover state grows the icon 128→134 and the button icon
        // 22→24 over 100ms (`authorizationItem` state "hover").
        let hover = state.hover_alpha(HoverTarget::SocialAuth(index))
            * state
                .social_press_scale
                .get(index)
                .copied()
                .unwrap_or(1.0)
                .clamp(0.0, 1.0);
        img.draw_rounded_rect(
            card.x,
            card.y,
            card.w,
            card.h,
            8.0,
            Color::rgba(16, 24, 34, 170),
        );
        img.draw_rounded_rect(
            card.x,
            card.y,
            card.w,
            card.h,
            8.0,
            Color::rgba(
                255,
                255,
                255,
                (28.0 + 40.0 * hover).round().clamp(0.0, 255.0) as u8,
            ),
        );
        let growth = (6.0 * hover).round() as i32;
        let icon_size = 128 + growth;
        let ix = card.x + (card.w - icon_size) / 2;
        let icon_cy = card.y + 18 + 64;
        let iy = icon_cy - icon_size / 2;
        img.draw_rounded_rect(ix, iy, icon_size, icon_size, 18.0, color);
        let tw = assets.text_width_px(letter, 56.0, true);
        let th = (56.0f32 * 1.3).round() as i32;
        assets.draw_text_px(
            img,
            ix + (icon_size - tw) / 2,
            iy + (icon_size - th) / 2,
            letter,
            56.0,
            Color::WHITE,
            true,
        );
        let authorized = state.social_authorized[index];
        let button_y = card.y + 18 + 128 + 16;
        let button_icon = if authorized { "tf_logout" } else { "tf_login" };
        let button_size = 22 + (2.0 * hover).round() as i32;
        let icon_rect = Rect {
            x: ix + 16,
            y: button_y,
            w: button_size,
            h: button_size,
        };
        if let Some(icon) = assets.named.get(button_icon) {
            composite_scaled(img, icon, icon_rect);
        } else {
            img.draw_rounded_rect(
                icon_rect.x,
                icon_rect.y,
                icon_rect.w,
                icon_rect.h,
                4.0,
                Color::rgba(76, 140, 200, 255),
            );
        }
        let label = assets.tr(if authorized { "Logout" } else { "Login" });
        assets.draw_text_px(
            img,
            ix + 16 + 22 + 8,
            button_y + 1,
            &label,
            16.0,
            Color::WHITE,
            false,
        );
    }
    let msg_key = match state.timeline_social_filter {
        1 => "VKontakte: social networks are not implemented (stub plugin)",
        2 => "Facebook: social networks are not implemented (stub plugin)",
        3 => "Manage Networks: social plugins are not connected in this build",
        _ => "Social networks are not implemented in this build",
    };
    let msg = assets.tr(msg_key);
    let top = top_bar_height(height) + 50;
    let bottom = height as i32 - BOTTOM_BAR_HEIGHT;
    let cy = (top + bottom) / 2;
    draw_wrapped_centered(
        assets,
        img,
        width as i32 / 2,
        cy + 122,
        &msg,
        14.0,
        Color::rgba(190, 200, 210, 255),
        (width as i32 - 80).max(200),
        2,
        false,
    );
}

/// Decorative post card for the social stub cloud/gallery states.
fn draw_social_post_card(img: &mut Image, assets: &UiAssets, rect: Rect, network: usize) {
    let (letter, r, g, b) = match network {
        0 => ("VK", 76u8, 117u8, 163u8),
        _ => ("f", 59, 89, 152),
    };
    if rect.w < 60 || rect.h < 64 {
        return;
    }
    img.draw_rounded_rect(
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        8.0,
        Color::rgba(16, 24, 34, 220),
    );
    img.draw_rounded_rect(
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        8.0,
        Color::rgba(255, 255, 255, 26),
    );
    let badge = 32;
    img.draw_rounded_rect(
        rect.x + 10,
        rect.y + 10,
        badge,
        badge,
        8.0,
        Color::rgba(r, g, b, 255),
    );
    let lw = if letter.len() > 1 {
        assets.text_width_px(letter, 12.0, true)
    } else {
        assets.text_width_px(letter, 16.0, true)
    };
    let fs = if letter.len() > 1 { 12.0 } else { 16.0 };
    assets.draw_text_px(
        img,
        rect.x + 10 + (badge - lw) / 2,
        rect.y + 10 + if letter.len() > 1 { 8 } else { 5 },
        letter,
        fs,
        Color::WHITE,
        true,
    );
    let line_w = (rect.w - 60).max(20);
    img.draw_rounded_rect(
        rect.x + 50,
        rect.y + 15,
        line_w,
        8,
        3.0,
        Color::rgba(255, 255, 255, 60),
    );
    img.draw_rounded_rect(
        rect.x + 50,
        rect.y + 29,
        (line_w / 2).max(12),
        8,
        3.0,
        Color::rgba(255, 255, 255, 35),
    );
    img.draw_rounded_rect(
        rect.x + 10,
        rect.y + 50,
        rect.w - 20,
        (rect.h - 64).max(12),
        6.0,
        Color::rgba(r, g, b, 120),
    );
}

/// Social cloud/gallery stub shown once at least one network is "authorized":
/// placeholder post cards tinted with the authorized network colors plus the
/// explanatory message. No network data is fetched.
fn render_social_stub(
    img: &mut Image,
    state: &UiState,
    assets: &UiAssets,
    width: u32,
    height: u32,
) {
    let mut selected: Vec<usize> = match state.timeline_social_filter {
        0 => state
            .social_authorized
            .iter()
            .enumerate()
            .filter(|(_, a)| **a)
            .map(|(i, _)| i)
            .collect(),
        1 => vec![0],
        2 => vec![1],
        _ => Vec::new(),
    };
    if selected.is_empty() {
        selected = state
            .social_authorized
            .iter()
            .enumerate()
            .filter(|(_, a)| **a)
            .map(|(i, _)| i)
            .collect();
    }
    let pick = |i: usize| -> usize {
        if selected.is_empty() {
            i % 2
        } else {
            selected[i % selected.len()]
        }
    };
    match state.timeline_view {
        TimelineView::Cloud => {
            let area = timeline_cloud_area(width, height);
            for (i, rect) in cloud_rects(area, 4).iter().enumerate() {
                draw_social_post_card(img, assets, *rect, pick(i));
            }
            let scale = timeline_scale_rect(width, height);
            let top = (scale.y + scale.h + 10).max(area.y + area.h + 10);
            let bottom = height as i32 - BOTTOM_BAR_HEIGHT - 72;
            if bottom - top > 100 {
                let lower = Rect {
                    x: area.x,
                    y: top,
                    w: area.w,
                    h: bottom - top,
                };
                for (i, rect) in cloud_rects(lower, 4).iter().enumerate() {
                    draw_social_post_card(img, assets, *rect, pick(i + 2));
                }
            }
        }
        TimelineView::Gallery => {
            let area = timeline_gallery_area(width, height);
            let gap = 12;
            let card_w = ((area.w - 2 * gap) / 3).max(80);
            let card_h = (area.h - 34).max(80);
            for i in 0..3 {
                let card = Rect {
                    x: area.x + i as i32 * (card_w + gap),
                    y: area.y + 28,
                    w: card_w,
                    h: card_h,
                };
                draw_social_post_card(img, assets, card, pick(i));
            }
        }
    }
    let msg_key = match state.timeline_social_filter {
        1 => "VKontakte: social networks are not implemented (stub plugin)",
        2 => "Facebook: social networks are not implemented (stub plugin)",
        3 => "Manage Networks: social plugins are not connected in this build",
        _ => "Social networks are not implemented in this build",
    };
    let msg = assets.tr(msg_key);
    let w = (width as i32 - 80).clamp(200, 600);
    let msg_rect = Rect {
        x: (width as i32 - w) / 2,
        y: height as i32 - BOTTOM_BAR_HEIGHT - 62,
        w,
        h: 44,
    };
    img.draw_rounded_rect(
        msg_rect.x,
        msg_rect.y,
        msg_rect.w,
        msg_rect.h,
        6.0,
        Color::rgba(12, 18, 28, 225),
    );
    draw_wrapped_centered(
        assets,
        img,
        width as i32 / 2,
        msg_rect.y + 5,
        &msg,
        13.0,
        Color::WHITE,
        msg_rect.w - 16,
        2,
        false,
    );
}

fn draw_timeline_dropdown_panel(
    img: &mut Image,
    state: &UiState,
    assets: &UiAssets,
    width: u32,
    height: u32,
    dd: TimelineDropdown,
    progress: f32,
) {
    let progress = progress.clamp(0.0, 1.0);
    if progress <= 0.001 {
        return;
    }
    let (local, social) = timeline_filter_rects(width, height);
    let box_rect = match dd {
        TimelineDropdown::Local => local,
        TimelineDropdown::Social => social,
    };
    let labels: &[&str] = match dd {
        TimelineDropdown::Local => &["All", "Images", "Video", "Documents"],
        TimelineDropdown::Social => &["All", "VKontakte", "Facebook", "Manage Networks"],
    };
    let list_h = (3.0 + labels.len() as f32 * 30.0 * progress).round() as i32;
    let bg = Rect {
        x: box_rect.x,
        y: box_rect.y + 30,
        w: box_rect.w,
        h: list_h,
    };
    img.draw_rounded_rect(bg.x, bg.y, bg.w, bg.h, 4.0, Color::rgba(18, 26, 36, 236));
    img.draw_rounded_rect(bg.x, bg.y, bg.w, bg.h, 4.0, Color::rgba(150, 160, 175, 80));
    let selected = match dd {
        TimelineDropdown::Local => state.timeline_local_filter_index(),
        TimelineDropdown::Social => state.timeline_social_filter,
    };
    for (idx, label) in labels.iter().enumerate() {
        let row_y = box_rect.y + 33 + idx as i32 * 30;
        if row_y + 30 > bg.y + bg.h {
            break;
        }
        let translated = assets.tr(label);
        assets.draw_text_px(
            img,
            box_rect.x + 10,
            row_y + 5,
            &translated,
            15.0,
            Color::WHITE,
            idx == selected,
        );
    }
}

fn draw_timeline_dropdown(
    img: &mut Image,
    state: &UiState,
    assets: &UiAssets,
    width: u32,
    height: u32,
) {
    let blend = state.timeline_dropdown_blend.clamp(0.0, 1.0);
    if let Some(dd) = state.timeline_dropdown {
        draw_timeline_dropdown_panel(img, state, assets, width, height, dd, blend);
    } else if let Some(dd) = state.timeline_dropdown_prev {
        draw_timeline_dropdown_panel(img, state, assets, width, height, dd, 1.0 - blend);
    }
}

fn render_timeframe(img: &mut Image, state: &UiState, assets: &UiAssets, width: u32, height: u32) {
    let (local, social) = timeline_filter_rects(width, height);
    let local_label = if state.timeline_filter == TimelineFilter::Local {
        assets.tr("My Local Documents")
    } else {
        assets.tr(state.timeline_filter_label())
    };
    draw_filter_box(assets, img, local, &local_label);
    let social_label = assets.tr(state.timeline_social_label());
    draw_filter_box(assets, img, social, &social_label);

    // socialAuthorization hides galleryButton and TimeScale in the reference.
    let auth_page = state.social_stub_notice && state.social_show_auth();
    if !auth_page {
        let gallery_rect = timeline_gallery_button_rect(width, height);
        let button_asset = match state.timeline_view {
            TimelineView::Cloud => "tf_gallery",
            TimelineView::Gallery => "tf_back",
        };
        if let Some(icon) = assets.named.get(button_asset) {
            composite_scaled(img, icon, gallery_rect);
        } else {
            img.draw_rounded_rect(
                gallery_rect.x,
                gallery_rect.y,
                gallery_rect.w,
                gallery_rect.h,
                4.0,
                Color::rgba(40, 54, 72, 190),
            );
        }
        render_time_scale(img, state, assets, width, height);
    }

    if state.social_stub_notice {
        if auth_page {
            render_social_auth(img, state, assets, width, height);
        } else {
            render_social_stub(img, state, assets, width, height);
        }
        draw_timeline_dropdown(img, state, assets, width, height);
        return;
    }

    if !state.timeline_enabled {
        let message = assets.tr("Baloo is disabled. You can enable it in the KDE Control Centre");
        draw_wrapped_centered(
            assets,
            img,
            width as i32 / 2,
            height as i32 / 2 - 34,
            &message,
            16.0,
            Color::WHITE,
            (width as i32 - 80).max(200),
            2,
            false,
        );
        let btn = timeline_enable_button_rect(width, height);
        if let Some(asset) = assets.named.get("tab_button") {
            composite_nine_slice(img, asset, 6, 7, 0, 0, btn);
        } else {
            img.draw_rounded_rect(
                btn.x,
                btn.y,
                btn.w,
                btn.h,
                5.0,
                Color::rgba(76, 140, 200, 255),
            );
        }
        let label = assets.tr("Enable...");
        let lw = assets.text_width_px(&label, 13.0, false);
        assets.draw_text_px(
            img,
            btn.x + (btn.w - lw) / 2,
            btn.y + 4,
            &label,
            13.0,
            Color::WHITE,
            false,
        );
        draw_timeline_dropdown(img, state, assets, width, height);
        return;
    }

    let days = timeline_filtered_days(state);
    if days.is_empty() {
        let message = assets.tr("No media indexed");
        draw_wrapped_centered(
            assets,
            img,
            width as i32 / 2,
            height as i32 / 2 - 20,
            &message,
            16.0,
            Color::WHITE,
            (width as i32 - 80).max(200),
            2,
            false,
        );
        draw_timeline_dropdown(img, state, assets, width, height);
        return;
    }
    match state.timeline_view {
        TimelineView::Cloud => render_cloud(img, state, assets, width, height),
        TimelineView::Gallery => render_gallery(img, state, assets, width, height),
    }
    draw_timeline_dropdown(img, state, assets, width, height);
}
pub fn text_width(assets: &UiAssets, text: &str, scale: i32) -> i32 {
    assets.text_width(text, scale)
}

pub fn draw_text(
    assets: &UiAssets,
    img: &mut Image,
    x: i32,
    y: i32,
    text: &str,
    scale: i32,
    color: Color,
) -> i32 {
    assets.draw_text(img, x, y, text, scale, color)
}

#[allow(clippy::too_many_arguments)]
pub fn draw_text_clipped(
    assets: &UiAssets,
    img: &mut Image,
    x: i32,
    y: i32,
    text: &str,
    scale: i32,
    color: Color,
    max_width: i32,
) -> i32 {
    assets.draw_text_clipped(img, x, y, text, scale, color, max_width)
}

/// Group search results by runner for callers that need owned maps.
pub fn group_search_results(results: &SearchResults) -> BTreeMap<String, usize> {
    results
        .groups
        .iter()
        .map(|g| (g.runner.clone(), g.items.len()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_and_focus_rules() {
        let mut state = UiState::new(0.5);
        assert_eq!(state.active_tab, Tab::Welcome);
        assert!(state.cycle_tab(true));
        assert_eq!(state.active_tab, Tab::Applications);
        assert!(state.cycle_tab(false));
        assert_eq!(state.active_tab, Tab::Welcome);
        assert!(state.set_tab(3));
        assert_eq!(state.active_tab, Tab::TimeFrame);
        assert!(!state.should_hide_on_focus_out());
        state.set_tab(1);
        assert!(state.should_hide_on_focus_out());
        state.popup_open = true;
        assert!(!state.handle_escape());
        assert!(!state.popup_open);
        assert!(state.handle_escape());
    }

    #[test]
    fn renders_shell_with_reference_sizes() {
        let mut state = UiState::new(0.5);
        state.recent_apps = vec![LauncherItem::app(
            0,
            "Firefox",
            "firefox",
            "/usr/share/applications/firefox.desktop",
            "firefox",
            "",
            "Web Browser",
            "",
        )];
        state.apps = state.recent_apps.clone();
        let img = render(&state, 800, 600);
        assert_eq!((img.width, img.height), (800, 600));
        // Reference has an opaque black backdrop with UI elements on top.
        assert_eq!(img.pixel(0, 0), Color::BLACK);
        assert!(img.pixels.iter().any(|&b| b != 0));
        // Active tab is highlighted; switching tabs changes the frame.
        let welcome = render(&state, 800, 600);
        state.set_tab(2);
        let apps = render(&state, 800, 600);
        assert_ne!(welcome.pixels, apps.pixels);

        // Wallpaper is stretched and composited at Background opacity over black.
        let mut assets = UiAssets::default();
        let mut bg = Image::new(4, 2);
        bg.fill(Color::WHITE);
        assets.background_source = Some(bg);
        assets.ensure_background_size(4, 2);
        let img = render_with_assets(&UiState::new(0.5), 4, 2, &assets);
        let c = img.pixel(0, 0);
        assert_eq!(c.a, 255);
        assert!(
            (126..=129).contains(&c.r),
            "unexpected blended pixel: {c:?}"
        );
    }

    #[test]
    fn renders_search_and_timeline_states() {
        let dir = tempfile::tempdir().unwrap();
        let apps = dir.path().join("applications");
        std::fs::create_dir_all(&apps).unwrap();
        std::fs::write(
            apps.join("firefox.desktop"),
            "[Desktop Entry]\nType=Application\nName=Firefox\nComment=Web\nExec=firefox\nIcon=firefox\n",
        )
        .unwrap();
        let catalog = r11_catalog::Catalog::scan(&[dir.path().to_path_buf()]);
        let mut state = UiState::new(0.5);
        state.search_query = "fire".into();
        state.search = r11_search::search("fire", &catalog, &[]);
        state.set_tab(0);
        let img = render(&state, 800, 600);
        assert_eq!((img.width, img.height), (800, 600));
        state.set_tab(3);
        state.timeline_days = vec![DayGroup {
            date: (2026, 12, 19),
            activities: vec![
                Activity {
                    path: std::path::PathBuf::from("/tmp/photo.jpg"),
                    kind: ActivityKind::Image,
                    modified_secs: 1_700_000_000,
                    mime: "image/jpeg".into(),
                    width: 100,
                    height: 100,
                    size: 1024,
                },
                Activity {
                    path: std::path::PathBuf::from("/tmp/clip.mp4"),
                    kind: ActivityKind::Video,
                    modified_secs: 1_699_999_900,
                    mime: "video/mp4".into(),
                    width: 0,
                    height: 0,
                    size: 2048,
                },
                Activity {
                    path: std::path::PathBuf::from("/tmp/report.pdf"),
                    kind: ActivityKind::Document,
                    modified_secs: 1_699_999_800,
                    mime: "application/pdf".into(),
                    width: 0,
                    height: 0,
                    size: 4096,
                },
            ],
        }];
        let img = render(&state, 800, 600);
        assert_eq!((img.width, img.height), (800, 600));
        assert!(img.pixels.iter().any(|&b| b != 0));
        // Filter and gallery view cycles affect state.
        assert_eq!(state.timeline_filter_label(), "All");
        state.cycle_timeline_filter();
        assert_eq!(state.timeline_filter_label(), "Images");
        assert_eq!(timeline_filtered_days(&state)[0].activities.len(), 1);
        state.toggle_timeline_view();
        assert_eq!(state.timeline_view, TimelineView::Gallery);
        let img = render(&state, 800, 600);
        assert_eq!(img.pixel(30, 100).a, 255);
    }

    #[test]
    fn translations_are_used_by_renderer() {
        let state = UiState::new(0.5);
        let english = render(&state, 800, 600);
        let mo = r11_i18n::write_mo(&[
            r11_i18n::Entry {
                context: None,
                msgid: "Welcome".into(),
                msgstr: "Приветствие".into(),
            },
            r11_i18n::Entry {
                context: None,
                msgid: "Applications".into(),
                msgstr: "Приложения".into(),
            },
            r11_i18n::Entry {
                context: None,
                msgid: "TimeFrame".into(),
                msgstr: "Хронология".into(),
            },
        ]);
        let assets = UiAssets {
            catalog: r11_i18n::Catalog::parse(&mo).unwrap(),
            ..UiAssets::default()
        };
        assert_eq!(assets.tr("Welcome"), "Приветствие");
        assert_eq!(assets.tr("Missing"), "Missing");
        let localized = render_with_assets(&state, 800, 600, &assets);
        assert_ne!(english.pixels, localized.pixels);
    }

    #[test]
    fn tab_transition_and_tooltip_render() {
        let mut state = UiState::new(0.5);
        state.apps = vec![LauncherItem::app(
            0,
            "Firefox",
            "firefox",
            "/usr/share/applications/firefox.desktop",
            "firefox",
            "",
            "Web Browser",
            "",
        )];
        state.recent_apps = state.apps.clone();
        assert!(state.set_tab_animated(2));
        assert_eq!(state.active_tab, Tab::Applications);
        assert!(state.advance_transition(120.0));
        let tr = state.tab_transition.expect("transition in progress");
        assert!((tr.progress - 0.5).abs() < 0.01);
        let mid = render(&state, 800, 600);
        assert!(state.advance_transition(200.0));
        assert!(state.tab_transition.is_none());
        let done = render(&state, 800, 600);
        assert_ne!(mid.pixels, done.pixels);

        let hit = selected_hit(&state, 800, 600).unwrap();
        let tip = tooltip_data(&state, &hit).unwrap();
        assert_eq!(tip.title, "Firefox");
        let mut with_tip = state.clone();
        with_tip.tooltip = Some(tip);
        with_tip.tooltip_alpha = 1.0;
        let plain = render(&state, 800, 600);
        let tip_img = render(&with_tip, 800, 600);
        assert_ne!(plain.pixels, tip_img.pixels);
    }

    #[test]
    fn stack_popup_renders_and_handles_hits() {
        let mut state = UiState::new(0.5);
        let child_a = LauncherItem::app(
            0,
            "Kate",
            "kate",
            "/usr/share/applications/kate.desktop",
            "kate",
            "",
            "Editor",
            "",
        );
        let child_b = LauncherItem::app(
            1,
            "KWrite",
            "kwrite",
            "/usr/share/applications/kwrite.desktop",
            "kwrite",
            "",
            "Editor",
            "",
        );
        let mut parent = child_a.clone();
        parent.storage_id = "stack-0".into();
        parent.stack = vec![child_a, child_b];
        state.apps = vec![parent];
        state.open_popup(StackPopup {
            title: "Editors".into(),
            items: state.apps[0].stack.clone(),
            parent_storage_id: "stack-0".into(),
        });
        assert!(state.advance_popup_dim(200.0));
        assert_eq!(state.popup_dim, 1.0);
        // Popup panel height reveal animates over 250ms (InOutQuad).
        let hidden = render(&state, 800, 600);
        assert!(state.advance_popup_anim(125.0));
        let mid = render(&state, 800, 600);
        assert!(state.advance_popup_anim(200.0));
        assert_eq!(state.popup_anim, 1.0);
        let img = render(&state, 800, 600);
        assert_ne!(hidden.pixels, mid.pixels);
        assert_ne!(mid.pixels, img.pixels);
        assert!(img.pixels.iter().any(|&b| b != 0));
        // Arrow asset above the panel is drawn when available.
        let mut with_arrow = UiAssets::default();
        let mut arrow = Image::new(8, 8);
        arrow.fill(Color::WHITE);
        with_arrow.named.insert("popup_arrow".to_string(), arrow);
        let plain = render(&state, 800, 600);
        let arrowed = render_with_assets(&state, 800, 600, &with_arrow);
        assert_ne!(plain.pixels, arrowed.pixels);
        let hits = flattened_hits(&state, 800, 600);
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].source, ItemSource::StackItem { index: 0 });
        let hit = hit_test(
            &state,
            800,
            600,
            hits[0].rect.x + hits[0].rect.w / 2,
            hits[0].rect.y + hits[0].rect.h / 2,
        );
        assert!(matches!(
            hit,
            HitTarget::Item(ItemHit {
                source: ItemSource::StackItem { index: 0 },
                ..
            })
        ));
        let tip = tooltip_data(&state, &hits[1]).unwrap();
        assert_eq!(tip.title, "KWrite");
        // Switching tabs closes the popup immediately.
        assert!(state.set_tab_animated(2));
        assert!(!state.popup_open);
        assert!(state.stack_popup.is_none());
    }

    #[test]
    fn highlight_and_animation_timers() {
        let mut state = UiState::new(0.5);
        state.set_tab(2);
        state.apps = vec![
            LauncherItem::app(0, "A", "a", "/a.desktop", "a", "", "", ""),
            LauncherItem::app(1, "B", "b", "/b.desktop", "b", "", "", ""),
        ];
        assert!(state.sync_highlight(800, 600));
        assert!(state.highlight.is_some());
        assert!((state.highlight_alpha() - 0.0).abs() < 0.001);
        assert!(state.advance_highlight(75.0));
        assert!((state.highlight_alpha() - 0.5).abs() < 0.01);
        assert!(state.advance_highlight(100.0));
        assert!(state.highlight.is_none());
        assert!((state.highlight_alpha() - 1.0).abs() < 0.001);
        let first = state.highlight_rect().unwrap();
        state.selected_item = 1;
        assert!(state.sync_highlight(800, 600));
        state.advance_highlight(75.0);
        let mid = state.highlight_rect().unwrap();
        assert!(mid.x != first.x || mid.y != first.y);
        state.advance_highlight(150.0);
        let second = state.highlight_rect().unwrap();
        assert_ne!(second, first);
        state.apps.clear();
        assert!(state.sync_highlight(800, 600));
        state.advance_highlight(150.0);
        assert!(state.highlight_rect().is_none());
        assert!((state.highlight_alpha() - 0.0).abs() < 0.001);

        state.start_show_animation();
        assert_eq!(state.window_fade, 0.0);
        assert!(state.advance_window_fade(250.0));
        assert!((state.window_fade - 0.5).abs() < 0.01);
        assert!(state.advance_window_fade(300.0));
        assert_eq!(state.window_fade, 1.0);
        assert!(!state.advance_window_fade(16.0));

        state.show_tooltip(TooltipData {
            title: "T".into(),
            content: "C".into(),
            anchor: Rect {
                x: 0,
                y: 0,
                w: 10,
                h: 10,
            },
        });
        assert!(state.advance_tooltip(150.0));
        assert!((state.tooltip_alpha - 0.5).abs() < 0.01);
        state.advance_tooltip(200.0);
        assert_eq!(state.tooltip_alpha, 1.0);
        state.hide_tooltip();
        state.advance_tooltip(300.0);
        assert!(state.tooltip.is_none());
        assert_eq!(state.tooltip_alpha, 0.0);
    }

    #[test]
    fn ui_animations_pin_opacity_page_dots_and_tab_labels() {
        let mut state = UiState::new(0.5);
        // 200ms tab label color transition.
        assert!(state.set_tab(2));
        assert_eq!(state.tab_label_prev, 1);
        assert!(state.advance_ui_animations(100.0));
        assert!((state.tab_label_blend - 0.5).abs() < 0.01);
        assert!(state.advance_ui_animations(150.0));
        assert_eq!(state.tab_label_blend, 1.0);

        // 300ms pin opacity fade while hovering a Recent Applications item.
        state.recent_apps = vec![LauncherItem {
            id: 0,
            caption: "Firefox".into(),
            storage_id: "firefox".into(),
            icon: "firefox".into(),
            pinned: Some(false),
            ..LauncherItem::default()
        }];
        state.hover_item = Some((ItemSource::RecentApps, 0));
        assert!(state.advance_ui_animations(150.0));
        let alpha = state.pin_alphas.get("firefox").copied().unwrap();
        assert!((alpha - 0.5).abs() < 0.01);
        state.hover_item = None;
        assert!(state.advance_ui_animations(150.0));
        let alpha = state.pin_alphas.get("firefox").copied().unwrap();
        assert_eq!(alpha, 0.0);

        // 200ms ColorAnimation for page dots.
        state.set_tab(2);
        state.apps = (0..40)
            .map(|i| {
                LauncherItem::app(
                    i,
                    format!("App {i}"),
                    format!("app{i}"),
                    format!("/usr/share/applications/app{i}.desktop"),
                    format!("app{i}"),
                    "",
                    "",
                    "",
                )
            })
            .collect();
        assert!(page_count(&state, 1280, 1024) > 1);
        assert!(state.set_page_animated(1));
        assert_eq!(state.page_dot_prev, 0);
        assert!(state.advance_ui_animations(100.0));
        assert!((state.page_dot_blend - 0.5).abs() < 0.01);
        assert!(state.advance_ui_animations(150.0));
        assert_eq!(state.page_dot_blend, 1.0);
    }

    #[test]
    fn popup_geometry_tracks_rows_and_is_clamped_to_tab() {
        let mut state = UiState::new(0.5);
        state.set_tab(2);
        state.apps = (0..14)
            .map(|i| {
                LauncherItem::app(
                    i,
                    format!("App {i}"),
                    format!("app{i}"),
                    format!("/usr/share/applications/app{i}.desktop"),
                    format!("app{i}"),
                    "",
                    "",
                    "",
                )
            })
            .collect();
        let child = state.apps[0].clone();
        state.open_popup(StackPopup {
            title: "Editors".into(),
            items: vec![child.clone(), child.clone()],
            parent_storage_id: state.apps[0].storage_id.clone(),
        });
        let (panel_two, layout_two) = stack_popup_layout(&state, 1280, 1024).unwrap();
        assert_eq!(panel_two.x, 0);
        assert_eq!(panel_two.w, 1280);
        let tab_h = 1024 - top_bar_height(1024) - BOTTOM_BAR_HEIGHT;
        assert_eq!(
            layout_two.grid.cell_h,
            ((tab_h - 75 - tab_h / 5 - 10) / 4 - 1).max(60)
        );
        assert!(panel_two.y > top_bar_height(1024));
        assert!(panel_two.y + panel_two.h <= 1024 - BOTTOM_BAR_HEIGHT);
        let title = stack_popup_title_rect(&state, 1280, 1024).unwrap();
        assert!(panel_two.contains(title.x, title.y));

        let many: Vec<_> = (0..12).map(|_| child.clone()).collect();
        state.open_popup(StackPopup {
            title: "Editors".into(),
            items: many,
            parent_storage_id: state.apps[0].storage_id.clone(),
        });
        let (panel_many, layout_many) = stack_popup_layout(&state, 1280, 1024).unwrap();
        assert!(panel_many.h > panel_two.h);
        assert!(panel_many.y + panel_many.h <= 1024 - BOTTOM_BAR_HEIGHT);
        assert_eq!(
            layout_many.grid_top,
            panel_many.y + 72,
            "grid top matches PopupFrame title area"
        );
    }

    #[test]
    fn window_fade_and_popup_closing_render() {
        let mut state = UiState::new(0.5);
        state.apps = vec![LauncherItem::app(
            0,
            "Firefox",
            "firefox",
            "/firefox.desktop",
            "firefox",
            "",
            "",
            "",
        )];
        let mut assets = UiAssets::default();
        let mut bg = Image::new(4, 4);
        bg.fill(Color::WHITE);
        assets.background_source = Some(bg);
        assets.ensure_background_size(800, 600);
        state.window_fade = 0.0;
        let dark = render_with_assets(&state, 800, 600, &assets);
        assert_eq!(dark.pixel(0, 0), Color::rgba(0, 0, 0, 255));
        state.window_fade = 1.0;
        let lit = render_with_assets(&state, 800, 600, &assets);
        assert!(lit.pixels.iter().any(|&b| b != 0));

        let child = LauncherItem::app(0, "Kate", "kate", "/kate.desktop", "kate", "", "", "");
        state.open_popup(StackPopup {
            title: "Editors".into(),
            items: vec![child],
            parent_storage_id: "stack".into(),
        });
        let at_open = render(&state, 800, 600);
        state.advance_popup_dim(200.0);
        state.advance_popup_anim(250.0);
        assert_eq!(state.popup_anim, 1.0);
        let opened = render(&state, 800, 600);
        assert_ne!(at_open.pixels, opened.pixels);
        state.close_popup();
        assert!(state.popup_closing);
        // Closing waits for both the darkener (200ms) and height collapse
        // (250ms) before dropping the popup.
        assert!(state.advance_popup_dim(200.0));
        assert!(state.popup_closing);
        assert!(state.stack_popup.is_some());
        assert!(state.advance_popup_anim(250.0));
        assert!(!state.popup_closing);
        assert!(state.stack_popup.is_none());
    }

    #[test]
    fn clear_animation_hover_crossfade_and_pressed_render() {
        let mut state = UiState::new(0.5);
        assert_eq!(state.clear_rotation_deg(), 0.0);
        state.start_clear_animation();
        assert!(state.clear_anim_active);
        assert!(state.advance_clear_animation(125.0));
        assert!((state.clear_rotation_deg() + 45.0).abs() < 1.0);
        state.advance_clear_animation(125.0);
        assert!((state.clear_rotation_deg() + 90.0).abs() < 0.1);
        state.advance_clear_animation(150.0);
        assert!(state.clear_rotation_deg().abs() < 0.1);
        state.advance_clear_animation(250.0);
        assert!((state.clear_rotation_deg() + 90.0).abs() < 0.1);
        assert!(!state.clear_anim_done);
        state.advance_clear_animation(150.0);
        assert!(!state.clear_anim_active);
        assert!(state.clear_anim_done);
        assert_eq!(state.clear_rotation_deg(), 0.0);
        state.clear_anim_done = false;

        state.hover_prev = Some(HoverTarget::Lock);
        state.hover = Some(HoverTarget::Shutdown);
        state.hover_blend = 0.0;
        assert_eq!(state.hover_alpha(HoverTarget::Lock), 1.0);
        assert_eq!(state.hover_alpha(HoverTarget::Shutdown), 0.0);
        assert!(state.advance_hover(50.0));
        assert!((state.hover_alpha(HoverTarget::Lock) - 0.5).abs() < 0.01);
        assert!((state.hover_alpha(HoverTarget::Shutdown) - 0.5).abs() < 0.01);
        assert!(state.advance_hover(100.0));
        assert_eq!(state.hover_blend, 1.0);
        assert_eq!(state.hover_alpha(HoverTarget::Lock), 0.0);
        assert_eq!(state.hover_alpha(HoverTarget::Shutdown), 1.0);
        assert!(!state.advance_hover(10.0));

        // Pressed artwork is chosen for session buttons.
        let mut assets = UiAssets::default();
        let mut normal = Image::new(4, 4);
        normal.fill(Color::WHITE);
        let mut pressed_img = Image::new(4, 4);
        pressed_img.fill(Color::rgba(255, 0, 0, 255));
        assets.named.insert("lock".to_string(), normal);
        assets.named.insert("lock_press".to_string(), pressed_img);
        let (_, lock, _) = session_button_rects(800, 600);
        let base = render_with_assets(&state, 800, 600, &assets);
        state.pressed = Some(HoverTarget::Lock);
        let pressed = render_with_assets(&state, 800, 600, &assets);
        assert_eq!(
            base.pixel(lock.x as u32, lock.y as u32),
            Color::rgba(255, 255, 255, 255)
        );
        assert_eq!(
            pressed.pixel(lock.x as u32, lock.y as u32),
            Color::rgba(255, 0, 0, 255)
        );
    }

    #[test]
    fn plugin_manager_overlay_toggles_and_renders() {
        let mut state = UiState::new(0.5);
        let entries = vec![
            PluginEntryView {
                id: "media-video".into(),
                name: "Video playback".into(),
                version: "1".into(),
                kind: "action".into(),
                enabled: false,
                has_wasm: true,
                capabilities: vec![
                    PluginCapabilityView {
                        spec: "run:mpv".into(),
                        granted: false,
                    },
                    PluginCapabilityView {
                        spec: "run:ffplay".into(),
                        granted: false,
                    },
                ],
            },
            PluginEntryView {
                id: "de-kde".into(),
                name: "KDE integration".into(),
                version: "1".into(),
                kind: "de-integration".into(),
                enabled: false,
                has_wasm: false,
                capabilities: vec![],
            },
        ];
        state.open_plugin_manager(entries);
        let base = render(&state, 800, 600);
        let action = state
            .plugin_manager
            .as_mut()
            .unwrap()
            .activate_selected()
            .unwrap();
        assert_eq!(
            action,
            PluginManagerAction::ToggleEnabled {
                id: "media-video".into(),
                enabled: true
            }
        );
        let enabled = render(&state, 800, 600);
        assert_ne!(base.pixels, enabled.pixels);
        assert!(state.plugin_manager.as_mut().unwrap().move_selection(false));
        assert_eq!(state.plugin_manager.as_ref().unwrap().selected_cap, Some(0));
        let action = state
            .plugin_manager
            .as_mut()
            .unwrap()
            .activate_selected()
            .unwrap();
        assert_eq!(
            action,
            PluginManagerAction::ToggleGrant {
                id: "media-video".into(),
                spec: "run:mpv".into(),
                granted: true
            }
        );
        let rows = plugin_manager_rows(&state, 800, 600);
        assert!(rows.len() >= 4);
        let panel = plugin_manager_panel(800, 600);
        assert!(panel.x > 0 && panel.y > 0 && panel.contains(400, 300));
        assert!(rows[0]
            .rect
            .contains(rows[0].rect.x + 5, rows[0].rect.y + 5));
        // sync_entries keeps the selected plugin/capability when still valid.
        let entries = state.plugin_manager.as_ref().unwrap().entries.clone();
        let mut pm = state.plugin_manager.take().unwrap();
        pm.sync_entries(entries);
        assert_eq!(pm.selected, 0);
        assert_eq!(pm.selected_cap, Some(0));
        state.plugin_manager = Some(pm);
        // The selected plugin's command list folds and unfolds again.
        assert!(plugin_manager_rows(&state, 800, 600)
            .iter()
            .any(|r| r.cap.is_some()));
        {
            let pm = state.plugin_manager.as_mut().unwrap();
            assert!(pm.expanded);
            assert!(pm.toggle_expanded());
            assert!(!pm.expanded);
            assert!(pm.selected_cap.is_none());
        }
        assert!(plugin_manager_rows(&state, 800, 600)
            .iter()
            .all(|r| r.cap.is_none()));
        {
            let pm = state.plugin_manager.as_mut().unwrap();
            assert!(pm.toggle_expanded());
            assert!(pm.expanded);
        }
        assert!(plugin_manager_rows(&state, 800, 600)
            .iter()
            .any(|r| r.cap.is_some()));
        // Long plugin lists auto-scroll so the selected plugin is visible.
        let many: Vec<PluginEntryView> = (0..20)
            .map(|i| PluginEntryView {
                id: format!("p{i}"),
                name: format!("Plugin {i}"),
                version: "1".into(),
                kind: "action".into(),
                enabled: false,
                has_wasm: true,
                capabilities: vec![],
            })
            .collect();
        let mut pm = PluginManagerState::new(many);
        pm.selected = 18;
        state.plugin_manager = Some(pm);
        assert!(plugin_manager_ensure_selected_visible(&mut state, 800, 400));
        let rows = plugin_manager_rows(&state, 800, 400);
        assert!(rows.iter().any(|r| r.plugin == 18));
        assert!(!rows.iter().any(|r| r.plugin == 0));
        // Wheel scroll moves the viewport independently of the selection,
        // is clamped to the content, and the scrollbar metrics are exposed.
        let scroll_before = state.plugin_manager.as_ref().unwrap().scroll;
        assert!(plugin_manager_scroll_by(&mut state, -44, 800, 400));
        assert!(state.plugin_manager.as_ref().unwrap().scroll < scroll_before);
        let (_viewport, _total, _scroll, max_scroll) =
            plugin_manager_scroll_metrics(&state, 800, 400);
        assert!(max_scroll > 0);
        assert!(plugin_manager_scroll_by(&mut state, 100_000, 800, 400));
        assert_eq!(state.plugin_manager.as_ref().unwrap().scroll, max_scroll);
        assert!(!plugin_manager_scroll_by(&mut state, 10, 800, 400));
        state.close_plugin_manager();
        assert!(state.plugin_manager.is_none());
    }

    #[test]
    fn applications_pages_reach_all_items() {
        let mut state = UiState::new(0.5);
        state.set_tab(2);
        state.apps = (0..40)
            .map(|i| {
                LauncherItem::app(
                    i,
                    format!("App {i}"),
                    "firefox",
                    format!("/usr/share/applications/app{i}.desktop"),
                    format!("app{i}"),
                    "",
                    "Description",
                    "",
                )
            })
            .collect();
        let count = page_count(&state, 800, 600);
        assert!(count > 1, "40 apps should span pages");
        let layout = applications_layout(&state, 800, 600).unwrap();
        assert_eq!(layout.item_offset, 0);
        assert!(layout.item_count < 40);
        let dots = page_dot_hit_rects(&state, 800, 600);
        assert_eq!(dots.len(), count);
        let dot_center_x = dots[1].x + dots[1].w / 2;
        let dot_center_y = dots[1].y + dots[1].h / 2;
        assert_eq!(
            hit_test(&state, 800, 600, dot_center_x, dot_center_y),
            HitTarget::PageDot(1)
        );
        let first = cell_rect(&layout.grid, layout.grid_top, 0);
        assert!(hit_test(&state, 800, 600, first.x + 4, first.y + 4).is_a_item());
        let top = render(&state, 800, 600);
        assert!(state.set_page_animated(1));
        state.advance_page_transition(120.0);
        let mid = render(&state, 800, 600);
        state.advance_page_transition(200.0);
        assert!(state.page_transition.is_none());
        let page2 = render(&state, 800, 600);
        assert_ne!(top.pixels, mid.pixels);
        assert_ne!(mid.pixels, page2.pixels);
        let layout = applications_layout(&state, 800, 600).unwrap();
        assert_eq!(layout.item_offset + layout.item_count, 40);
        let last_idx = layout.item_count - 1;
        let last_rect = cell_rect(&layout.grid, layout.grid_top, last_idx);
        assert!(matches!(
            hit_test(&state, 800, 600, last_rect.x + 4, last_rect.y + 4),
            HitTarget::Item(ItemHit {
                source: ItemSource::Applications,
                index: 39,
                ..
            })
        ));
    }

    #[test]
    fn page_swipe_follows_drag_and_snaps_with_flick() {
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
                    "Description",
                    "",
                )
            })
            .collect();
        let width = 800.0;
        assert_eq!(page_count(&state, 800, 600), 3);
        let top = render(&state, 800, 600);
        assert!(state.begin_page_scroll(3));
        // Drag left half a page: position 0.5, pages follow the pointer.
        assert!(state.drag_page_scroll(-400.0, width, 3));
        assert!((state.page_scroll.unwrap().position - 0.5).abs() < 0.001);
        let mid = render(&state, 800, 600);
        assert_ne!(top.pixels, mid.pixels);
        // Fast left flick advances to page 1 and ease-out snaps.
        assert_eq!(state.release_page_scroll(-0.8, width, 3), Some(1));
        assert_eq!(state.page, 1);
        let scroll = state.page_scroll.unwrap();
        assert!(!scroll.dragging);
        assert!(state.advance_page_scroll(60.0));
        assert!(state.page_scroll.is_some());
        assert!(state.advance_page_scroll(400.0));
        assert!(state.page_scroll.is_none());
        assert_eq!(state.page, 1);
        // Slow short drag snaps back to the same page.
        assert!(state.begin_page_scroll(3));
        assert!(state.drag_page_scroll(-80.0, width, 3));
        assert_eq!(state.release_page_scroll(0.0, width, 3), Some(1));
        assert!(state.advance_page_scroll(500.0));
        assert_eq!(state.page, 1);
        assert!(state.page_scroll.is_none());
        // Rubber-band resistance at the first page.
        state.page = 0;
        assert!(state.begin_page_scroll(3));
        assert!(state.drag_page_scroll(400.0, width, 3));
        let pos = state.page_scroll.unwrap().position;
        assert!(pos < 0.0 && pos > -0.5);
        state.page_scroll = None;
        // Fast right flick from page 1 returns to page 0.
        state.page = 1;
        assert!(state.begin_page_scroll(3));
        assert!(state.drag_page_scroll(120.0, width, 3));
        assert_eq!(state.release_page_scroll(0.9, width, 3), Some(0));
        assert_eq!(state.page, 0);
        assert!(state.advance_page_scroll(500.0));
        assert!(state.page_scroll.is_none());
        // Programmatic transitions cancel an ongoing swipe.
        state.page_scroll = Some(PageScroll {
            origin: 0.0,
            position: 0.4,
            dragging: true,
            anim_from: 0.0,
            anim_to: 0.0,
            progress: 0.0,
            duration_ms: 0.0,
        });
        assert!(state.set_page_animated(1));
        assert!(state.page_scroll.is_none());
    }

    #[test]
    fn cloud_hover_shows_klook_badge() {
        let mut state = UiState::new(0.5);
        state.set_tab(3);
        state.timeline_days = vec![DayGroup {
            date: (2026, 12, 20),
            activities: vec![Activity {
                path: std::path::PathBuf::from("/tmp/photo.jpg"),
                kind: ActivityKind::Image,
                modified_secs: 1_797_724_800,
                mime: "image/jpeg".into(),
                width: 100,
                height: 100,
                size: 1024,
            }],
        }];
        let before = render(&state, 800, 600);
        state.hover_item = Some((
            ItemSource::Timeline {
                day_index: 0,
                activity_index: 0,
            },
            0,
        ));
        let hovered = render(&state, 800, 600);
        assert_ne!(before.pixels, hovered.pixels);
    }

    #[test]
    fn timeline_swipe_flick_and_gallery_strip() {
        let mut state = UiState::new(0.5);
        state.set_tab(3);
        let make_day = |day: u32, secs: u64, count: usize| DayGroup {
            date: (2026, 12, day),
            activities: (0..count)
                .map(|i| Activity {
                    path: std::path::PathBuf::from(format!("/tmp/d{day}_{i}.jpg")),
                    kind: ActivityKind::Image,
                    modified_secs: secs + i as u64,
                    mime: "image/jpeg".into(),
                    width: 100,
                    height: 100,
                    size: 1024,
                })
                .collect(),
        };
        state.timeline_days = vec![
            make_day(19, 1_700_000_000, 1),
            make_day(18, 1_690_000_000, 4),
            make_day(17, 1_680_000_000, 2),
        ];
        let col_w = (800 / 3) as f32;
        let top = render(&state, 800, 600);
        assert!(state.begin_timeline_scroll());
        assert!(state.drag_timeline_scroll(col_w * 0.5, col_w, 3));
        let pos = state.timeline_scroll.unwrap().position;
        assert!((pos - 0.5).abs() < 0.01);
        let mid = render(&state, 800, 600);
        assert_ne!(top.pixels, mid.pixels);
        // Fast right flick reveals the older day (index 1) with ease-out snap.
        assert_eq!(state.release_timeline_scroll(0.8, col_w, 3), Some(1));
        assert_eq!(state.timeline_index, 1);
        assert!(!state.timeline_scroll.unwrap().dragging);
        assert!(state.advance_timeline_scroll(60.0));
        assert!(state.timeline_scroll.is_some());
        assert!(state.advance_timeline_scroll(500.0));
        assert!(state.timeline_scroll.is_none());
        assert_eq!(state.timeline_index, 1);

        // Rubber-band at the newest end and left flick back to day 0.
        state.timeline_index = 0;
        state.timeline_scroll = None;
        assert!(state.begin_timeline_scroll());
        assert!(state.drag_timeline_scroll(-col_w, col_w, 3));
        let pos = state.timeline_scroll.unwrap().position;
        assert!(pos < 0.0 && pos > -0.5);
        state.timeline_scroll = None;
        state.timeline_index = 1;
        assert!(state.begin_timeline_scroll());
        assert!(state.drag_timeline_scroll(-col_w * 0.3, col_w, 3));
        assert_eq!(state.release_timeline_scroll(-0.9, col_w, 3), Some(0));
        assert_eq!(state.timeline_index, 0);
        assert!(state.advance_timeline_scroll(500.0));
        assert!(state.timeline_scroll.is_none());

        // Stronger flick coasts multiple days (ListView deceleration 5000):
        // v = 2 px/ms over a 266px day = 1.5 days of extra momentum.
        state.timeline_index = 0;
        assert!(state.begin_timeline_scroll());
        assert!(state.drag_timeline_scroll(col_w * 0.1, col_w, 3));
        assert_eq!(state.release_timeline_scroll(2.0, col_w, 3), Some(2));
        assert_eq!(state.timeline_index, 2);
        assert!(state.advance_timeline_scroll(500.0));
        assert!(state.timeline_scroll.is_none());

        // Programmatic day change animates visually (wheel/keyboard/month).
        state.timeline_index = 0;
        assert!(state.animate_timeline_to(2, 3));
        assert_eq!(state.timeline_index, 2);
        assert!(state.timeline_scroll.is_some());
        assert!(state.advance_timeline_scroll(80.0));
        assert!(state.advance_timeline_scroll(500.0));
        assert!(state.timeline_scroll.is_none());

        // Gallery horizontal strip: day blocks sized by ceil(count / 3).
        state.timeline_index = 0;
        state.toggle_timeline_view();
        let area = timeline_gallery_area(1280, 1024);
        let cell = gallery_cell_size(1024);
        let day0_count = timeline_gallery_activities(&state, 0).len();
        let w0 = gallery_day_width(1024, day0_count);
        assert_eq!(
            w0,
            day0_count.div_ceil(3) as i32 * cell + 2 * GALLERY_MARGIN
        );
        let blocks = timeline_gallery_blocks_current(&state, 1280, 1024);
        let b0 = blocks.iter().find(|b| b.day_index == 0).unwrap();
        assert_eq!(b0.block.w, w0);
        assert!(b0.block.x >= area.x);
        assert!(b0.block.x + b0.block.w <= area.x + area.w);
        assert_eq!(b0.cells.len(), day0_count);
        // Neighbouring day blocks are laid out to the right of the centered day.
        let b1 = blocks.iter().find(|b| b.day_index == 1).unwrap();
        assert!(b1.block.x >= b0.block.x + b0.block.w - 2);
        let before = render(&state, 1280, 1024);
        assert!(state.begin_timeline_scroll());
        let day_w = w0 as f32;
        assert!(state.drag_timeline_scroll(day_w * 0.5, day_w, 3));
        let during = render(&state, 1280, 1024);
        assert_ne!(before.pixels, during.pixels);
        assert_eq!(state.release_timeline_scroll(0.8, day_w, 3), Some(1));
        assert_eq!(state.timeline_index, 1);
        assert!(state.advance_timeline_scroll(500.0));
        assert!(state.timeline_scroll.is_none());
    }

    #[test]
    fn time_scale_chronological_window_and_highlight_animation() {
        let make_day = |month: u32, month_secs: u64| DayGroup {
            date: (2026, month, 15),
            activities: vec![Activity {
                path: std::path::PathBuf::from(format!("/tmp/month{month}.jpg")),
                kind: ActivityKind::Image,
                modified_secs: month_secs,
                mime: "image/jpeg".into(),
                width: 100,
                height: 100,
                size: 1024,
            }],
        };
        let mut state = UiState::new(0.5);
        state.set_tab(3);
        // Six days one month apart (newest first: Dec 2026 .. Jul 2026).
        state.timeline_days = vec![
            make_day(12, 1_797_292_800),
            make_day(11, 1_794_700_800),
            make_day(10, 1_792_022_400),
            make_day(9, 1_789_430_400),
            make_day(8, 1_786_752_000),
            make_day(7, 1_784_073_600),
        ];
        let months = timeline_month_scale(&state);
        assert_eq!(months.len(), 6);
        let visible = timeline_months_visible(&state, 640, 600);
        let max_months = ((timeline_scale_rect(640, 600).w - 100) / 110) as usize;
        assert_eq!(visible.len(), max_months);
        // Newest selection keeps the window anchored at the end, newest on
        // the right (reference ListView.positionViewAtEnd()).
        assert_eq!(visible.last().unwrap().0, months[0]);
        let rects = timeline_month_rects(&state, 640, 600);
        assert_eq!(rects[0].0, max_months - 1);
        // Selecting the oldest day scrolls the window so that it becomes the
        // leftmost visible month (positionViewAtIndex(..., Beginning)).
        state.timeline_index = 5;
        let visible = timeline_months_visible(&state, 640, 600);
        assert_eq!(visible.first().unwrap().0, months[5]);

        // 300ms highlight slide between months.
        state.timeline_index = 0;
        assert!(state.sync_timeline_month_scale(300.0));
        assert_eq!(state.month_scale_current, Some(months[0]));
        state.timeline_index = 1;
        assert!(state.sync_timeline_month_scale(0.0));
        assert_eq!(state.month_scale_prev, Some(months[0]));
        assert_eq!(state.month_scale_current, Some(months[1]));
        let mut assets = UiAssets::default();
        let mut highlight = Image::new(8, 8);
        highlight.fill(Color::WHITE);
        assets
            .named
            .insert("tf_active_center".to_string(), highlight);
        let start = render_with_assets(&state, 640, 600, &assets);
        assert!(state.sync_timeline_month_scale(150.0));
        assert!((state.month_scale_blend - 0.5).abs() < 0.01);
        let mid = render_with_assets(&state, 640, 600, &assets);
        assert_ne!(start.pixels, mid.pixels);
        assert!(state.sync_timeline_month_scale(200.0));
        assert_eq!(state.month_scale_blend, 1.0);
        let end = render_with_assets(&state, 640, 600, &assets);
        assert_ne!(mid.pixels, end.pixels);
    }

    #[test]
    fn inline_video_frame_and_controls_render() {
        let mut state = UiState::new(0.5);
        state.set_tab(3);
        let path = PathBuf::from("/tmp/clip.mp4");
        state.timeline_days = vec![DayGroup {
            date: (2026, 12, 20),
            activities: vec![Activity {
                path: path.clone(),
                kind: ActivityKind::Video,
                modified_secs: 1_797_724_800,
                mime: "video/mp4".into(),
                width: 320,
                height: 240,
                size: 2048,
            }],
        }];
        let mut assets = UiAssets::default();
        let mut frame = Image::new(32, 24);
        frame.fill(Color::rgba(220, 30, 30, 255));
        assets.video_frame = Some((path.clone(), frame));
        // Frame is only shown for the active video tile.
        let inactive = render_with_assets(&state, 800, 600, &assets);
        state.video_path = Some(path.clone());
        state.video_control_alpha = 1.0;
        let playing = render_with_assets(&state, 800, 600, &assets);
        assert_ne!(inactive.pixels, playing.pixels);
        state.video_paused = true;
        let paused = render_with_assets(&state, 800, 600, &assets);
        assert_ne!(playing.pixels, paused.pixels);
        // Hover control opacity follows the reference 300ms fade.
        state.video_paused = false;
        state.video_control_alpha = 0.0;
        state.hover_item = Some((
            ItemSource::Timeline {
                day_index: 0,
                activity_index: 0,
            },
            0,
        ));
        assert!(state.advance_ui_animations(150.0));
        assert!((state.video_control_alpha - 0.5).abs() < 0.01);
        state.hover_item = None;
        assert!(state.advance_ui_animations(150.0));
        assert_eq!(state.video_control_alpha, 0.0);
    }

    #[test]
    fn dropdown_open_close_animates_over_100ms() {
        let mut state = UiState::new(0.5);
        state.set_tab(3);
        state.set_timeline_dropdown(Some(TimelineDropdown::Local));
        assert_eq!(state.timeline_dropdown, Some(TimelineDropdown::Local));
        assert_eq!(state.timeline_dropdown_blend, 0.0);
        let closed = render(&state, 800, 600);
        assert!(state.advance_timeline_dropdown(50.0));
        assert!((state.timeline_dropdown_blend - 0.5).abs() < 0.01);
        let mid = render(&state, 800, 600);
        assert_ne!(closed.pixels, mid.pixels);
        assert!(state.advance_timeline_dropdown(80.0));
        assert_eq!(state.timeline_dropdown_blend, 1.0);
        let open = render(&state, 800, 600);
        assert_ne!(mid.pixels, open.pixels);
        assert!(!state.advance_timeline_dropdown(50.0));
        // Closing keeps the previous list visible while its height collapses.
        state.close_timeline_dropdown();
        assert!(state.timeline_dropdown.is_none());
        assert_eq!(state.timeline_dropdown_prev, Some(TimelineDropdown::Local));
        let closing = render(&state, 800, 600);
        assert!(state.advance_timeline_dropdown(50.0));
        let closing_mid = render(&state, 800, 600);
        assert_ne!(closing.pixels, closing_mid.pixels);
        assert!(state.advance_timeline_dropdown(80.0));
        assert_eq!(state.timeline_dropdown_prev, None);
        assert_eq!(render(&state, 800, 600).pixels, closed.pixels);
    }

    #[test]
    fn popup_title_editing_moves_cursor_and_edits_text() {
        let mut state = UiState::new(0.5);
        state.set_tab(2);
        let a = LauncherItem::app(0, "A", "a", "/a.desktop", "a", "", "", "");
        let b = LauncherItem::app(1, "B", "b", "/b.desktop", "b", "", "", "");
        let mut stack = LauncherItem::app(2, "Editors", "a", "/a.desktop", "{Editors}", "", "", "");
        stack.stack = vec![a, b];
        state.apps = vec![stack.clone()];
        state.open_popup(StackPopup {
            title: "Editors".into(),
            parent_storage_id: "{Editors}".into(),
            items: stack.stack.clone(),
        });
        state.popup_title_edit = Some("Editors".into());
        state.popup_title_cursor = 7;
        // Left/Right/Home/End and insertion in the middle.
        state.popup_title_move_cursor(-3, false);
        assert_eq!(state.popup_title_cursor, 4);
        assert!(state.popup_title_insert("X"));
        assert_eq!(state.popup_title_edit.as_deref(), Some("EditXors"));
        state.popup_title_set_cursor(0, false);
        assert!(state.popup_title_delete_forward());
        assert_eq!(state.popup_title_edit.as_deref(), Some("ditXors"));
        // Shift+Right selects "di"; typing replaces the selection.
        state.popup_title_move_cursor(2, true);
        assert_eq!(state.popup_title_selection(), Some((0, 2)));
        assert_eq!(state.popup_title_selected_text().as_deref(), Some("di"));
        assert!(state.popup_title_insert("D"));
        assert_eq!(state.popup_title_edit.as_deref(), Some("DtXors"));
        assert_eq!(state.popup_title_cursor, 1);
        assert!(state.popup_title_backspace());
        assert_eq!(state.popup_title_edit.as_deref(), Some("tXors"));
        assert_eq!(state.popup_title_cursor, 0);
        state.popup_title_set_cursor(5, false);
        assert!(state.popup_title_backspace());
        assert_eq!(state.popup_title_edit.as_deref(), Some("tXor"));
        state.popup_title_select_all();
        assert_eq!(state.popup_title_selection(), Some((0, 4)));
        // Caret position changes the rendered frame.
        state.advance_popup_dim(200.0);
        state.advance_popup_anim(250.0);
        state.popup_title_set_cursor(0, false);
        let start = render(&state, 800, 600);
        state.popup_title_set_cursor(4, false);
        let end = render(&state, 800, 600);
        assert_ne!(start.pixels, end.pixels);
    }

    #[test]
    fn popup_close_restores_previous_grid_selection() {
        let mut state = UiState::new(0.5);
        state.set_tab(2);
        let make = |i: usize, name: &str| {
            LauncherItem::app(
                i,
                name,
                "firefox",
                format!("/usr/share/applications/{name}.desktop"),
                name,
                "",
                "",
                "",
            )
        };
        let a = make(0, "a");
        let b = make(1, "b");
        let mut stack = make(2, "c");
        stack.storage_id = "{C}".into();
        stack.stack = vec![a.clone(), b.clone()];
        state.apps = vec![a, b, stack.clone()];
        state.selected_item = 2;
        state.open_popup(StackPopup {
            title: "C".into(),
            parent_storage_id: "{C}".into(),
            items: stack.stack.clone(),
        });
        assert_eq!(state.selected_item, 0);
        assert!(state.advance_popup_dim(200.0));
        assert!(state.advance_popup_anim(250.0));
        state.close_popup();
        assert_eq!(state.selected_item, 2);
        assert!(state.advance_popup_dim(200.0));
        assert!(state.advance_popup_anim(250.0));
        assert!(state.stack_popup.is_none());
        assert_eq!(state.selected_item, 2);
        // Immediate close also restores the focused stack icon.
        state.selected_item = 1;
        state.open_popup(StackPopup {
            title: "C".into(),
            parent_storage_id: "{C}".into(),
            items: stack.stack.clone(),
        });
        assert_eq!(state.selected_item, 0);
        state.close_popup_immediate();
        assert_eq!(state.selected_item, 1);
    }

    #[test]
    fn social_stub_blocks_hidden_local_timeline_hits() {
        let mut state = UiState::new(0.5);
        state.set_tab(3);
        state.timeline_days = vec![DayGroup {
            date: (2026, 12, 20),
            activities: vec![Activity {
                path: std::path::PathBuf::from("/tmp/screenshot.png"),
                kind: ActivityKind::Image,
                modified_secs: 1_797_724_800,
                mime: "image/png".into(),
                width: 100,
                height: 100,
                size: 1024,
            }],
        }];
        // Local timeline has a clickable item before switching to social.
        let local_hits = timeline_hits(&state, 800, 600);
        assert_eq!(local_hits.len(), 1);
        state.set_timeline_social_filter(1);
        state.social_authorized = [true, false];
        assert!(!state.social_show_auth());
        assert!(timeline_hits(&state, 800, 600).is_empty());
        assert!(flattened_hits(&state, 800, 600).is_empty());
        let rect = local_hits[0].rect;
        assert!(matches!(
            hit_test(&state, 800, 600, rect.x + 5, rect.y + 5),
            HitTarget::None
        ));
        // The stub page itself still renders.
        let img = render(&state, 800, 600);
        assert!(img.pixels.iter().any(|&b| b != 0));
    }

    #[test]
    fn social_authorization_stub_toggles_and_renders() {
        let mut state = UiState::new(0.5);
        state.set_tab(3);
        state.set_timeline_social_filter(3);
        assert!(state.social_stub_notice);
        assert!(state.social_show_auth());
        let auth = render(&state, 800, 600);
        assert!(auth.pixels.iter().any(|&b| b != 0));
        let cards = social_auth_card_rects(800, 600);
        assert_eq!(cards.len(), 2);
        assert!(cards[0].1.x < cards[1].1.x);
        // Hovering a card grows its icon (100ms hover crossfade).
        state.hover = Some(HoverTarget::SocialAuth(0));
        state.hover_blend = 0.0;
        let hover_start = render(&state, 800, 600);
        assert!(state.advance_hover(100.0));
        let hover_end = render(&state, 800, 600);
        assert_ne!(hover_start.pixels, hover_end.pixels);
        // Pressing shrinks the card over 100ms, releasing grows it back.
        state.hover_blend = 1.0;
        state.pressed = Some(HoverTarget::SocialAuth(0));
        assert!(state.advance_ui_animations(50.0));
        assert!((state.social_press_scale[0] - 0.5).abs() < 0.01);
        let pressed_mid = render(&state, 800, 600);
        assert_ne!(hover_end.pixels, pressed_mid.pixels);
        assert!(state.advance_ui_animations(100.0));
        assert_eq!(state.social_press_scale[0], 0.0);
        state.pressed = None;
        assert!(state.advance_ui_animations(50.0));
        assert!((state.social_press_scale[0] - 0.5).abs() < 0.01);
        assert!(state.advance_ui_animations(100.0));
        assert_eq!(state.social_press_scale[0], 1.0);
        state.hover = None;
        state.hover_blend = 1.0;
        assert!(state.toggle_social_network(0));
        assert!(state.social_authorized[0]);
        let after = render(&state, 800, 600);
        assert_ne!(auth.pixels, after.pixels);
        // All: with one authorized network the social stub view is shown
        // instead of the authorization page.
        state.set_timeline_social_filter(0);
        assert!(!state.social_show_auth());
        let cloud_stub = render(&state, 800, 600);
        assert_ne!(auth.pixels, cloud_stub.pixels);
        state.toggle_timeline_view();
        assert_eq!(state.timeline_view, TimelineView::Gallery);
        let gallery_stub = render(&state, 800, 600);
        assert_ne!(cloud_stub.pixels, gallery_stub.pixels);
        state.toggle_timeline_view();
        // VKontakte is authorized, Facebook is not.
        state.set_timeline_social_filter(1);
        assert!(!state.social_show_auth());
        state.set_timeline_social_filter(2);
        assert!(state.social_show_auth());
        assert!(state.toggle_social_network(0));
        assert!(!state.social_authorized[0]);
    }

    #[test]
    fn drag_visual_animations_and_cell_moves() {
        let mut state = UiState::new(0.5);
        state.set_tab(2);
        state.apps = (0..3)
            .map(|i| {
                LauncherItem::app(
                    i,
                    format!("App {i}"),
                    "firefox",
                    format!("/usr/share/applications/app{i}.desktop"),
                    format!("app{i}"),
                    "",
                    "Description",
                    "",
                )
            })
            .collect();
        let before = render(&state, 800, 600);
        let layout = applications_layout(&state, 800, 600).unwrap();
        let rect = cell_rect(&layout.grid, layout.grid_top, 0);
        let item = state.apps[0].clone();
        let follow = Rect {
            x: 260,
            y: 220,
            w: rect.w,
            h: rect.h,
        };
        state.start_drag_visual(item.clone(), layout.grid, rect, follow);
        let v = state.drag_visual.as_ref().unwrap();
        assert_eq!(v.phase, DragVisualPhase::Dragging);
        assert_eq!(v.anim_from, rect);
        let lifted = render(&state, 800, 600);
        assert_ne!(before.pixels, lifted.pixels);
        assert!(state.advance_drag_visual(50.0));
        let mid = state.drag_visual_rect().unwrap();
        assert!(mid.x > rect.x && mid.x < follow.x);
        assert!(state.advance_drag_visual(60.0));
        let completed = state.drag_visual.as_ref().unwrap();
        assert_eq!(completed.anim_from, follow);
        assert!((completed.progress - 1.0).abs() < 0.001);
        assert!(!state.advance_drag_visual(16.0));
        state.follow_drag_visual(300, 150);
        let followed = state.drag_visual.as_ref().unwrap();
        assert_eq!(followed.anim_to.x, 300 - layout.grid.tile_w / 2);
        assert_eq!(followed.anim_to.y, 150 - layout.grid.cell_h / 2);
        let dest = Rect {
            x: 420,
            y: 260,
            w: rect.w,
            h: rect.h,
        };
        state.drop_drag_visual_to(dest);
        assert_eq!(
            state.drag_visual.as_ref().unwrap().phase,
            DragVisualPhase::Dropping
        );
        assert!(state.advance_drag_visual(50.0));
        assert!(state.drag_visual.is_some());
        assert!(state.advance_drag_visual(80.0));
        assert!(state.drag_visual.is_none());
        // Removal into a stack scales to zero over 250ms.
        state.start_drag_visual(item, layout.grid, rect, follow);
        assert!(state.advance_drag_visual(120.0));
        state.remove_drag_visual();
        assert_eq!(
            state.drag_visual.as_ref().unwrap().phase,
            DragVisualPhase::Removing
        );
        assert!(state.advance_drag_visual(100.0));
        assert!(state.drag_visual.is_some());
        assert!(state.advance_drag_visual(200.0));
        assert!(state.drag_visual.is_none());
        // Grid reflow: 150ms InOutQuad move from old to new position.
        let from = Rect {
            x: 10,
            y: 10,
            w: rect.w,
            h: rect.h,
        };
        let to = Rect {
            x: 210,
            y: 10,
            w: rect.w,
            h: rect.h,
        };
        state.set_cell_moves(vec![("app1".into(), from, to)]);
        assert!(state.advance_cell_moves(75.0));
        let mid = state.cell_move_rect("app1", to);
        assert!(mid.x > 10 && mid.x < 210);
        assert!(state.advance_cell_moves(100.0));
        assert!(state.cell_moves.is_empty());
    }

    #[test]
    fn search_text_editing_and_document_preview_render() {
        let mut state = UiState::new(0.5);
        state.set_tab(0);
        assert!(state.search_insert("Привет"));
        assert_eq!(state.search_query, "Привет");
        assert_eq!(state.search_cursor, 6);
        state.search_set_cursor(3, false);
        assert!(state.search_insert("!"));
        assert_eq!(state.search_query, "При!вет");
        assert_eq!(state.search_cursor, 4);
        state.search_select_all();
        assert_eq!(state.search_selected_text().as_deref(), Some("При!вет"));
        assert!(state.search_insert("ёж"));
        assert_eq!(state.search_query, "ёж");
        assert_eq!(state.search_cursor, 2);
        assert!(state.search_backspace());
        assert_eq!(state.search_query, "ё");
        state.search_set_cursor(0, false);
        assert!(state.search_delete_forward());
        assert_eq!(state.search_query, "");
        assert!(state.search_insert("abc def"));
        state.search_set_cursor(7, false);
        state.search_move_cursor(-3, true);
        assert_eq!(state.search_selection(), Some((4, 7)));
        assert_eq!(state.search_selected_text().as_deref(), Some("def"));
        let rendered = render(&state, 800, 600);
        assert!(rendered.pixels.iter().any(|&b| b != 0));

        // Recent Documents preview thumbnails replace the generic icon.
        let mut state = UiState::new(0.5);
        state.set_tab(1);
        state.documents = vec![LauncherItem {
            id: 0,
            caption: "Report.pdf".into(),
            destination: "file:///home/user/Report.pdf".into(),
            icon: "application-pdf".into(),
            image_path: "image://generalicon/appicon/application-pdf".into(),
            description: "/home/user/Report.pdf".into(),
            ..LauncherItem::default()
        }];
        let assets_plain = UiAssets::default();
        let without = render_with_assets(&state, 800, 600, &assets_plain);
        let mut assets = UiAssets::default();
        let mut thumb = Image::new(40, 40);
        thumb.fill(Color::rgba(240, 30, 30, 255));
        assets
            .doc_previews
            .insert("file:///home/user/Report.pdf".into(), thumb);
        let with = render_with_assets(&state, 800, 600, &assets);
        assert_ne!(without.pixels, with.pixels);
    }

    trait HitItemExt {
        fn is_a_item(&self) -> bool;
    }
    impl HitItemExt for HitTarget {
        fn is_a_item(&self) -> bool {
            matches!(self, HitTarget::Item(_))
        }
    }

    #[test]
    fn bundled_font_renders_with_empty_font_database() {
        // Simulate a builder/container with no system fonts at all.
        let db = fontdb::Database::new();
        let system = cosmic_text::FontSystem::new_with_locale_and_db_and_fallback(
            "en-US".to_string(),
            db,
            cosmic_text::PlatformFallback,
        );
        let mut renderer = TextRenderer::from_font_system(system);
        let (w, h) = renderer.measure("Привет, Firefox 123", 14.0, None, false);
        assert!(w > 0 && h > 0, "measured {w}x{h}");
        let (bw, bh) = renderer.measure("Bold", 14.0, None, true);
        assert!(bw > 0 && bh > 0);
        let mut img = Image::new(200, 32);
        renderer.draw(&mut img, 2, 2, "Привет", 14.0, Color::WHITE, false);
        assert!(img.pixels.iter().any(|&b| b != 0));
    }

    #[test]
    fn truetype_text_measure_clip_and_cyrillic() {
        let assets = UiAssets::default();
        let w1 = text_width(&assets, "AB", 1);
        let w2 = text_width(&assets, "AB", 2);
        assert!(w1 > 0);
        assert!(w2 > w1);
        let mut img = Image::new(200, 80);
        draw_text_clipped(&assets, &mut img, 0, 0, "LONG TEXT", 1, Color::WHITE, 25);
        assert!(img.pixels.iter().any(|&b| b != 0));
        let mut img = Image::new(200, 80);
        let drawn = draw_text(&assets, &mut img, 4, 4, "Привет", 1, Color::WHITE);
        assert!(drawn > 0);
        assert!(img.pixels.iter().any(|&b| b != 0));
    }
}
