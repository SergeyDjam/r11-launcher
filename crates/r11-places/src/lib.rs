//! File system places (bookmarks) from XBEL files.
//!
//! The reference uses `KFilePlacesModel`; here the same user/system XBEL
//! files are parsed directly without KDE libraries.

#![forbid(unsafe_code)]

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use quick_xml::events::Event;
use quick_xml::Reader;
use r11_core::LauncherItem;

/// Maximum number of places shown on the Welcome tab.
pub const MAX_PLACES: usize = 14;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bookmark {
    pub href: String,
    pub title: String,
    pub icon: String,
    pub hidden: bool,
    pub is_system: bool,
}

/// Parse an XBEL document. Malformed XML yields whatever was parsed before
/// the error; invalid entries are skipped.
pub fn parse_xbel(text: &str) -> Vec<Bookmark> {
    let mut reader = Reader::from_str(text);
    let mut bookmarks = Vec::new();
    let mut current: Option<Bookmark> = None;
    let mut in_title = false;
    let mut in_hidden = false;
    let mut in_system = false;
    let mut text_buf = String::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let local = e.local_name();
                let local = String::from_utf8_lossy(local.as_ref()).to_ascii_lowercase();
                match local.as_str() {
                    "bookmark" => {
                        let mut bm = Bookmark::default();
                        for attr in e.attributes().flatten() {
                            let key =
                                String::from_utf8_lossy(attr.key.as_ref()).to_ascii_lowercase();
                            if key == "href" {
                                bm.href = attr
                                    .unescape_value()
                                    .map(|v| v.into_owned())
                                    .unwrap_or_default();
                            }
                        }
                        current = Some(bm);
                    }
                    "title" if current.is_some() => {
                        in_title = true;
                        text_buf.clear();
                    }
                    "ishidden" if current.is_some() => {
                        in_hidden = true;
                        text_buf.clear();
                    }
                    "issystemitem" if current.is_some() => {
                        in_system = true;
                        text_buf.clear();
                    }
                    "icon" if current.is_some() => {
                        if let Some(bm) = current.as_mut() {
                            for attr in e.attributes().flatten() {
                                let key =
                                    String::from_utf8_lossy(attr.key.as_ref()).to_ascii_lowercase();
                                if key == "name" {
                                    bm.icon = attr
                                        .unescape_value()
                                        .map(|v| v.into_owned())
                                        .unwrap_or_default();
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Empty(e)) => {
                let local = e.local_name();
                let local = String::from_utf8_lossy(local.as_ref()).to_ascii_lowercase();
                if (local == "icon" || local == "bookmark:icon") && current.is_some() {
                    if let Some(bm) = current.as_mut() {
                        for attr in e.attributes().flatten() {
                            let key =
                                String::from_utf8_lossy(attr.key.as_ref()).to_ascii_lowercase();
                            if key == "name" {
                                bm.icon = attr
                                    .unescape_value()
                                    .map(|v| v.into_owned())
                                    .unwrap_or_default();
                            }
                        }
                    }
                }
            }
            Ok(Event::Text(e)) => {
                if in_title || in_hidden || in_system {
                    if let Ok(t) = e.unescape() {
                        text_buf.push_str(&t);
                    }
                }
            }
            Ok(Event::End(e)) => {
                let local = e.local_name();
                let local = String::from_utf8_lossy(local.as_ref()).to_ascii_lowercase();
                if local == "title" && in_title {
                    if let Some(bm) = current.as_mut() {
                        bm.title = text_buf.trim().to_string();
                    }
                    in_title = false;
                } else if local == "ishidden" && in_hidden {
                    if let Some(bm) = current.as_mut() {
                        bm.hidden = text_buf.trim().eq_ignore_ascii_case("true");
                    }
                    in_hidden = false;
                } else if local == "issystemitem" && in_system {
                    if let Some(bm) = current.as_mut() {
                        bm.is_system = text_buf.trim().eq_ignore_ascii_case("true");
                    }
                    in_system = false;
                } else if local == "bookmark" {
                    if let Some(bm) = current.take() {
                        if !bm.href.is_empty() {
                            bookmarks.push(bm);
                        }
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
    }
    bookmarks
}

/// Extract a local path from a `file://` URL, percent-decoding it.
pub fn url_to_local_path(url: &str) -> Option<String> {
    let rest = url.strip_prefix("file://")?;
    let path = if let Some(after_host) = rest.strip_prefix("localhost/") {
        format!("/{after_host}")
    } else if rest.starts_with('/') {
        rest.to_string()
    } else if let Some((_host, path)) = rest.split_once('/') {
        format!("/{path}")
    } else {
        rest.to_string()
    };
    Some(percent_decode(&path))
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push(h * 16 + l);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Places model built from user XBEL first and system files afterwards.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Places {
    pub items: Vec<LauncherItem>,
}

impl Places {
    pub fn load(user_file: Option<&Path>, system_files: &[PathBuf]) -> Self {
        let mut files: Vec<PathBuf> = Vec::new();
        if let Some(user) = user_file {
            if user.is_file() {
                files.push(user.to_path_buf());
            }
        }
        for sys in system_files {
            if sys.is_file() {
                files.push(sys.clone());
            }
        }
        let mut seen: HashSet<String> = HashSet::new();
        let mut items = Vec::new();
        for file in files {
            let Ok(text) = fs::read_to_string(&file) else {
                continue;
            };
            for bm in parse_xbel(&text) {
                if items.len() >= MAX_PLACES {
                    break;
                }
                if bm.hidden || bm.href.is_empty() || !seen.insert(bm.href.clone()) {
                    continue;
                }
                let caption = if bm.title.is_empty() {
                    url_to_local_path(&bm.href).unwrap_or_else(|| bm.href.clone())
                } else {
                    bm.title.clone()
                };
                let icon = if bm.icon.is_empty() {
                    "folder".to_string()
                } else {
                    bm.icon.clone()
                };
                let description = url_to_local_path(&bm.href).unwrap_or_else(|| bm.href.clone());
                let id = items.len();
                items.push(LauncherItem {
                    id,
                    image_path: format!("image://generalicon/appicon/{icon}"),
                    caption,
                    desktop_entry: bm.href.clone(),
                    group: String::new(),
                    description,
                    icon,
                    rel_path: if bm.is_system {
                        "system".into()
                    } else {
                        String::new()
                    },
                    ..LauncherItem::default()
                });
            }
        }
        Self { items }
    }

    pub fn from_text(text: &str) -> Self {
        // Mostly useful for tests: parse a single XBEL document.
        let dir = std::env::temp_dir();
        let _ = dir;
        let mut seen = HashSet::new();
        let mut items = Vec::new();
        for bm in parse_xbel(text) {
            if items.len() >= MAX_PLACES
                || bm.hidden
                || bm.href.is_empty()
                || !seen.insert(bm.href.clone())
            {
                continue;
            }
            let caption = if bm.title.is_empty() {
                url_to_local_path(&bm.href).unwrap_or_else(|| bm.href.clone())
            } else {
                bm.title.clone()
            };
            let icon = if bm.icon.is_empty() {
                "folder".into()
            } else {
                bm.icon.clone()
            };
            let description = url_to_local_path(&bm.href).unwrap_or_else(|| bm.href.clone());
            let id = items.len();
            items.push(LauncherItem {
                id,
                image_path: format!("image://generalicon/appicon/{icon}"),
                caption,
                desktop_entry: bm.href,
                description,
                icon,
                rel_path: if bm.is_system {
                    "system".into()
                } else {
                    String::new()
                },
                ..LauncherItem::default()
            });
        }
        Self { items }
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn item_url_dnd(&self, id: i32) -> String {
        if id < 0 {
            return String::new();
        }
        self.items
            .get(id as usize)
            .map(|it| it.desktop_entry.clone())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const XBEL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<xbel version="1.0">
  <bookmark href="file:///home/user/Documents">
    <title>Documents</title>
    <info>
      <metadata owner="http://freedesktop.org">
        <bookmark:icon xmlns:bookmark="http://www.freedesktop.org/standards/desktop-bookmarks" name="folder-documents"/>
      </metadata>
    </info>
  </bookmark>
  <bookmark href="file:///home/user/Secret">
    <title>Secret</title>
    <info><metadata owner="http://www.freedesktop.org"><bookmark:isHidden xmlns:bookmark="http://www.freedesktop.org/standards/desktop-bookmarks">true</bookmark:isHidden></metadata></info>
  </bookmark>
  <bookmark href="file:///home/user/My%20Music">
    <title>My Music</title>
    <info><metadata owner="http://www.freedesktop.org"><bookmark:isSystemItem xmlns:bookmark="http://www.freedesktop.org/standards/desktop-bookmarks">true</bookmark:isSystemItem></metadata></info>
  </bookmark>
</xbel>
"#;

    #[test]
    fn parse_xbel_filters_hidden_and_extracts_fields() {
        let places = Places::from_text(XBEL);
        assert_eq!(places.len(), 2);
        assert_eq!(places.items[0].caption, "Documents");
        assert_eq!(places.items[0].icon, "folder-documents");
        assert_eq!(places.items[0].description, "/home/user/Documents");
        assert_eq!(places.items[0].desktop_entry, "file:///home/user/Documents");
        assert_eq!(places.items[1].caption, "My Music");
        assert_eq!(places.items[1].description, "/home/user/My Music");
        assert_eq!(places.items[1].rel_path, "system");
        assert_eq!(places.item_url_dnd(1), "file:///home/user/My%20Music");
        assert_eq!(places.item_url_dnd(-1), "");
    }

    #[test]
    fn loads_user_then_system_and_deduplicates() {
        let dir = tempfile::tempdir().unwrap();
        let user = dir.path().join("user-places.xbel");
        let sys = dir.path().join("system-places.xbel");
        fs::write(
            &user,
            "<xbel><bookmark href=\"file:///a\"><title>User A</title></bookmark></xbel>",
        )
        .unwrap();
        fs::write(
            &sys,
            "<xbel><bookmark href=\"file:///a\"><title>System A</title></bookmark><bookmark href=\"file:///b\"><title>System B</title></bookmark></xbel>",
        )
        .unwrap();
        let places = Places::load(Some(&user), &[sys]);
        assert_eq!(places.len(), 2);
        assert_eq!(places.items[0].caption, "User A");
        assert_eq!(places.items[1].caption, "System B");
    }

    #[test]
    fn max_fourteen_places() {
        let mut xbel = String::from("<xbel>");
        for i in 0..20 {
            xbel.push_str(&format!(
                "<bookmark href=\"file:///p{i}\"><title>P{i}</title></bookmark>"
            ));
        }
        xbel.push_str("</xbel>");
        assert_eq!(Places::from_text(&xbel).len(), MAX_PLACES);
    }
}
