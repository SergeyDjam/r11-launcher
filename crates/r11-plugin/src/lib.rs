//! Plugin foundation for r11-launcher.
//!
//! Version 0.1.0 provides the manifest format, capability model, discovery
//! registry and the pure-Rust social stub providers. The sandboxed WASM
//! execution host (`wasmi`) is scheduled for a later release; no FFI or
//! dynamic loading is ever used.

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};

use r11_config::Config;
use serde::{Deserialize, Serialize};

/// Version of the plugin manifest/API contract.
pub const PLUGIN_API_VERSION: u32 = 1;

/// Kinds of extensions a plugin can provide.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PluginKind {
    Social,
    SearchRunner,
    Preview,
    TimelineSource,
    DeIntegration,
    Action,
    Import,
}

impl PluginKind {
    pub fn as_str(self) -> &'static str {
        match self {
            PluginKind::Social => "social",
            PluginKind::SearchRunner => "search-runner",
            PluginKind::Preview => "preview",
            PluginKind::TimelineSource => "timeline-source",
            PluginKind::DeIntegration => "de-integration",
            PluginKind::Action => "action",
            PluginKind::Import => "import",
        }
    }
}

/// Permissions a plugin may request. Granted permissions are stored in the
/// launcher config (`plugin_grants`); network is denied by default.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Capability {
    ReadPath(String),
    RunProcess(String),
    DbusService(String),
    WriteConfig,
    Network,
}

impl Capability {
    /// Parse manifest capability strings such as `read:/usr/share/...`,
    /// `run:xdg-open`, `dbus:org.kde.KRunner`, `config:write`, `network`.
    pub fn parse(spec: &str) -> Result<Self, ManifestError> {
        let spec = spec.trim();
        if spec == "network" {
            return Ok(Capability::Network);
        }
        if spec == "config:write" {
            return Ok(Capability::WriteConfig);
        }
        if let Some(rest) = spec.strip_prefix("read:") {
            if rest.is_empty() {
                return Err(ManifestError::InvalidCapability(spec.to_string()));
            }
            return Ok(Capability::ReadPath(rest.to_string()));
        }
        if let Some(rest) = spec.strip_prefix("run:") {
            if rest.is_empty() {
                return Err(ManifestError::InvalidCapability(spec.to_string()));
            }
            return Ok(Capability::RunProcess(rest.to_string()));
        }
        if let Some(rest) = spec.strip_prefix("dbus:") {
            if rest.is_empty() {
                return Err(ManifestError::InvalidCapability(spec.to_string()));
            }
            return Ok(Capability::DbusService(rest.to_string()));
        }
        Err(ManifestError::InvalidCapability(spec.to_string()))
    }

    pub fn as_spec(&self) -> String {
        match self {
            Capability::ReadPath(p) => format!("read:{p}"),
            Capability::RunProcess(p) => format!("run:{p}"),
            Capability::DbusService(s) => format!("dbus:{s}"),
            Capability::WriteConfig => "config:write".to_string(),
            Capability::Network => "network".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestError {
    Parse(String),
    MissingField(&'static str),
    UnsupportedApiVersion(u32),
    InvalidCapability(String),
}

impl std::fmt::Display for ManifestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ManifestError::Parse(e) => write!(f, "invalid plugin.toml: {e}"),
            ManifestError::MissingField(field) => write!(f, "missing manifest field: {field}"),
            ManifestError::UnsupportedApiVersion(v) => {
                write!(f, "unsupported plugin API version {v}")
            }
            ManifestError::InvalidCapability(c) => write!(f, "invalid capability '{c}'"),
        }
    }
}

impl std::error::Error for ManifestError {}

/// Raw TOML representation of `plugin.toml`.
#[derive(Debug, Clone, Deserialize, Serialize)]
struct RawManifest {
    id: String,
    name: String,
    version: String,
    #[serde(default = "default_api_version")]
    api_version: u32,
    kind: String,
    #[serde(default)]
    capabilities: Vec<String>,
    #[serde(default)]
    icon: String,
}

fn default_api_version() -> u32 {
    PLUGIN_API_VERSION
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub api_version: u32,
    pub kind: PluginKind,
    pub capabilities: Vec<Capability>,
    pub icon: String,
}

impl PluginManifest {
    pub fn parse(text: &str) -> Result<Self, ManifestError> {
        let raw: RawManifest =
            toml::from_str(text).map_err(|e| ManifestError::Parse(e.to_string()))?;
        if raw.id.trim().is_empty() {
            return Err(ManifestError::MissingField("id"));
        }
        if raw.name.trim().is_empty() {
            return Err(ManifestError::MissingField("name"));
        }
        if raw.version.trim().is_empty() {
            return Err(ManifestError::MissingField("version"));
        }
        if raw.api_version != PLUGIN_API_VERSION {
            return Err(ManifestError::UnsupportedApiVersion(raw.api_version));
        }
        let kind = match raw.kind.as_str() {
            "social" => PluginKind::Social,
            "search-runner" => PluginKind::SearchRunner,
            "preview" => PluginKind::Preview,
            "timeline-source" => PluginKind::TimelineSource,
            "de-integration" => PluginKind::DeIntegration,
            "action" => PluginKind::Action,
            "import" => PluginKind::Import,
            other => return Err(ManifestError::Parse(format!("unknown kind '{other}'"))),
        };
        let mut capabilities = Vec::new();
        for cap in &raw.capabilities {
            capabilities.push(Capability::parse(cap)?);
        }
        Ok(Self {
            id: raw.id,
            name: raw.name,
            version: raw.version,
            api_version: raw.api_version,
            kind,
            capabilities,
            icon: raw.icon,
        })
    }

    pub fn from_file(path: &Path) -> Result<Self, ManifestError> {
        let text = fs::read_to_string(path)
            .map_err(|e| ManifestError::Parse(format!("cannot read {}: {e}", path.display())))?;
        Self::parse(&text)
    }
}

/// A discovered plugin on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginDescriptor {
    pub manifest: PluginManifest,
    pub dir: PathBuf,
    pub manifest_path: PathBuf,
    pub wasm_path: Option<PathBuf>,
    /// Embedded WASM bytes for built-in plugins (always available).
    pub embedded_wasm: Option<&'static [u8]>,
    pub enabled: bool,
    /// Requested capabilities not yet granted by config.
    pub ungranted: Vec<Capability>,
}

/// A manifest error encountered during discovery, kept for diagnostics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginLoadError {
    pub path: PathBuf,
    pub error: String,
}

/// Scan plugin directories for `plugin.toml` manifests, skipping invalid
/// plugins without failing.
pub fn discover(
    plugin_dirs: &[PathBuf],
    config: &Config,
) -> (Vec<PluginDescriptor>, Vec<PluginLoadError>) {
    let mut plugins: Vec<PluginDescriptor> = Vec::new();
    let mut errors = Vec::new();
    for dir in plugin_dirs {
        let Ok(rd) = fs::read_dir(dir) else {
            continue;
        };
        let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        entries.sort();
        for path in entries {
            let manifest_path = if path.is_dir() {
                path.join("plugin.toml")
            } else {
                continue;
            };
            if !manifest_path.is_file() {
                continue;
            }
            match PluginManifest::from_file(&manifest_path) {
                Ok(manifest) => {
                    // Earlier plugin directories take precedence (XDG order);
                    // the same repo directory may be reached via relative and
                    // absolute paths.
                    if plugins.iter().any(|p| p.manifest.id == manifest.id) {
                        continue;
                    }
                    let granted_specs = config
                        .plugin_grants
                        .get(&manifest.id)
                        .cloned()
                        .unwrap_or_default();
                    let ungranted: Vec<Capability> = manifest
                        .capabilities
                        .iter()
                        .filter(|c| !granted_specs.contains(&c.as_spec()))
                        .cloned()
                        .collect();
                    let wasm_path = {
                        let candidate = path.join("plugin.wasm");
                        candidate.is_file().then_some(candidate)
                    };
                    let enabled = config.plugins.get(&manifest.id).copied().unwrap_or(false);
                    plugins.push(PluginDescriptor {
                        manifest,
                        dir: path,
                        manifest_path,
                        wasm_path,
                        embedded_wasm: None,
                        enabled,
                        ungranted,
                    });
                }
                Err(e) => errors.push(PluginLoadError {
                    path: manifest_path,
                    error: e.to_string(),
                }),
            }
        }
    }
    (plugins, errors)
}

/// Built-in plugins compiled into the binary as fallback, so the plugin
/// manager/list and action plugins work even when no plugins directory was
/// installed next to the executable.
pub fn builtin_plugins(config: &Config) -> Vec<PluginDescriptor> {
    let entries: [(&str, &str, &[u8]); 7] = [
        (
            "social-stub",
            include_str!("../../../plugins/social-stub/plugin.toml"),
            include_bytes!("../../../plugins/social-stub/plugin.wasm"),
        ),
        (
            "media-video",
            include_str!("../../../plugins/media-video/plugin.toml"),
            include_bytes!("../../../plugins/media-video/plugin.wasm"),
        ),
        (
            "preview-extra",
            include_str!("../../../plugins/preview-extra/plugin.toml"),
            include_bytes!("../../../plugins/preview-extra/plugin.wasm"),
        ),
        (
            "import-rosa-launcher",
            include_str!("../../../plugins/import-rosa-launcher/plugin.toml"),
            include_bytes!("../../../plugins/import-rosa-launcher/plugin.wasm"),
        ),
        (
            "de-kde",
            include_str!("../../../plugins/de-kde/plugin.toml"),
            include_bytes!("../../../plugins/de-kde/plugin.wasm"),
        ),
        (
            "de-gnome",
            include_str!("../../../plugins/de-gnome/plugin.toml"),
            include_bytes!("../../../plugins/de-gnome/plugin.wasm"),
        ),
        (
            "search-extra",
            include_str!("../../../plugins/search-extra/plugin.toml"),
            include_bytes!("../../../plugins/search-extra/plugin.wasm"),
        ),
    ];
    let mut out = Vec::new();
    for (id, manifest_text, wasm) in entries {
        let Ok(manifest) = PluginManifest::parse(manifest_text) else {
            continue;
        };
        let granted_specs = config
            .plugin_grants
            .get(&manifest.id)
            .cloned()
            .unwrap_or_default();
        let ungranted: Vec<Capability> = manifest
            .capabilities
            .iter()
            .filter(|c| !granted_specs.contains(&c.as_spec()))
            .cloned()
            .collect();
        let enabled = config.plugins.get(&manifest.id).copied().unwrap_or(false);
        out.push(PluginDescriptor {
            manifest,
            dir: PathBuf::from(format!("<builtin>/{id}")),
            manifest_path: PathBuf::from(format!("<builtin>/{id}/plugin.toml")),
            wasm_path: None,
            embedded_wasm: Some(wasm),
            enabled,
            ungranted,
        });
    }
    out
}

/// Discover filesystem plugins and fill in missing built-ins from the binary.
pub fn discover_with_builtins(
    plugin_dirs: &[PathBuf],
    config: &Config,
) -> (Vec<PluginDescriptor>, Vec<PluginLoadError>) {
    let (mut plugins, errors) = discover(plugin_dirs, config);
    for builtin in builtin_plugins(config) {
        if !plugins.iter().any(|p| p.manifest.id == builtin.manifest.id) {
            plugins.push(builtin);
        }
    }
    (plugins, errors)
}

/// Result of a plugin capability check before executing an action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PermissionError {
    NotGranted(Capability),
    Disabled(String),
}

/// Check whether `plugin` has the capability granted in config and is
/// enabled.
pub fn check_permission(
    plugin: &PluginDescriptor,
    config: &Config,
    required: &Capability,
) -> Result<(), PermissionError> {
    let enabled = config
        .plugins
        .get(&plugin.manifest.id)
        .copied()
        .unwrap_or(plugin.enabled);
    if !enabled {
        return Err(PermissionError::Disabled(plugin.manifest.id.clone()));
    }
    let granted = config
        .plugin_grants
        .get(&plugin.manifest.id)
        .cloned()
        .unwrap_or_default();
    if granted.iter().any(|g| g == &required.as_spec()) {
        Ok(())
    } else {
        Err(PermissionError::NotGranted(required.clone()))
    }
}

/// Check process execution against the manifest and granted config.
/// `program` may be an absolute path; the capability may name either the full
/// string or the basename (e.g. `run:mpv` allows `/usr/bin/mpv`).
pub fn check_process_permission(
    plugin: &PluginDescriptor,
    config: &Config,
    program: &str,
) -> Result<(), PermissionError> {
    let enabled = config
        .plugins
        .get(&plugin.manifest.id)
        .copied()
        .unwrap_or(plugin.enabled);
    if !enabled {
        return Err(PermissionError::Disabled(plugin.manifest.id.clone()));
    }
    let base = Path::new(program)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(program);
    let declared = plugin
        .manifest
        .capabilities
        .iter()
        .find(|c| matches!(c, Capability::RunProcess(p) if p == program || p == base));
    let Some(cap) = declared else {
        return Err(PermissionError::NotGranted(Capability::RunProcess(
            program.to_string(),
        )));
    };
    check_permission(plugin, config, cap)
}

/// Check file read access against a manifest `read:<prefix>` capability and
/// its grant. A prefix matches the path itself or any path under it.
pub fn check_read_permission(
    plugin: &PluginDescriptor,
    config: &Config,
    path: &Path,
) -> Result<(), PermissionError> {
    let enabled = config
        .plugins
        .get(&plugin.manifest.id)
        .copied()
        .unwrap_or(plugin.enabled);
    if !enabled {
        return Err(PermissionError::Disabled(plugin.manifest.id.clone()));
    }
    let path_str = path.to_string_lossy();
    let declared = plugin.manifest.capabilities.iter().find(|c| {
        matches!(c, Capability::ReadPath(prefix) if {
            let base = prefix.trim_end_matches('/');
            base.is_empty()
                || path_str == prefix.as_str()
                || path_str.starts_with(&format!("{base}/"))
        })
    });
    let Some(cap) = declared else {
        return Err(PermissionError::NotGranted(Capability::ReadPath(
            path_str.into_owned(),
        )));
    };
    check_permission(plugin, config, cap)
}

/// Check a D-Bus service call against a manifest `dbus:<service>` capability
/// and its grant.
pub fn check_dbus_permission(
    plugin: &PluginDescriptor,
    config: &Config,
    service: &str,
) -> Result<(), PermissionError> {
    let enabled = config
        .plugins
        .get(&plugin.manifest.id)
        .copied()
        .unwrap_or(plugin.enabled);
    if !enabled {
        return Err(PermissionError::Disabled(plugin.manifest.id.clone()));
    }
    let declared = plugin
        .manifest
        .capabilities
        .iter()
        .find(|c| matches!(c, Capability::DbusService(s) if s == service));
    let Some(cap) = declared else {
        return Err(PermissionError::NotGranted(Capability::DbusService(
            service.to_string(),
        )));
    };
    check_permission(plugin, config, cap)
}

/// Parse the line-based `key=value` response protocol into a map.
pub fn parse_key_values(text: &str) -> Result<std::collections::BTreeMap<String, String>, String> {
    let mut out = std::collections::BTreeMap::new();
    for raw in text.lines() {
        let line = raw.trim_end_matches('\r');
        if line.trim().is_empty() {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(format!("invalid response line: {line}"));
        };
        out.insert(key.trim().to_string(), value.to_string());
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Social stub providers (pure Rust, no network requests, no OAuth/tokens).

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SocialState {
    /// Social networks are intentionally stubbed in r11-launcher 0.1.0.
    NotImplemented,
}

/// Social provider trait (future WASM host and built-in stubs implement it).
pub trait SocialProvider {
    fn id(&self) -> &str;
    fn display_name(&self) -> &str;
    fn icon(&self) -> &str;
    fn state(&self) -> SocialState;
    fn login(&mut self) -> Result<(), String>;
    fn logout(&mut self) -> Result<(), String>;
}

/// Stub provider for a social network. Never performs network I/O.
#[derive(Debug, Clone)]
pub struct SocialStub {
    id: &'static str,
    name: &'static str,
    icon: &'static str,
}

impl SocialStub {
    pub const fn new(id: &'static str, name: &'static str, icon: &'static str) -> Self {
        Self { id, name, icon }
    }
}

impl SocialProvider for SocialStub {
    fn id(&self) -> &str {
        self.id
    }
    fn display_name(&self) -> &str {
        self.name
    }
    fn icon(&self) -> &str {
        self.icon
    }
    fn state(&self) -> SocialState {
        SocialState::NotImplemented
    }
    fn login(&mut self) -> Result<(), String> {
        Err("social networks are not implemented in this build".to_string())
    }
    fn logout(&mut self) -> Result<(), String> {
        Ok(())
    }
}

/// Built-in social network stubs matching the reference UI entries.
pub fn social_stubs() -> Vec<SocialStub> {
    vec![
        SocialStub::new("vkontakte", "VKontakte", "vk"),
        SocialStub::new("facebook", "Facebook", "facebook"),
    ]
}

// ---------------------------------------------------------------------------
// Sandboxed WASM plugin host (wasmi, pure Rust, no FFI).
//
// ABI v1 (exports only, no host imports):
//   r11_api_version() -> i32          must equal PLUGIN_API_VERSION
//   r11_call(op: i32) -> i32          operation dispatch
//   memory                            exported linear memory
//   r11_message_ptr()/r11_message_len() -> i32   optional UTF-8 status message
//
// No imports are linked into plugin modules in v1, so a plugin has no access
// to the file system, network, environment or host functions. Each call
// resets the fuel budget; exceeding the budget or trapping disables the call.

pub const PLUGIN_FUEL_LIMIT: u64 = 1_000_000;
pub const OP_PING: i32 = 0;
pub const OP_SOCIAL_STATE: i32 = 1;
pub const OP_SOCIAL_LOGIN: i32 = 2;
pub const OP_SOCIAL_LOGOUT: i32 = 3;
/// Structured text request/response operation (ABI v1 extension).
pub const OP_EXEC_REQUEST: i32 = 16;
/// Maximum request/response size exchanged through plugin memory.
pub const MAX_REQUEST_BYTES: usize = 64 * 1024;
pub const MAX_RESPONSE_BYTES: usize = 256 * 1024;

/// Structured result returned by action plugins (e.g. media-video,
/// preview-extra) over the ABI v1 text protocol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginExec {
    /// Command line template; `{path}` / `{out}` placeholders are substituted
    /// by the host after capability checks.
    Command(Vec<String>),
    /// Plugin declines to handle the request.
    Skip,
}

/// Parse the key=value response protocol:
/// `status=skip` or `argv=<program>` followed by `arg=<value>` lines.
pub fn parse_exec_response(text: &str) -> Result<PluginExec, String> {
    let mut program: Option<String> = None;
    let mut args: Vec<String> = Vec::new();
    for raw in text.lines() {
        let line = raw.trim_end_matches('\r');
        if line.trim().is_empty() {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(format!("invalid response line: {line}"));
        };
        match key {
            "status" if value == "skip" => return Ok(PluginExec::Skip),
            "status" => {}
            "argv" => program = Some(value.to_string()),
            "arg" => args.push(value.to_string()),
            _ => {}
        }
    }
    match program {
        Some(p) if !p.is_empty() => {
            let mut argv = vec![p];
            argv.append(&mut args);
            Ok(PluginExec::Command(argv))
        }
        _ => Err("plugin response has no argv".into()),
    }
}

/// Encode a key=value request; values must not contain newlines.
pub fn encode_request(lines: &[(&str, &str)]) -> String {
    let mut out = String::new();
    for (k, v) in lines {
        out.push_str(k);
        out.push('=');
        out.push_str(&v.replace(['\n', '\r'], " "));
        out.push('\n');
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginRuntimeError {
    MissingWasm,
    Io(String),
    Module(String),
    Instantiation(String),
    VersionMismatch(i32),
    Export(String),
    Trap(String),
    Protocol(String),
}

impl std::fmt::Display for PluginRuntimeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PluginRuntimeError::MissingWasm => write!(f, "plugin.wasm is missing"),
            PluginRuntimeError::Io(e) => write!(f, "cannot read plugin.wasm: {e}"),
            PluginRuntimeError::Module(e) => write!(f, "invalid WASM module: {e}"),
            PluginRuntimeError::Instantiation(e) => write!(f, "cannot instantiate plugin: {e}"),
            PluginRuntimeError::VersionMismatch(v) => {
                write!(f, "plugin ABI version mismatch: {v}")
            }
            PluginRuntimeError::Export(e) => write!(f, "missing/invalid export: {e}"),
            PluginRuntimeError::Trap(e) => write!(f, "plugin trapped: {e}"),
            PluginRuntimeError::Protocol(e) => write!(f, "plugin protocol error: {e}"),
        }
    }
}

impl std::error::Error for PluginRuntimeError {}

struct HostState;

/// An instantiated, sandboxed WASM plugin.
pub struct WasmPlugin {
    manifest: PluginManifest,
    store: wasmi::Store<HostState>,
    instance: wasmi::Instance,
    memory: wasmi::Memory,
    fuel_limit: u64,
}

impl WasmPlugin {
    /// Validate and instantiate `plugin.wasm` for a discovered plugin.
    pub fn load(descriptor: &PluginDescriptor) -> Result<Self, PluginRuntimeError> {
        Self::load_with_fuel(descriptor, PLUGIN_FUEL_LIMIT)
    }

    pub fn load_with_fuel(
        descriptor: &PluginDescriptor,
        fuel_limit: u64,
    ) -> Result<Self, PluginRuntimeError> {
        let bytes: Vec<u8> = if let Some(wasm_path) = &descriptor.wasm_path {
            fs::read(wasm_path).map_err(|e| PluginRuntimeError::Io(e.to_string()))?
        } else if let Some(bytes) = descriptor.embedded_wasm {
            bytes.to_vec()
        } else {
            return Err(PluginRuntimeError::MissingWasm);
        };
        let mut config = wasmi::Config::default();
        config.consume_fuel(true);
        let engine = wasmi::Engine::new(&config);
        let module = wasmi::Module::new(&engine, &bytes[..])
            .map_err(|e| PluginRuntimeError::Module(e.to_string()))?;
        let mut store = wasmi::Store::new(&engine, HostState);
        store
            .set_fuel(fuel_limit)
            .map_err(|e| PluginRuntimeError::Instantiation(e.to_string()))?;
        let linker = wasmi::Linker::<HostState>::new(&engine);
        let instance_pre = linker
            .instantiate(&mut store, &module)
            .map_err(|e| PluginRuntimeError::Instantiation(e.to_string()))?;
        let instance = instance_pre
            .start(&mut store)
            .map_err(|e| PluginRuntimeError::Instantiation(e.to_string()))?;

        let version_fn = instance
            .get_typed_func::<(), i32>(&store, "r11_api_version")
            .map_err(|_| PluginRuntimeError::Export("r11_api_version".into()))?;
        store
            .set_fuel(fuel_limit)
            .map_err(|e| PluginRuntimeError::Trap(e.to_string()))?;
        let version = version_fn
            .call(&mut store, ())
            .map_err(|e| PluginRuntimeError::Trap(e.to_string()))?;
        if version != PLUGIN_API_VERSION as i32 {
            return Err(PluginRuntimeError::VersionMismatch(version));
        }
        let _call_fn = instance
            .get_typed_func::<i32, i32>(&store, "r11_call")
            .map_err(|_| PluginRuntimeError::Export("r11_call".into()))?;
        let memory = instance
            .get_memory(&store, "memory")
            .ok_or_else(|| PluginRuntimeError::Export("memory".into()))?;

        Ok(Self {
            manifest: descriptor.manifest.clone(),
            store,
            instance,
            memory,
            fuel_limit,
        })
    }

    pub fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }

    /// Invoke `r11_call(op)` with a fresh fuel budget.
    pub fn call(&mut self, op: i32) -> Result<i32, PluginRuntimeError> {
        self.store
            .set_fuel(self.fuel_limit)
            .map_err(|e| PluginRuntimeError::Trap(e.to_string()))?;
        let func = self
            .instance
            .get_typed_func::<i32, i32>(&self.store, "r11_call")
            .map_err(|_| PluginRuntimeError::Export("r11_call".into()))?;
        func.call(&mut self.store, op)
            .map_err(|e| PluginRuntimeError::Trap(e.to_string()))
    }

    /// Optional UTF-8 status message exported by the plugin.
    pub fn message(&mut self) -> Result<Option<String>, PluginRuntimeError> {
        let ptr_fn = match self
            .instance
            .get_typed_func::<(), i32>(&self.store, "r11_message_ptr")
        {
            Ok(f) => f,
            Err(_) => return Ok(None),
        };
        let len_fn = match self
            .instance
            .get_typed_func::<(), i32>(&self.store, "r11_message_len")
        {
            Ok(f) => f,
            Err(_) => return Ok(None),
        };
        self.store
            .set_fuel(self.fuel_limit)
            .map_err(|e| PluginRuntimeError::Trap(e.to_string()))?;
        let ptr = ptr_fn
            .call(&mut self.store, ())
            .map_err(|e| PluginRuntimeError::Trap(e.to_string()))?;
        let len = len_fn
            .call(&mut self.store, ())
            .map_err(|e| PluginRuntimeError::Trap(e.to_string()))?;
        if ptr < 0 || len < 0 {
            return Err(PluginRuntimeError::Protocol(
                "negative message pointer/length".into(),
            ));
        }
        let start = ptr as usize;
        let end = start
            .checked_add(len as usize)
            .ok_or_else(|| PluginRuntimeError::Protocol("message range overflow".into()))?;
        let data = self.memory.data(&self.store);
        let slice = data
            .get(start..end)
            .ok_or_else(|| PluginRuntimeError::Protocol("message out of bounds".into()))?;
        Ok(Some(String::from_utf8_lossy(slice).into_owned()))
    }

    pub fn ping(&mut self) -> Result<i32, PluginRuntimeError> {
        self.call(OP_PING)
    }

    pub fn social_state(&mut self) -> Result<SocialState, PluginRuntimeError> {
        match self.call(OP_SOCIAL_STATE)? {
            1 => Ok(SocialState::NotImplemented),
            other => Err(PluginRuntimeError::Protocol(format!(
                "unknown social state code {other}"
            ))),
        }
    }

    pub fn social_login(&mut self) -> Result<bool, PluginRuntimeError> {
        Ok(self.call(OP_SOCIAL_LOGIN)? != 0)
    }

    pub fn social_logout(&mut self) -> Result<bool, PluginRuntimeError> {
        Ok(self.call(OP_SOCIAL_LOGOUT)? != 0)
    }

    /// Whether the plugin implements the optional structured text ABI.
    pub fn supports_requests(&self) -> bool {
        let has = |name: &str| {
            self.instance
                .get_typed_func::<(), i32>(&self.store, name)
                .is_ok()
        };
        has("r11_request_ptr")
            && has("r11_request_cap")
            && has("r11_response_ptr")
            && has("r11_response_len")
    }

    fn call_i32_export(&mut self, name: &str) -> Result<i32, PluginRuntimeError> {
        let func = self
            .instance
            .get_typed_func::<(), i32>(&self.store, name)
            .map_err(|_| PluginRuntimeError::Export(name.into()))?;
        self.store
            .set_fuel(self.fuel_limit)
            .map_err(|e| PluginRuntimeError::Trap(e.to_string()))?;
        func.call(&mut self.store, ())
            .map_err(|e| PluginRuntimeError::Trap(e.to_string()))
    }

    /// Structured text call: the host writes `request` into the plugin's
    /// request buffer before invoking `r11_call(op)` and reads the response
    /// buffer afterwards. All pointers/lengths are bounds-checked; no host
    /// imports are linked. Returns `(status, response)`.
    pub fn call_request(
        &mut self,
        op: i32,
        request: &str,
    ) -> Result<(i32, String), PluginRuntimeError> {
        if request.len() > MAX_REQUEST_BYTES {
            return Err(PluginRuntimeError::Protocol(format!(
                "request too large ({} > {MAX_REQUEST_BYTES})",
                request.len()
            )));
        }
        let req_ptr = self.call_i32_export("r11_request_ptr")?;
        let req_cap = self.call_i32_export("r11_request_cap")?;
        if req_ptr < 0 || req_cap < 0 {
            return Err(PluginRuntimeError::Protocol(
                "negative request pointer/capacity".into(),
            ));
        }
        let capacity = (req_cap as usize).min(MAX_REQUEST_BYTES);
        if request.len() > capacity {
            return Err(PluginRuntimeError::Protocol(format!(
                "request exceeds plugin buffer ({} > {capacity})",
                request.len()
            )));
        }
        let start = req_ptr as usize;
        let end = start
            .checked_add(request.len())
            .ok_or_else(|| PluginRuntimeError::Protocol("request range overflow".into()))?;
        {
            let data = self.memory.data_mut(&mut self.store);
            let slice = data
                .get_mut(start..end)
                .ok_or_else(|| PluginRuntimeError::Protocol("request out of bounds".into()))?;
            slice.copy_from_slice(request.as_bytes());
        }
        let status = self.call(op)?;
        let resp_ptr = self.call_i32_export("r11_response_ptr")?;
        let resp_len = self.call_i32_export("r11_response_len")?;
        if resp_ptr < 0 || resp_len < 0 {
            return Err(PluginRuntimeError::Protocol(
                "negative response pointer/length".into(),
            ));
        }
        let len = resp_len as usize;
        if len > MAX_RESPONSE_BYTES {
            return Err(PluginRuntimeError::Protocol(format!(
                "response too large ({len} > {MAX_RESPONSE_BYTES})"
            )));
        }
        let start = resp_ptr as usize;
        let end = start
            .checked_add(len)
            .ok_or_else(|| PluginRuntimeError::Protocol("response range overflow".into()))?;
        let data = self.memory.data(&self.store);
        let slice = data
            .get(start..end)
            .ok_or_else(|| PluginRuntimeError::Protocol("response out of bounds".into()))?;
        Ok((status, String::from_utf8_lossy(slice).into_owned()))
    }

    /// Call `OP_EXEC_REQUEST` and require status 0.
    pub fn exec_request(&mut self, request: &str) -> Result<String, PluginRuntimeError> {
        let (status, response) = self.call_request(OP_EXEC_REQUEST, request)?;
        if status == 0 {
            Ok(response)
        } else {
            Err(PluginRuntimeError::Protocol(format!(
                "plugin request failed with status {status}: {}",
                response.trim()
            )))
        }
    }
}

#[cfg(test)]
mod wasm_tests {
    use super::*;

    fn make_descriptor(dir: &Path, wasm: &[u8]) -> PluginDescriptor {
        let plugin_dir = dir.join("test");
        fs::create_dir_all(&plugin_dir).unwrap();
        fs::write(
            plugin_dir.join("plugin.toml"),
            "id=\"test\"\nname=\"Test\"\nversion=\"0.3.0\"\napi_version=1\nkind=\"social\"\n",
        )
        .unwrap();
        fs::write(plugin_dir.join("plugin.wasm"), wasm).unwrap();
        let mut cfg = Config::default();
        cfg.plugins.insert("test".into(), true);
        let (mut plugins, errors) = discover(&[dir.to_path_buf()], &cfg);
        assert!(errors.is_empty(), "{errors:?}");
        plugins.remove(0)
    }

    #[test]
    fn sandboxed_plugin_calls_and_message() {
        let wat = r#"(module
            (memory (export "memory") 1)
            (data (i32.const 0) "stub ready")
            (func (export "r11_api_version") (result i32) i32.const 1)
            (func (export "r11_call") (param i32) (result i32) local.get 0)
            (func (export "r11_message_ptr") (result i32) i32.const 0)
            (func (export "r11_message_len") (result i32) i32.const 10)
        )"#;
        let wasm = wat::parse_str(wat).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let desc = make_descriptor(dir.path(), &wasm);
        let mut plugin = WasmPlugin::load(&desc).unwrap();
        assert_eq!(plugin.ping().unwrap(), OP_PING);
        assert_eq!(plugin.social_state().unwrap(), SocialState::NotImplemented);
        assert_eq!(plugin.message().unwrap().as_deref(), Some("stub ready"));
    }

    #[test]
    fn rejects_version_mismatch_missing_wasm_and_imports() {
        let wasm = wat::parse_str(r#"(module (memory (export "memory") 1) (func (export "r11_api_version") (result i32) i32.const 2) (func (export "r11_call") (param i32) (result i32) i32.const 0))"#).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let desc = make_descriptor(dir.path(), &wasm);
        assert_eq!(
            WasmPlugin::load(&desc).err(),
            Some(PluginRuntimeError::VersionMismatch(2))
        );

        // Missing wasm file.
        let dir2 = tempfile::tempdir().unwrap();
        let plugin_dir2 = dir2.path().join("no-wasm");
        fs::create_dir_all(&plugin_dir2).unwrap();
        fs::write(
            plugin_dir2.join("plugin.toml"),
            "id=\"no-wasm\"\nname=\"No\"\nversion=\"1\"\nkind=\"action\"\n",
        )
        .unwrap();
        let cfg = Config::default();
        let (plugins, _) = discover(&[dir2.path().to_path_buf()], &cfg);
        assert_eq!(
            WasmPlugin::load(&plugins[0]).err(),
            Some(PluginRuntimeError::MissingWasm)
        );

        // Plugin importing a host function cannot be instantiated (no imports linked).
        let wasm = wat::parse_str(r#"(module (import "env" "evil" (func $e)) (memory (export "memory") 1) (func (export "r11_api_version") (result i32) i32.const 1) (func (export "r11_call") (param i32) (result i32) call $e i32.const 0))"#).unwrap();
        let dir3 = tempfile::tempdir().unwrap();
        let desc = make_descriptor(dir3.path(), &wasm);
        assert!(matches!(
            WasmPlugin::load(&desc),
            Err(PluginRuntimeError::Instantiation(_))
        ));
    }

    #[test]
    fn shipped_social_stub_wasm_is_sandboxed_stub() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins");
        let mut cfg = Config::default();
        cfg.plugins.insert("social-stub".into(), true);
        let (plugins, errors) = discover(&[root], &cfg);
        assert!(errors.is_empty(), "{errors:?}");
        let stub = plugins
            .iter()
            .find(|p| p.manifest.id == "social-stub")
            .expect("social-stub manifest");
        assert!(stub.wasm_path.is_some(), "plugin.wasm must be present");
        let mut wasm = WasmPlugin::load(stub).expect("stub loads");
        assert_eq!(wasm.ping().unwrap(), 42);
        assert_eq!(wasm.social_state().unwrap(), SocialState::NotImplemented);
        assert!(!wasm.social_login().unwrap());
        assert!(wasm.social_logout().unwrap());
        let msg = wasm.message().unwrap().unwrap_or_default();
        assert!(msg.contains("not implemented"), "message: {msg}");
    }

    #[test]
    fn builtin_plugins_list_and_load_embedded_wasm() {
        let cfg = Config::default();
        let builtins = builtin_plugins(&cfg);
        assert_eq!(builtins.len(), 7);
        for p in &builtins {
            assert!(
                p.embedded_wasm.is_some(),
                "{} missing embedded wasm",
                p.manifest.id
            );
        }
        let media = builtins
            .iter()
            .find(|p| p.manifest.id == "media-video")
            .unwrap();
        let mut wasm = WasmPlugin::load(media).expect("builtin wasm loads without files");
        assert!(wasm.supports_requests());
        let response = wasm
            .exec_request("kind=video\naction=media\npath=/tmp/a.mp4\n")
            .unwrap();
        assert!(response.contains("argv=mpv"));
        // discover_with_builtins keeps filesystem plugins and fills missing ids.
        let tmp = tempfile::tempdir().unwrap();
        let (merged, errors) = discover_with_builtins(&[tmp.path().to_path_buf()], &cfg);
        assert!(errors.is_empty());
        assert_eq!(merged.len(), 7);
    }

    #[test]
    fn fuel_limit_stops_infinite_loop() {
        let wasm = wat::parse_str(r#"(module (memory (export "memory") 1) (func (export "r11_api_version") (result i32) i32.const 1) (func (export "r11_call") (param i32) (result i32) (loop $l br $l) i32.const 0))"#).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let desc = make_descriptor(dir.path(), &wasm);
        let mut plugin = WasmPlugin::load_with_fuel(&desc, 10_000).unwrap();
        assert!(matches!(plugin.ping(), Err(PluginRuntimeError::Trap(_))));
    }

    #[test]
    fn structured_request_response_and_bounds() {
        let response = "argv=echo\narg={path}\n";
        let escaped = response.replace('\n', "\\n");
        let wat = format!(
            r#"(module
  (memory (export "memory") 1)
  (data (i32.const 512) "{escaped}")
  (func (export "r11_api_version") (result i32) i32.const 1)
  (func (export "r11_call") (param i32) (result i32) i32.const 0)
  (func (export "r11_request_ptr") (result i32) i32.const 256)
  (func (export "r11_request_cap") (result i32) i32.const 128)
  (func (export "r11_response_ptr") (result i32) i32.const 512)
  (func (export "r11_response_len") (result i32) i32.const {len})
)"#,
            len = response.len()
        );
        let wasm = wat::parse_str(&wat).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let desc = make_descriptor(dir.path(), &wasm);
        let mut plugin = WasmPlugin::load(&desc).unwrap();
        assert!(plugin.supports_requests());
        assert_eq!(plugin.exec_request("action=test\n").unwrap(), response);
        let (status, text) = plugin.call_request(OP_PING, "hello").unwrap();
        assert_eq!(status, 0);
        assert_eq!(text, response);
        let too_long = "x".repeat(129);
        assert!(matches!(
            plugin.exec_request(&too_long),
            Err(PluginRuntimeError::Protocol(_))
        ));

        // Out-of-bounds response pointer is rejected.
        let wat = r#"(module
  (memory (export "memory") 1)
  (func (export "r11_api_version") (result i32) i32.const 1)
  (func (export "r11_call") (param i32) (result i32) i32.const 0)
  (func (export "r11_request_ptr") (result i32) i32.const 256)
  (func (export "r11_request_cap") (result i32) i32.const 16)
  (func (export "r11_response_ptr") (result i32) i32.const 65530)
  (func (export "r11_response_len") (result i32) i32.const 64)
)"#;
        let wasm = wat::parse_str(wat).unwrap();
        let dir2 = tempfile::tempdir().unwrap();
        let desc2 = make_descriptor(dir2.path(), &wasm);
        let mut plugin2 = WasmPlugin::load(&desc2).unwrap();
        assert!(matches!(
            plugin2.exec_request("x"),
            Err(PluginRuntimeError::Protocol(_))
        ));
    }

    #[test]
    fn response_protocol_parsing() {
        assert_eq!(
            parse_exec_response("argv=mpv\narg=--\narg={path}\n").unwrap(),
            PluginExec::Command(vec!["mpv".into(), "--".into(), "{path}".into()])
        );
        assert_eq!(
            parse_exec_response("status=skip\n").unwrap(),
            PluginExec::Skip
        );
        assert!(parse_exec_response("status=ok\n").is_err());
        assert!(parse_exec_response("garbage").is_err());
        let req = encode_request(&[("kind", "video"), ("path", "/tmp/a\nb")]);
        assert_eq!(req, "kind=video\npath=/tmp/a b\n");
        let kv = parse_key_values("status=ok\nservice=org.kde.screensaver\npath=/ScreenSaver\n")
            .unwrap();
        assert_eq!(kv.get("status").map(String::as_str), Some("ok"));
        assert_eq!(
            kv.get("service").map(String::as_str),
            Some("org.kde.screensaver")
        );
        assert!(parse_key_values("broken").is_err());
    }

    const MEDIA_VIDEO_WAT: &str =
        include_str!("../../../plugins-src/extra-plugins/wat/media-video.wat");
    const PREVIEW_EXTRA_WAT: &str =
        include_str!("../../../plugins-src/extra-plugins/wat/preview-extra.wat");

    /// Use the checked-in plugin tree when its WASM files are present;
    /// otherwise generate equivalent temp plugins from the text WAT sources
    /// so the test is independent of whether binary files survived packaging.
    fn action_plugin_tree() -> (Option<tempfile::TempDir>, PathBuf) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins");
        let present = ["media-video", "preview-extra"]
            .iter()
            .all(|id| root.join(id).join("plugin.wasm").is_file());
        if present {
            return (None, root);
        }
        let dir = tempfile::tempdir().unwrap();
        let new_root = dir.path().to_path_buf();
        for (id, wat_src) in [
            ("media-video", MEDIA_VIDEO_WAT),
            ("preview-extra", PREVIEW_EXTRA_WAT),
        ] {
            let plugin_dir = new_root.join(id);
            fs::create_dir_all(&plugin_dir).unwrap();
            let manifest_path = root.join(id).join("plugin.toml");
            let manifest = fs::read_to_string(&manifest_path).unwrap_or_else(|_| {
                format!(
                    "id=\"{id}\"\nname=\"{id}\"\nversion=\"0.14.0\"\napi_version=1\nkind=\"action\"\n"
                )
            });
            fs::write(plugin_dir.join("plugin.toml"), manifest).unwrap();
            let wasm = wat::parse_str(wat_src).unwrap();
            fs::write(plugin_dir.join("plugin.wasm"), wasm).unwrap();
        }
        (Some(dir), new_root)
    }

    #[test]
    fn shipped_action_plugins_load_and_respond() {
        let (_tmp, root) = action_plugin_tree();
        let mut cfg = Config::default();
        cfg.plugins.insert("media-video".into(), true);
        cfg.plugins.insert("preview-extra".into(), true);
        let (plugins, errors) = discover(&[root], &cfg);
        assert!(errors.is_empty(), "{errors:?}");
        let media = plugins
            .iter()
            .find(|p| p.manifest.id == "media-video")
            .expect("media-video manifest");
        assert!(media.wasm_path.is_some());
        let mut media_wasm = WasmPlugin::load(media).expect("media-video loads");
        assert!(media_wasm.supports_requests());
        assert_eq!(media_wasm.ping().unwrap(), 0);
        let resp = media_wasm
            .exec_request("kind=video\naction=media\npath=/tmp/x.mp4\n")
            .unwrap();
        assert_eq!(
            parse_exec_response(&resp).unwrap(),
            PluginExec::Command(vec!["mpv".into(), "--".into(), "{path}".into()])
        );
        let cap = Capability::RunProcess("mpv".into());
        assert_eq!(
            check_process_permission(media, &cfg, "/usr/bin/mpv"),
            Err(PermissionError::NotGranted(cap.clone()))
        );
        cfg.plugin_grants
            .insert("media-video".into(), vec![cap.as_spec()]);
        assert_eq!(
            check_process_permission(media, &cfg, "/usr/bin/mpv"),
            Ok(())
        );

        let preview = plugins
            .iter()
            .find(|p| p.manifest.id == "preview-extra")
            .expect("preview-extra manifest");
        let mut preview_wasm = WasmPlugin::load(preview).expect("preview-extra loads");
        let pdf = preview_wasm
            .exec_request("kind=pdf\naction=preview\npath=/tmp/a.pdf\n")
            .unwrap();
        let PluginExec::Command(pdf_argv) = parse_exec_response(&pdf).unwrap() else {
            panic!("pdf command expected");
        };
        assert_eq!(pdf_argv[0], "pdftoppm");
        assert!(pdf_argv.contains(&"{out}".to_string()));
        let video = preview_wasm
            .exec_request("kind=video\naction=preview\npath=/tmp/a.mp4\n")
            .unwrap();
        let PluginExec::Command(video_argv) = parse_exec_response(&video).unwrap() else {
            panic!("video command expected");
        };
        assert_eq!(video_argv[0], "ffmpeg");
        assert!(video_argv.contains(&"{out}.png".to_string()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_parses_and_validates() {
        let manifest = PluginManifest::parse(
            r#"
id = "de-kde"
name = "KDE Integration"
version = "0.1.0"
api_version = 1
kind = "de-integration"
icon = "kde"
capabilities = ["run:kmenuedit", "dbus:org.kde.KRunner", "read:/usr/share/backgrounds", "config:write"]
"#,
        )
        .unwrap();
        assert_eq!(manifest.kind, PluginKind::DeIntegration);
        assert_eq!(manifest.capabilities.len(), 4);
        assert_eq!(
            manifest.capabilities[0],
            Capability::RunProcess("kmenuedit".into())
        );
        assert!(matches!(
            PluginManifest::parse(
                "id=\"x\"\nname=\"X\"\nversion=\"1\"\napi_version=99\nkind=\"action\""
            ),
            Err(ManifestError::UnsupportedApiVersion(99))
        ));
        assert!(matches!(
            PluginManifest::parse(
                "id=\"x\"\nname=\"X\"\nversion=\"1\"\nkind=\"action\"\ncapabilities=[\"evil:all\"]"
            ),
            Err(ManifestError::InvalidCapability(_))
        ));
        assert!(
            PluginManifest::parse("id=\"\"\nname=\"X\"\nversion=\"1\"\nkind=\"action\"").is_err()
        );
    }

    #[test]
    fn discovery_skips_invalid_and_checks_permissions() {
        let dir = tempfile::tempdir().unwrap();
        let good = dir.path().join("de-kde");
        fs::create_dir_all(&good).unwrap();
        fs::write(
            good.join("plugin.toml"),
            "id=\"de-kde\"\nname=\"KDE\"\nversion=\"0.1.0\"\nkind=\"de-integration\"\ncapabilities=[\"run:kmenuedit\"]\n",
        )
        .unwrap();
        let bad = dir.path().join("broken");
        fs::create_dir_all(&bad).unwrap();
        fs::write(
            bad.join("plugin.toml"),
            "id=\"broken\"\nname=\"Broken\"\nversion=\"0.1.0\"\nkind=\"unknown-kind\"\n",
        )
        .unwrap();
        let mut cfg = Config::default();
        cfg.plugins.insert("de-kde".into(), true);
        let (plugins, errors) = discover(&[dir.path().to_path_buf()], &cfg);
        assert_eq!(plugins.len(), 1);
        assert_eq!(errors.len(), 1);
        let cap = Capability::RunProcess("kmenuedit".into());
        assert_eq!(
            check_permission(&plugins[0], &cfg, &cap),
            Err(PermissionError::NotGranted(cap.clone()))
        );
        cfg.plugin_grants
            .insert("de-kde".into(), vec![cap.as_spec()]);
        assert_eq!(check_permission(&plugins[0], &cfg, &cap), Ok(()));
        cfg.plugins.insert("de-kde".into(), false);
        assert_eq!(
            check_permission(&plugins[0], &cfg, &cap),
            Err(PermissionError::Disabled("de-kde".into()))
        );
    }

    #[test]
    fn read_permission_prefix_and_grant() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("home");
        fs::create_dir_all(&home).unwrap();
        let allowed = home.join("rc");
        let outside = dir.path().join("outside");
        fs::write(&allowed, "x").unwrap();
        fs::write(&outside, "x").unwrap();
        let plugin_dir = dir.path().join("import");
        fs::create_dir_all(&plugin_dir).unwrap();
        fs::write(
            plugin_dir.join("plugin.toml"),
            format!(
                "id=\"importer\"\nname=\"Importer\"\nversion=\"1\"\nkind=\"import\"\ncapabilities=[\"read:{}\", \"config:write\"]\n",
                home.display()
            ),
        )
        .unwrap();
        let mut cfg = Config::default();
        cfg.plugins.insert("importer".into(), true);
        let (plugins, _) = discover(&[dir.path().to_path_buf()], &cfg);
        let plugin = &plugins[0];
        assert!(check_read_permission(plugin, &cfg, &allowed).is_err());
        cfg.plugin_grants
            .insert("importer".into(), vec![format!("read:{}", home.display())]);
        assert_eq!(check_read_permission(plugin, &cfg, &allowed), Ok(()));
        assert!(check_read_permission(plugin, &cfg, &outside).is_err());
        cfg.plugins.insert("importer".into(), false);
        assert_eq!(
            check_read_permission(plugin, &cfg, &allowed),
            Err(PermissionError::Disabled("importer".into()))
        );
    }

    #[test]
    fn social_stubs_never_authenticate() {
        let mut stubs = social_stubs();
        assert_eq!(stubs.len(), 2);
        let mut vk = stubs.remove(0);
        assert_eq!(vk.display_name(), "VKontakte");
        assert_eq!(vk.state(), SocialState::NotImplemented);
        assert!(vk.login().is_err());
        assert_eq!(vk.logout(), Ok(()));
    }
}
