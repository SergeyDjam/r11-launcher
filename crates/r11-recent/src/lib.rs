//! Recent applications, ported from the reference `DataSource_RecentApps`.

#![forbid(unsafe_code)]

use std::path::Path;

use r11_catalog::Catalog;
use r11_config::Config;
use r11_core::LauncherItem;

/// Maximum number of recent applications kept in the list.
pub const MAX_RECENT_APPS: usize = 7;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecentApps {
    items: Vec<LauncherItem>,
}

impl RecentApps {
    pub fn new() -> Self {
        Self::default()
    }

    /// Load the list from configuration, mirroring the reference constructor:
    /// `recent_apps` is iterated in file order and each entry is prepended,
    /// so the display order is the reverse of the stored order.
    pub fn load(config: &Config, catalog: &Catalog) -> Self {
        let mut list = Self::new();
        for sid in &config.recent_apps {
            let pinned = config.pinned_recent_apps.iter().any(|p| p == sid);
            list.add_recent_app(sid, pinned, true, catalog);
        }
        list
    }

    pub fn items(&self) -> &[LauncherItem] {
        &self.items
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<&LauncherItem> {
        self.items.get(index)
    }

    /// Add or touch an application. Returns `true` if the list changed.
    pub fn add_recent_app(
        &mut self,
        storage_id: &str,
        is_pinned: bool,
        is_simply_load: bool,
        catalog: &Catalog,
    ) -> bool {
        let normalized = storage_id.strip_suffix(".desktop").unwrap_or(storage_id);
        let found = catalog.find_entry_flexible(normalized);
        let canonical = found
            .map(|entry| entry.storage_id.clone())
            .unwrap_or_else(|| normalized.to_string());
        if let Some(i) = self
            .items
            .iter()
            .position(|it| it.storage_id == normalized || it.storage_id == canonical)
        {
            if is_simply_load {
                let item = self.items.remove(i);
                self.items.insert(0, item);
            } else {
                self.move_icon_skipping_pinned(i);
            }
            self.refresh_ids();
            return true;
        }

        let Some(entry) = found else {
            return false;
        };

        let mut item = entry.to_launcher_item(0);
        item.pinned = Some(is_pinned);
        if item.caption.is_empty() {
            return false;
        }
        if is_simply_load {
            self.items.insert(0, item);
        } else {
            self.items.push(item);
            let last = self.items.len() - 1;
            self.move_icon_skipping_pinned(last);
        }
        if self.items.len() > MAX_RECENT_APPS {
            self.items.truncate(MAX_RECENT_APPS);
        }
        self.refresh_ids();
        true
    }

    /// Move an unpinned item at `id` to the front of the unpinned items.
    pub fn move_icon_skipping_pinned(&mut self, id: usize) {
        if id >= self.items.len() || self.items[id].pinned.unwrap_or(false) {
            return;
        }
        for i in 0..id {
            if !self.items[i].pinned.unwrap_or(false) {
                // The reference swaps with every preceding unpinned item,
                // which moves the selected item to the front-most unpinned
                // position while keeping the relative order of the rest.
                self.items.swap(id, i);
            }
        }
    }

    /// Mimic clicking an item: return its desktop entry after moving it to
    /// the beginning of the unpinned section.
    pub fn item_clicked(&mut self, index: usize) -> Option<String> {
        let entry = self.items.get(index)?.desktop_entry.clone();
        self.move_icon_skipping_pinned(index);
        self.refresh_ids();
        Some(entry)
    }

    /// Toggle pinned state; returns the new state.
    pub fn item_pinned_toggle(&mut self, index: usize) -> Option<bool> {
        let item = self.items.get_mut(index)?;
        let new = !item.pinned.unwrap_or(false);
        item.pinned = Some(new);
        Some(new)
    }

    /// Move an item to the given index, keeping indices dense.
    pub fn item_dragged(&mut self, from: usize, to: usize) -> bool {
        if from >= self.items.len() || to >= self.items.len() || from == to {
            return false;
        }
        let item = self.items.remove(from);
        let dest = to.min(self.items.len());
        self.items.insert(dest, item);
        self.refresh_ids();
        true
    }

    /// Remove entries whose desktop file no longer exists.
    pub fn check_apps(&mut self) -> bool {
        let before = self.items.len();
        self.items
            .retain(|it| !it.desktop_entry.is_empty() && Path::new(&it.desktop_entry).exists());
        let changed = before != self.items.len();
        if changed {
            self.refresh_ids();
        }
        changed
    }

    pub fn item_url_dnd(&self, id: i32) -> String {
        if id < 0 {
            return String::new();
        }
        self.items
            .get(id as usize)
            .filter(|it| !it.desktop_entry.is_empty())
            .map(|it| r11_core::file_url_from_path(&it.desktop_entry))
            .unwrap_or_default()
    }

    /// Write the list into the configuration fields using the reference
    /// serialization order (`Recent applications` is stored reversed because
    /// the loader prepends each entry).
    pub fn write_to_config(&self, config: &mut Config) {
        config.recent_apps = self
            .items
            .iter()
            .rev()
            .map(|it| it.storage_id.clone())
            .collect();
        config.pinned_recent_apps = self
            .items
            .iter()
            .filter(|it| it.pinned.unwrap_or(false))
            .map(|it| it.storage_id.clone())
            .collect();
    }

    /// Update config and persist it atomically.
    pub fn save(&self, config: &mut Config, path: &Path) -> std::io::Result<()> {
        self.write_to_config(config);
        config.save_to(path)
    }

    fn refresh_ids(&mut self) {
        for (i, item) in self.items.iter_mut().enumerate() {
            item.id = i;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn fixture() -> (tempfile::TempDir, Catalog) {
        let dir = tempfile::tempdir().unwrap();
        let apps = dir.path().join("applications");
        fs::create_dir_all(&apps).unwrap();
        for name in ["a", "b", "c", "d", "e", "f", "g", "h", "i"] {
            fs::write(
                apps.join(format!("{name}.desktop")),
                format!(
                    "[Desktop Entry]\nType=Application\nName={}\nExec={name}\nIcon={name}\n",
                    name.to_uppercase()
                ),
            )
            .unwrap();
        }
        let catalog = Catalog::scan(&[dir.path().to_path_buf()]);
        (dir, catalog)
    }

    fn names(list: &RecentApps) -> Vec<&str> {
        list.items().iter().map(|i| i.caption.as_str()).collect()
    }

    #[test]
    fn limit_is_seven_and_missing_are_skipped() {
        let (_dir, catalog) = fixture();
        let mut list = RecentApps::new();
        for sid in ["a", "b", "c", "d", "e", "f", "g", "h", "i", "missing"] {
            list.add_recent_app(sid, false, false, &catalog);
        }
        assert_eq!(list.len(), 7);
        // Latest added is moved to the front of the unpinned list.
        assert_eq!(names(&list), vec!["I", "H", "G", "F", "E", "D", "C"]);
    }

    #[test]
    fn pinned_items_stay_first_and_click_moves_within_unpinned() {
        let (_dir, catalog) = fixture();
        let mut list = RecentApps::new();
        list.add_recent_app("a", false, true, &catalog);
        list.add_recent_app("b", true, true, &catalog);
        list.add_recent_app("c", false, true, &catalog);
        // simply_load prepends: C, B(pinned), A -> we keep exact legacy order
        assert_eq!(names(&list), vec!["C", "B", "A"]);
        // Click A (unpinned): swaps with preceding unpinned C, skips pinned B.
        let expected_entry = list.items()[2].desktop_entry.clone();
        assert_eq!(
            list.item_clicked(2).as_deref(),
            Some(expected_entry.as_str())
        );
        assert_eq!(names(&list), vec!["A", "B", "C"]);
        assert_eq!(list.item_pinned_toggle(0), Some(true));
        assert_eq!(names(&list), vec!["A", "B", "C"]);
        assert_eq!(
            list.item_url_dnd(0),
            format!("file://{}", list.items()[0].desktop_entry)
        );
    }

    #[test]
    fn save_and_load_roundtrip_with_reference_serialization() {
        let (_dir, catalog) = fixture();
        let mut list = RecentApps::new();
        list.add_recent_app("a", false, false, &catalog);
        list.add_recent_app("b", true, false, &catalog);
        list.add_recent_app("c", false, false, &catalog);
        // append + move: c ends at front of unpinned, pinned b stays
        assert_eq!(names(&list), vec!["C", "B", "A"]);
        let mut cfg = Config::default();
        list.write_to_config(&mut cfg);
        // stored list is reversed for legacy prepend-on-load semantics
        assert_eq!(cfg.recent_apps, vec!["a", "b", "c"]);
        assert_eq!(cfg.pinned_recent_apps, vec!["b"]);

        let mut path_cfg = cfg.clone();
        let path = tempfile::tempdir().unwrap();
        list.save(&mut path_cfg, &path.path().join("config.toml"))
            .unwrap();
        let loaded_cfg = Config::load_from(&path.path().join("config.toml")).config;
        let restored = RecentApps::load(&loaded_cfg, &catalog);
        assert_eq!(names(&restored), vec!["C", "B", "A"]);
        assert_eq!(restored.items()[1].pinned, Some(true));
    }

    #[test]
    fn drag_and_check_apps() {
        let (dir, catalog) = fixture();
        let mut list = RecentApps::new();
        list.add_recent_app("a", false, true, &catalog);
        list.add_recent_app("b", false, true, &catalog);
        list.add_recent_app("c", false, true, &catalog);
        assert_eq!(names(&list), vec!["C", "B", "A"]);
        assert!(list.item_dragged(0, 2));
        assert_eq!(names(&list), vec!["B", "A", "C"]);
        assert!(!list.item_dragged(0, 0));
        fs::remove_file(dir.path().join("applications/c.desktop")).unwrap();
        assert!(list.check_apps());
        assert_eq!(names(&list), vec!["B", "A"]);
        assert_eq!(list.items()[0].id, 0);
        assert_eq!(list.items()[1].id, 1);
    }
}
