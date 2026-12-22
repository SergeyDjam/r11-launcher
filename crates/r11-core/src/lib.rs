//! Core types shared by the r11-launcher workspace.
//!
//! All crates in the product are `#![forbid(unsafe_code)]` and contain no FFI.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

/// Product name used in CLI output, D-Bus names and paths.
pub const APP_NAME: &str = "r11-launcher";
/// Product version (single source of truth is the workspace version).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// D-Bus well-known name.
pub const DBUS_NAME: &str = "org.r11.Launcher";
/// D-Bus object path.
pub const DBUS_PATH: &str = "/org/r11/Launcher";
/// Translation domain.
pub const I18N_DOMAIN: &str = "r11-launcher";

/// A generic launcher item displayed in the UI.
///
/// The same shape is used for applications, recent applications, places and
/// recent documents; fields not relevant for a given source remain empty.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LauncherItem {
    pub id: usize,
    /// Reference-like path understood by the icon loader (for example
    /// `image://generalicon/appicon/firefox`).
    pub image_path: String,
    pub caption: String,
    /// Absolute path to a `.desktop` file (for applications/documents).
    pub desktop_entry: String,
    /// `storageId` without the `.desktop` suffix (applications).
    pub storage_id: String,
    /// Menu group / search runner group.
    pub group: String,
    pub description: String,
    pub pinned: Option<bool>,
    /// Destination URL (documents).
    pub destination: String,
    /// Raw icon name (applications/documents).
    pub icon: String,
    /// Relative menu path (applications).
    pub rel_path: String,
    /// Child applications when this item represents a stack/folder.
    pub stack: Vec<LauncherItem>,
}

impl LauncherItem {
    /// Create an application item with the same derived fields as the
    /// reference `GetFlatList` implementation.
    #[allow(clippy::too_many_arguments)]
    pub fn app(
        id: usize,
        caption: impl Into<String>,
        icon: impl Into<String>,
        desktop_entry: impl Into<String>,
        storage_id: impl Into<String>,
        group: impl Into<String>,
        description: impl Into<String>,
        rel_path: impl Into<String>,
    ) -> Self {
        let icon = icon.into();
        Self {
            id,
            image_path: format!("image://generalicon/appicon/{icon}"),
            caption: caption.into(),
            desktop_entry: desktop_entry.into(),
            storage_id: storage_id.into(),
            group: group.into(),
            description: description.into(),
            pinned: None,
            destination: String::new(),
            icon,
            rel_path: rel_path.into(),
            stack: Vec::new(),
        }
    }

    /// URL used when dragging this item to an external application.
    pub fn file_url(&self) -> Option<String> {
        if self.desktop_entry.is_empty() {
            None
        } else if self.desktop_entry.contains("://") {
            Some(self.desktop_entry.clone())
        } else {
            Some(file_url_from_path(&self.desktop_entry))
        }
    }
}

/// Build a `file://` URL from a local filesystem path, percent-encoding
/// bytes outside the RFC 3986 unreserved set and `/` (matching `KUrl`).
pub fn file_url_from_path(path: &str) -> String {
    if path.starts_with("file://") {
        return path.to_string();
    }
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(path.len() + 7);
    out.push_str("file://");
    for &b in path.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~' | b'/') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0f) as usize] as char);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_semver_prefixed() {
        let parts: Vec<&str> = VERSION.split('.').collect();
        assert_eq!(parts.len(), 3);
        assert!(parts.iter().all(|p| p.chars().all(|c| c.is_ascii_digit())));
    }

    #[test]
    fn file_urls_percent_encode_spaces_and_unicode() {
        assert_eq!(
            file_url_from_path("/usr/share/applications/firefox.desktop"),
            "file:///usr/share/applications/firefox.desktop"
        );
        assert_eq!(
            file_url_from_path("/home/user/My Documents/Отчёт 100%.pdf"),
            "file:///home/user/My%20Documents/%D0%9E%D1%82%D1%87%D1%91%D1%82%20100%25.pdf"
        );
        assert_eq!(
            file_url_from_path("file:///already/encoded%20path"),
            "file:///already/encoded%20path"
        );
    }

    #[test]
    fn app_item_builds_reference_image_path() {
        let item = LauncherItem::app(
            3,
            "Firefox",
            "firefox",
            "/usr/share/applications/firefox.desktop",
            "firefox",
            "",
            "Web Browser",
            "",
        );
        assert_eq!(item.image_path, "image://generalicon/appicon/firefox");
        assert_eq!(
            item.file_url().as_deref(),
            Some("file:///usr/share/applications/firefox.desktop")
        );
    }
}
