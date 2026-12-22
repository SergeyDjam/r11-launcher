//! Loading of all launcher data sources and diagnostic dumps.

use std::collections::HashSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use r11_catalog::Catalog;
use r11_config::{paths, Config};
use r11_documents::RecentDocuments;
use r11_i18n::Catalog as I18nCatalog;
use r11_places::Places;
use r11_plugin::{discover_with_builtins, PluginDescriptor, PluginLoadError};
use r11_recent::RecentApps;
use r11_timeline::{build_days, default_index_dirs, index_directories, Activity, DayGroup};

pub fn config_path() -> PathBuf {
    std::env::var_os("R11_CONFIG_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(paths::config_path)
}

/// Location of the installed/reference assets directory.
pub fn assets_dir() -> PathBuf {
    let mut candidates = Vec::new();
    if let Some(dir) = std::env::var_os("R11_ASSETS_DIR") {
        candidates.push(PathBuf::from(dir));
    }
    candidates.push(PathBuf::from("/usr/share/r11-launcher/assets"));
    if let Ok(exe) = std::env::current_exe() {
        if let Some(prefix) = exe.parent().and_then(|p| p.parent()) {
            candidates.push(prefix.join("share/r11-launcher/assets"));
        }
    }
    candidates.push(PathBuf::from("assets"));
    candidates.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets"));
    // Prefer a directory that actually contains the UI assets; empty/stale
    // install directories must not shadow the bundled fallback.
    for dir in &candidates {
        if dir.join("search_bar_bg.png").is_file() {
            return dir.clone();
        }
    }
    candidates
        .first()
        .cloned()
        .unwrap_or_else(|| PathBuf::from("assets"))
}

pub struct AppData {
    pub config_path: PathBuf,
    pub config: Config,
    pub config_warning: Option<String>,
    pub data_dirs: Vec<PathBuf>,
    pub catalog: Catalog,
    pub recent: RecentApps,
    pub places: Places,
    pub documents: RecentDocuments,
    pub timeline_activities: Vec<Activity>,
    pub timeline_days: Vec<DayGroup>,
    pub plugins: Vec<PluginDescriptor>,
    pub plugin_errors: Vec<PluginLoadError>,
    pub i18n: Option<I18nCatalog>,
}

fn catalog_data_dirs() -> Vec<PathBuf> {
    let home = paths::home_dir();
    // User-specific application entries live in the XDG data home and,
    // on KDE4/R11.1, may also be stored in legacy ~/.kde*/share.
    let mut data_dirs = vec![
        paths::xdg_data_home(),
        home.join(".local/share"),
        home.join(".kde/share"),
        home.join(".kde4/share"),
    ];
    data_dirs.extend(paths::xdg_data_dirs());
    let mut deduped = Vec::new();
    for dir in data_dirs {
        if !deduped.contains(&dir) {
            deduped.push(dir);
        }
    }
    deduped
}

fn load_places(data_dirs: &[PathBuf]) -> Places {
    let home = paths::home_dir();
    let user_places = paths::xdg_data_home().join("user-places.xbel");
    let mut system_places = Vec::new();
    for dir in data_dirs {
        system_places.push(dir.join("user-places.xbel"));
        system_places.push(dir.join("kfileplaces/bookmarks.xml"));
    }
    system_places.push(home.join(".kde/share/apps/kfileplaces/bookmarks.xml"));
    system_places.push(home.join(".kde4/share/apps/kfileplaces/bookmarks.xml"));
    system_places.push(PathBuf::from(
        "/usr/share/kde4/apps/kfileplaces/bookmarks.xml",
    ));
    system_places.push(PathBuf::from(
        "/usr/share/kde4/config/kfileplaces/bookmarks.xml",
    ));
    system_places.sort();
    system_places.dedup();
    Places::load(Some(&user_places), &system_places)
}

/// Translate system Places captions with the reference context
/// (`i18nc("KFile System Bookmarks", ...)`).
fn localize_places(places: &mut Places, catalog: Option<&I18nCatalog>) {
    let Some(catalog) = catalog else {
        return;
    };
    for item in &mut places.items {
        if item.rel_path == "system" {
            if let Some(translated) = catalog.lookup(&item.caption, Some("KFile System Bookmarks"))
            {
                item.caption = translated.to_string();
            }
        }
    }
}

fn load_documents(places: &Places) -> RecentDocuments {
    let favorites: HashSet<String> = places
        .items
        .iter()
        .map(|p| p.desktop_entry.clone())
        .filter(|u| !u.is_empty())
        .collect();
    RecentDocuments::load_default(&favorites)
}

impl AppData {
    pub fn load() -> Self {
        let config_path = config_path();
        let outcome = Config::load_from(&config_path);
        let config = outcome.config;
        let data_dirs = catalog_data_dirs();
        let catalog = Catalog::scan(&data_dirs);
        let recent = RecentApps::load(&config, &catalog);
        let i18n = r11_i18n::load_default(r11_core::I18N_DOMAIN);
        let mut places = load_places(&data_dirs);
        localize_places(&mut places, i18n.as_ref());
        let documents = load_documents(&places);

        let (timeline_activities, timeline_days) = if config.timeline.enabled {
            let dirs = default_index_dirs(&config.timeline.dirs);
            let activities = index_directories(
                &dirs,
                config.timeline.max_depth,
                config.timeline.max_per_day as usize,
            );
            let days = build_days(&activities, config.timeline.max_per_day as usize);
            (activities, days)
        } else {
            (Vec::new(), Vec::new())
        };

        let (plugins, plugin_errors) = discover_with_builtins(&paths::plugin_dirs(), &config);

        Self {
            config_path,
            config,
            config_warning: outcome.warning,
            data_dirs,
            catalog,
            recent,
            places,
            documents,
            timeline_activities,
            timeline_days,
            plugins,
            plugin_errors,
            i18n,
        }
    }

    /// Re-read dynamic sources when the launcher is shown again (reference
    /// KSycoca/KDirWatch behaviour: updates are picked up while hidden).
    pub fn reload_dynamic(&mut self) {
        self.catalog = Catalog::scan(&self.data_dirs);
        self.recent = RecentApps::load(&self.config, &self.catalog);
        self.places = load_places(&self.data_dirs);
        localize_places(&mut self.places, self.i18n.as_ref());
        self.documents = load_documents(&self.places);
    }

    /// Re-scan local index directories for TimeFrame (reference starts a new
    /// Baloo search when TimeFrame is opened).
    pub fn reload_timeline(&mut self) {
        if !self.config.timeline.enabled {
            self.timeline_activities.clear();
            self.timeline_days.clear();
            return;
        }
        let dirs = default_index_dirs(&self.config.timeline.dirs);
        let activities = index_directories(
            &dirs,
            self.config.timeline.max_depth,
            self.config.timeline.max_per_day as usize,
        );
        let days = build_days(&activities, self.config.timeline.max_per_day as usize);
        self.timeline_activities = activities;
        self.timeline_days = days;
    }

    /// Translate a message using the loaded `r11-launcher` catalog.
    pub fn tr(&self, msgid: &str) -> String {
        self.i18n
            .as_ref()
            .map(|c| c.gettext(msgid).to_string())
            .unwrap_or_else(|| msgid.to_string())
    }

    pub fn dump_apps(&self) -> String {
        let mut out = String::new();
        for item in self.catalog.flat_list() {
            let _ = writeln!(
                out,
                "{}\t{}\t{}\t{}\t{}",
                item.id, item.caption, item.storage_id, item.description, item.desktop_entry
            );
        }
        out
    }

    pub fn dump_places(&self) -> String {
        let mut out = String::new();
        for item in &self.places.items {
            let _ = writeln!(
                out,
                "{}\t{}\t{}\t{}",
                item.id, item.caption, item.desktop_entry, item.description
            );
        }
        out
    }

    pub fn dump_docs(&self) -> String {
        let mut out = String::new();
        for item in &self.documents.items {
            let _ = writeln!(
                out,
                "{}\t{}\t{}\t{}",
                item.id, item.caption, item.destination, item.description
            );
        }
        out
    }

    pub fn dump_search(&self, query: &str) -> String {
        let results = r11_search::search(query, &self.catalog, &self.documents.items);
        let mut out = String::new();
        for group in &results.groups {
            let _ = writeln!(out, "[{}]", group.runner);
            for item in &group.items {
                let _ = writeln!(
                    out,
                    "{}\t{}\t{}\t{}",
                    item.id, item.caption, item.description, item.data
                );
            }
        }
        out
    }

    pub fn dump_timeline(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "days\t{}", self.timeline_days.len());
        let _ = writeln!(out, "activities\t{}", self.timeline_activities.len());
        for day in &self.timeline_days {
            let _ = writeln!(out, "{}\t{}", day.date_string(), day.activities.len());
        }
        out
    }

    pub fn dump_config(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "# {}", self.config_path.display());
        out.push_str(&toml::to_string_pretty(&self.config).unwrap_or_default());
        out
    }

    pub fn dump_plugins(&self) -> String {
        let mut out = String::new();
        for plugin in &self.plugins {
            let ungranted: Vec<String> = plugin.ungranted.iter().map(|c| c.as_spec()).collect();
            let _ = writeln!(
                out,
                "{}\t{}\t{}\t{}\tenabled={}\twasm={}\tungranted={}",
                plugin.manifest.id,
                plugin.manifest.name,
                plugin.manifest.version,
                plugin.manifest.kind.as_str(),
                plugin.enabled,
                plugin.wasm_path.is_some(),
                ungranted.join(",")
            );
        }
        for err in &self.plugin_errors {
            let _ = writeln!(out, "error\t{}\t{}", err.path.display(), err.error);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn localize_places_uses_system_bookmark_context() {
        let po = r#"
msgid "Home"
msgstr "Дом"

msgctxt "KFile System Bookmarks"
msgid "Home"
msgstr "Домашняя папка"

msgctxt "KFile System Bookmarks"
msgid "Documents"
msgstr "Документы"
"#;
        let entries = r11_i18n::parse_po(po).unwrap();
        let cat = I18nCatalog::parse(&r11_i18n::write_mo(&entries)).unwrap();
        let xbel = r#"<xbel>
  <bookmark href="file:///home/u">
    <title>Home</title>
    <info><metadata owner="x"><bookmark:isSystemItem xmlns:bookmark="http://www.freedesktop.org/standards/desktop-bookmarks">true</bookmark:isSystemItem></metadata></info>
  </bookmark>
  <bookmark href="file:///home/u/My">
    <title>Home</title>
  </bookmark>
</xbel>"#;
        let mut places = Places::from_text(xbel);
        localize_places(&mut places, Some(&cat));
        assert_eq!(places.items[0].caption, "Домашняя папка");
        assert_eq!(places.items[1].caption, "Home");
        assert_eq!(
            cat.pgettext("KFile System Bookmarks", "Documents"),
            "Документы"
        );
        assert_eq!(cat.gettext("Home"), "Дом");
    }
}
