//! Reference geometry for the launcher shell (TopBar/BottomBar/grids).

use r11_layout::SizesCalculator;

use crate::{timeline_cloud_activities, Tab, TimelineView, UiState};

pub const BOTTOM_BAR_HEIGHT: i32 = 50;
pub const GRID_LIST_TOP_MARGIN: i32 = 16;
pub const GRID_LIST_BOTTOM_GAP: i32 = 50;

fn content_grid_area(height: u32) -> (i32, i32) {
    let top = top_bar_height(height) + GRID_LIST_TOP_MARGIN;
    let bottom = height as i32 - BOTTOM_BAR_HEIGHT - 34;
    (top, bottom)
}

/// Height of `GridWithGroupTabListView` (`tabRoot.height - 50`), which is
/// the viewport used by the reference page-splitting algorithm.
fn grid_list_height(height: u32) -> i32 {
    (height as i32 - top_bar_height(height) - BOTTOM_BAR_HEIGHT - 50).max(1)
}

fn grid_cell_height_apps(width: u32, height: u32) -> i32 {
    let _ = width;
    // ApplicationsTab: `groupCellHeight: tabListView.height / 5 - 1`.
    (grid_list_height(height) / 5 - 1).max(1)
}

fn grid_cell_height_welcome(height: u32) -> i32 {
    // WelcomeTab: `tabCellHeight = (tabListView.height -
    // (textToGridSpacing + groupTextHeight) * 3 - gridWithGroupsSpacing * 2) / 4`.
    let spacings = (16 + 24) * 3 + 32 * 2;
    ((grid_list_height(height) - spacings) / 4).max(1)
}

type PageEntry = (String, usize, usize);
type SearchPageEntry = (String, String, usize, usize);

/// Split grid groups into horizontal pages, mirroring the reference
/// `createTabsFromGroups` algorithm (groups may be split across pages by
/// rows). Returns per-page entries of `(title, start_index, item_count)`.
fn split_pages(
    groups: &[(String, usize)],
    cell_h: i32,
    columns: usize,
    available: i32,
    header_h: i32,
    spacing: i32,
) -> Vec<Vec<PageEntry>> {
    let cols = columns.max(1);
    let mut pages: Vec<Vec<PageEntry>> = Vec::new();
    let mut page: Vec<PageEntry> = Vec::new();
    let mut used = 0i32;
    for (title, total) in groups {
        if *total == 0 {
            continue;
        }
        let mut start = 0usize;
        let mut remaining = *total;
        while remaining > 0 {
            let gap = if page.is_empty() { 0 } else { spacing };
            let max_rows = if page.is_empty() {
                ((available - header_h) / cell_h).max(1)
            } else {
                ((available - used - gap - header_h) / cell_h).max(0)
            };
            if max_rows <= 0 {
                pages.push(std::mem::take(&mut page));
                used = 0;
                continue;
            }
            let rows_left = remaining.div_ceil(cols) as i32;
            let take_rows = rows_left.min(max_rows);
            let take_items = (take_rows as usize * cols).min(remaining);
            page.push((title.clone(), start, take_items));
            used += gap + header_h + take_rows * cell_h;
            start += take_items;
            remaining -= take_items;
            if remaining > 0 {
                pages.push(std::mem::take(&mut page));
                used = 0;
            }
        }
    }
    if !page.is_empty() {
        pages.push(page);
    }
    pages
}

fn welcome_page_specs(state: &UiState, width: u32, height: u32) -> (Vec<Vec<PageEntry>>, i32) {
    let _ = width;
    let cell_h = grid_cell_height_welcome(height);
    let groups: Vec<(String, usize)> = vec![
        ("Recent Applications".to_string(), state.recent_apps.len()),
        ("Places".to_string(), state.places.len()),
        ("Recent Documents".to_string(), state.documents.len()),
    ]
    .into_iter()
    .filter(|(_, n)| *n > 0)
    .collect();
    if groups.is_empty() {
        return (Vec::new(), cell_h);
    }
    // WelcomeTab reference uses `isForceOnOneScreen: true` with a fixed
    // `tabCellHeight`; all groups live on one page and the container is
    // bottom-aligned (no per-page shrink).
    let page = groups
        .into_iter()
        .map(|(title, count)| (title, 0, count))
        .collect();
    (vec![page], cell_h)
}

fn search_page_specs(state: &UiState, width: u32, height: u32) -> (Vec<Vec<SearchPageEntry>>, i32) {
    let sizes = SizesCalculator::new(width as i32, height as i32);
    let cell_h = sizes.cell_height();
    let (top, bottom) = content_grid_area(height);
    let available = (bottom - top).max(40);
    let raw: Vec<(String, String, usize)> = state
        .search
        .groups
        .iter()
        .filter(|g| !g.items.is_empty())
        .map(|g| {
            (
                g.runner.clone(),
                r11_search::runner_display_name(&g.runner).to_string(),
                g.items.len(),
            )
        })
        .collect();
    let split_input: Vec<(String, usize)> = raw
        .iter()
        .map(|(runner, title, count)| (format!("{runner}\u{1f}{title}"), *count))
        .collect();
    let split = split_pages(
        &split_input,
        cell_h,
        sizes.grid_columns().max(1) as usize,
        available,
        40,
        32,
    );
    let pages = split
        .into_iter()
        .map(|page| {
            page.into_iter()
                .map(|(key, start, count)| {
                    let (runner, title) = key.split_once('\u{1f}').unwrap_or(("", key.as_str()));
                    (runner.to_string(), title.to_string(), start, count)
                })
                .collect()
        })
        .collect();
    (pages, cell_h)
}

pub fn applications_page_size(width: u32, height: u32) -> usize {
    let sizes = SizesCalculator::new(width as i32, height as i32);
    let cell_h = grid_cell_height_apps(width, height);
    let available = grid_list_height(height);
    let rows = (available / cell_h).max(1) as usize;
    rows * sizes.grid_columns().max(1) as usize
}

/// Number of horizontal pages in the active tab.
pub fn page_count(state: &UiState, width: u32, height: u32) -> usize {
    match state.active_tab {
        Tab::Applications => {
            let per = applications_page_size(width, height).max(1);
            state.apps.len().div_ceil(per).max(1)
        }
        Tab::Welcome => welcome_page_specs(state, width, height).0.len().max(1),
        Tab::Search => search_page_specs(state, width, height).0.len().max(1),
        Tab::TimeFrame => 1,
    }
}

/// Clickable rectangles (26x30) for the reference bottom page dots.
pub fn page_dot_hit_rects(state: &UiState, width: u32, height: u32) -> Vec<Rect> {
    let count = page_count(state, width, height);
    if count <= 1 {
        return Vec::new();
    }
    let grid_bottom = height as i32 - BOTTOM_BAR_HEIGHT - 34;
    // Reference Row sits at gridsListView.bottom; dots are 6px at its top.
    let cy = grid_bottom + 3;
    let total = count as i32 * 6 + (count as i32 - 1) * 20;
    let start_x = (width as i32 - total) / 2;
    (0..count)
        .map(|i| {
            let cx = start_x + i as i32 * 26 + 3;
            Rect {
                x: cx - 13,
                y: cy - 15,
                w: 26,
                h: 30,
            }
        })
        .collect()
}

pub fn top_bar_height(height: u32) -> i32 {
    if height > 800 {
        80
    } else {
        60
    }
}

pub fn is_large_variant(height: u32) -> bool {
    height > 800
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
}

/// Rectangles of the session buttons in TopBar (lock/shutdown + background).
pub fn session_button_rects(width: u32, height: u32) -> (Rect, Rect, Rect) {
    let large = is_large_variant(height);
    let (bg_w, bg_h) = if large { (114, 68) } else { (85, 51) };
    let bg_x = width as i32 - 10 - bg_w;
    let bg_y = if large { 10 } else { 5 };
    let bg = Rect {
        x: bg_x,
        y: bg_y,
        w: bg_w,
        h: bg_h,
    };
    let (lock_size, shut_size) = if large { (41, 55) } else { (30, 41) };
    let lock = Rect {
        x: bg_x + if large { 7 } else { 6 },
        y: bg_y + bg_h - if large { 9 } else { 7 } - lock_size,
        w: lock_size,
        h: lock_size,
    };
    let shutdown = Rect {
        x: bg_x + bg_w - if large { 7 } else { 5 } - shut_size,
        y: bg_y + bg_h - if large { 6 } else { 5 } - shut_size,
        w: shut_size,
        h: shut_size,
    };
    (bg, lock, shutdown)
}

/// Search field rectangle (visible when stack tab is not TimeFrame).
pub fn search_field_rect(width: u32, height: u32) -> Rect {
    let large = is_large_variant(height);
    let w = if width > 1024 {
        400
    } else if width > 800 {
        250
    } else {
        200
    };
    let h = if large { 35 } else { 30 };
    let top_h = top_bar_height(height);
    Rect {
        x: (width as i32 - w) / 2,
        y: (top_h - h) / 2 + 2,
        w,
        h,
    }
}

pub fn bottom_tab_rects(width: u32, height: u32) -> Vec<Rect> {
    let tab_buttons_x = ((width as i32 - (width as i32 - 39)) / 2) - 1;
    let tab_buttons_w = width as i32 - 39;
    let top = height as i32 - 60;
    let row_y = top + (49 - 4 - 27);
    let btn_w = tab_buttons_w / 3;
    (0..3)
        .map(|i| Rect {
            x: tab_buttons_x + i * btn_w,
            y: row_y,
            w: btn_w,
            h: 27,
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridGeometry {
    /// Left margin of `IconGridView` (`cellHorizontalSpacing`).
    pub left: i32,
    /// Horizontal slot stride (`GridView.cellWidth`, a real number in QML).
    pub stride: f32,
    /// Actual width of one `Cell` (`constants.cellWidth`).
    pub tile_w: i32,
    pub cell_h: i32,
    pub columns: i32,
    pub icon_size: i32,
    pub icon_top: i32,
    pub caption_gap: i32,
}

pub fn grid_geometry(width: i32, cell_h: i32, sizes: &SizesCalculator) -> GridGeometry {
    let columns = sizes.grid_columns().max(1);
    let tile_w = sizes.cell_width();
    // IconGridView.qml:
    //   cellHorizontalSpacing = max(0, (width - cellWidth * columns) / (columns + 1))
    //   GridView.cellWidth = (width - cellHorizontalSpacing) / columns - 1
    let spacing = ((width - tile_w * columns) / (columns + 1)).max(0);
    let stride = ((width - spacing) as f32 / columns as f32 - 1.0).max(1.0);
    let icon_size = sizes.icon_size();
    GridGeometry {
        left: spacing,
        stride,
        tile_w,
        cell_h,
        columns,
        icon_size,
        icon_top: icon_size / 5,
        caption_gap: icon_size / 8,
    }
}

pub fn cell_rect(grid: &GridGeometry, grid_top: i32, index: usize) -> Rect {
    let cols = grid.columns.max(1) as usize;
    let col = (index % cols) as i32;
    let row = (index / cols) as i32;
    // Delegates are left-aligned in GridView cells whose stride is
    // `GridView.cellWidth`, while `Cell` itself is `constants.cellWidth` wide.
    let x = grid.left + (col as f32 * grid.stride).round() as i32;
    Rect {
        x,
        y: grid_top + row * grid.cell_h,
        w: grid.tile_w,
        h: grid.cell_h,
    }
}

#[derive(Debug, Clone)]
pub struct GroupLayout {
    pub title: String,
    pub header_y: Option<i32>,
    pub grid_top: i32,
    pub grid: GridGeometry,
    /// Start index in the backing item list (pages may show a slice).
    pub item_offset: usize,
    pub item_count: usize,
}

/// Welcome tab: three groups stacked vertically and bottom-aligned per page.
pub fn welcome_groups(state: &UiState, width: u32, height: u32) -> Vec<GroupLayout> {
    let (pages, cell_h) = welcome_page_specs(state, width, height);
    if pages.is_empty() {
        return Vec::new();
    }
    let page_idx = state.page.min(pages.len() - 1);
    let entries = &pages[page_idx];
    let sizes = SizesCalculator::new(width as i32, height as i32);
    let grid = grid_geometry(width as i32, cell_h, &sizes);
    let (_, grid_bottom) = content_grid_area(height);
    let cols = sizes.grid_columns().max(1) as usize;
    let heights: Vec<i32> = entries
        .iter()
        .map(|(_, _, count)| 40 + (*count).div_ceil(cols).max(1) as i32 * cell_h)
        .collect();
    let total: i32 = heights.iter().sum::<i32>() + 32 * (entries.len() as i32 - 1).max(0);
    let mut y = grid_bottom - total;
    let mut out = Vec::new();
    for ((title, start, count), gh) in entries.iter().zip(heights) {
        out.push(GroupLayout {
            title: title.clone(),
            header_y: Some(y),
            grid_top: y + 40,
            grid,
            item_offset: *start,
            item_count: *count,
        });
        y += gh + 32;
    }
    out
}

/// Applications tab: single unframed grid for the current page.
pub fn applications_layout(state: &UiState, width: u32, height: u32) -> Option<GroupLayout> {
    if state.apps.is_empty() {
        return None;
    }
    let sizes = SizesCalculator::new(width as i32, height as i32);
    let cell_h = grid_cell_height_apps(width, height);
    let per = applications_page_size(width, height).max(1);
    let pages = state.apps.len().div_ceil(per).max(1);
    let page = state.page.min(pages - 1);
    let start = page * per;
    let count = (state.apps.len() - start).min(per);
    let (grid_top, _) = content_grid_area(height);
    Some(GroupLayout {
        title: String::new(),
        header_y: None,
        grid_top,
        grid: grid_geometry(width as i32, cell_h, &sizes),
        item_offset: start,
        item_count: count,
    })
}

/// Search tab: one group per non-empty runner for the current page.
pub fn search_groups(
    state: &UiState,
    width: u32,
    height: u32,
) -> Vec<(String, usize, GroupLayout)> {
    let (pages, cell_h) = search_page_specs(state, width, height);
    if pages.is_empty() {
        return Vec::new();
    }
    let page_idx = state.page.min(pages.len() - 1);
    let entries = &pages[page_idx];
    let sizes = SizesCalculator::new(width as i32, height as i32);
    let grid = grid_geometry(width as i32, cell_h, &sizes);
    let (_, grid_bottom) = content_grid_area(height);
    let cols = sizes.grid_columns().max(1) as usize;
    let heights: Vec<i32> = entries
        .iter()
        .map(|(_, _, _, count)| 40 + (*count).div_ceil(cols).max(1) as i32 * cell_h)
        .collect();
    let total: i32 = heights.iter().sum::<i32>() + 32 * (entries.len() as i32 - 1).max(0);
    let mut y = grid_bottom - total;
    let mut out = Vec::new();
    for ((runner, title, start, count), gh) in entries.iter().zip(heights) {
        let layout = GroupLayout {
            title: title.clone(),
            header_y: Some(y),
            grid_top: y + 40,
            grid,
            item_offset: *start,
            item_count: *count,
        };
        out.push((runner.clone(), *count, layout));
        y += gh + 32;
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemSource {
    RecentApps,
    Places,
    Documents,
    Applications,
    Search(String),
    Timeline {
        day_index: usize,
        activity_index: usize,
    },
    StackItem {
        index: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemHit {
    pub source: ItemSource,
    pub index: usize,
    pub rect: Rect,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HitTarget {
    Tab(usize),
    PageDot(usize),
    Lock,
    Shutdown,
    SearchField,
    TimelineFilter,
    TimelineSocial,
    TimelineGallery,
    SocialAuth(usize),
    RecentPin(usize),
    Item(ItemHit),
    None,
}

/// Local and social filter boxes in the TimeFrame tab.
pub fn timeline_filter_rects(width: u32, height: u32) -> (Rect, Rect) {
    let total_w = 330 * 2 + 10;
    let x0 = (width as i32 - total_w) / 2;
    let y = top_bar_height(height) + 16;
    let local = Rect {
        x: x0,
        y,
        w: 330,
        h: 30,
    };
    let social = Rect {
        x: x0 + 340,
        y,
        w: 330,
        h: 30,
    };
    (local, social)
}

pub fn timeline_gallery_button_rect(width: u32, height: u32) -> Rect {
    let _ = width;
    Rect {
        x: 20,
        y: top_bar_height(height) + 11,
        w: 60,
        h: 32,
    }
}

/// Clickable cards of the social authorization stub page
/// (`SocialAuthorization.qml`: 128px plugin icons with Login/Logout).
pub fn social_auth_card_rects(width: u32, height: u32) -> Vec<(usize, Rect)> {
    let top = top_bar_height(height) + 50;
    let bottom = height as i32 - BOTTOM_BAR_HEIGHT;
    let cy = (top + bottom) / 2;
    let card_w = 180;
    let card_h = 210;
    let gap = 40;
    let total = 2 * card_w + gap;
    let start = (width as i32 - total) / 2;
    (0..2)
        .map(|i| {
            (
                i,
                Rect {
                    x: start + i as i32 * (card_w + gap),
                    y: cy - card_h / 2,
                    w: card_w,
                    h: card_h,
                },
            )
        })
        .collect()
}

pub fn timeline_enable_button_rect(width: u32, height: u32) -> Rect {
    Rect {
        x: width as i32 / 2 - 90,
        y: height as i32 / 2 + 26,
        w: 180,
        h: 27,
    }
}

pub fn timeline_dropdown_box_rect(state: &UiState, width: u32, height: u32) -> Option<Rect> {
    let (local, social) = timeline_filter_rects(width, height);
    match state.timeline_dropdown? {
        crate::TimelineDropdown::Local => Some(local),
        crate::TimelineDropdown::Social => Some(social),
    }
}

/// Item rectangles of the open TimeFrame filter dropdown (30px rows below
/// the box, matching `DropFilterBox.qml`).
pub fn timeline_dropdown_item_rects(
    state: &UiState,
    width: u32,
    height: u32,
) -> Vec<(usize, Rect)> {
    let Some(box_rect) = timeline_dropdown_box_rect(state, width, height) else {
        return Vec::new();
    };
    let count = state.timeline_dropdown_items().len();
    (0..count)
        .map(|i| {
            (
                i,
                Rect {
                    x: box_rect.x,
                    y: box_rect.y + 33 + i as i32 * 30,
                    w: box_rect.w,
                    h: 30,
                },
            )
        })
        .collect()
}

/// Visible months of the TimeFrame `TimeScale` in chronological order
/// (oldest visible on the left, newest on the right, like the reference
/// horizontal ListView scrolled to the end on startup). The window follows
/// the selected day: while the selection is within the newest visible months
/// the window stays anchored at the end; when an older month is selected it
/// becomes the leftmost visible month (`positionViewAtIndex(..., Beginning)`).
pub fn timeline_months_visible(
    state: &UiState,
    width: u32,
    height: u32,
) -> Vec<((i32, u32), Rect)> {
    let newest_first = crate::timeline_month_scale(state);
    if newest_first.is_empty() {
        return Vec::new();
    }
    let chrono: Vec<(i32, u32)> = newest_first.into_iter().rev().collect();
    let rect = timeline_scale_rect(width, height);
    let max_months = ((rect.w - 100).max(0) / 110).max(1) as usize;
    let shown = chrono.len().min(max_months);
    let days = crate::timeline_filtered_days(state);
    let visible_index = crate::timeline_display_index(state, days.len());
    let selected = days
        .get(visible_index)
        .map(|d| (d.date.0, d.date.1))
        .unwrap_or(chrono[chrono.len() - 1]);
    let sel_pos = chrono
        .iter()
        .position(|m| *m == selected)
        .unwrap_or(chrono.len() - 1);
    let start = if chrono.len() <= shown {
        0
    } else if sel_pos >= chrono.len() - shown {
        chrono.len() - shown
    } else {
        sel_pos
    };
    let list_w = shown as i32 * 110;
    let list_x = rect.x + rect.w - list_w;
    chrono[start..start + shown]
        .iter()
        .enumerate()
        .map(|(i, month)| {
            (
                *month,
                Rect {
                    x: list_x + i as i32 * 110,
                    y: rect.y + 8,
                    w: 110,
                    h: 60,
                },
            )
        })
        .collect()
}

/// Rects of the visible month cells in the TimeFrame `TimeScale`
/// (`TimeScale.qml`: 110×80 cells, 60px label area), keyed by the index in
/// `timeline_month_scale` (newest first).
pub fn timeline_month_rects(state: &UiState, width: u32, height: u32) -> Vec<(usize, Rect)> {
    let months = crate::timeline_month_scale(state);
    timeline_months_visible(state, width, height)
        .into_iter()
        .map(|(month, rect)| {
            let idx = months.iter().position(|m| *m == month).unwrap_or_default();
            (idx, rect)
        })
        .collect()
}

pub fn stack_popup_title_rect(state: &UiState, width: u32, height: u32) -> Option<Rect> {
    let (panel, _) = stack_popup_layout(state, width, height)?;
    Some(Rect {
        x: panel.x + 39,
        y: panel.y + 24,
        w: (panel.w - 100).clamp(120, 440),
        h: 34,
    })
}

pub fn timeline_scale_rect(width: u32, height: u32) -> Rect {
    let top_h = top_bar_height(height);
    let tab_bottom = height as i32 - BOTTOM_BAR_HEIGHT;
    let top = top_h + 51;
    let bottom = tab_bottom - 10;
    let center_y = (top + bottom) / 2;
    Rect {
        x: 50,
        y: center_y - 40,
        w: (width as i32 - 100).max(100),
        h: 80,
    }
}

pub fn timeline_cloud_area(width: u32, height: u32) -> Rect {
    let top_h = top_bar_height(height);
    let scale = timeline_scale_rect(width, height);
    let top = top_h + 60;
    let bottom = (scale.y - 10).max(top + 120);
    let w = ((width as i32) / 3 + 200).min(width as i32 - 40).max(200);
    Rect {
        x: (width as i32 - w) / 2,
        y: top,
        w,
        h: (bottom - top).max(120),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineColumn {
    pub day_index: usize,
    pub area: Rect,
    pub rects: Vec<Rect>,
}

/// Three-column horizontal day timeline: selected day in the center column,
/// older day on the left, newer day on the right; clouds alternate above/below
/// the centered time scale by day parity (as TimeLineDelegate.qml).
pub fn timeline_cloud_columns(state: &UiState, width: u32, height: u32) -> Vec<TimelineColumn> {
    let days = crate::timeline_filtered_days(state);
    if days.is_empty() {
        return Vec::new();
    }
    let selected = state.timeline_index.min(days.len() - 1);
    timeline_cloud_columns_at(state, width, height, selected as f32)
}

/// Continuous-position variant of `timeline_cloud_columns`: `position` is a
/// floating day index (day 0 newest, increasing toward older days). Used while
/// swiping/flicking the horizontal day list.
pub fn timeline_cloud_columns_at(
    state: &UiState,
    width: u32,
    height: u32,
    position: f32,
) -> Vec<TimelineColumn> {
    let days = crate::timeline_filtered_days(state);
    if days.is_empty() {
        return Vec::new();
    }
    let max = (days.len() - 1) as f32;
    let position = position.clamp(0.0, max);
    let base = position.round() as i32;
    let top_h = top_bar_height(height);
    let tab_bottom = height as i32 - BOTTOM_BAR_HEIGHT;
    let timeline_top = top_h + 51;
    let timeline_bottom = tab_bottom - 10;
    let timeline_h = (timeline_bottom - timeline_top).max(160);
    let center_y = (timeline_top + timeline_bottom) / 2;
    let cloud_h = (timeline_h / 2 - 60).max(120);
    let col_w = (width as i32 / 3).max(120);
    let mut columns = Vec::new();
    for slot in 0..3 {
        let day_index = base + 1 - slot;
        if day_index < 0 || day_index >= days.len() as i32 {
            continue;
        }
        let day_index = day_index as usize;
        let area_y = if day_index % 2 == 1 {
            center_y + 40
        } else {
            timeline_top
        };
        let x = ((position - day_index as f32 + 1.0) * col_w as f32).round() as i32 - 100;
        let area = Rect {
            x,
            y: area_y,
            w: col_w + 200,
            h: cloud_h,
        };
        let activities = timeline_cloud_activities(state, day_index);
        let rects = cloud_rects(area, activities.len());
        columns.push(TimelineColumn {
            day_index,
            area,
            rects,
        });
    }
    columns
}

/// Cloud layout for 1..7 activities, derived from `CloudOne..CloudSeven.qml`.
pub fn cloud_rects(area: Rect, count: usize) -> Vec<Rect> {
    let w = area.w as f32;
    let h = area.h as f32;
    let m = 10.0f32;
    let rect = |x: f32, y: f32, rw: f32, rh: f32| Rect {
        x: area.x + x.round() as i32,
        y: area.y + y.round() as i32,
        w: rw.round().max(24.0) as i32,
        h: rh.round().max(24.0) as i32,
    };
    match count {
        0 => Vec::new(),
        1 => vec![rect(0.0, 30.0, w / 3.0, h * 4.0 / 5.0)],
        2 => vec![
            rect(0.0, h / 2.0, w / 3.0, h / 2.0),
            rect(
                w / 3.0 + 20.0,
                h / 10.0,
                w * 2.0 / 3.0 - 20.0,
                h * 4.0 / 5.0,
            ),
        ],
        3 => vec![
            rect(0.0, 0.0, w / 3.0, h * 3.0 / 5.0),
            rect(w / 3.0 + m, h / 10.0, w * 2.0 / 3.0 - m, h * 4.0 / 5.0),
            rect(0.0, h * 3.0 / 5.0 + m, w / 4.0, h * 2.0 / 5.0 - m),
        ],
        4 => vec![
            rect(w * 3.0 / 7.0, 0.0, w * 4.0 / 7.0, h * 3.0 / 5.0),
            rect(0.0, h / 10.0, w * 3.0 / 7.0 - m, h * 2.0 / 5.0),
            rect(
                w * 3.0 / 7.0 - w * 2.0 / 7.0,
                h * 3.0 / 5.0,
                w * 2.0 / 7.0,
                h * 2.0 / 5.0,
            ),
            rect(
                w * 3.0 / 7.0,
                h * 3.0 / 5.0 + 2.0 * m,
                w * 2.0 / 7.0,
                h * 2.0 / 5.0 - 2.0 * m,
            ),
        ],
        5 => vec![
            rect(0.0, h / 6.0 + h / 10.0, w / 3.0, h * 3.0 / 5.0),
            rect(w / 3.0 + m, 0.0, w / 3.0, h * 5.0 / 9.0),
            rect(
                w * 2.0 / 3.0 + 2.0 * m,
                h / 9.0,
                w / 3.0 - 2.0 * m,
                h * 4.0 / 9.0,
            ),
            rect(
                w / 3.0 + m,
                h * 5.0 / 9.0 + 2.0 * m,
                w * 2.0 / 9.0,
                h * 4.0 / 9.0 - 2.0 * m,
            ),
            rect(
                w / 3.0 + m + w * 2.0 / 9.0 + m,
                h * 5.0 / 9.0 + 2.0 * m,
                w * 2.0 / 9.0,
                h * 4.0 / 9.0 - 2.0 * m,
            ),
        ],
        6 => vec![
            rect(0.0, h / 6.0 + h / 10.0, w / 3.0, h * 3.0 / 5.0),
            rect(w / 3.0 + m, 0.0, w / 3.0, h * 5.0 / 9.0),
            rect(w * 2.0 / 3.0 + 2.0 * m, h / 9.0, w / 4.0, h * 4.0 / 9.0),
            rect(
                w / 3.0 + m,
                h * 5.0 / 9.0 + 2.0 * m,
                w * 2.0 / 9.0,
                h * 4.0 / 9.0 - 2.0 * m,
            ),
            rect(
                w / 3.0 + m + w * 2.0 / 9.0 + m,
                h * 5.0 / 9.0 + 2.0 * m,
                w * 2.0 / 9.0,
                h * 4.0 / 9.0 - 2.0 * m,
            ),
            rect(
                w / 3.0 + m + 2.0 * (w * 2.0 / 9.0 + m),
                h * 5.0 / 9.0 + 2.0 * m,
                w * 2.0 / 9.0,
                h * 4.0 / 9.0 - 2.0 * m,
            ),
        ],
        _ => vec![
            rect(w / 10.0, h / 10.0, w / 4.0, h * 3.0 / 5.0),
            rect(w / 4.0 + w / 10.0 + m, h / 10.0, w / 4.0, h * 5.0 / 9.0),
            rect(w * 6.0 / 10.0 + 2.0 * m, h / 10.0, w / 3.0, h * 4.0 / 9.0),
            rect(
                w / 4.0 + w / 10.0 + m,
                h * 5.0 / 9.0 + 2.0 * m,
                w / 6.0,
                h * 4.0 / 9.0 - 2.0 * m,
            ),
            rect(
                w / 4.0 + w / 10.0 + m + w / 6.0 + m,
                h * 5.0 / 9.0 + 2.0 * m,
                w / 6.0,
                h * 4.0 / 9.0 - 2.0 * m,
            ),
            rect(
                w / 4.0 + w / 10.0 + m + 2.0 * (w / 6.0 + m),
                h * 5.0 / 9.0 + 2.0 * m,
                w / 6.0,
                h * 4.0 / 9.0 - 2.0 * m,
            ),
            rect(w / 2.0, h / 10.0, w / 5.0, h * 4.0 / 9.0),
        ],
    }
}

/// Gallery cells (up to 3 rows) for the selected day.
pub fn gallery_cell_rects(area: Rect, count: usize) -> Vec<Rect> {
    if area.w <= 0 || area.h <= 0 || count == 0 {
        return Vec::new();
    }
    let cell = ((area.h - 20) / 3).max(48);
    let cols = (area.w / cell).max(1);
    let max_items = cols as usize * 3;
    (0..count.min(max_items))
        .map(|i| {
            let col = i as i32 % cols;
            let row = i as i32 / cols;
            Rect {
                x: area.x + col * cell,
                y: area.y + row * cell,
                w: cell - 2,
                h: cell - 2,
            }
        })
        .collect()
}

pub const GALLERY_MARGIN: i32 = 10;
pub const GALLERY_LABEL_HEIGHT: i32 = 20;

/// Gallery viewport: below the filter row and above the centered TimeScale
/// (`galleryView` anchors bottom to `timeScale.top`, GalleryDelegate.qml).
pub fn timeline_gallery_area(width: u32, height: u32) -> Rect {
    let top_h = top_bar_height(height);
    let top = top_h + 60;
    let scale_y = timeline_scale_rect(width, height).y;
    let bottom = (scale_y - 10).max(top + 120);
    Rect {
        x: 20,
        y: top,
        w: (width as i32 - 40).max(40),
        h: bottom - top,
    }
}

/// Height of the gallery band, independent of window width.
fn gallery_band_height(height: u32) -> i32 {
    let top_h = top_bar_height(height);
    let top = top_h + 60;
    let scale_y = timeline_scale_rect(400, height).y;
    let bottom = (scale_y - 10).max(top + 120);
    bottom - top
}

/// Gallery cell width/height basis: `(parent.height - 2*margin -
/// dateLabel.height) / 3` from GalleryDelegate.qml.
pub fn gallery_cell_size(height: u32) -> i32 {
    ((gallery_band_height(height) - 2 * GALLERY_MARGIN - GALLERY_LABEL_HEIGHT) / 3).max(24)
}

/// Width of one day block in the horizontal gallery list:
/// `getDelegateWidth(count) * cellSize + 2 * margin`, where
/// `getDelegateWidth(count) = ceil(count / 3)`.
pub fn gallery_day_width(height: u32, count: usize) -> i32 {
    let cell = gallery_cell_size(height);
    let cols = count.max(1).div_ceil(3) as i32;
    cols * cell + 2 * GALLERY_MARGIN
}

/// One day block in the horizontal Gallery ListView.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GalleryDayBlock {
    pub day_index: usize,
    pub block: Rect,
    pub cells: Vec<Rect>,
}

/// Lay out visible day blocks of the horizontal gallery strip at continuous
/// day `position`. The selected day block is centered in the viewport when
/// narrower than it (left-aligned when wider); neighbours follow in strip
/// order so dragging moves the whole strip.
pub fn timeline_gallery_blocks(
    state: &UiState,
    width: u32,
    height: u32,
    position: f32,
) -> Vec<GalleryDayBlock> {
    let days = crate::timeline_filtered_days(state);
    if days.is_empty() {
        return Vec::new();
    }
    let area = timeline_gallery_area(width, height);
    if area.w <= 0 || area.h <= 0 {
        return Vec::new();
    }
    let cell = gallery_cell_size(height);
    let counts: Vec<usize> = days.iter().map(|day| day.activities.len()).collect();
    let widths: Vec<i32> = counts
        .iter()
        .map(|&count| gallery_day_width(height, count))
        .collect();
    let mut prefix = Vec::with_capacity(widths.len());
    let mut acc = 0i32;
    for w in &widths {
        prefix.push(acc);
        acc += *w;
    }
    let max = (days.len() - 1) as f32;
    let pos = position.clamp(0.0, max);
    let lo = pos.floor() as usize;
    let hi = (lo + 1).min(days.len() - 1);
    let frac = pos - lo as f32;
    let anchor = |i: usize| -> i32 {
        let day_w = widths[i];
        let base_x = if day_w >= area.w {
            area.x
        } else {
            area.x + (area.w - day_w) / 2
        };
        base_x - prefix[i]
    };
    let anchor_x = anchor(lo) as f32 + (anchor(hi) as f32 - anchor(lo) as f32) * frac;
    let mut blocks = Vec::new();
    for (d, &activity_count) in counts.iter().enumerate() {
        let bw = widths[d];
        let bx = anchor_x.round() as i32 + prefix[d];
        if bx + bw < area.x - 2 || bx > area.x + area.w + 2 {
            continue;
        }
        let block = Rect {
            x: bx,
            y: area.y,
            w: bw,
            h: area.h,
        };
        let mut cells = Vec::new();
        for i in 0..activity_count {
            let col = (i / 3) as i32;
            let row = (i % 3) as i32;
            cells.push(Rect {
                x: bx + GALLERY_MARGIN + col * cell,
                y: area.y + GALLERY_LABEL_HEIGHT + GALLERY_MARGIN + row * (cell - 1),
                w: cell - 2,
                h: (cell - 1 - 2).max(8),
            });
        }
        blocks.push(GalleryDayBlock {
            day_index: d,
            block,
            cells,
        });
    }
    blocks
}

/// Gallery blocks at the current continuous timeline position.
pub fn timeline_gallery_blocks_current(
    state: &UiState,
    width: u32,
    height: u32,
) -> Vec<GalleryDayBlock> {
    let day_count = crate::timeline_filtered_days(state).len();
    timeline_gallery_blocks(state, width, height, state.timeline_position(day_count))
}

/// Geometry of the open application-stack popup (panel + item grid).
///
/// Mirrors `PopupFrame.qml` / `GridWithGroup.qml`: the panel spans the full
/// tab width, is anchored below the opened stack icon's cell and is sized to
/// the popup rows using `groupCellHeight = (tabRoot.height - 75 -
/// tabRoot.height / 5 - 10) / 4 - 1`, clamped to the tab area.
pub fn stack_popup_layout(state: &UiState, width: u32, height: u32) -> Option<(Rect, GroupLayout)> {
    let popup = state.stack_popup.as_ref()?;
    let top_h = top_bar_height(height);
    let tab_h = (height as i32 - top_h - BOTTOM_BAR_HEIGHT).max(160);
    let sizes = SizesCalculator::new(width as i32, height as i32);
    let cell_h = ((tab_h - 75 - tab_h / 5 - 10) / 4 - 1).max(60);
    let panel_w = width as i32;
    let mut grid = grid_geometry(panel_w, cell_h, &sizes);
    let columns = grid.columns.max(1) as usize;
    let rows = popup.items.len().max(1).div_ceil(columns) as i32;
    let grid_h = rows * cell_h;
    // GridWithGroup height = label + spacing + grid; groupBorder adds 54px
    // padding, plus 20px when the panel fits with that extra space.
    let base_h = grid_h + 94;
    let anchor_y = applications_layout(state, width, height)
        .and_then(|layout| {
            let idx = state
                .apps
                .iter()
                .position(|a| a.storage_id == popup.parent_storage_id)?;
            if idx < layout.item_offset || idx >= layout.item_offset + layout.item_count {
                return None;
            }
            let cell = cell_rect(&layout.grid, layout.grid_top, idx - layout.item_offset);
            let content_h =
                layout.grid.icon_top + layout.grid.icon_size + layout.grid.icon_size / 2 + 18;
            Some(cell.y + content_h + 6)
        })
        .unwrap_or(top_h + 16);
    let max_bottom = height as i32 - BOTTOM_BAR_HEIGHT - 10;
    let extra = if anchor_y + base_h + 3 + 20 <= max_bottom {
        20
    } else {
        0
    };
    let panel_h = base_h + extra;
    let panel_y = anchor_y.min(max_bottom - panel_h).max(top_h + 6);
    let panel = Rect {
        x: 0,
        y: panel_y,
        w: panel_w,
        h: panel_h,
    };
    grid.left += panel.x;
    let grid_top = panel.y + 72;
    Some((
        panel,
        GroupLayout {
            title: popup.title.clone(),
            header_y: Some(panel.y + 24),
            grid_top,
            grid,
            item_offset: 0,
            item_count: popup.items.len(),
        },
    ))
}

/// One clickable row of the plugin manager overlay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginRowLayout {
    pub rect: Rect,
    pub plugin: usize,
    pub cap: Option<usize>,
    pub toggle: Option<Rect>,
}

pub fn plugin_manager_panel(width: u32, height: u32) -> Rect {
    let w = (width as i32 - 80).clamp(360, 620);
    let h = (height as i32 - 120).clamp(260, 520);
    Rect {
        x: (width as i32 - w) / 2,
        y: (height as i32 - h) / 2,
        w,
        h,
    }
}

struct PluginRowSpec {
    plugin: usize,
    cap: Option<usize>,
    h: i32,
    gap: i32,
    offset: i32,
}

fn plugin_manager_specs(
    state: &UiState,
    width: u32,
    height: u32,
) -> (Rect, i32, Vec<PluginRowSpec>) {
    let panel = plugin_manager_panel(width, height);
    let viewport_h = (panel.h - 60 - 36).max(0);
    let mut specs: Vec<PluginRowSpec> = Vec::new();
    if let Some(pm) = &state.plugin_manager {
        for (pi, entry) in pm.entries.iter().enumerate() {
            specs.push(PluginRowSpec {
                plugin: pi,
                cap: None,
                h: 38,
                gap: 4,
                offset: 0,
            });
            if pi == pm.selected && pm.expanded {
                for (ci, _cap) in entry.capabilities.iter().enumerate() {
                    specs.push(PluginRowSpec {
                        plugin: pi,
                        cap: Some(ci),
                        h: 24,
                        gap: 4,
                        offset: 0,
                    });
                }
            }
            if let Some(last) = specs.last_mut() {
                last.gap += 6;
            }
        }
    }
    let mut y = 0i32;
    let len = specs.len();
    for (i, spec) in specs.iter_mut().enumerate() {
        spec.offset = y;
        y += spec.h;
        if i + 1 < len {
            y += spec.gap;
        }
    }
    (panel, viewport_h, specs)
}

fn plugin_manager_total_height(specs: &[PluginRowSpec]) -> i32 {
    specs.last().map(|s| s.offset + s.h).unwrap_or(0)
}

fn plugin_manager_max_scroll(viewport_h: i32, total: i32) -> i32 {
    (total - viewport_h).max(0)
}

/// Scroll the plugin list by `delta_y` pixels (wheel). Keeps the selection
/// visible only as far as the scroll range allows; manual scrolling can move
/// the list independently while the selected row stays highlighted.
pub fn plugin_manager_scroll_by(
    state: &mut UiState,
    delta_y: i32,
    width: u32,
    height: u32,
) -> bool {
    let (_, viewport_h, specs) = plugin_manager_specs(state, width, height);
    let total = plugin_manager_total_height(&specs);
    let max_scroll = plugin_manager_max_scroll(viewport_h, total);
    let Some(pm) = state.plugin_manager.as_mut() else {
        return false;
    };
    let next = (pm.scroll + delta_y).clamp(0, max_scroll);
    if next == pm.scroll {
        return false;
    }
    pm.scroll = next;
    true
}

/// Auto-scroll the plugin list so the selected plugin (and its capability
/// rows) is visible after keyboard navigation or entry changes.
pub fn plugin_manager_ensure_selected_visible(
    state: &mut UiState,
    width: u32,
    height: u32,
) -> bool {
    let (_, viewport_h, specs) = plugin_manager_specs(state, width, height);
    let total = plugin_manager_total_height(&specs);
    let max_scroll = plugin_manager_max_scroll(viewport_h, total);
    let selected = state
        .plugin_manager
        .as_ref()
        .map(|pm| pm.selected)
        .unwrap_or(0);
    let Some(start) = specs.iter().find(|s| s.plugin == selected) else {
        return false;
    };
    let start_off = start.offset;
    let end_off = specs
        .iter()
        .filter(|s| s.plugin == selected)
        .map(|s| s.offset + s.h)
        .max()
        .unwrap_or(start_off + start.h);
    let Some(pm) = state.plugin_manager.as_mut() else {
        return false;
    };
    let mut next = pm.scroll.clamp(0, max_scroll);
    if end_off - start_off >= viewport_h || start_off < next {
        next = start_off;
    } else if end_off > next + viewport_h {
        next = end_off - viewport_h;
    }
    next = next.clamp(0, max_scroll);
    if next == pm.scroll {
        return false;
    }
    pm.scroll = next;
    true
}

pub fn plugin_manager_rows(state: &UiState, width: u32, height: u32) -> Vec<PluginRowLayout> {
    let Some(pm) = &state.plugin_manager else {
        return Vec::new();
    };
    let (panel, viewport_h, specs) = plugin_manager_specs(state, width, height);
    let total = plugin_manager_total_height(&specs);
    let max_scroll = plugin_manager_max_scroll(viewport_h, total);
    let scroll = pm.scroll.clamp(0, max_scroll);
    let mut rows = Vec::new();
    let top = panel.y + 60;
    let bottom = top + viewport_h;
    for spec in specs {
        let y = top + spec.offset - scroll;
        if y + spec.h <= top {
            continue;
        }
        if y >= bottom {
            break;
        }
        let rect = if spec.cap.is_some() {
            Rect {
                x: panel.x + 34,
                y,
                w: panel.w - 50,
                h: spec.h,
            }
        } else {
            Rect {
                x: panel.x + 16,
                y,
                w: panel.w - 32,
                h: spec.h,
            }
        };
        let toggle = if spec.cap.is_some() {
            Some(Rect {
                x: rect.x + 6,
                y: rect.y + 4,
                w: 16,
                h: 16,
            })
        } else {
            Some(Rect {
                x: rect.x + rect.w - 92,
                y: rect.y + 8,
                w: 78,
                h: 22,
            })
        };
        rows.push(PluginRowLayout {
            rect,
            plugin: spec.plugin,
            cap: spec.cap,
            toggle,
        });
    }
    rows
}

/// Metrics of the plugin list viewport: `(top, height, scroll, max_scroll)`.
pub fn plugin_manager_scroll_metrics(
    state: &UiState,
    width: u32,
    height: u32,
) -> (Rect, i32, i32, i32) {
    let (panel, viewport_h, specs) = plugin_manager_specs(state, width, height);
    let total = plugin_manager_total_height(&specs);
    let max_scroll = plugin_manager_max_scroll(viewport_h, total);
    let scroll = state
        .plugin_manager
        .as_ref()
        .map(|pm| pm.scroll.clamp(0, max_scroll))
        .unwrap_or(0);
    (
        Rect {
            x: panel.x,
            y: panel.y + 60,
            w: panel.w,
            h: viewport_h,
        },
        total,
        scroll,
        max_scroll,
    )
}

/// Hit-test the shell: session buttons, search field, bottom tabs, and grid
/// items of the active tab.
pub fn hit_test(state: &UiState, width: u32, height: u32, x: i32, y: i32) -> HitTarget {
    let top_h = top_bar_height(height);
    if state.popup_open {
        if let Some((_panel, layout)) = stack_popup_layout(state, width, height) {
            if let Some(popup) = &state.stack_popup {
                for idx in 0..popup.items.len() {
                    let rect = cell_rect(&layout.grid, layout.grid_top, idx);
                    if rect.contains(x, y) {
                        return HitTarget::Item(ItemHit {
                            source: ItemSource::StackItem { index: idx },
                            index: idx,
                            rect,
                        });
                    }
                }
            }
        }
        return HitTarget::None;
    }
    if y < top_h {
        let (_bg, lock, shutdown) = session_button_rects(width, height);
        if lock.contains(x, y) {
            return HitTarget::Lock;
        }
        if shutdown.contains(x, y) {
            return HitTarget::Shutdown;
        }
        if state.active_tab != Tab::TimeFrame && search_field_rect(width, height).contains(x, y) {
            return HitTarget::SearchField;
        }
        return HitTarget::None;
    }
    if let Some((i, _)) = page_dot_hit_rects(state, width, height)
        .into_iter()
        .enumerate()
        .find(|(_, rect)| rect.contains(x, y))
    {
        return HitTarget::PageDot(i);
    }
    if state.active_tab == Tab::TimeFrame {
        let (local, social) = timeline_filter_rects(width, height);
        if local.contains(x, y) {
            return HitTarget::TimelineFilter;
        }
        if social.contains(x, y) {
            return HitTarget::TimelineSocial;
        }
        if state.social_show_auth() {
            if let Some((index, _)) = social_auth_card_rects(width, height)
                .into_iter()
                .find(|(_, rect)| rect.contains(x, y))
            {
                return HitTarget::SocialAuth(index);
            }
        }
        if !state.social_show_auth() && timeline_gallery_button_rect(width, height).contains(x, y) {
            return HitTarget::TimelineGallery;
        }
    }
    for (i, rect) in bottom_tab_rects(width, height).into_iter().enumerate() {
        if rect.contains(x, y) {
            return HitTarget::Tab(i + 1);
        }
    }
    let item_hit = match state.active_tab {
        Tab::Welcome => {
            let groups = welcome_groups(state, width, height);
            let lists: [(&[r11_core::LauncherItem], ItemSource); 3] = [
                (&state.recent_apps, ItemSource::RecentApps),
                (&state.places, ItemSource::Places),
                (&state.documents, ItemSource::Documents),
            ];
            let mut found = None;
            for layout in &groups {
                let source_idx = match layout.title.as_str() {
                    "Recent Applications" => 0,
                    "Places" => 1,
                    _ => 2,
                };
                let (items, source) = &lists[source_idx];
                let offset = layout.item_offset.min(items.len());
                let count = layout.item_count.min(items.len() - offset);
                for idx in 0..count {
                    let rect = cell_rect(&layout.grid, layout.grid_top, idx);
                    let index = offset + idx;
                    if source_idx == 0 {
                        // Pin toggle hot zone at the top-right corner of the cell.
                        let pin = Rect {
                            x: rect.x + rect.w - 6 - 24,
                            y: (rect.y - 9).max(0),
                            w: 24,
                            h: 24,
                        };
                        if pin.contains(x, y) {
                            return HitTarget::RecentPin(index);
                        }
                    }
                    if rect.contains(x, y) {
                        found = Some(ItemHit {
                            source: source.clone(),
                            index,
                            rect,
                        });
                        break;
                    }
                }
                if found.is_some() {
                    break;
                }
            }
            found
        }
        Tab::Applications => {
            let Some(layout) = applications_layout(state, width, height) else {
                return HitTarget::None;
            };
            let offset = layout.item_offset;
            (0..layout.item_count).find_map(|idx| {
                let rect = cell_rect(&layout.grid, layout.grid_top, idx);
                rect.contains(x, y).then_some(ItemHit {
                    source: ItemSource::Applications,
                    index: offset + idx,
                    rect,
                })
            })
        }
        Tab::Search => {
            let groups = search_groups(state, width, height);
            let mut found = None;
            for (runner, _count, layout) in groups {
                let Some(group) = state.search.groups.iter().find(|g| g.runner == runner) else {
                    continue;
                };
                let offset = layout.item_offset.min(group.items.len());
                let count = layout.item_count.min(group.items.len() - offset);
                for idx in 0..count {
                    let rect = cell_rect(&layout.grid, layout.grid_top, idx);
                    if rect.contains(x, y) {
                        found = Some(ItemHit {
                            source: ItemSource::Search(runner.clone()),
                            index: offset + idx,
                            rect,
                        });
                        break;
                    }
                }
                if found.is_some() {
                    break;
                }
            }
            found
        }
        Tab::TimeFrame => {
            if state.social_stub_notice {
                // Social stub pages have no local timeline items; avoid
                // falling through to hidden local days on click.
                return HitTarget::None;
            }
            let day_count = state.timeline_day_count();
            if day_count == 0 {
                return HitTarget::None;
            }
            match state.timeline_view {
                TimelineView::Cloud => timeline_cloud_columns(state, width, height)
                    .into_iter()
                    .find_map(|col| {
                        col.rects
                            .iter()
                            .enumerate()
                            .find(|(_, rect)| rect.contains(x, y))
                            .map(|(idx, rect)| ItemHit {
                                source: ItemSource::Timeline {
                                    day_index: col.day_index,
                                    activity_index: idx,
                                },
                                index: idx,
                                rect: *rect,
                            })
                    }),
                TimelineView::Gallery => {
                    let visible = crate::timeline_display_index(state, day_count);
                    timeline_gallery_blocks_current(state, width, height)
                        .into_iter()
                        .find(|b| b.day_index == visible)
                        .and_then(|b| {
                            b.cells
                                .iter()
                                .enumerate()
                                .find(|(_, rect)| rect.contains(x, y))
                                .map(|(idx, rect)| ItemHit {
                                    source: ItemSource::Timeline {
                                        day_index: visible,
                                        activity_index: idx,
                                    },
                                    index: idx,
                                    rect: *rect,
                                })
                        })
                }
            }
        }
    };
    match item_hit {
        Some(hit) => HitTarget::Item(hit),
        None => HitTarget::None,
    }
}

/// All keyboard-navigable items of the active tab in visual order.
/// Keyboard-navigable items of the TimeFrame selected day in the current view.
pub fn timeline_hits(state: &UiState, width: u32, height: u32) -> Vec<ItemHit> {
    if state.social_stub_notice {
        return Vec::new();
    }
    let days = crate::timeline_filtered_days(state);
    if days.is_empty() {
        return Vec::new();
    }
    let visible = crate::timeline_display_index(state, days.len());
    let activities = crate::timeline_display_activities(state, visible);
    if activities.is_empty() {
        return Vec::new();
    }
    let position = state.timeline_position(days.len());
    let rects: Vec<Rect> = match state.timeline_view {
        crate::TimelineView::Cloud => timeline_cloud_columns_at(state, width, height, position)
            .into_iter()
            .find(|c| c.day_index == visible)
            .map(|c| c.rects)
            .unwrap_or_default(),
        crate::TimelineView::Gallery => timeline_gallery_blocks_current(state, width, height)
            .into_iter()
            .find(|b| b.day_index == visible)
            .map(|b| b.cells)
            .unwrap_or_default(),
    };
    rects
        .into_iter()
        .take(activities.len())
        .enumerate()
        .map(|(idx, rect)| ItemHit {
            source: ItemSource::Timeline {
                day_index: visible,
                activity_index: idx,
            },
            index: idx,
            rect,
        })
        .collect()
}

/// Navigable groups (one per QML IconGridView) of the active tab.
pub fn navigation_groups(state: &UiState, width: u32, height: u32) -> Vec<Vec<ItemHit>> {
    let mut groups: Vec<Vec<ItemHit>> = Vec::new();
    if state.popup_open {
        if let (Some(popup), Some((_panel, layout))) =
            (&state.stack_popup, stack_popup_layout(state, width, height))
        {
            let hits = (0..popup.items.len())
                .map(|idx| ItemHit {
                    source: ItemSource::StackItem { index: idx },
                    index: idx,
                    rect: cell_rect(&layout.grid, layout.grid_top, idx),
                })
                .collect();
            groups.push(hits);
        }
        return groups.into_iter().filter(|g| !g.is_empty()).collect();
    }
    match state.active_tab {
        Tab::Welcome => {
            let layouts = welcome_groups(state, width, height);
            let lists: [(&[r11_core::LauncherItem], ItemSource); 3] = [
                (&state.recent_apps, ItemSource::RecentApps),
                (&state.places, ItemSource::Places),
                (&state.documents, ItemSource::Documents),
            ];
            for layout in &layouts {
                let source_idx = match layout.title.as_str() {
                    "Recent Applications" => 0,
                    "Places" => 1,
                    _ => 2,
                };
                let (items, source) = &lists[source_idx];
                let offset = layout.item_offset.min(items.len());
                let count = layout.item_count.min(items.len() - offset);
                let hits: Vec<ItemHit> = (0..count)
                    .map(|idx| ItemHit {
                        source: source.clone(),
                        index: offset + idx,
                        rect: cell_rect(&layout.grid, layout.grid_top, idx),
                    })
                    .collect();
                if !hits.is_empty() {
                    groups.push(hits);
                }
            }
        }
        Tab::Applications => {
            if let Some(layout) = applications_layout(state, width, height) {
                let offset = layout.item_offset;
                let hits: Vec<ItemHit> = (0..layout.item_count)
                    .map(|idx| ItemHit {
                        source: ItemSource::Applications,
                        index: offset + idx,
                        rect: cell_rect(&layout.grid, layout.grid_top, idx),
                    })
                    .collect();
                if !hits.is_empty() {
                    groups.push(hits);
                }
            }
        }
        Tab::Search => {
            for (runner, _count, layout) in search_groups(state, width, height) {
                let Some(group) = state.search.groups.iter().find(|g| g.runner == runner) else {
                    continue;
                };
                let offset = layout.item_offset.min(group.items.len());
                let limit = layout.item_count.min(group.items.len() - offset);
                let hits: Vec<ItemHit> = (0..limit)
                    .map(|idx| ItemHit {
                        source: ItemSource::Search(runner.clone()),
                        index: offset + idx,
                        rect: cell_rect(&layout.grid, layout.grid_top, idx),
                    })
                    .collect();
                if !hits.is_empty() {
                    groups.push(hits);
                }
            }
        }
        Tab::TimeFrame => {
            let hits = timeline_hits(state, width, height);
            if !hits.is_empty() {
                groups.push(hits);
            }
        }
    }
    groups
}

/// All keyboard-navigable items of the active tab in visual order.
pub fn flattened_hits(state: &UiState, width: u32, height: u32) -> Vec<ItemHit> {
    navigation_groups(state, width, height)
        .into_iter()
        .flatten()
        .collect()
}

/// Direction of keyboard grid navigation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavDirection {
    Left,
    Right,
    Up,
    Down,
}

fn prev_group_pos(prev_count: usize, current_index: usize, columns: usize) -> usize {
    if prev_count == 0 {
        return 0;
    }
    let round_count = (prev_count / columns) * columns;
    let remainder = prev_count - round_count;
    let floor = if remainder > 0 {
        ((current_index % columns) as f32 / remainder as f32).floor() as usize
    } else {
        1
    };
    let new_current = (current_index % columns) + round_count;
    let subtract = columns * floor.min(1);
    if new_current < subtract {
        prev_count - 1
    } else {
        (new_current - subtract).min(prev_count - 1)
    }
}

/// Move the keyboard selection following `IconGridView.processKeyboard`:
/// grid edges wrap to the previous/next group (Recent → Places → Documents
/// → Recent on Welcome, runner groups on Search).
pub fn move_selection(state: &mut UiState, width: u32, height: u32, dir: NavDirection) -> bool {
    let groups = navigation_groups(state, width, height);
    let total: usize = groups.iter().map(|g| g.len()).sum();
    if total == 0 {
        return false;
    }
    let sel = state.selected_item.min(total - 1);
    let mut start = 0usize;
    let mut gidx = 0usize;
    let mut local = 0usize;
    for (gi, group) in groups.iter().enumerate() {
        if sel < start + group.len() {
            gidx = gi;
            local = sel - start;
            break;
        }
        start += group.len();
    }
    let columns = 7usize;
    // Reference IconGridView.processKeyboard: reaching the edge of the first/
    // last group on a multi-page ListView switches to the previous/next page
    // (wrapping around) with the same 240ms slide transition.
    let pages = page_count(state, width, height);
    if pages > 1 && state.active_tab != Tab::TimeFrame && !state.popup_open && !state.popup_closing
    {
        let at_page_edge = match dir {
            NavDirection::Left => sel == 0 && gidx == 0,
            NavDirection::Right => sel + 1 >= total && gidx + 1 == groups.len(),
            NavDirection::Up => local < columns && gidx == 0,
            NavDirection::Down => local + columns >= groups[gidx].len() && gidx + 1 == groups.len(),
        };
        if at_page_edge {
            let target = match dir {
                NavDirection::Left | NavDirection::Up => {
                    if state.page == 0 {
                        pages - 1
                    } else {
                        state.page - 1
                    }
                }
                NavDirection::Right | NavDirection::Down => {
                    if state.page + 1 >= pages {
                        0
                    } else {
                        state.page + 1
                    }
                }
            };
            if state.set_page_animated(target) {
                let new_groups = navigation_groups(state, width, height);
                let new_total: usize = new_groups.iter().map(|g| g.len()).sum();
                if new_total == 0 {
                    state.selected_item = 0;
                    return true;
                }
                state.selected_item = match dir {
                    NavDirection::Left => new_total - 1,
                    NavDirection::Right => 0,
                    NavDirection::Up => {
                        let last_len = new_groups.last().map(|g| g.len()).unwrap_or(0);
                        let pos = prev_group_pos(last_len, local, columns);
                        new_total - last_len + pos.min(last_len.saturating_sub(1))
                    }
                    NavDirection::Down => {
                        let first_len = new_groups.first().map(|g| g.len()).unwrap_or(0);
                        (local % columns).min(first_len.saturating_sub(1))
                    }
                };
                return true;
            }
        }
    }
    let (new_gi, new_local) = match dir {
        NavDirection::Left => {
            if local == 0 {
                let pg = if gidx == 0 {
                    groups.len() - 1
                } else {
                    gidx - 1
                };
                (pg, groups[pg].len() - 1)
            } else {
                (gidx, local - 1)
            }
        }
        NavDirection::Right => {
            let group = &groups[gidx];
            if local + 1 >= group.len() {
                ((gidx + 1) % groups.len(), 0)
            } else {
                (gidx, local + 1)
            }
        }
        NavDirection::Up => {
            if local < columns {
                let pg = if gidx == 0 {
                    groups.len() - 1
                } else {
                    gidx - 1
                };
                let pos = prev_group_pos(groups[pg].len(), local, columns);
                (pg, pos)
            } else {
                (gidx, local - columns)
            }
        }
        NavDirection::Down => {
            let group = &groups[gidx];
            if local + columns >= group.len() {
                let ng = (gidx + 1) % groups.len();
                let pos = (local % columns).min(groups[ng].len() - 1);
                (ng, pos)
            } else {
                (gidx, local + columns)
            }
        }
    };
    let mut flat = 0usize;
    for group in groups.iter().take(new_gi) {
        flat += group.len();
    }
    flat += new_local.min(groups[new_gi].len() - 1);
    if flat == state.selected_item {
        return false;
    }
    state.selected_item = flat;
    true
}

pub fn selection_len(state: &UiState, width: u32, height: u32) -> usize {
    flattened_hits(state, width, height).len()
}

/// Currently selected item (clamped to the available items).
pub fn selected_hit(state: &UiState, width: u32, height: u32) -> Option<ItemHit> {
    let hits = flattened_hits(state, width, height);
    if hits.is_empty() {
        None
    } else {
        Some(hits[state.selected_item.min(hits.len() - 1)].clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use r11_core::LauncherItem;

    fn sample_state() -> UiState {
        let mut state = UiState::new(0.5);
        state.recent_apps = vec![LauncherItem::app(
            0,
            "Firefox",
            "firefox",
            "/usr/share/applications/firefox.desktop",
            "firefox",
            "",
            "",
            "",
        )];
        state.apps = state.recent_apps.clone();
        state
    }

    #[test]
    fn top_and_bottom_bar_geometry_matches_reference() {
        assert_eq!(top_bar_height(800), 60);
        assert_eq!(top_bar_height(801), 80);
        assert_eq!(bottom_tab_rects(1920, 1080).len(), 3);
        let tabs = bottom_tab_rects(1920, 1080);
        assert_eq!(tabs[0].y, 1080 - 42);
        assert_eq!(tabs[0].h, 27);
        let (bg, lock, shutdown) = session_button_rects(1920, 1080);
        assert_eq!((bg.w, bg.h), (114, 68));
        assert!(bg.contains(lock.x, lock.y));
        assert!(bg.contains(shutdown.x, shutdown.y));
        let search = search_field_rect(1920, 1080);
        assert_eq!(search.w, 400);
        assert_eq!(search.h, 35);
        assert_eq!(search_field_rect(1024, 768).w, 250);
        assert_eq!(search_field_rect(800, 600).w, 200);
    }

    #[test]
    fn timeframe_hits_filters_gallery_and_cloud_items() {
        let mut state = sample_state();
        state.set_tab(3);
        state.timeline_days = vec![r11_timeline::DayGroup {
            date: (2026, 12, 19),
            activities: vec![r11_timeline::Activity {
                path: std::path::PathBuf::from("/tmp/photo.jpg"),
                kind: r11_timeline::ActivityKind::Image,
                modified_secs: 1_700_000_000,
                mime: "image/jpeg".into(),
                width: 100,
                height: 100,
                size: 10,
            }],
        }];
        let (local, social) = timeline_filter_rects(1280, 1024);
        assert_eq!(
            hit_test(&state, 1280, 1024, local.x + 5, local.y + 5),
            HitTarget::TimelineFilter
        );
        assert_eq!(
            hit_test(&state, 1280, 1024, social.x + 5, social.y + 5),
            HitTarget::TimelineSocial
        );
        let gb = timeline_gallery_button_rect(1280, 1024);
        assert_eq!(
            hit_test(&state, 1280, 1024, gb.x + 5, gb.y + 5),
            HitTarget::TimelineGallery
        );
        let columns = timeline_cloud_columns(&state, 1280, 1024);
        let center = columns
            .iter()
            .find(|c| c.day_index == 0)
            .expect("selected day column");
        assert_eq!(center.rects.len(), 1);
        assert!(matches!(
            hit_test(
                &state,
                1280,
                1024,
                center.rects[0].x + 5,
                center.rects[0].y + 5
            ),
            HitTarget::Item(ItemHit {
                source: ItemSource::Timeline {
                    day_index: 0,
                    activity_index: 0
                },
                ..
            })
        ));
        state.toggle_timeline_view();
        let hits = timeline_hits(&state, 1280, 1024);
        assert_eq!(hits.len(), 1);
        let rect = hits[0].rect;
        assert!(matches!(
            hit_test(&state, 1280, 1024, rect.x + 5, rect.y + 5),
            HitTarget::Item(ItemHit {
                source: ItemSource::Timeline {
                    day_index: 0,
                    activity_index: 0
                },
                ..
            })
        ));
    }

    #[test]
    fn flattened_hits_and_selected_item() {
        let mut state = sample_state();
        assert_eq!(selection_len(&state, 1280, 1024), 1);
        let hit = selected_hit(&state, 1280, 1024).unwrap();
        assert_eq!(hit.source, ItemSource::RecentApps);
        assert_eq!(hit.index, 0);
        state.set_tab(2);
        assert_eq!(selection_len(&state, 1280, 1024), 1);
        assert_eq!(
            selected_hit(&state, 1280, 1024).unwrap().source,
            ItemSource::Applications
        );
        state.selected_item = 99;
        assert_eq!(selected_hit(&state, 1280, 1024).unwrap().index, 0);
        assert!(state.set_tab(3));
        assert!(selected_hit(&state, 1280, 1024).is_none());
    }

    fn make_items(prefix: &str, count: usize) -> Vec<LauncherItem> {
        (0..count)
            .map(|i| {
                LauncherItem::app(
                    i,
                    format!("{prefix}-{i}"),
                    prefix,
                    format!("/usr/share/applications/{prefix}-{i}.desktop"),
                    format!("{prefix}-{i}"),
                    "",
                    "",
                    "",
                )
            })
            .collect()
    }

    #[test]
    fn move_selection_wraps_between_welcome_groups() {
        let mut state = sample_state();
        state.recent_apps = make_items("recent", 8);
        state.places = make_items("place", 2);
        state.documents = make_items("doc", 2);
        // Flat order: recent 0..7, places 8..9, docs 10..11.
        state.selected_item = 0;
        assert!(move_selection(&mut state, 1280, 1024, NavDirection::Left));
        assert_eq!(state.selected_item, 11);
        assert_eq!(
            selected_hit(&state, 1280, 1024).unwrap().source,
            ItemSource::Documents
        );
        assert!(move_selection(&mut state, 1280, 1024, NavDirection::Right));
        assert_eq!(state.selected_item, 0);
        // Down from row 0 -> row 1 within the same group.
        assert!(move_selection(&mut state, 1280, 1024, NavDirection::Down));
        assert_eq!(state.selected_item, 7);
        // Down from the last row wraps to the next group (Places).
        assert!(move_selection(&mut state, 1280, 1024, NavDirection::Down));
        assert_eq!(state.selected_item, 8);
        assert_eq!(
            selected_hit(&state, 1280, 1024).unwrap().source,
            ItemSource::Places
        );
        // Up from the first row of Places goes to the previous group.
        assert!(move_selection(&mut state, 1280, 1024, NavDirection::Up));
        assert_eq!(
            selected_hit(&state, 1280, 1024).unwrap().source,
            ItemSource::RecentApps
        );
    }

    #[test]
    fn move_selection_wraps_single_applications_grid() {
        let mut state = sample_state();
        state.set_tab(2);
        state.apps = make_items("app", 10);
        state.selected_item = 0;
        assert!(move_selection(&mut state, 1280, 1024, NavDirection::Left));
        assert_eq!(state.selected_item, 9);
        assert!(move_selection(&mut state, 1280, 1024, NavDirection::Right));
        assert_eq!(state.selected_item, 0);
        assert!(move_selection(&mut state, 1280, 1024, NavDirection::Up));
        assert_eq!(state.selected_item, 7);
        state.selected_item = 9;
        assert!(move_selection(&mut state, 1280, 1024, NavDirection::Down));
        assert_eq!(state.selected_item, 2);
    }

    #[test]
    fn move_selection_switches_pages_without_animation_skip() {
        let mut state = sample_state();
        state.set_tab(2);
        state.apps = make_items("app", 80);
        let pages = page_count(&state, 800, 600);
        assert!(pages >= 3);
        state.selected_item = 0;
        // Left from the first item wraps to the last page, selecting its end.
        assert!(move_selection(&mut state, 800, 600, NavDirection::Left));
        assert_eq!(state.page, pages - 1);
        let total_last: usize = navigation_groups(&state, 800, 600)
            .iter()
            .map(|g| g.len())
            .sum();
        assert_eq!(state.selected_item, total_last - 1);
        assert!(state.page_transition.is_some());
        // Right from the last item wraps back to the first page.
        assert!(move_selection(&mut state, 800, 600, NavDirection::Right));
        assert_eq!(state.page, 0);
        assert_eq!(state.selected_item, 0);
        // Down from the last row of page 0 moves to page 1 (same column).
        let total_first: usize = navigation_groups(&state, 800, 600)
            .iter()
            .map(|g| g.len())
            .sum();
        state.selected_item = total_first - 1;
        assert!(move_selection(&mut state, 800, 600, NavDirection::Down));
        assert_eq!(state.page, 1);
        assert_eq!(state.selected_item, (total_first - 1) % 7);
        // Up from the first row of page 1 returns to page 0.
        let first_len = navigation_groups(&state, 800, 600)
            .first()
            .map(|g| g.len())
            .unwrap_or(0);
        state.selected_item = 0;
        assert!(first_len > 0);
        assert!(move_selection(&mut state, 800, 600, NavDirection::Up));
        assert_eq!(state.page, 0);
    }

    #[test]
    fn timeframe_tiles_are_keyboard_selectable() {
        let mut state = sample_state();
        state.set_tab(3);
        state.timeline_days = vec![r11_timeline::DayGroup {
            date: (2026, 12, 19),
            activities: (0..5)
                .map(|i| r11_timeline::Activity {
                    path: std::path::PathBuf::from(format!("/tmp/photo{i}.jpg")),
                    kind: r11_timeline::ActivityKind::Image,
                    modified_secs: 1_700_000_000 + i,
                    mime: "image/jpeg".into(),
                    width: 100,
                    height: 100,
                    size: 10,
                })
                .collect(),
        }];
        // Cloud shows at most 4 images per day; the gallery shows all 5.
        let hits = flattened_hits(&state, 1280, 1024);
        assert_eq!(hits.len(), 4);
        assert!(matches!(
            hits[0].source,
            ItemSource::Timeline {
                day_index: 0,
                activity_index: 0
            }
        ));
        let first = selected_hit(&state, 1280, 1024).unwrap();
        let hit = hit_test(&state, 1280, 1024, first.rect.x + 4, first.rect.y + 4);
        assert!(matches!(hit, HitTarget::Item(ItemHit { index: 0, .. })));
        state.selected_item = 2;
        assert!(move_selection(&mut state, 1280, 1024, NavDirection::Right));
        assert_eq!(state.selected_item, 3);
        assert!(move_selection(&mut state, 1280, 1024, NavDirection::Right));
        assert_eq!(state.selected_item, 0);
        state.toggle_timeline_view();
        let gallery = flattened_hits(&state, 1280, 1024);
        assert_eq!(gallery.len(), 5);
        assert!(gallery[0].rect.w > first.rect.w || gallery[0].rect != first.rect);
    }

    #[test]
    fn welcome_overflow_stays_on_one_screen() {
        let mut state = sample_state();
        state.recent_apps = make_items("recent", 7);
        state.places = make_items("place", 14);
        state.documents = make_items("doc", 7);
        assert_eq!(page_count(&state, 1280, 1024), 1);
        assert!(page_dot_hit_rects(&state, 1280, 1024).is_empty());
        let groups = welcome_groups(&state, 1280, 1024);
        assert_eq!(groups.len(), 3);
        // 1 + 2 + 1 rows with tabCellHeight = (844 - 3*40 - 2*32)/4 = 165
        // and a bottom-aligned container fill the viewport exactly.
        assert_eq!(groups[0].grid.cell_h, 165);
        assert_eq!(groups[0].header_y, Some(top_bar_height(1024) + 16));
        let last = groups.last().unwrap();
        let last_cell = cell_rect(&last.grid, last.grid_top, last.item_count - 1);
        assert_eq!(last_cell.y + last_cell.h, 1024 - BOTTOM_BAR_HEIGHT - 34);
    }

    #[test]
    fn grid_geometry_matches_reference_layout() {
        let mut state = sample_state();
        state.apps = make_items("app", 40);
        state.set_tab(2);
        let sizes = SizesCalculator::new(1280, 1024);
        assert_eq!(sizes.grid_columns(), 7);
        assert_eq!(sizes.cell_width(), 130);
        // Applications: groupCellHeight = gridsListView.height/5 - 1
        // = 844/5 - 1 = 167, so a page holds floor(844/167) = 5 rows (35).
        let layout = applications_layout(&state, 1280, 1024).unwrap();
        assert_eq!(page_count(&state, 1280, 1024), 2);
        assert_eq!(layout.grid.cell_h, 167);
        assert_eq!(layout.item_count, 35);
        // horizontal spacing=(1280-910)/8=46, GridView.cellWidth=175.2857,
        // Cell.width=constants.cellWidth=130.
        assert_eq!(layout.grid.left, 46);
        assert!((layout.grid.stride - 175.2857).abs() < 0.01);
        assert_eq!(layout.grid.tile_w, 130);
        let c0 = cell_rect(&layout.grid, layout.grid_top, 0);
        let c1 = cell_rect(&layout.grid, layout.grid_top, 1);
        let c7 = cell_rect(&layout.grid, layout.grid_top, 7);
        assert_eq!(c0.w, 130);
        assert_eq!((c0.x, c0.y), (46, top_bar_height(1024) + 16));
        assert_eq!(c1.x, 46 + 175);
        assert_eq!(c7.y, c0.y + 167);
        // Gaps between cells are not part of the tile hit rect.
        assert!(!c0.contains(c0.x + 131, c0.y + 10));
    }

    #[test]
    fn search_hits_use_actual_runner_ids() {
        let mut state = sample_state();
        state.set_tab(0);
        let item = r11_search::SearchItem {
            id: 0,
            runner: "services".into(),
            group: "services".into(),
            caption: "Firefox".into(),
            description: "Web browser".into(),
            image_path: "image://generalicon/search/Firefox".into(),
            icon: "firefox".into(),
            data: "/usr/share/applications/firefox.desktop".into(),
            match_id: "services_firefox.desktop".into(),
        };
        state.search = r11_search::SearchResults {
            groups: vec![r11_search::SearchGroup {
                runner: "services".into(),
                items: vec![item],
            }],
        };
        let hits = flattened_hits(&state, 1280, 1024);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].source, ItemSource::Search("services".into()));
        let rect = hits[0].rect;
        assert!(matches!(
            hit_test(&state, 1280, 1024, rect.x + 3, rect.y + 3),
            HitTarget::Item(ItemHit {
                source: ItemSource::Search(ref r),
                ..
            }) if r == "services"
        ));
        assert_eq!(
            selected_hit(&state, 1280, 1024).unwrap().source,
            ItemSource::Search("services".into())
        );
    }

    #[test]
    fn hit_test_regions_and_items() {
        let state = sample_state();
        let (_, lock, shutdown) = session_button_rects(1280, 1024);
        assert_eq!(
            hit_test(&state, 1280, 1024, lock.x + 1, lock.y + 1),
            HitTarget::Lock
        );
        assert_eq!(
            hit_test(&state, 1280, 1024, shutdown.x + 1, shutdown.y + 1),
            HitTarget::Shutdown
        );
        let tabs = bottom_tab_rects(1280, 1024);
        assert_eq!(
            hit_test(&state, 1280, 1024, tabs[1].x + 1, tabs[1].y + 1),
            HitTarget::Tab(2)
        );
        let search = search_field_rect(1280, 1024);
        assert_eq!(
            hit_test(&state, 1280, 1024, search.x + 2, search.y + 2),
            HitTarget::SearchField
        );
        // Welcome tab item hit and pin hot zone.
        let groups = welcome_groups(&state, 1280, 1024);
        assert_eq!(groups.len(), 1);
        let cell = cell_rect(&groups[0].grid, groups[0].grid_top, 0);
        assert!(matches!(
            hit_test(&state, 1280, 1024, cell.x + 2, cell.y + 2),
            HitTarget::Item(ItemHit {
                source: ItemSource::RecentApps,
                index: 0,
                ..
            })
        ));
        let pin_x = cell.x + cell.w - 6 - 12;
        let pin_y = (cell.y - 9).max(0) + 12;
        assert_eq!(
            hit_test(&state, 1280, 1024, pin_x, pin_y),
            HitTarget::RecentPin(0)
        );
        // TimeFrame hides the search field.
        let mut state = state;
        state.set_tab(3);
        assert_eq!(
            hit_test(&state, 1280, 1024, search.x + 2, search.y + 2),
            HitTarget::None
        );
    }
}
