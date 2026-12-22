//! Recent documents, ported from `DataSource_Documents` / KRecentDocument.
//!
//! Two sources are understood: KDE-style recent `.desktop` link files
//! (`RecentDocuments/*.desktop`) and the freedesktop `recently-used.xbel`.

#![forbid(unsafe_code)]

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use r11_catalog::{is_desktop_file, DesktopEntry};
use r11_config::paths;
use r11_core::LauncherItem;
use r11_places::{parse_xbel, url_to_local_path};

pub const MAX_RECENT_DOCUMENTS: usize = 7;
const EMPTY_XBEL: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<xbel version=\"1.0\"/>\n";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecentDocuments {
    pub items: Vec<LauncherItem>,
}

impl RecentDocuments {
    /// Load recent documents from explicit desktop directories and XBEL
    /// files. `favorite_urls` is the set of place URLs to filter out.
    pub fn load_from_paths(
        desktop_dirs: &[PathBuf],
        xbel_files: &[PathBuf],
        favorite_urls: &HashSet<String>,
    ) -> Self {
        let mut candidates: Vec<(SystemTime, PathBuf)> = Vec::new();
        for dir in desktop_dirs {
            let Ok(rd) = fs::read_dir(dir) else {
                continue;
            };
            for entry in rd.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                    continue;
                }
                let mtime = entry
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(SystemTime::UNIX_EPOCH);
                candidates.push((mtime, path));
            }
        }
        candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

        let mut seen: HashSet<String> = HashSet::new();
        let mut items = Vec::new();

        for (_, path) in candidates {
            if items.len() >= MAX_RECENT_DOCUMENTS {
                break;
            }
            if !is_desktop_file(&path) {
                continue;
            }
            let Ok(entry) = DesktopEntry::from_file(&path, "") else {
                continue;
            };
            if entry.no_display || entry.hidden {
                continue;
            }
            let url = entry.url.clone();
            if url.is_empty() || favorite_urls.contains(&url) {
                continue;
            }
            if local_path_if_dir(&url) {
                continue;
            }
            if entry.name.is_empty() || !seen.insert(url.clone()) {
                continue;
            }
            let description = describe_url(&url);
            let icon = if entry.icon.is_empty() {
                "application-octet-stream".to_string()
            } else {
                entry.icon.clone()
            };
            let id = items.len();
            items.push(LauncherItem {
                id,
                image_path: format!("image://generalicon/appicon/{icon}"),
                caption: entry.name.clone(),
                desktop_entry: path.to_string_lossy().into_owned(),
                description,
                destination: url,
                icon,
                ..LauncherItem::default()
            });
        }

        // XBEL fallback / supplement (freedesktop recent documents).
        for file in xbel_files {
            if items.len() >= MAX_RECENT_DOCUMENTS {
                break;
            }
            let Ok(text) = fs::read_to_string(file) else {
                continue;
            };
            for bm in parse_xbel(&text) {
                if items.len() >= MAX_RECENT_DOCUMENTS {
                    break;
                }
                let url = bm.href;
                if url.is_empty() || favorite_urls.contains(&url) || seen.contains(&url) {
                    continue;
                }
                let exists_ok = match url_to_local_path(&url) {
                    Some(local) => {
                        let p = Path::new(&local);
                        p.exists() && !p.is_dir()
                    }
                    None => true,
                };
                if !exists_ok {
                    continue;
                }
                let caption = if !bm.title.is_empty() {
                    bm.title.clone()
                } else {
                    url_to_local_path(&url)
                        .and_then(|p| {
                            Path::new(&p)
                                .file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                        })
                        .unwrap_or_default()
                };
                if caption.is_empty() {
                    continue;
                }
                seen.insert(url.clone());
                let icon = if bm.icon.is_empty() {
                    "application-octet-stream".to_string()
                } else {
                    bm.icon.clone()
                };
                let id = items.len();
                items.push(LauncherItem {
                    id,
                    image_path: format!("image://generalicon/appicon/{icon}"),
                    caption,
                    desktop_entry: String::new(),
                    description: describe_url(&url),
                    destination: url,
                    icon,
                    ..LauncherItem::default()
                });
            }
        }

        Self { items }
    }

    /// Default paths for KDE/XDG recent documents.
    pub fn load_default(favorite_urls: &HashSet<String>) -> Self {
        Self::load_from_paths(
            &recent_desktop_dirs(),
            &[paths::xdg_data_home().join("recently-used.xbel")],
            favorite_urls,
        )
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

    /// Clear recent document entries. Returns number of removed desktop files.
    pub fn clear(desktop_dirs: &[PathBuf], xbel_files: &[PathBuf]) -> io::Result<usize> {
        let mut removed = 0;
        for dir in desktop_dirs {
            let Ok(rd) = fs::read_dir(dir) else {
                continue;
            };
            for entry in rd.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) == Some("desktop")
                    && fs::remove_file(&path).is_ok()
                {
                    removed += 1;
                }
            }
        }
        for file in xbel_files {
            if file.is_file() {
                fs::write(file, EMPTY_XBEL)?;
            }
        }
        Ok(removed)
    }

    /// Clear the default KDE/XDG recent document locations.
    pub fn clear_default() -> io::Result<usize> {
        let xbel = paths::xdg_data_home().join("recently-used.xbel");
        Self::clear(&recent_desktop_dirs(), &[xbel])
    }

    /// URL returned for dragging a recent document.
    pub fn item_url_dnd(&self, id: i32) -> String {
        if id < 0 {
            return String::new();
        }
        let Some(item) = self.items.get(id as usize) else {
            return String::new();
        };
        if !item.desktop_entry.is_empty() {
            if let Some(url) = DesktopEntry::read_url_file(Path::new(&item.desktop_entry)) {
                if !url.is_empty() {
                    return url;
                }
            }
        }
        item.destination.clone()
    }
}

pub fn recent_desktop_dirs() -> Vec<PathBuf> {
    let home = paths::home_dir();
    let mut dirs = vec![
        paths::xdg_data_home().join("RecentDocuments"),
        home.join(".kde/share/apps/RecentDocuments"),
        home.join(".kde4/share/apps/RecentDocuments"),
    ];
    dirs.dedup();
    dirs
}

fn local_path_if_dir(url: &str) -> bool {
    match url_to_local_path(url) {
        Some(local) => Path::new(&local).is_dir(),
        None => false,
    }
}

fn describe_url(url: &str) -> String {
    if let Some(local) = url_to_local_path(url) {
        if !local.is_empty() {
            return local;
        }
    }
    percent_decode(url)
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let h = (bytes[i + 1] as char).to_digit(16);
            let l = (bytes[i + 2] as char).to_digit(16);
            if let (Some(h), Some(l)) = (h, l) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::time::Duration;

    fn write_recent(dir: &Path, name: &str, body: &str, secs: u64) {
        fs::create_dir_all(dir).unwrap();
        let path = dir.join(name);
        fs::write(&path, body).unwrap();
        let f = File::options().write(true).open(&path).unwrap();
        let t = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000 + secs);
        f.set_times(fs::FileTimes::new().set_modified(t)).unwrap();
    }

    fn recent_desktop(caption: &str, url: &str, extra: &str) -> String {
        format!(
            "[Desktop Entry]\nType=Link\nName={caption}\nIcon=text-plain\nURL[$e]={url}\n{extra}"
        )
    }

    #[test]
    fn filters_and_orders_recent_documents() {
        let dir = tempfile::tempdir().unwrap();
        let recent = dir.path().join("RecentDocuments");
        let doc_dir = dir.path().join("folder");
        fs::create_dir_all(&doc_dir).unwrap();
        let existing = dir.path().join("report.pdf");
        fs::write(&existing, b"pdf").unwrap();
        let url_existing = format!("file://{}", existing.display());
        let url_dir = format!("file://{}", doc_dir.display());
        write_recent(
            &recent,
            "1.desktop",
            &recent_desktop("Report", &url_existing, ""),
            5,
        );
        write_recent(
            &recent,
            "2.desktop",
            &recent_desktop("Hidden", &url_existing, "NoDisplay=true\n"),
            10,
        );
        write_recent(
            &recent,
            "3.desktop",
            &recent_desktop("Folder", &url_dir, ""),
            8,
        );
        write_recent(
            &recent,
            "4.desktop",
            &recent_desktop("Missing", "file:///does/not/exist", ""),
            9,
        );
        write_recent(
            &recent,
            "5.desktop",
            &recent_desktop("Favorite", "file:///fav", ""),
            7,
        );
        write_recent(
            &recent,
            "6.desktop",
            &recent_desktop("Dup", &url_existing, ""),
            1,
        );
        write_recent(
            &recent,
            "7.desktop",
            &recent_desktop("", "file:///empty-name", ""),
            20,
        );
        let mut favorites = HashSet::new();
        favorites.insert("file:///fav".to_string());
        let docs = RecentDocuments::load_from_paths(&[recent], &[], &favorites);
        // The reference only filters directories and places; a missing target
        // file is still kept (as with KRecentDocument).
        assert_eq!(docs.len(), 2);
        assert_eq!(docs.items[0].caption, "Missing");
        assert_eq!(docs.items[1].caption, "Report");
        assert_eq!(docs.items[1].destination, url_existing);
        assert_eq!(
            docs.items[1].description,
            existing.to_string_lossy().into_owned()
        );
        assert_eq!(
            docs.item_url_dnd(1),
            format!("file://{}", existing.display())
        );
    }

    #[test]
    fn max_seven_and_xbel_fallback() {
        let dir = tempfile::tempdir().unwrap();
        let recent = dir.path().join("RecentDocuments");
        let mut doc_urls = Vec::new();
        for i in 0..9 {
            let f = dir.path().join(format!("file{i}.txt"));
            fs::write(&f, b"x").unwrap();
            let url = format!("file://{}", f.display());
            doc_urls.push(url.clone());
            write_recent(
                &recent,
                &format!("{i}.desktop"),
                &recent_desktop(&format!("Doc {i}"), &url, ""),
                i as u64,
            );
        }
        let docs =
            RecentDocuments::load_from_paths(std::slice::from_ref(&recent), &[], &HashSet::new());
        assert_eq!(docs.len(), 7);
        assert_eq!(docs.items[0].caption, "Doc 8");
        assert_eq!(docs.items[6].caption, "Doc 2");

        // XBEL only fallback.
        let xbel = dir.path().join("recently-used.xbel");
        let f = dir.path().join("xbel.txt");
        fs::write(&f, b"x").unwrap();
        let url = format!("file://{}", f.display());
        fs::write(
            &xbel,
            format!("<xbel><bookmark href=\"{url}\"><title>XBEL Doc</title></bookmark></xbel>"),
        )
        .unwrap();
        let docs =
            RecentDocuments::load_from_paths(&[], std::slice::from_ref(&xbel), &HashSet::new());
        assert_eq!(docs.len(), 1);
        assert_eq!(docs.items[0].caption, "XBEL Doc");
        assert_eq!(docs.item_url_dnd(0), url);

        // clear removes desktop files and empties XBEL.
        let removed =
            RecentDocuments::clear(std::slice::from_ref(&recent), std::slice::from_ref(&xbel))
                .unwrap();
        assert_eq!(removed, 9);
        assert_eq!(fs::read_to_string(&xbel).unwrap(), EMPTY_XBEL);
    }
}
