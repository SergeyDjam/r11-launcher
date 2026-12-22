//! Configuration storage for r11-launcher.
//!
//! The launcher owns its configuration format: TOML at
//! `$XDG_CONFIG_HOME/r11-launcher/config.toml`. Writes are atomic and a
//! corrupt file is backed up next to the original before defaults are used.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use r11_core::APP_NAME;
use serde::{Deserialize, Serialize};

/// Default background opacity, matching the reference launcher.
pub const DEFAULT_BACKGROUND_OPACITY: f64 = 0.5;
/// Default global hotkey.
pub const DEFAULT_HOTKEY: &str = "Alt+F1";
/// Default tray mode.
pub const DEFAULT_TRAY: &str = "auto";

/// Timeline indexing configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TimelineConfig {
    pub enabled: bool,
    /// Explicit directories to index. Empty means the default XDG media
    /// directories (Documents, Pictures, Videos, Downloads).
    pub dirs: Vec<PathBuf>,
    pub max_depth: u32,
    pub max_per_day: u32,
}

impl Default for TimelineConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            dirs: Vec::new(),
            max_depth: 6,
            max_per_day: 500,
        }
    }
}

/// Launcher configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub recent_apps: Vec<String>,
    pub pinned_recent_apps: Vec<String>,
    pub stacks: BTreeMap<String, String>,
    pub icon_positions: BTreeMap<String, i64>,
    pub background_opacity: f64,
    pub hotkey: String,
    pub tray: String,
    pub timeline: TimelineConfig,
    /// Plugin id -> enabled.
    pub plugins: BTreeMap<String, bool>,
    /// Plugin id -> granted capability names.
    pub plugin_grants: BTreeMap<String, Vec<String>>,
    pub locale: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            recent_apps: Vec::new(),
            pinned_recent_apps: Vec::new(),
            stacks: BTreeMap::new(),
            icon_positions: BTreeMap::new(),
            background_opacity: DEFAULT_BACKGROUND_OPACITY,
            hotkey: DEFAULT_HOTKEY.to_string(),
            tray: DEFAULT_TRAY.to_string(),
            timeline: TimelineConfig::default(),
            plugins: BTreeMap::new(),
            plugin_grants: BTreeMap::new(),
            locale: None,
        }
    }
}

impl Config {
    /// Load configuration from `path`, returning defaults and a backup of the
    /// original file if it is unreadable or malformed.
    pub fn load_from(path: &Path) -> LoadOutcome {
        let data = match fs::read_to_string(path) {
            Ok(data) => data,
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                return LoadOutcome {
                    config: Config::default(),
                    recovered: false,
                    backup: None,
                    warning: None,
                }
            }
            Err(err) => {
                return LoadOutcome {
                    config: Config::default(),
                    recovered: false,
                    backup: None,
                    warning: Some(format!("cannot read {}: {err}", path.display())),
                }
            }
        };
        match toml::from_str::<Config>(&data) {
            Ok(config) => LoadOutcome {
                config,
                recovered: false,
                backup: None,
                warning: None,
            },
            Err(err) => {
                let backup = backup_file(path).ok();
                LoadOutcome {
                    config: Config::default(),
                    recovered: true,
                    backup,
                    warning: Some(format!("invalid config {}: {err}", path.display())),
                }
            }
        }
    }
}

/// Configuration imported from the reference `rosa-launcher` KConfig file
/// (`rosalauncherrc`/`rosa-launcherrc`, KDE4 format).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RosaLauncherImport {
    pub recent_apps: Vec<String>,
    pub pinned_recent_apps: Vec<String>,
    pub stacks: BTreeMap<String, String>,
    pub icon_positions: BTreeMap<String, i64>,
    pub background_opacity: Option<f64>,
}

/// Parse the reference launcher's KConfig text. Unknown sections/keys are
/// ignored; malformed lines return an error instead of panicking.
pub fn parse_rosa_launcherrc(text: &str) -> Result<RosaLauncherImport, String> {
    let mut out = RosaLauncherImport::default();
    let mut section = String::new();
    for (lineno, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some(inner) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = inner.trim().to_string();
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(format!("line {}: expected key=value", lineno + 1));
        };
        let key = key.trim().trim_matches('"');
        let value = value.trim();
        match section.as_str() {
            "General" => match key {
                "Recent applications" => out.recent_apps = split_kconfig_list(value),
                "Pinned recent applications" => out.pinned_recent_apps = split_kconfig_list(value),
                "Background opacity" => {
                    let v: f64 = value
                        .parse()
                        .map_err(|_| format!("invalid Background opacity '{value}'"))?;
                    if !v.is_finite() {
                        return Err(format!("invalid Background opacity '{value}'"));
                    }
                    out.background_opacity = Some(v.clamp(0.0, 1.0));
                }
                _ => {}
            },
            "Stacks" => {
                out.stacks.insert(key.to_string(), value.to_string());
            }
            "Apps positions" => {
                if let Ok(pos) = value.parse::<i64>() {
                    out.icon_positions.insert(key.to_string(), pos);
                }
            }
            _ => {}
        }
    }
    Ok(out)
}

fn split_kconfig_list(value: &str) -> Vec<String> {
    let mut items = Vec::new();
    let mut cur = String::new();
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(next) = chars.next() {
                cur.push(next);
            }
        } else if c == ',' {
            let s = cur.trim().to_string();
            if !s.is_empty() {
                items.push(s);
            }
            cur.clear();
        } else {
            cur.push(c);
        }
    }
    let s = cur.trim().to_string();
    if !s.is_empty() {
        items.push(s);
    }
    items
}

impl Config {
    /// Apply imported reference settings (non-empty fields override ours).
    pub fn apply_rosa_import(&mut self, import: &RosaLauncherImport) {
        if !import.recent_apps.is_empty() {
            self.recent_apps = import.recent_apps.clone();
        }
        if !import.pinned_recent_apps.is_empty() {
            self.pinned_recent_apps = import.pinned_recent_apps.clone();
        }
        for (k, v) in &import.stacks {
            self.stacks.insert(k.clone(), v.clone());
        }
        for (k, v) in &import.icon_positions {
            self.icon_positions.insert(k.clone(), *v);
        }
        if let Some(opacity) = import.background_opacity {
            self.background_opacity = opacity;
        }
    }

    /// Save atomically: write to a sibling temporary file, fsync, rename.
    pub fn save_to(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let text = toml::to_string_pretty(self)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let mut tmp_name = path.as_os_str().to_os_string();
        tmp_name.push(".tmp");
        let tmp = PathBuf::from(tmp_name);
        {
            use std::io::Write;
            let mut file = fs::File::create(&tmp)?;
            file.write_all(text.as_bytes())?;
            file.sync_all()?;
        }
        fs::rename(&tmp, path)?;
        Ok(())
    }
}

/// Result of loading a configuration file.
#[derive(Debug, Clone)]
pub struct LoadOutcome {
    pub config: Config,
    pub recovered: bool,
    pub backup: Option<PathBuf>,
    pub warning: Option<String>,
}

fn backup_file(path: &Path) -> io::Result<PathBuf> {
    let mut name = path.as_os_str().to_os_string();
    name.push(".bak");
    let bak = PathBuf::from(name);
    fs::copy(path, &bak)?;
    Ok(bak)
}

/// XDG base directories used by r11-launcher.
pub mod paths {
    use super::*;

    pub fn home_dir() -> PathBuf {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
    }

    pub fn xdg_config_home() -> PathBuf {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home_dir().join(".config"))
    }

    pub fn xdg_cache_home() -> PathBuf {
        std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home_dir().join(".cache"))
    }

    pub fn xdg_data_home() -> PathBuf {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home_dir().join(".local/share"))
    }

    pub fn xdg_data_dirs() -> Vec<PathBuf> {
        match std::env::var_os("XDG_DATA_DIRS") {
            Some(value) if !value.is_empty() => std::env::split_paths(&value).collect(),
            _ => vec![
                PathBuf::from("/usr/local/share"),
                PathBuf::from("/usr/share"),
            ],
        }
    }

    pub fn xdg_runtime_dir() -> PathBuf {
        std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| std::env::temp_dir().join(APP_NAME))
    }

    pub fn config_dir() -> PathBuf {
        xdg_config_home().join(APP_NAME)
    }

    pub fn config_path() -> PathBuf {
        config_dir().join("config.toml")
    }

    pub fn cache_dir() -> PathBuf {
        xdg_cache_home().join(APP_NAME)
    }

    pub fn data_dir() -> PathBuf {
        xdg_data_home().join(APP_NAME)
    }

    pub fn plugin_dirs() -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = Vec::new();
        if let Some(value) = std::env::var_os("R11_PLUGIN_DIRS") {
            for path in std::env::split_paths(&value) {
                if !path.as_os_str().is_empty() {
                    dirs.push(path);
                }
            }
        }
        dirs.push(format!("/usr/share/{APP_NAME}/plugins").into());
        dirs.push(data_dir().join("plugins"));
        if let Ok(exe) = std::env::current_exe() {
            if let Some(prefix) = exe.parent().and_then(|p| p.parent()) {
                dirs.push(prefix.join(format!("share/{APP_NAME}/plugins")));
            }
        }
        let local = PathBuf::from("plugins");
        if local.is_dir() {
            dirs.push(local);
        }
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins");
        if repo.is_dir() {
            dirs.push(repo);
        }
        let mut out = Vec::new();
        let mut seen = Vec::new();
        for dir in dirs {
            if !dir.is_dir() {
                continue;
            }
            let canonical = fs::canonicalize(&dir).unwrap_or(dir);
            if !seen.contains(&canonical) {
                seen.push(canonical.clone());
                out.push(canonical);
            }
        }
        out
    }

    pub fn runtime_socket_path() -> PathBuf {
        xdg_runtime_dir().join("r11-launcher.sock")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_reference_values() {
        let cfg = Config::default();
        assert_eq!(cfg.background_opacity, 0.5);
        assert_eq!(cfg.hotkey, "Alt+F1");
        assert_eq!(cfg.tray, "auto");
        assert!(cfg.timeline.enabled);
    }

    #[test]
    fn roundtrip_and_atomic_save() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("r11-launcher/config.toml");
        let cfg = Config {
            recent_apps: vec!["firefox".into(), "kate".into()],
            pinned_recent_apps: vec!["firefox".into()],
            background_opacity: 0.75,
            ..Config::default()
        };
        let mut cfg = cfg;
        cfg.icon_positions.insert("firefox".into(), 3);
        cfg.save_to(&path).unwrap();
        let loaded = Config::load_from(&path);
        assert!(!loaded.recovered);
        assert_eq!(loaded.config, cfg);
        assert!(!dir.path().join("r11-launcher/config.toml.tmp").exists());
    }

    #[test]
    fn corrupted_config_is_backed_up_and_defaults_returned() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        fs::write(&path, "this is = [not toml").unwrap();
        let loaded = Config::load_from(&path);
        assert!(loaded.recovered);
        assert_eq!(loaded.config, Config::default());
        let backup = loaded.backup.expect("backup path");
        assert_eq!(fs::read_to_string(backup).unwrap(), "this is = [not toml");
    }

    #[test]
    fn missing_file_is_not_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let loaded = Config::load_from(&dir.path().join("missing.toml"));
        assert!(!loaded.recovered);
        assert_eq!(loaded.config, Config::default());
    }

    #[test]
    fn imports_reference_rosa_launcher_kconfig() {
        let text = r#"# reference KDE4 config
[General]
Recent applications=kate,firefox\,beta,konsole
Pinned recent applications=firefox\,beta
Background opacity=0.75
Other=ignored

[Stacks]
editors=kate,kwrite

[Apps positions]
firefox=2
editors=0
bad=notanumber
"#;
        let parsed = parse_rosa_launcherrc(text).unwrap();
        assert_eq!(parsed.recent_apps, ["kate", "firefox,beta", "konsole"]);
        assert_eq!(parsed.pinned_recent_apps, ["firefox,beta"]);
        assert_eq!(
            parsed.stacks.get("editors").map(String::as_str),
            Some("kate,kwrite")
        );
        assert_eq!(parsed.icon_positions.get("firefox"), Some(&2));
        assert_eq!(parsed.icon_positions.get("editors"), Some(&0));
        assert!(!parsed.icon_positions.contains_key("bad"));
        assert_eq!(parsed.background_opacity, Some(0.75));

        let mut cfg = Config {
            hotkey: "Super_L".into(),
            ..Config::default()
        };
        cfg.apply_rosa_import(&parsed);
        assert_eq!(cfg.recent_apps, ["kate", "firefox,beta", "konsole"]);
        assert_eq!(cfg.pinned_recent_apps, ["firefox,beta"]);
        assert_eq!(
            cfg.stacks.get("editors").map(String::as_str),
            Some("kate,kwrite")
        );
        assert_eq!(cfg.icon_positions.get("firefox"), Some(&2));
        assert_eq!(cfg.background_opacity, 0.75);
        assert_eq!(cfg.hotkey, "Super_L");

        assert!(parse_rosa_launcherrc("broken line\n").is_err());
        assert!(parse_rosa_launcherrc("[General]\nBackground opacity=NaN\n").is_err());
    }
}
