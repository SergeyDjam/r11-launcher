//! Host-side execution of sandboxed action/preview plugins.
//!
//! Plugins only return command templates over the ABI v1 structured text
//! protocol; the host substitutes paths, checks the manifest/grant for the
//! program via `r11_plugin::check_process_permission` and runs the process.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use r11_config::{paths, Config};
use r11_plugin::{
    check_dbus_permission, check_process_permission, discover_with_builtins, encode_request,
    parse_exec_response, parse_key_values, Capability, PluginDescriptor, PluginExec, WasmPlugin,
};

/// Substitute `{path}` and `{out}` placeholders in a plugin command template.
pub fn substitute_argv(argv: &[String], path: &str, out: Option<&Path>) -> Vec<String> {
    let out_str = out
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    argv.iter()
        .map(|arg| arg.replace("{path}", path).replace("{out}", &out_str))
        .collect()
}

fn plugin_enabled(plugin: &PluginDescriptor, config: &Config) -> bool {
    config
        .plugins
        .get(&plugin.manifest.id)
        .copied()
        .unwrap_or(plugin.enabled)
}

/// Turn a plugin response into a concrete argv, validating the process
/// capability. Returns `Ok(None)` when the plugin skips the request.
pub fn resolve_plugin_argv(
    plugin: &PluginDescriptor,
    config: &Config,
    response: &str,
    path: &str,
    out: Option<&Path>,
) -> Result<Option<Vec<String>>, String> {
    let exec = parse_exec_response(response)?;
    let PluginExec::Command(template) = exec else {
        return Ok(None);
    };
    let argv = substitute_argv(&template, path, out);
    if argv.is_empty() || argv[0].is_empty() {
        return Ok(None);
    }
    check_process_permission(plugin, config, &argv[0])
        .map_err(|e| format!("permission denied for {}: {e:?}", argv[0]))?;
    Ok(Some(argv))
}

/// Ask an instantiated plugin for a command with `request`.
pub fn request_argv(
    plugin: &PluginDescriptor,
    wasm: &mut WasmPlugin,
    config: &Config,
    request: &str,
    path: &str,
    out: Option<&Path>,
) -> Result<Option<Vec<String>>, String> {
    if !plugin_enabled(plugin, config) {
        return Ok(None);
    }
    let response = wasm.exec_request(request).map_err(|e| e.to_string())?;
    resolve_plugin_argv(plugin, config, &response, path, out)
}

/// Load an enabled plugin that implements the structured text ABI.
pub fn load_enabled_plugin(
    plugins: &[PluginDescriptor],
    config: &Config,
    id: &str,
) -> Option<(PluginDescriptor, WasmPlugin)> {
    let plugin = plugins.iter().find(|p| p.manifest.id == id)?;
    if !plugin_enabled(plugin, config)
        || (plugin.wasm_path.is_none() && plugin.embedded_wasm.is_none())
    {
        return None;
    }
    let wasm = WasmPlugin::load(plugin).ok()?;
    if !wasm.supports_requests() {
        return None;
    }
    Some((plugin.clone(), wasm))
}

/// Command for playing a video through the `media-video` plugin.
pub fn media_video_command(
    plugins: &[PluginDescriptor],
    config: &Config,
    path: &str,
    mime: &str,
) -> Option<Vec<String>> {
    let (plugin, mut wasm) = load_enabled_plugin(plugins, config, "media-video")?;
    let request = encode_request(&[
        ("kind", "video"),
        ("action", "media"),
        ("mime", mime),
        ("path", path),
    ]);
    match request_argv(&plugin, &mut wasm, config, &request, path, None) {
        Ok(argv) => argv,
        Err(e) => {
            if std::env::var_os("R11_DEBUG").is_some() {
                eprintln!("r11-launcher: media-video plugin: {e}");
            }
            None
        }
    }
}

/// Command for generating a PDF/video preview through `preview-extra`.
pub fn preview_command(
    plugin: &PluginDescriptor,
    wasm: &mut WasmPlugin,
    config: &Config,
    kind: &str,
    path: &str,
    mime: &str,
    out_base: &Path,
) -> Option<Vec<String>> {
    let request = encode_request(&[
        ("kind", kind),
        ("action", "preview"),
        ("mime", mime),
        ("path", path),
    ]);
    match request_argv(plugin, wasm, config, &request, path, Some(out_base)) {
        Ok(argv) => argv,
        Err(e) => {
            if std::env::var_os("R11_DEBUG").is_some() {
                eprintln!("r11-launcher: preview-extra plugin: {e}");
            }
            None
        }
    }
}

/// Run a program detached (stdin/stdout/stderr to /dev/null).
pub fn spawn_detached(argv: &[String]) -> Result<(), String> {
    let Some((program, args)) = argv.split_first() else {
        return Err("empty argv".into());
    };
    Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("cannot start {program}: {e}"))
}

fn run_preview_process(argv: &[String], timeout: Duration) -> Result<(), String> {
    let Some((program, args)) = argv.split_first() else {
        return Err("empty argv".into());
    };
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("cannot start {program}: {e}"))?;
    let started = Instant::now();
    loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(status) => {
                if status.success() {
                    return Ok(());
                }
                return Err(format!("{program} exited with {status}"));
            }
            None => {
                if started.elapsed() > timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("{program} timed out"));
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }
}

/// Execute a preview command and decode the produced image. Checks
/// `out_base`, `out_base.png` and `out_base.jpg` and always cleans them up.
pub fn run_preview_command(
    argv: &[String],
    out_base: &Path,
    timeout: Duration,
) -> Result<r11_render::Image, String> {
    let mut out_png = out_base.as_os_str().to_os_string();
    out_png.push(".png");
    let mut out_jpg = out_base.as_os_str().to_os_string();
    out_jpg.push(".jpg");
    let candidates = [
        out_base.to_path_buf(),
        PathBuf::from(out_png),
        PathBuf::from(out_jpg),
    ];
    for c in &candidates {
        let _ = std::fs::remove_file(c);
    }
    let result = run_preview_process(argv, timeout).and_then(|()| {
        for c in &candidates {
            if c.is_file() {
                if let Ok(img) = r11_icons::load_image(c) {
                    return Ok(img);
                }
            }
        }
        Err("preview command produced no image".into())
    });
    for c in &candidates {
        let _ = std::fs::remove_file(c);
    }
    result
}

// ---------------------------------------------------------------------------
// Plugin management and reference config import (CLI).

fn config_at(path: &Path) -> Config {
    Config::load_from(path).config
}

/// Enable or disable a discovered plugin in `config.toml`.
pub fn set_plugin_enabled_at(
    config_path: &Path,
    plugin_dirs: &[PathBuf],
    id: &str,
    enabled: bool,
) -> Result<String, String> {
    let mut cfg = config_at(config_path);
    let (plugins, _errors) = discover_with_builtins(plugin_dirs, &cfg);
    if !plugins.iter().any(|p| p.manifest.id == id) {
        return Err(format!("plugin '{id}' not found"));
    }
    cfg.plugins.insert(id.to_string(), enabled);
    cfg.save_to(config_path)
        .map_err(|e| format!("cannot save config: {e}"))?;
    Ok(format!(
        "plugin {id}: {}",
        if enabled { "enabled" } else { "disabled" }
    ))
}

/// Grant or revoke a declared capability of a discovered plugin.
pub fn set_plugin_grant_at(
    config_path: &Path,
    plugin_dirs: &[PathBuf],
    id: &str,
    cap_spec: &str,
    grant: bool,
) -> Result<String, String> {
    let cap = Capability::parse(cap_spec).map_err(|e| e.to_string())?;
    let spec = cap.as_spec();
    let mut cfg = config_at(config_path);
    let (plugins, _errors) = discover_with_builtins(plugin_dirs, &cfg);
    let plugin = plugins
        .iter()
        .find(|p| p.manifest.id == id)
        .ok_or_else(|| format!("plugin '{id}' not found"))?;
    if !plugin.manifest.capabilities.contains(&cap) {
        return Err(format!(
            "plugin '{id}' does not declare capability '{spec}'"
        ));
    }
    if grant {
        let list = cfg.plugin_grants.entry(id.to_string()).or_default();
        if !list.contains(&spec) {
            list.push(spec.clone());
        }
    } else {
        let mut empty = false;
        if let Some(list) = cfg.plugin_grants.get_mut(id) {
            list.retain(|s| s != &spec);
            empty = list.is_empty();
        }
        if empty {
            cfg.plugin_grants.remove(id);
        }
    }
    cfg.save_to(config_path)
        .map_err(|e| format!("cannot save config: {e}"))?;
    Ok(format!(
        "plugin {id}: {} {spec}",
        if grant { "granted" } else { "revoked" }
    ))
}

/// Import a reference `rosa-launcher` KConfig file. The sandboxed
/// `import-rosa-launcher` plugin must be enabled with `read:` access to the
/// file and `config:write`; the host performs the actual parsing and saving.
pub fn import_rosa_file(
    config_path: &Path,
    plugin_dirs: &[PathBuf],
    source: &Path,
) -> Result<String, String> {
    let mut cfg = config_at(config_path);
    let (plugins, _errors) = discover_with_builtins(plugin_dirs, &cfg);
    let plugin = plugins
        .iter()
        .find(|p| p.manifest.id == "import-rosa-launcher")
        .ok_or_else(|| "plugin 'import-rosa-launcher' not found".to_string())?;
    let canonical = std::fs::canonicalize(source)
        .map_err(|e| format!("cannot read {}: {e}", source.display()))?;
    if !canonical.is_file() {
        return Err(format!("{} is not a file", canonical.display()));
    }
    r11_plugin::check_read_permission(plugin, &cfg, &canonical)
        .map_err(|e| format!("import-rosa-launcher: {e:?}"))?;
    r11_plugin::check_permission(plugin, &cfg, &Capability::WriteConfig)
        .map_err(|e| format!("import-rosa-launcher: {e:?}"))?;
    let mut wasm = WasmPlugin::load(plugin).map_err(|e| format!("import-rosa-launcher: {e}"))?;
    if !wasm.supports_requests() {
        return Err("import-rosa-launcher plugin does not support structured requests".into());
    }
    let text = std::fs::read_to_string(&canonical)
        .map_err(|e| format!("cannot read {}: {e}", canonical.display()))?;
    let path_str = canonical.to_string_lossy();
    let request = encode_request(&[
        ("kind", "rosa-launcher-config"),
        ("action", "import"),
        ("path", &path_str),
    ]);
    let response = wasm
        .exec_request(&request)
        .map_err(|e| format!("import-rosa-launcher: {e}"))?;
    if !response
        .lines()
        .any(|l| l.trim() == "importer=rosa-launcher")
    {
        return Err(format!(
            "unexpected import-rosa-launcher response: {}",
            response.trim()
        ));
    }
    let parsed = r11_config::parse_rosa_launcherrc(&text)?;
    let summary = format!(
        "{} recent apps, {} pinned, {} stacks, {} icon positions{}",
        parsed.recent_apps.len(),
        parsed.pinned_recent_apps.len(),
        parsed.stacks.len(),
        parsed.icon_positions.len(),
        parsed
            .background_opacity
            .map(|o| format!(", background opacity {o}"))
            .unwrap_or_default()
    );
    cfg.apply_rosa_import(&parsed);
    cfg.save_to(config_path)
        .map_err(|e| format!("cannot save config: {e}"))?;
    Ok(format!("Imported {summary} from {}", canonical.display()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeDbusAction {
    pub service: String,
    pub path: String,
    pub interface: String,
    pub method: String,
}

fn desktop_plugin_order() -> [&'static str; 2] {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_lowercase();
    if desktop.contains("gnome") {
        ["de-gnome", "de-kde"]
    } else {
        ["de-kde", "de-gnome"]
    }
}

/// Ask a DE integration plugin for a lock/logout D-Bus action and validate its
/// grants (`dbus:<service>`).
pub fn de_dbus_action(
    plugins: &[PluginDescriptor],
    config: &Config,
    plugin_id: &str,
    op: &str,
) -> Option<DeDbusAction> {
    let (plugin, mut wasm) = load_enabled_plugin(plugins, config, plugin_id)?;
    let request = encode_request(&[("kind", "de"), ("op", op)]);
    let response = wasm.exec_request(&request).ok()?;
    let map = parse_key_values(&response).ok()?;
    if map.get("status").map(String::as_str) == Some("skip") {
        return None;
    }
    let get = |key: &str| map.get(key).cloned().unwrap_or_default();
    let action = DeDbusAction {
        service: get("service"),
        path: get("path"),
        interface: get("interface"),
        method: get("method"),
    };
    if action.service.is_empty()
        || action.path.is_empty()
        || action.interface.is_empty()
        || action.method.is_empty()
    {
        return None;
    }
    if let Err(e) = check_dbus_permission(&plugin, config, &action.service) {
        if std::env::var_os("R11_DEBUG").is_some() {
            eprintln!("r11-launcher: {plugin_id} plugin: {e:?}");
        }
        return None;
    }
    Some(action)
}

/// Resolve lock/logout through the first enabled DE plugin (order follows
/// `XDG_CURRENT_DESKTOP`).
pub fn resolve_session_action(
    plugins: &[PluginDescriptor],
    config: &Config,
    op: &str,
) -> Option<DeDbusAction> {
    for id in desktop_plugin_order() {
        if let Some(action) = de_dbus_action(plugins, config, id, op) {
            return Some(action);
        }
    }
    None
}

/// Command for "Edit menu" via the `de-kde` plugin (`run:kmenuedit`).
pub fn menu_editor_command(plugins: &[PluginDescriptor], config: &Config) -> Option<Vec<String>> {
    let (plugin, mut wasm) = load_enabled_plugin(plugins, config, "de-kde")?;
    let request = encode_request(&[("kind", "de"), ("op", "menu-editor")]);
    match request_argv(&plugin, &mut wasm, config, &request, "", None) {
        Ok(argv) => argv,
        Err(e) => {
            if std::env::var_os("R11_DEBUG").is_some() {
                eprintln!("r11-launcher: de-kde plugin: {e}");
            }
            None
        }
    }
}

fn percent_encode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char)
            }
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

/// Extra search group supplied by the `search-extra` plugin.
pub fn search_extra_group(
    plugins: &[PluginDescriptor],
    config: &Config,
    query: &str,
) -> Option<r11_search::SearchGroup> {
    let query = query.trim();
    if query.is_empty() {
        return None;
    }
    let (_plugin, mut wasm) = load_enabled_plugin(plugins, config, "search-extra")?;
    let request = encode_request(&[("kind", "search"), ("query", query)]);
    let response = match wasm.exec_request(&request) {
        Ok(response) => response,
        Err(e) => {
            if std::env::var_os("R11_DEBUG").is_some() {
                eprintln!("r11-launcher: search-extra plugin: {e}");
            }
            return None;
        }
    };
    let map = parse_key_values(&response).ok()?;
    if map.get("status").map(String::as_str) == Some("skip") {
        return None;
    }
    let url_template = map.get("url")?;
    if url_template.is_empty() {
        return None;
    }
    let url = url_template.replace("{query}", &percent_encode(query));
    let caption_base = map
        .get("caption")
        .cloned()
        .unwrap_or_else(|| "Web Search".to_string());
    let description = map
        .get("description")
        .cloned()
        .unwrap_or_else(|| url.clone());
    let runner = r11_search::RUNNER_PLUGIN_WEB.to_string();
    Some(r11_search::SearchGroup {
        runner: runner.clone(),
        items: vec![r11_search::SearchItem {
            id: 0,
            runner: runner.clone(),
            group: runner,
            caption: format!("{caption_base}: {query}"),
            description,
            image_path: "image://generalicon/search/web".to_string(),
            icon: "applications-internet".to_string(),
            data: url,
            match_id: "plugin_web_0".to_string(),
        }],
    })
}

/// Snapshot of discovered plugins and effective config for the UI manager.
pub fn plugin_entries(
    plugins: &[PluginDescriptor],
    config: &Config,
) -> Vec<r11_ui::PluginEntryView> {
    plugins
        .iter()
        .map(|plugin| {
            let id = &plugin.manifest.id;
            let enabled = config.plugins.get(id).copied().unwrap_or(plugin.enabled);
            let grants = config.plugin_grants.get(id);
            let capabilities = plugin
                .manifest
                .capabilities
                .iter()
                .map(|cap| {
                    let spec = cap.as_spec();
                    let granted = grants.map(|list| list.contains(&spec)).unwrap_or(false);
                    r11_ui::PluginCapabilityView { spec, granted }
                })
                .collect();
            r11_ui::PluginEntryView {
                id: id.clone(),
                name: plugin.manifest.name.clone(),
                version: plugin.manifest.version.clone(),
                kind: plugin.manifest.kind.as_str().to_string(),
                enabled,
                has_wasm: plugin.wasm_path.is_some() || plugin.embedded_wasm.is_some(),
                capabilities,
            }
        })
        .collect()
}

/// First image file (sorted) in a directory, for DE background fallback.
pub fn background_from_dir(dir: &Path) -> Option<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .collect();
    files.sort();
    files.into_iter().find(|path| {
        matches!(
            path.extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase())
                .as_deref(),
            Some("png" | "jpg" | "jpeg" | "svg")
        )
    })
}

/// Directory supplied by an enabled DE plugin with `read:` grant.
pub fn de_background_dir(plugins: &[PluginDescriptor], config: &Config) -> Option<PathBuf> {
    for id in desktop_plugin_order() {
        let Some((plugin, mut wasm)) = load_enabled_plugin(plugins, config, id) else {
            continue;
        };
        let request = encode_request(&[("kind", "de"), ("op", "background")]);
        let response = match wasm.exec_request(&request) {
            Ok(response) => response,
            Err(e) => {
                if std::env::var_os("R11_DEBUG").is_some() {
                    eprintln!("r11-launcher: {id} plugin: {e}");
                }
                continue;
            }
        };
        let Ok(map) = parse_key_values(&response) else {
            continue;
        };
        if map.get("status").map(String::as_str) == Some("skip") {
            continue;
        }
        let Some(dir) = map.get("dir") else {
            continue;
        };
        let dir_path = PathBuf::from(dir);
        if let Err(e) = r11_plugin::check_read_permission(&plugin, config, &dir_path) {
            if std::env::var_os("R11_DEBUG").is_some() {
                eprintln!("r11-launcher: {id} background grant: {e:?}");
            }
            continue;
        }
        return Some(dir_path);
    }
    None
}

/// Background image supplied by an enabled DE plugin with `read:` grant.
pub fn de_background_image(plugins: &[PluginDescriptor], config: &Config) -> Option<PathBuf> {
    let dir = de_background_dir(plugins, config)?;
    background_from_dir(&dir)
}

/// KLook viewer command for an image/document/video through `de-kde`.
pub fn de_klook_command(
    plugins: &[PluginDescriptor],
    config: &Config,
    path: &str,
) -> Option<Vec<String>> {
    let (plugin, mut wasm) = load_enabled_plugin(plugins, config, "de-kde")?;
    let request = encode_request(&[("kind", "de"), ("op", "klook")]);
    let response = match wasm.exec_request(&request) {
        Ok(response) => response,
        Err(e) => {
            if std::env::var_os("R11_DEBUG").is_some() {
                eprintln!("r11-launcher: de-kde plugin: {e}");
            }
            return None;
        }
    };
    match resolve_plugin_argv(&plugin, config, &response, path, None) {
        Ok(argv) => argv,
        Err(e) => {
            if std::env::var_os("R11_DEBUG").is_some() {
                eprintln!("r11-launcher: de-kde plugin: {e}");
            }
            None
        }
    }
}

pub fn cli_set_plugin_enabled(id: &str, enabled: bool) -> Result<String, String> {
    set_plugin_enabled_at(
        &crate::data::config_path(),
        &paths::plugin_dirs(),
        id,
        enabled,
    )
}

pub fn cli_set_plugin_grant(id: &str, cap: &str, grant: bool) -> Result<String, String> {
    set_plugin_grant_at(
        &crate::data::config_path(),
        &paths::plugin_dirs(),
        id,
        cap,
        grant,
    )
}

pub fn cli_import_rosa(source: &Path) -> Result<String, String> {
    import_rosa_file(&crate::data::config_path(), &paths::plugin_dirs(), source)
}

pub fn cli_menu_editor() -> Result<String, String> {
    let cfg = config_at(&crate::data::config_path());
    let (plugins, _errors) = discover_with_builtins(&paths::plugin_dirs(), &cfg);
    let argv = menu_editor_command(&plugins, &cfg)
        .ok_or_else(|| "de-kde plugin is disabled or run:kmenuedit is not granted".to_string())?;
    spawn_detached(&argv)?;
    Ok(format!("launched {}", argv.join(" ")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use r11_plugin::discover;

    const MEDIA_VIDEO_WAT: &str =
        include_str!("../../../plugins-src/extra-plugins/wat/media-video.wat");
    const PREVIEW_EXTRA_WAT: &str =
        include_str!("../../../plugins-src/extra-plugins/wat/preview-extra.wat");
    const IMPORT_ROSA_WAT: &str =
        include_str!("../../../plugins-src/extra-plugins/wat/import-rosa-launcher.wat");
    const DE_KDE_WAT: &str = include_str!("../../../plugins-src/extra-plugins/wat/de-kde.wat");
    const DE_GNOME_WAT: &str = include_str!("../../../plugins-src/extra-plugins/wat/de-gnome.wat");
    const SEARCH_EXTRA_WAT: &str =
        include_str!("../../../plugins-src/extra-plugins/wat/search-extra.wat");

    struct PluginTree {
        _tmp: Option<tempfile::TempDir>,
        root: PathBuf,
    }

    /// Use checked-in plugin binaries when present; otherwise build equivalent
    /// plugins from the text WAT sources so tests pass even if binary assets
    /// were skipped by source packaging.
    fn test_plugin_tree() -> PluginTree {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins");
        let ids = [
            "media-video",
            "preview-extra",
            "import-rosa-launcher",
            "de-kde",
            "de-gnome",
            "search-extra",
        ];
        if ids
            .iter()
            .all(|id| repo.join(id).join("plugin.wasm").is_file())
        {
            return PluginTree {
                _tmp: None,
                root: repo,
            };
        }
        let tmp = tempfile::tempdir().unwrap();
        for (id, kind, caps, wat_src) in [
            (
                "media-video",
                "action",
                "capabilities = [\"run:mpv\", \"run:ffplay\"]",
                MEDIA_VIDEO_WAT,
            ),
            (
                "preview-extra",
                "preview",
                "capabilities = [\"run:pdftoppm\", \"run:ffmpeg\"]",
                PREVIEW_EXTRA_WAT,
            ),
            (
                "import-rosa-launcher",
                "import",
                "capabilities = [\"read:/home\", \"config:write\"]",
                IMPORT_ROSA_WAT,
            ),
            (
                "de-kde",
                "de-integration",
                "capabilities = [\"run:kmenuedit\", \"run:klook\", \"read:/usr/share/backgrounds\", \"dbus:org.kde.ksmserver\", \"dbus:org.kde.screensaver\"]",
                DE_KDE_WAT,
            ),
            (
                "de-gnome",
                "de-integration",
                "capabilities = [\"read:/usr/share/backgrounds\", \"dbus:org.gnome.ScreenSaver\", \"dbus:org.gnome.SessionManager\"]",
                DE_GNOME_WAT,
            ),
            (
                "search-extra",
                "search-runner",
                "capabilities = [\"read:/usr/share/applications\"]",
                SEARCH_EXTRA_WAT,
            ),
        ] {
            let dir = tmp.path().join(id);
            std::fs::create_dir_all(&dir).unwrap();
            let manifest = std::fs::read_to_string(repo.join(id).join("plugin.toml"))
                .unwrap_or_else(|_| {
                    format!(
                        "id=\"{id}\"\nname=\"{id}\"\nversion=\"0.14.0\"\napi_version=1\nkind=\"{kind}\"\n{caps}\n"
                    )
                });
            std::fs::write(dir.join("plugin.toml"), manifest).unwrap();
            let wasm = wat::parse_str(wat_src).unwrap();
            std::fs::write(dir.join("plugin.wasm"), wasm).unwrap();
        }
        PluginTree {
            root: tmp.path().to_path_buf(),
            _tmp: Some(tmp),
        }
    }

    #[test]
    fn media_plugin_requires_grant_and_substitutes_path() {
        let tree = test_plugin_tree();
        let mut cfg = Config::default();
        cfg.plugins.insert("media-video".into(), true);
        let (plugins, errors) = discover(std::slice::from_ref(&tree.root), &cfg);
        assert!(errors.is_empty(), "{errors:?}");
        // No grant yet: the command is rejected by permissions.
        assert!(media_video_command(&plugins, &cfg, "/tmp/clip.mp4", "video/mp4").is_none());
        cfg.plugin_grants
            .insert("media-video".into(), vec!["run:mpv".into()]);
        let argv = media_video_command(&plugins, &cfg, "/tmp/my clip.mp4", "video/mp4")
            .expect("mpv command");
        assert_eq!(argv, ["mpv", "--", "/tmp/my clip.mp4"]);
        cfg.plugins.insert("media-video".into(), false);
        assert!(media_video_command(&plugins, &cfg, "/tmp/clip.mp4", "video/mp4").is_none());
    }

    #[test]
    fn preview_plugin_selects_pdf_and_video_commands() {
        let tree = test_plugin_tree();
        let mut cfg = Config::default();
        cfg.plugins.insert("preview-extra".into(), true);
        cfg.plugin_grants.insert(
            "preview-extra".into(),
            vec!["run:pdftoppm".into(), "run:ffmpeg".into()],
        );
        let (plugins, _) = discover(std::slice::from_ref(&tree.root), &cfg);
        let (plugin, mut wasm) =
            load_enabled_plugin(&plugins, &cfg, "preview-extra").expect("preview-extra plugin");
        let out = Path::new("/tmp/r11-test-preview");
        let pdf = preview_command(
            &plugin,
            &mut wasm,
            &cfg,
            "pdf",
            "/tmp/doc.pdf",
            "application/pdf",
            out,
        )
        .expect("pdf command");
        assert_eq!(pdf[0], "pdftoppm");
        assert!(pdf.contains(&"/tmp/doc.pdf".to_string()));
        assert!(pdf.contains(&"/tmp/r11-test-preview".to_string()));
        let video = preview_command(
            &plugin,
            &mut wasm,
            &cfg,
            "video",
            "/tmp/clip.mp4",
            "video/mp4",
            out,
        )
        .expect("video command");
        assert_eq!(video[0], "ffmpeg");
        assert!(video.iter().any(|a| a.ends_with("r11-test-preview.png")));
        // Missing grant is rejected.
        cfg.plugin_grants.get_mut("preview-extra").unwrap().pop();
        assert!(preview_command(
            &plugin,
            &mut wasm,
            &cfg,
            "video",
            "/tmp/clip.mp4",
            "video/mp4",
            out
        )
        .is_none());
    }

    #[test]
    fn de_plugins_resolve_session_actions_and_menu_editor() {
        let tree = test_plugin_tree();
        let mut cfg = Config::default();
        cfg.plugins.insert("de-kde".into(), true);
        let (plugins, errors) = discover(std::slice::from_ref(&tree.root), &cfg);
        assert!(errors.is_empty(), "{errors:?}");
        // No grants yet: actions are rejected.
        assert!(de_dbus_action(&plugins, &cfg, "de-kde", "lock").is_none());
        cfg.plugin_grants.insert(
            "de-kde".into(),
            vec![
                "dbus:org.kde.screensaver".into(),
                "dbus:org.kde.ksmserver".into(),
                "run:kmenuedit".into(),
            ],
        );
        assert!(de_background_dir(&plugins, &cfg).is_none());
        assert!(de_klook_command(&plugins, &cfg, "/tmp/pic.png").is_none());
        let lock = de_dbus_action(&plugins, &cfg, "de-kde", "lock").expect("kde lock");
        assert_eq!(lock.service, "org.kde.screensaver");
        assert_eq!(lock.path, "/ScreenSaver");
        assert_eq!(lock.interface, "org.freedesktop.ScreenSaver");
        assert_eq!(lock.method, "Lock");
        let logout = de_dbus_action(&plugins, &cfg, "de-kde", "logout").expect("kde logout");
        assert_eq!(logout.service, "org.kde.ksmserver");
        assert_eq!(logout.method, "logout");
        let menu = menu_editor_command(&plugins, &cfg).expect("menu editor command");
        assert_eq!(menu, ["kmenuedit"]);
        cfg.plugin_grants
            .get_mut("de-kde")
            .unwrap()
            .extend(["run:klook".into(), "read:/usr/share/backgrounds".into()]);
        assert_eq!(
            de_background_dir(&plugins, &cfg),
            Some(PathBuf::from("/usr/share/backgrounds"))
        );
        let klook = de_klook_command(&plugins, &cfg, "/tmp/pic.png").expect("klook command");
        assert_eq!(klook, ["klook", "/tmp/pic.png"]);

        cfg.plugins.insert("de-gnome".into(), true);
        cfg.plugin_grants.insert(
            "de-gnome".into(),
            vec![
                "dbus:org.gnome.ScreenSaver".into(),
                "dbus:org.gnome.SessionManager".into(),
            ],
        );
        let glock = de_dbus_action(&plugins, &cfg, "de-gnome", "lock").expect("gnome lock");
        assert_eq!(glock.service, "org.gnome.ScreenSaver");
        assert_eq!(glock.path, "/org/gnome/ScreenSaver");
        let glogout = de_dbus_action(&plugins, &cfg, "de-gnome", "logout").expect("gnome logout");
        assert_eq!(glogout.service, "org.gnome.SessionManager");
        assert_eq!(glogout.method, "Logout");
        cfg.plugins.insert("de-gnome".into(), false);
        assert!(de_dbus_action(&plugins, &cfg, "de-gnome", "lock").is_none());
    }

    #[test]
    fn search_extra_plugin_adds_web_group() {
        let tree = test_plugin_tree();
        let mut cfg = Config::default();
        cfg.plugins.insert("search-extra".into(), true);
        let (plugins, _) = discover(std::slice::from_ref(&tree.root), &cfg);
        assert!(search_extra_group(&plugins, &cfg, "   ").is_none());
        let group = search_extra_group(&plugins, &cfg, "fire fox").expect("web group");
        assert_eq!(group.runner, r11_search::RUNNER_PLUGIN_WEB);
        assert_eq!(group.items.len(), 1);
        assert_eq!(group.items[0].data, "https://duckduckgo.com/?q=fire%20fox");
        assert!(group.items[0].caption.contains("fire fox"));
        cfg.plugins.insert("search-extra".into(), false);
        assert!(search_extra_group(&plugins, &cfg, "fire").is_none());
    }

    #[test]
    fn background_dir_scan_and_grant_flow() {
        let dir = tempfile::tempdir().unwrap();
        assert!(background_from_dir(dir.path()).is_none());
        std::fs::write(dir.path().join("readme.txt"), "x").unwrap();
        std::fs::write(dir.path().join("b.jpg"), "x").unwrap();
        std::fs::write(dir.path().join("a.png"), "x").unwrap();
        assert_eq!(
            background_from_dir(dir.path()),
            Some(dir.path().join("a.png"))
        );
        // de-gnome background permission gate with the shipped plugin shape.
        let tree = test_plugin_tree();
        let mut cfg = Config::default();
        cfg.plugins.insert("de-gnome".into(), true);
        let (plugins, _) = discover(std::slice::from_ref(&tree.root), &cfg);
        assert!(de_background_dir(&plugins, &cfg).is_none());
        cfg.plugin_grants.insert(
            "de-gnome".into(),
            vec!["read:/usr/share/backgrounds".into()],
        );
        assert_eq!(
            de_background_dir(&plugins, &cfg),
            Some(PathBuf::from("/usr/share/backgrounds"))
        );
    }

    #[test]
    fn plugin_entries_reflect_config_and_grants() {
        let tree = test_plugin_tree();
        let mut cfg = Config::default();
        cfg.plugins.insert("media-video".into(), true);
        cfg.plugin_grants
            .insert("media-video".into(), vec!["run:mpv".into()]);
        let (plugins, _) = discover(std::slice::from_ref(&tree.root), &cfg);
        let entries = plugin_entries(&plugins, &cfg);
        let media = entries
            .iter()
            .find(|e| e.id == "media-video")
            .expect("media entry");
        assert!(media.enabled);
        assert!(media.has_wasm);
        assert!(
            media
                .capabilities
                .iter()
                .find(|c| c.spec == "run:mpv")
                .unwrap()
                .granted
        );
        assert!(
            !media
                .capabilities
                .iter()
                .find(|c| c.spec == "run:ffplay")
                .unwrap()
                .granted
        );
        let kde = entries
            .iter()
            .find(|e| e.id == "de-kde")
            .expect("kde entry");
        assert!(!kde.enabled);
        assert!(!kde.capabilities.is_empty());
    }

    #[test]
    fn plugin_management_updates_config_and_validates_capabilities() {
        let tmp = tempfile::tempdir().unwrap();
        let plugins_root = tmp.path().join("plugins");
        let plugin_dir = plugins_root.join("de-kde");
        std::fs::create_dir_all(&plugin_dir).unwrap();
        std::fs::write(
            plugin_dir.join("plugin.toml"),
            "id=\"de-kde\"\nname=\"KDE\"\nversion=\"0.14.0\"\nkind=\"de-integration\"\ncapabilities=[\"run:kmenuedit\"]\n",
        )
        .unwrap();
        let cfg_path = tmp.path().join("config.toml");
        let dirs = vec![plugins_root.clone()];
        assert!(set_plugin_enabled_at(&cfg_path, &dirs, "missing", true).is_err());
        let msg = set_plugin_enabled_at(&cfg_path, &dirs, "de-kde", true).unwrap();
        assert!(msg.contains("enabled"));
        let cfg = Config::load_from(&cfg_path).config;
        assert_eq!(cfg.plugins.get("de-kde"), Some(&true));
        // Undeclared capability is rejected.
        assert!(set_plugin_grant_at(&cfg_path, &dirs, "de-kde", "run:evil", true).is_err());
        let msg = set_plugin_grant_at(&cfg_path, &dirs, "de-kde", "run:kmenuedit", true).unwrap();
        assert!(msg.contains("granted"));
        let cfg = Config::load_from(&cfg_path).config;
        assert_eq!(
            cfg.plugin_grants.get("de-kde"),
            Some(&vec!["run:kmenuedit".to_string()])
        );
        set_plugin_grant_at(&cfg_path, &dirs, "de-kde", "run:kmenuedit", true).unwrap();
        let cfg = Config::load_from(&cfg_path).config;
        assert_eq!(cfg.plugin_grants.get("de-kde").map(Vec::len), Some(1));
        set_plugin_grant_at(&cfg_path, &dirs, "de-kde", "run:kmenuedit", false).unwrap();
        let cfg = Config::load_from(&cfg_path).config;
        assert!(!cfg.plugin_grants.contains_key("de-kde"));
        set_plugin_enabled_at(&cfg_path, &dirs, "de-kde", false).unwrap();
        let cfg = Config::load_from(&cfg_path).config;
        assert_eq!(cfg.plugins.get("de-kde"), Some(&false));
    }

    #[test]
    fn import_rosa_plugin_checks_permissions_and_imports_kconfig() {
        let tmp = tempfile::tempdir().unwrap();
        let plugins_root = tmp.path().join("plugins");
        let plugin_dir = plugins_root.join("import-rosa-launcher");
        std::fs::create_dir_all(&plugin_dir).unwrap();
        let home = tmp.path().join("home");
        std::fs::create_dir_all(&home).unwrap();
        let source = home.join("rosa-launcherrc");
        std::fs::write(
            &source,
            "[General]\nRecent applications=kate,firefox\nPinned recent applications=firefox\nBackground opacity=0.8\n[Stacks]\neditors=kate,kwrite\n[Apps positions]\nfirefox=1\n",
        )
        .unwrap();
        let cap_prefix = home.to_string_lossy().into_owned();
        std::fs::write(
            plugin_dir.join("plugin.toml"),
            format!(
                "id=\"import-rosa-launcher\"\nname=\"Import\"\nversion=\"0.14.0\"\nkind=\"import\"\ncapabilities=[\"read:{cap_prefix}\", \"config:write\"]\n"
            ),
        )
        .unwrap();
        let wasm = wat::parse_str(IMPORT_ROSA_WAT).unwrap();
        std::fs::write(plugin_dir.join("plugin.wasm"), wasm).unwrap();
        let cfg_path = tmp.path().join("config.toml");
        let dirs = vec![plugins_root.clone()];
        // Disabled plugin is rejected.
        assert!(import_rosa_file(&cfg_path, &dirs, &source).is_err());
        set_plugin_enabled_at(&cfg_path, &dirs, "import-rosa-launcher", true).unwrap();
        // Missing grants are rejected.
        assert!(import_rosa_file(&cfg_path, &dirs, &source).is_err());
        set_plugin_grant_at(
            &cfg_path,
            &dirs,
            "import-rosa-launcher",
            &format!("read:{cap_prefix}"),
            true,
        )
        .unwrap();
        set_plugin_grant_at(
            &cfg_path,
            &dirs,
            "import-rosa-launcher",
            "config:write",
            true,
        )
        .unwrap();
        let msg = import_rosa_file(&cfg_path, &dirs, &source).unwrap();
        assert!(msg.contains("2 recent apps"), "{msg}");
        let cfg = Config::load_from(&cfg_path).config;
        assert_eq!(cfg.recent_apps, ["kate", "firefox"]);
        assert_eq!(cfg.pinned_recent_apps, ["firefox"]);
        assert_eq!(
            cfg.stacks.get("editors").map(String::as_str),
            Some("kate,kwrite")
        );
        assert_eq!(cfg.icon_positions.get("firefox"), Some(&1));
        assert_eq!(cfg.background_opacity, 0.8);
        // A file outside the granted prefix is denied.
        let outside = tmp.path().join("outside.rc");
        std::fs::write(&outside, "[General]\n").unwrap();
        assert!(import_rosa_file(&cfg_path, &dirs, &outside).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn preview_command_runs_allowed_helper_and_decodes_output() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("fake-preview.sh");
        let png = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/clear.png");
        std::fs::write(
            &script,
            format!("#!/bin/sh\ncp '{}' \"$1.png\"\n", png.display()),
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let out = dir.path().join("out");
        let argv = vec![
            script.to_string_lossy().into_owned(),
            out.to_string_lossy().into_owned(),
        ];
        let img = run_preview_command(&argv, &out, Duration::from_secs(5)).expect("image");
        assert!(img.width > 0 && img.height > 0);
        assert!(!out.with_extension("png").exists());
        // Missing program fails cleanly.
        assert!(run_preview_command(
            &["/nonexistent/r11-program".into()],
            &out,
            Duration::from_millis(200)
        )
        .is_err());
    }
}
