//! Application catalog based on XDG `.desktop` / `.directory` files and
//! launch helpers. No Qt/KDE libraries are involved.

#![forbid(unsafe_code)]

use std::collections::{HashMap, HashSet};
use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use r11_core::LauncherItem;

/// Parsed `.desktop` file (subset needed by the launcher).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DesktopEntry {
    pub path: PathBuf,
    pub storage_id: String,
    pub name: String,
    pub generic_name: String,
    pub comment: String,
    pub icon: String,
    pub exec: String,
    pub try_exec: String,
    pub working_dir: String,
    pub terminal: bool,
    pub no_display: bool,
    pub hidden: bool,
    pub entry_type: String,
    pub url: String,
}

impl DesktopEntry {
    pub fn from_file(path: &Path, storage_id: impl Into<String>) -> io::Result<Self> {
        let text = fs::read_to_string(path)?;
        let mut entry = parse_desktop_text(&text);
        entry.path = path.to_path_buf();
        entry.storage_id = storage_id.into();
        entry.icon = normalize_icon_spec(&entry.icon, path.parent());
        Ok(entry)
    }

    /// Parse just enough of a `.desktop` file to know whether it is one and
    /// to read its URL (used for recent documents and search DnD).
    pub fn read_url_file(path: &Path) -> Option<String> {
        let text = fs::read_to_string(path).ok()?;
        if !text.contains("[Desktop Entry]") {
            return None;
        }
        let entry = parse_desktop_text(&text);
        if entry.url.is_empty() {
            None
        } else {
            Some(entry.url)
        }
    }

    pub fn description(&self) -> String {
        if !self.comment.is_empty() {
            self.comment.clone()
        } else {
            self.generic_name.clone()
        }
    }

    pub fn to_launcher_item(&self, id: usize) -> LauncherItem {
        LauncherItem::app(
            id,
            self.name.clone(),
            self.icon.clone(),
            self.path.to_string_lossy(),
            self.storage_id.clone(),
            "",
            self.description(),
            "",
        )
    }
}

/// Whether `path` looks like a `.desktop` file (exists and has the group header).
pub fn is_desktop_file(path: &Path) -> bool {
    match fs::read_to_string(path) {
        Ok(text) => text.contains("[Desktop Entry]"),
        Err(_) => false,
    }
}

/// Parse `.desktop` text. Only keys from the `[Desktop Entry]` group are used.
pub fn parse_desktop_text(text: &str) -> DesktopEntry {
    parse_desktop_text_with_locales(text, &desktop_locale_tags())
}

/// Resolve a `{caption}` stack key through the KDE/XDG directory catalog:
/// `KDesktopFile("xdgdata-dirs", "mandriva-<caption-lower>.directory").readName()`
/// in the reference `loadStacks`. Searches both the XDG
/// `desktop-directories` and KDE4 `apps/desktop-directories` subdirectories.
pub fn directory_name_for_stack(key: &str, data_dirs: &[PathBuf]) -> Option<String> {
    let caption = key.strip_prefix('{')?.strip_suffix('}')?;
    let caption = caption.trim();
    if caption.is_empty() {
        return None;
    }
    let file = format!("mandriva-{}.directory", caption.to_lowercase());
    for dir in data_dirs {
        for sub in ["desktop-directories", "apps/desktop-directories"] {
            let path = dir.join(sub).join(&file);
            if let Ok(text) = fs::read_to_string(&path) {
                let entry = parse_desktop_text(&text);
                if !entry.name.trim().is_empty() {
                    return Some(entry.name);
                }
            }
        }
    }
    None
}

fn desktop_locale_tags() -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    for key in ["LC_ALL", "LC_MESSAGES", "LANGUAGE", "LANG"] {
        let Ok(value) = env::var(key) else {
            continue;
        };
        if value.is_empty() {
            continue;
        }
        for part in value.split(':') {
            let base = part.split('.').next().unwrap_or(part);
            let base = base.split('@').next().unwrap_or(base);
            if base.is_empty() || base == "C" || base == "POSIX" {
                continue;
            }
            if !tags.iter().any(|t| t.eq_ignore_ascii_case(base)) {
                tags.push(base.to_string());
            }
            if let Some(lang) = base.split('_').next() {
                if !lang.is_empty() && !tags.iter().any(|t| t.eq_ignore_ascii_case(lang)) {
                    tags.push(lang.to_string());
                }
            }
        }
        if !tags.is_empty() {
            break;
        }
    }
    tags
}

fn parse_desktop_text_with_locales(text: &str, locale_tags: &[String]) -> DesktopEntry {
    let mut entry = DesktopEntry::default();
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut in_desktop_entry = false;
    let mut localized: Vec<(String, String, String)> = Vec::new();
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_desktop_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_desktop_entry {
            continue;
        }
        let Some((raw_key, raw_value)) = line.split_once('=') else {
            continue;
        };
        let key = raw_key.trim();
        let value = unescape_desktop_value(raw_value.trim());
        let (base_key, locale_tag) = match key.split_once('[') {
            Some((base, rest)) if rest.ends_with(']') => {
                let tag = &rest[..rest.len() - 1];
                if tag == "$e" {
                    (base, None)
                } else {
                    (base, Some(tag))
                }
            }
            Some(_) => continue,
            None => (key, None),
        };
        if let Some(tag) = locale_tag {
            if matches!(base_key, "Name" | "GenericName" | "Comment") {
                localized.push((base_key.to_string(), tag.to_string(), value));
            }
            continue;
        }
        match base_key {
            "Name" => entry.name = value,
            "GenericName" => entry.generic_name = value,
            "Comment" => entry.comment = value,
            "Icon" => entry.icon = value,
            "Exec" => entry.exec = value,
            "TryExec" => entry.try_exec = value,
            "Path" => entry.working_dir = value,
            "Terminal" => entry.terminal = value.eq_ignore_ascii_case("true"),
            "NoDisplay" => entry.no_display = value.eq_ignore_ascii_case("true"),
            "Hidden" => entry.hidden = value.eq_ignore_ascii_case("true"),
            "Type" => entry.entry_type = value,
            "URL" => entry.url = value,
            _ => {}
        }
    }
    for key in ["Name", "GenericName", "Comment"] {
        let picked = locale_tags.iter().find_map(|tag| {
            localized
                .iter()
                .find(|(k, t, v)| k == key && t.eq_ignore_ascii_case(tag) && !v.is_empty())
                .map(|(_, _, v)| v.clone())
        });
        if let Some(value) = picked {
            match key {
                "Name" => entry.name = value,
                "GenericName" => entry.generic_name = value,
                _ => entry.comment = value,
            }
        }
    }
    // If the requested locale has no entry and the base field is empty,
    // still show a localized name rather than a blank tile.
    if entry.name.is_empty() {
        if let Some((_, _, value)) = localized
            .iter()
            .find(|(k, _, v)| k == "Name" && !v.is_empty())
        {
            entry.name = value.clone();
        }
    }
    entry
}

/// Resolve the `Icon=` key for a `.desktop` file. Handles `~/`, `$HOME`,
/// `file://`, absolute paths and paths relative to the `.desktop` directory
/// (common in user-created shortcuts in the home directory).
pub fn normalize_icon_spec(icon: &str, base_dir: Option<&Path>) -> String {
    let trimmed = icon.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let value = trimmed.strip_prefix("file://").unwrap_or(trimmed);
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    if let Some(rest) = value.strip_prefix("~/") {
        return home.join(rest).to_string_lossy().into_owned();
    }
    if value == "~" {
        return home.to_string_lossy().into_owned();
    }
    if let Some(rest) = value
        .strip_prefix("$HOME/")
        .or_else(|| value.strip_prefix("${HOME}/"))
    {
        return home.join(rest).to_string_lossy().into_owned();
    }
    let path = Path::new(value);
    if path.is_absolute() {
        return value.to_string();
    }
    let looks_like_path = value.contains('/') || path.extension().is_some();
    if looks_like_path {
        if let Some(dir) = base_dir {
            let candidate = dir.join(path);
            if candidate.is_file() {
                let resolved = fs::canonicalize(&candidate).unwrap_or(candidate);
                return resolved.to_string_lossy().into_owned();
            }
        }
    }
    value.to_string()
}

fn unescape_desktop_value(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('s') => out.push(' '),
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Scanned application catalog.
#[derive(Debug, Clone, Default)]
pub struct Catalog {
    pub entries: Vec<DesktopEntry>,
    // storage_id (without .desktop) -> index in `entries`
    index: HashMap<String, usize>,
}

impl Catalog {
    /// Scan `$data_dir/applications` recursively in the order of `data_dirs`.
    /// Later duplicates of the same storage id are ignored (earlier data dirs
    /// take precedence, as with XDG menus).
    pub fn scan(data_dirs: &[PathBuf]) -> Self {
        let mut entries: Vec<DesktopEntry> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        for data_dir in data_dirs {
            let apps_dir = data_dir.join("applications");
            let mut files = Vec::new();
            collect_desktop_files(&apps_dir, 0, 8, &mut files);
            files.sort();
            for path in files {
                let rel = path
                    .strip_prefix(&apps_dir)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                let storage_id = rel.strip_suffix(".desktop").unwrap_or(&rel).to_string();
                // The first (highest-priority) desktop file claims the id:
                // Hidden=true/NoDisplay=true user overrides must hide the
                // system entry instead of letting it reappear.
                if !seen.insert(storage_id.clone()) {
                    continue;
                }
                let Ok(mut entry) = DesktopEntry::from_file(&path, storage_id.clone()) else {
                    continue;
                };
                if entry.name.trim().is_empty() {
                    if !entry.generic_name.trim().is_empty() {
                        entry.name = entry.generic_name.clone();
                    } else if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                        entry.name = stem.replace(['-', '_'], " ");
                    }
                }
                if entry.no_display || entry.hidden {
                    continue;
                }
                if !entry.entry_type.is_empty() && entry.entry_type != "Application" {
                    continue;
                }
                if !entry.try_exec.is_empty() && !executable_available(&entry.try_exec) {
                    continue;
                }
                if entry.icon.trim().is_empty() {
                    entry.icon = "application-x-executable".to_string();
                }
                entries.push(entry);
            }
        }
        let mut catalog = Self {
            entries,
            index: HashMap::new(),
        };
        catalog.sort();
        catalog
    }

    fn sort(&mut self) {
        self.entries.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.storage_id.cmp(&b.storage_id))
        });
        self.index.clear();
        for (i, entry) in self.entries.iter().enumerate() {
            self.index.insert(entry.storage_id.clone(), i);
        }
    }

    /// Flat list equivalent of `GetFlatList("")` after final sorting.
    pub fn flat_list(&self) -> Vec<LauncherItem> {
        self.entries
            .iter()
            .enumerate()
            .map(|(i, e)| e.to_launcher_item(i))
            .collect()
    }

    pub fn find_by_storage_id(&self, storage_id: &str) -> Option<&DesktopEntry> {
        let id = storage_id.strip_suffix(".desktop").unwrap_or(storage_id);
        self.index.get(id).map(|&i| &self.entries[i])
    }

    /// Lenient lookup for imported/locale storage ids: exact match, the
    /// reference `kde4-`/`kde5-` slash workaround, then a unique basename.
    pub fn find_entry_flexible(&self, storage_id: &str) -> Option<&DesktopEntry> {
        let normalized = storage_id.strip_suffix(".desktop").unwrap_or(storage_id);
        if let Some(entry) = self.find_by_storage_id(normalized) {
            return Some(entry);
        }
        if normalized.starts_with("kde4-") || normalized.starts_with("kde5-") {
            let slash = format!("{}/{}", &normalized[..4], &normalized[5..]);
            if let Some(entry) = self.find_by_storage_id(&slash) {
                return Some(entry);
            }
        }
        let base = normalized.rsplit('/').next().unwrap_or(normalized);
        let mut matches = self
            .entries
            .iter()
            .filter(|e| e.storage_id.rsplit('/').next() == Some(base));
        let first = matches.next()?;
        if matches.next().is_none() {
            Some(first)
        } else {
            None
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// URL for dragging the item with the given index.
    pub fn item_url_dnd(&self, id: i32) -> String {
        if id < 0 {
            return String::new();
        }
        self.entries
            .get(id as usize)
            .map(|e| r11_core::file_url_from_path(&e.path.to_string_lossy()))
            .unwrap_or_default()
    }
}

fn collect_desktop_files(dir: &Path, depth: u32, max_depth: u32, out: &mut Vec<PathBuf>) {
    if depth > max_depth {
        return;
    }
    let Ok(read_dir) = fs::read_dir(dir) else {
        return;
    };
    let mut children: Vec<PathBuf> = read_dir.filter_map(|e| e.ok().map(|e| e.path())).collect();
    children.sort();
    for path in children {
        if path.is_dir() {
            collect_desktop_files(&path, depth + 1, max_depth, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("desktop") {
            out.push(path);
        }
    }
}

fn executable_available(program: &str) -> bool {
    let path = Path::new(program);
    if program.contains('/') {
        return path.is_file();
    }
    env::var_os("PATH")
        .map(|paths| env::split_paths(&paths).any(|dir| dir.join(program).is_file()))
        .unwrap_or(false)
}

/// Parse an `Exec=` command line into argv, applying desktop field codes.
pub fn expand_exec(exec: &str, entry: &DesktopEntry) -> Vec<String> {
    let tokens = split_command_line(exec);
    let mut out = Vec::new();
    for token in tokens {
        expand_field_codes(&token, entry, &mut out);
    }
    out
}

/// Split a command line honoring single/double quotes and backslashes.
pub fn split_command_line(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut has_token = false;
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\'' if !in_double => {
                in_single = !in_single;
                has_token = true;
            }
            '"' if !in_single => {
                in_double = !in_double;
                has_token = true;
            }
            '\\' if !in_single => {
                if let Some(next) = chars.next() {
                    current.push(next);
                    has_token = true;
                }
            }
            c if c.is_whitespace() && !in_single && !in_double => {
                if has_token {
                    tokens.push(std::mem::take(&mut current));
                    has_token = false;
                }
            }
            c => {
                current.push(c);
                has_token = true;
            }
        }
    }
    if has_token {
        tokens.push(current);
    }
    tokens
}

fn expand_field_codes(token: &str, entry: &DesktopEntry, out: &mut Vec<String>) {
    let mut current = String::new();
    let mut chars = token.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '%' {
            current.push(c);
            continue;
        }
        let Some(code) = chars.next() else {
            current.push('%');
            break;
        };
        match code {
            '%' => current.push('%'),
            'i' => {
                if !entry.icon.is_empty() {
                    if !current.is_empty() {
                        out.push(std::mem::take(&mut current));
                    }
                    out.push("--icon".into());
                    out.push(entry.icon.clone());
                }
            }
            'c' => current.push_str(&entry.name),
            'k' => current.push_str(&entry.path.to_string_lossy()),
            // File/url and deprecated codes expand to nothing when no target
            // files are supplied (application launch from the catalog).
            'f' | 'F' | 'u' | 'U' | 'd' | 'D' | 'n' | 'N' | 'v' | 'm' => {}
            other => {
                current.push('%');
                current.push(other);
            }
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
}

/// Launch a `.desktop` entry as a detached child process.
pub fn launch_entry(entry: &DesktopEntry) -> io::Result<Child> {
    let argv = expand_exec(&entry.exec, entry);
    if argv.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "desktop entry has empty Exec",
        ));
    }
    let (program, args) = if entry.terminal {
        let terminal = env::var("R11_TERMINAL").unwrap_or_else(|_| "x-terminal-emulator".into());
        (
            terminal,
            vec!["-e".to_string(), argv[0].clone(), argv[1..].join(" ")],
        )
    } else {
        (argv[0].clone(), argv[1..].to_vec())
    };
    let mut cmd = Command::new(program);
    cmd.args(args);
    if !entry.working_dir.is_empty() && Path::new(&entry.working_dir).is_dir() {
        cmd.current_dir(&entry.working_dir);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
}

/// Open a URL/path with the system opener (`xdg-open` by default).
pub fn open_url(url: &str) -> io::Result<Child> {
    let opener = env::var("R11_OPENER").unwrap_or_else(|_| "xdg-open".into());
    Command::new(opener)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn write_desktop(dir: &Path, rel: &str, body: &str) {
        let path = dir.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, body).unwrap();
    }

    #[test]
    fn parse_basic_desktop_entry() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("firefox.desktop");
        fs::write(
            &path,
            "[Desktop Entry]\nType=Application\nName=Firefox\nGenericName=Web Browser\nComment=Browse the web\nIcon=firefox\nExec=firefox %u\nTerminal=false\n",
        )
        .unwrap();
        let entry = DesktopEntry::from_file(&path, "firefox").unwrap();
        assert_eq!(entry.name, "Firefox");
        assert_eq!(entry.description(), "Browse the web");
        assert_eq!(entry.icon, "firefox");
        assert!(!entry.no_display);
    }

    #[test]
    fn parse_localized_desktop_fields() {
        let text = "[Desktop Entry]\nType=Application\nName=Kate\nName[ru]=Катя\nGenericName=Editor\nGenericName[ru]=Текстовый редактор\nComment=Edit text\nComment[ru]=Редактировать текст\nExec=kate\n";
        let tags = ["ru_RU".to_string(), "ru".to_string()];
        let entry = parse_desktop_text_with_locales(text, &tags);
        assert_eq!(entry.name, "Катя");
        assert_eq!(entry.generic_name, "Текстовый редактор");
        assert_eq!(entry.comment, "Редактировать текст");
        let entry = parse_desktop_text_with_locales(text, &[]);
        assert_eq!(entry.name, "Kate");
        assert_eq!(entry.comment, "Edit text");
        // A localized-only name is still picked up for the active locale.
        let text2 = "[Desktop Entry]\nType=Application\nName[ru]=Только русский\nExec=x\n";
        let entry = parse_desktop_text_with_locales(text2, &["ru".to_string()]);
        assert_eq!(entry.name, "Только русский");
    }

    #[test]
    fn relative_icon_and_missing_name_fallbacks_work() {
        let dir = tempfile::tempdir().unwrap();
        let data_dir = dir.path().join(".local/share");
        let apps = data_dir.join("applications");
        let icon = apps.join("my-icon.png");
        fs::create_dir_all(&apps).unwrap();
        fs::write(&icon, b"\x89PNG\r\n\x1a\n").unwrap();
        write_desktop(
            &apps,
            "userapp.desktop",
            "[Desktop Entry]\nType=Application\nName[ru]=Пользовательское приложение\nIcon=./my-icon.png\nExec=myapp\n",
        );
        write_desktop(
            &apps,
            "no-name.desktop",
            "[Desktop Entry]\nType=Application\nExec=foo\n",
        );
        let catalog = Catalog::scan(&[data_dir]);
        let entry = catalog.find_by_storage_id("userapp").unwrap();
        // Localized-only Name is used even when the current locale does not
        // match, and the relative Icon is resolved against the desktop file.
        assert_eq!(entry.name, "Пользовательское приложение");
        assert_eq!(entry.icon, icon.to_string_lossy());
        let unnamed = catalog.find_by_storage_id("no-name").unwrap();
        assert!(!unnamed.name.is_empty(), "blank captions must be avoided");
    }

    #[test]
    fn user_hidden_entry_suppresses_system_duplicate() {
        let dir = tempfile::tempdir().unwrap();
        let user = dir.path().join("user");
        let system = dir.path().join("system");
        write_desktop(
            &system,
            "applications/foo.desktop",
            "[Desktop Entry]\nType=Application\nName=System Foo\nIcon=foo\nExec=foo\n",
        );
        write_desktop(
            &user,
            "applications/foo.desktop",
            "[Desktop Entry]\nType=Application\nName=Foo\nHidden=true\nExec=foo\n",
        );
        let catalog = Catalog::scan(&[user, system]);
        assert!(catalog.find_by_storage_id("foo").is_none());
    }

    #[test]
    fn flexible_storage_id_lookup() {
        let dir = tempfile::tempdir().unwrap();
        let apps = dir.path().join("applications");
        write_desktop(
            &apps,
            "kde4/kate.desktop",
            "[Desktop Entry]\nType=Application\nName=Kate\nExec=kate\n",
        );
        let catalog = Catalog::scan(&[dir.path().to_path_buf()]);
        assert_eq!(
            catalog
                .find_entry_flexible("kde4-kate")
                .map(|e| e.name.as_str()),
            Some("Kate")
        );
        assert_eq!(
            catalog.find_entry_flexible("kate").map(|e| e.name.as_str()),
            Some("Kate")
        );
        assert!(catalog.find_entry_flexible("missing").is_none());
    }

    #[test]
    fn scan_sorts_filters_and_deduplicates() {
        let d1 = tempfile::tempdir().unwrap();
        let d2 = tempfile::tempdir().unwrap();
        let a1 = d1.path().join("applications");
        let a2 = d2.path().join("applications");
        write_desktop(
            &a1,
            "zeta.desktop",
            "[Desktop Entry]\nType=Application\nName=zeta\nExec=zeta\n",
        );
        write_desktop(
            &a1,
            "hidden.desktop",
            "[Desktop Entry]\nType=Application\nName=Hidden\nNoDisplay=true\nExec=hidden\n",
        );
        write_desktop(
            &a1,
            "alpha.desktop",
            "[Desktop Entry]\nType=Application\nName=Alpha\nExec=alpha\n",
        );
        write_desktop(
            &a2,
            "alpha.desktop",
            "[Desktop Entry]\nType=Application\nName=Alpha duplicate\nExec=dup\n",
        );
        write_desktop(
            &a2,
            "kde4/kate.desktop",
            "[Desktop Entry]\nType=Application\nName=Kate\nExec=kate\nIcon=kate\n",
        );
        let catalog = Catalog::scan(&[d1.path().to_path_buf(), d2.path().to_path_buf()]);
        let list = catalog.flat_list();
        let names: Vec<&str> = list.iter().map(|i| i.caption.as_str()).collect();
        assert_eq!(names, vec!["Alpha", "Kate", "zeta"]);
        assert_eq!(list[0].storage_id, "alpha");
        let kate = catalog.find_by_storage_id("kde4/kate").unwrap();
        assert_eq!(kate.name, "Kate");
        assert_eq!(list[1].image_path, "image://generalicon/appicon/kate");
        assert_eq!(list[2].id, 2);
        assert_eq!(
            catalog.item_url_dnd(1),
            format!("file://{}", a2.join("kde4/kate.desktop").display())
        );
    }

    #[test]
    fn stack_caption_resolves_mandriva_directory() {
        let dir = tempfile::tempdir().unwrap();
        let dd = dir.path().join("desktop-directories");
        fs::create_dir_all(&dd).unwrap();
        fs::write(
            dd.join("mandriva-office.directory"),
            "[Desktop Entry]\nType=Directory\nName=Office\nIcon=folder\n",
        )
        .unwrap();
        let dirs = vec![dir.path().to_path_buf()];
        assert_eq!(
            directory_name_for_stack("{Office}", &dirs).as_deref(),
            Some("Office")
        );
        assert_eq!(
            directory_name_for_stack("{OFFICE}", &dirs).as_deref(),
            Some("Office")
        );
        assert_eq!(directory_name_for_stack("{Unknown}", &dirs), None);
        assert_eq!(directory_name_for_stack("Office", &dirs), None);
        // KDE4 legacy apps/desktop-directories path.
        let kde = dir.path().join("apps/desktop-directories");
        fs::create_dir_all(&kde).unwrap();
        fs::write(
            kde.join("mandriva-games.directory"),
            "[Desktop Entry]\nType=Directory\nName=Games\n",
        )
        .unwrap();
        assert_eq!(
            directory_name_for_stack("{Games}", &dirs).as_deref(),
            Some("Games")
        );
    }

    #[test]
    fn exec_field_codes_and_quoting() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.desktop");
        fs::write(
            &path,
            "[Desktop Entry]\nType=Application\nName=My App\nIcon=myicon\nExec=\"/opt/my app/bin\" --title \"Hello World\" %i %U %%\n",
        )
        .unwrap();
        let entry = DesktopEntry::from_file(&path, "app").unwrap();
        let argv = expand_exec(&entry.exec, &entry);
        assert_eq!(
            argv,
            vec![
                "/opt/my app/bin",
                "--title",
                "Hello World",
                "--icon",
                "myicon",
                "%"
            ]
        );
    }

    #[test]
    fn read_url_from_kde_recent_desktop_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("doc.desktop");
        fs::write(
            &path,
            "[Desktop Entry]\nType=Link\nName=report.pdf\nIcon=application-pdf\nURL[$e]=file:///home/user/report.pdf\n",
        )
        .unwrap();
        assert_eq!(
            DesktopEntry::read_url_file(&path).as_deref(),
            Some("file:///home/user/report.pdf")
        );
        let entry = DesktopEntry::from_file(&path, "doc").unwrap();
        assert_eq!(entry.entry_type, "Link");
    }
}
