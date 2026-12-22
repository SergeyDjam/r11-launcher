//! Base search implementation: runners `shell`, `recentdocuments`, `services`.
//!
//! This replaces the KRunner dependency with deterministic built-in runners
//! compatible with the reference launcher's three allowed runners. Extra
//! runners are intended to be supplied by plugins (not part of the core yet).

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};

use r11_catalog::{is_desktop_file, split_command_line, Catalog, DesktopEntry};
use r11_core::LauncherItem;

pub const RUNNER_SHELL: &str = "shell";
pub const RUNNER_RECENT_DOCUMENTS: &str = "recentdocuments";
pub const RUNNER_SERVICES: &str = "services";
/// Extra web-search result supplied by the `search-extra` plugin.
pub const RUNNER_PLUGIN_WEB: &str = "plugin:web";
pub const BASE_RUNNERS: [&str; 3] = [RUNNER_SHELL, RUNNER_RECENT_DOCUMENTS, RUNNER_SERVICES];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchItem {
    pub id: usize,
    pub runner: String,
    pub group: String,
    pub caption: String,
    pub description: String,
    /// Reference-like icon path (`image://generalicon/search/<caption>`).
    pub image_path: String,
    pub icon: String,
    /// Raw data used for launch / drag-and-drop.
    pub data: String,
    pub match_id: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchGroup {
    pub runner: String,
    pub items: Vec<SearchItem>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchResults {
    pub groups: Vec<SearchGroup>,
}

impl SearchResults {
    pub fn get(&self, runner: &str, index: usize) -> Option<&SearchItem> {
        self.groups
            .iter()
            .find(|g| g.runner == runner)
            .and_then(|g| g.items.get(index))
    }

    pub fn get_item_count(&self, runner: &str) -> usize {
        self.groups
            .iter()
            .find(|g| g.runner == runner)
            .map(|g| g.items.len())
            .unwrap_or(0)
    }

    pub fn get_content(&self, index: usize, runner: &str) -> Option<&SearchItem> {
        self.get(runner, index)
    }

    pub fn icon_for_caption(&self, caption: &str) -> Option<&str> {
        self.groups
            .iter()
            .flat_map(|g| g.items.iter())
            .find(|it| it.caption == caption)
            .map(|it| it.icon.as_str())
            .filter(|icon| !icon.is_empty())
    }
}

pub fn runner_display_name(runner: &str) -> &'static str {
    match runner {
        RUNNER_SHELL => "Shell",
        RUNNER_RECENT_DOCUMENTS => "Recent Documents",
        RUNNER_SERVICES => "Applications",
        RUNNER_PLUGIN_WEB => "Web Search",
        _ => "Plugin",
    }
}

/// Execute the built-in runners for `query`.
pub fn search(query: &str, catalog: &Catalog, recent_docs: &[LauncherItem]) -> SearchResults {
    let query = query.trim();
    if query.is_empty() {
        return SearchResults::default();
    }
    let needle = query.to_lowercase();
    let mut groups = Vec::new();

    // shell runner: always offers running the entered command line.
    groups.push(SearchGroup {
        runner: RUNNER_SHELL.to_string(),
        items: vec![SearchItem {
            id: 0,
            runner: RUNNER_SHELL.to_string(),
            group: RUNNER_SHELL.to_string(),
            caption: query.to_string(),
            description: "Run command".to_string(),
            image_path: "image://generalicon/appicon/utilities-terminal".to_string(),
            icon: "utilities-terminal".to_string(),
            data: query.to_string(),
            match_id: "shell_0".to_string(),
        }],
    });

    // recentdocuments runner.
    let mut recent_items = Vec::new();
    for doc in recent_docs {
        if recent_items.len() >= 20 {
            break;
        }
        if !doc.caption.to_lowercase().contains(&needle) {
            continue;
        }
        let data = if !doc.desktop_entry.is_empty() {
            doc.desktop_entry.clone()
        } else {
            doc.destination.clone()
        };
        let id = recent_items.len();
        recent_items.push(SearchItem {
            id,
            runner: RUNNER_RECENT_DOCUMENTS.to_string(),
            group: RUNNER_RECENT_DOCUMENTS.to_string(),
            caption: doc.caption.clone(),
            description: doc.description.clone(),
            image_path: format!("image://generalicon/search/{}", doc.caption),
            icon: doc.icon.clone(),
            data,
            match_id: format!("recentdocuments_{id}"),
        });
    }
    if !recent_items.is_empty() {
        groups.push(SearchGroup {
            runner: RUNNER_RECENT_DOCUMENTS.to_string(),
            items: recent_items,
        });
    }

    // services runner (applications).
    let mut service_items = Vec::new();
    for entry in &catalog.entries {
        if service_items.len() >= 20 {
            break;
        }
        let hay_name = entry.name.to_lowercase();
        let hay_desc = entry.description().to_lowercase();
        let hay_id = entry.storage_id.to_lowercase();
        if !(hay_name.contains(&needle) || hay_desc.contains(&needle) || hay_id.contains(&needle)) {
            continue;
        }
        let id = service_items.len();
        service_items.push(SearchItem {
            id,
            runner: RUNNER_SERVICES.to_string(),
            group: RUNNER_SERVICES.to_string(),
            caption: entry.name.clone(),
            description: entry.description(),
            image_path: format!("image://generalicon/search/{}", entry.name),
            icon: entry.icon.clone(),
            data: entry.path.to_string_lossy().into_owned(),
            match_id: format!("services_{}.desktop", entry.storage_id),
        });
    }
    if !service_items.is_empty() {
        groups.push(SearchGroup {
            runner: RUNNER_SERVICES.to_string(),
            items: service_items,
        });
    }

    SearchResults { groups }
}

/// Locate a desktop file by name in the standard XDG locations, mirroring
/// `KStandardDirs::locate` for `xdgdata-apps`, `apps`, `services`,
/// `servicetypes`.
pub fn find_full_path_to_desktop_file(value: &str, data_dirs: &[PathBuf]) -> Option<PathBuf> {
    for base in data_dirs {
        for sub in ["applications", "apps", "services", "servicetypes"] {
            let candidate = base.join(sub).join(value);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// `itemUrlDnd` for search results. `data_dirs` are the XDG data dirs
/// (`XDG_DATA_HOME` + `XDG_DATA_DIRS`).
pub fn item_url_dnd(value: &str, runner: &str, data_dirs: &[PathBuf]) -> String {
    if runner == RUNNER_RECENT_DOCUMENTS {
        let path = Path::new(value);
        if value.ends_with(".desktop") && is_desktop_file(path) {
            if let Some(url) = DesktopEntry::read_url_file(path) {
                if !url.is_empty() {
                    return url;
                }
            }
        }
        return value.to_string();
    }

    if value.ends_with(".desktop") {
        if value.starts_with('/') {
            return r11_core::file_url_from_path(value);
        }
        let mut candidate = value.to_string();
        let mut path = find_full_path_to_desktop_file(&candidate, data_dirs);
        // Workaround from rosa-launcher-2.1.6-kde5.patch: kde4-name.desktop
        // (and kde5-name.desktop) may physically live in kde4/name.desktop.
        if path.is_none() && (value.starts_with("kde4-") || value.starts_with("kde5-")) {
            let mut bytes = value.as_bytes().to_vec();
            if bytes.len() > 4 {
                bytes[4] = b'/';
                candidate = String::from_utf8_lossy(&bytes).into_owned();
            }
            path = find_full_path_to_desktop_file(&candidate, data_dirs);
        }
        if let Some(found) = path {
            return r11_core::file_url_from_path(&found.to_string_lossy());
        }
    }
    value.to_string()
}

/// Resolve a `krunner://` style service URL the way `serviceForUrl` does.
pub fn service_for_url<'a>(url: &str, catalog: &'a Catalog) -> Option<&'a DesktopEntry> {
    let rest = url.strip_prefix("krunner://")?;
    let (runner, mut id) = rest.split_once('/')?;
    if runner != RUNNER_SERVICES {
        return None;
    }
    id = id.strip_prefix('/').unwrap_or(id);
    id = id.strip_prefix("services_").unwrap_or(id);
    catalog.find_by_storage_id(id)
}

/// The action to perform when a search result is activated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchAction {
    LaunchDesktop(String),
    RunCommand(Vec<String>),
    OpenUrl(String),
    None,
}

pub fn action_for(item: &SearchItem, catalog: &Catalog) -> SearchAction {
    match item.runner.as_str() {
        RUNNER_SERVICES => {
            let path = Path::new(&item.data);
            if let Some(entry) = catalog.entries.iter().find(|e| e.path == path) {
                SearchAction::LaunchDesktop(entry.path.to_string_lossy().into_owned())
            } else if path.is_file() {
                SearchAction::LaunchDesktop(item.data.clone())
            } else {
                SearchAction::None
            }
        }
        RUNNER_RECENT_DOCUMENTS => {
            let path = Path::new(&item.data);
            if item.data.ends_with(".desktop") && is_desktop_file(path) {
                if let Some(url) = DesktopEntry::read_url_file(path) {
                    if !url.is_empty() {
                        return SearchAction::OpenUrl(url);
                    }
                }
            }
            if item.data.is_empty() {
                SearchAction::None
            } else {
                SearchAction::OpenUrl(item.data.clone())
            }
        }
        RUNNER_SHELL => {
            let argv = split_command_line(&item.data);
            if argv.is_empty() {
                SearchAction::None
            } else {
                SearchAction::RunCommand(argv)
            }
        }
        RUNNER_PLUGIN_WEB => {
            if item.data.is_empty() {
                SearchAction::None
            } else {
                SearchAction::OpenUrl(item.data.clone())
            }
        }
        _ => SearchAction::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn catalog_and_docs() -> (tempfile::TempDir, Catalog, Vec<LauncherItem>) {
        let dir = tempfile::tempdir().unwrap();
        let apps = dir.path().join("applications");
        fs::create_dir_all(&apps).unwrap();
        for (id, name, desc) in [
            ("firefox", "Firefox Web Browser", "Browse the web"),
            ("kate", "Kate", "Advanced text editor"),
        ] {
            fs::write(
                apps.join(format!("{id}.desktop")),
                format!("[Desktop Entry]\nType=Application\nName={name}\nComment={desc}\nIcon={id}\nExec={id}\n"),
            )
            .unwrap();
        }
        let catalog = Catalog::scan(&[dir.path().to_path_buf()]);
        let docs = vec![LauncherItem {
            id: 0,
            caption: "Quarterly report".into(),
            desktop_entry: String::new(),
            destination: "file:///home/user/quarterly.pdf".into(),
            description: "/home/user/quarterly.pdf".into(),
            icon: "application-pdf".into(),
            image_path: "image://generalicon/appicon/application-pdf".into(),
            ..LauncherItem::default()
        }];
        (dir, catalog, docs)
    }

    #[test]
    fn search_groups_and_empty_query() {
        let (_dir, catalog, docs) = catalog_and_docs();
        assert!(search("   ", &catalog, &docs).groups.is_empty());
        let res = search("fire", &catalog, &docs);
        let runners: Vec<&str> = res.groups.iter().map(|g| g.runner.as_str()).collect();
        assert_eq!(runners, vec![RUNNER_SHELL, RUNNER_SERVICES]);
        let services = res
            .groups
            .iter()
            .find(|g| g.runner == RUNNER_SERVICES)
            .unwrap();
        assert_eq!(services.items.len(), 1);
        assert_eq!(services.items[0].caption, "Firefox Web Browser");
        assert_eq!(services.items[0].match_id, "services_firefox.desktop");
        assert_eq!(res.icon_for_caption("Firefox Web Browser"), Some("firefox"));
        assert_eq!(
            search("report", &catalog, &docs).get_item_count(RUNNER_RECENT_DOCUMENTS),
            1
        );
    }

    #[test]
    fn plugin_web_runner_opens_url() {
        assert_eq!(runner_display_name(RUNNER_PLUGIN_WEB), "Web Search");
        let item = SearchItem {
            id: 0,
            runner: RUNNER_PLUGIN_WEB.into(),
            group: RUNNER_PLUGIN_WEB.into(),
            caption: "Search the web: fire".into(),
            description: "Open web search".into(),
            image_path: "image://generalicon/search/web".into(),
            icon: "applications-internet".into(),
            data: "https://duckduckgo.com/?q=fire".into(),
            match_id: "plugin_web_0".into(),
        };
        let (_dir, catalog, _docs) = catalog_and_docs();
        assert_eq!(
            action_for(&item, &catalog),
            SearchAction::OpenUrl("https://duckduckgo.com/?q=fire".into())
        );
        let mut empty = item.clone();
        empty.data.clear();
        assert_eq!(action_for(&empty, &catalog), SearchAction::None);
    }

    #[test]
    fn item_url_dnd_kde4_and_kde5_workaround() {
        let dir = tempfile::tempdir().unwrap();
        let apps = dir.path().join("applications");
        fs::create_dir_all(apps.join("kde5")).unwrap();
        fs::create_dir_all(apps.join("kde4")).unwrap();
        fs::write(
            apps.join("kde5/firefox.desktop"),
            "[Desktop Entry]\nType=Application\nName=Firefox\nExec=firefox\n",
        )
        .unwrap();
        fs::write(
            apps.join("kde4/kate.desktop"),
            "[Desktop Entry]\nType=Application\nName=Kate\nExec=kate\n",
        )
        .unwrap();
        let data_dirs = vec![dir.path().to_path_buf()];
        assert_eq!(
            item_url_dnd("kde5-firefox.desktop", RUNNER_SERVICES, &data_dirs),
            format!("file://{}", apps.join("kde5/firefox.desktop").display())
        );
        assert_eq!(
            item_url_dnd("kde4-kate.desktop", RUNNER_SERVICES, &data_dirs),
            format!("file://{}", apps.join("kde4/kate.desktop").display())
        );
        assert_eq!(
            item_url_dnd("/opt/app.desktop", RUNNER_SERVICES, &data_dirs),
            "file:///opt/app.desktop"
        );
        assert_eq!(
            item_url_dnd("https://example.org", RUNNER_SERVICES, &data_dirs),
            "https://example.org"
        );
    }

    #[test]
    fn item_url_dnd_recent_document_extracts_url() {
        let dir = tempfile::tempdir().unwrap();
        let recent = dir.path().join("recent.desktop");
        fs::write(
            &recent,
            "[Desktop Entry]\nType=Link\nName=Doc\nURL[$e]=file:///home/user/doc.pdf\n",
        )
        .unwrap();
        let value = recent.to_string_lossy().into_owned();
        assert_eq!(
            item_url_dnd(&value, RUNNER_RECENT_DOCUMENTS, &[]),
            "file:///home/user/doc.pdf"
        );
        assert_eq!(
            item_url_dnd("file:///plain.pdf", RUNNER_RECENT_DOCUMENTS, &[]),
            "file:///plain.pdf"
        );
    }

    #[test]
    fn service_url_and_actions() {
        let (_dir, catalog, docs) = catalog_and_docs();
        let entry =
            service_for_url("krunner://services/services_firefox.desktop", &catalog).unwrap();
        assert_eq!(entry.storage_id, "firefox");
        let res = search("fire", &catalog, &docs);
        let item = res.get(RUNNER_SERVICES, 0).unwrap();
        assert_eq!(
            action_for(item, &catalog),
            SearchAction::LaunchDesktop(entry.path.to_string_lossy().into_owned())
        );
        let shell = res.get(RUNNER_SHELL, 0).unwrap();
        assert_eq!(
            action_for(shell, &catalog),
            SearchAction::RunCommand(vec!["fire".into()])
        );
        let _ = is_desktop_file(Path::new("/nonexistent"));
    }
}
