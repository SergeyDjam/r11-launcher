//! Command line parsing for r11-launcher (no external argument parser).

use r11_core::{APP_NAME, VERSION};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Cli {
    pub silent: bool,
    pub toggle: bool,
    pub show: bool,
    pub hide: bool,
    pub version: bool,
    pub help: bool,
    pub plugins: bool,
    pub dump_apps: bool,
    pub dump_places: bool,
    pub dump_docs: bool,
    pub dump_search: Option<String>,
    pub dump_timeline: bool,
    pub dump_config: bool,
    pub lock: bool,
    pub logout: bool,
    pub plugin_enable: Option<String>,
    pub plugin_disable: Option<String>,
    pub plugin_grant: Option<(String, String)>,
    pub plugin_revoke: Option<(String, String)>,
    pub import_rosa: Option<String>,
    pub menu_editor: bool,
    pub plugin_manager: bool,
}

pub fn parse_args<I: IntoIterator<Item = String>>(args: I) -> Result<Cli, String> {
    let mut cli = Cli::default();
    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "-s" | "--silent" => cli.silent = true,
            "--toggle" => cli.toggle = true,
            "--show" => cli.show = true,
            "--hide" => cli.hide = true,
            "-V" | "--version" => cli.version = true,
            "-h" | "--help" => cli.help = true,
            "--plugins" => cli.plugins = true,
            "--dump-apps" => cli.dump_apps = true,
            "--dump-places" => cli.dump_places = true,
            "--dump-docs" => cli.dump_docs = true,
            "--dump-timeline" => cli.dump_timeline = true,
            "--dump-config" => cli.dump_config = true,
            "--dump-search" => {
                let q = it
                    .next()
                    .ok_or_else(|| "--dump-search requires a query argument".to_string())?;
                cli.dump_search = Some(q);
            }
            "--lock" => cli.lock = true,
            "--logout" => cli.logout = true,
            "--plugin-enable" => {
                let id = it
                    .next()
                    .ok_or_else(|| "--plugin-enable requires a plugin id".to_string())?;
                cli.plugin_enable = Some(id);
            }
            "--plugin-disable" => {
                let id = it
                    .next()
                    .ok_or_else(|| "--plugin-disable requires a plugin id".to_string())?;
                cli.plugin_disable = Some(id);
            }
            "--plugin-grant" => {
                let id = it
                    .next()
                    .ok_or_else(|| "--plugin-grant requires a plugin id".to_string())?;
                let cap = it
                    .next()
                    .ok_or_else(|| "--plugin-grant requires a capability".to_string())?;
                cli.plugin_grant = Some((id, cap));
            }
            "--plugin-revoke" => {
                let id = it
                    .next()
                    .ok_or_else(|| "--plugin-revoke requires a plugin id".to_string())?;
                let cap = it
                    .next()
                    .ok_or_else(|| "--plugin-revoke requires a capability".to_string())?;
                cli.plugin_revoke = Some((id, cap));
            }
            "--import-rosa" => {
                let path = it
                    .next()
                    .ok_or_else(|| "--import-rosa requires a config file path".to_string())?;
                cli.import_rosa = Some(path);
            }
            "--menu-editor" => cli.menu_editor = true,
            "--plugin-manager" => cli.plugin_manager = true,
            other if other.starts_with("--dump-search=") => {
                cli.dump_search = Some(other["--dump-search=".len()..].to_string());
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    let actions = [
        cli.toggle,
        cli.show,
        cli.hide,
        cli.plugins,
        cli.plugin_manager,
        cli.dump_apps,
        cli.dump_places,
        cli.dump_docs,
        cli.dump_search.is_some(),
        cli.dump_timeline,
        cli.dump_config,
        cli.lock,
        cli.logout,
        cli.plugin_enable.is_some(),
        cli.plugin_disable.is_some(),
        cli.plugin_grant.is_some(),
        cli.plugin_revoke.is_some(),
        cli.import_rosa.is_some(),
        cli.menu_editor,
    ]
    .into_iter()
    .filter(|v| *v)
    .count();
    if actions > 1 {
        return Err("only one action option may be used at a time".to_string());
    }
    Ok(cli)
}

pub fn help_text() -> String {
    format!(
        r#"{APP_NAME} {VERSION} — lightweight launcher for R11 and X11 desktops

USAGE:
    {APP_NAME} [OPTIONS]

OPTIONS:
    -s, --silent           Start hidden (autostart)
        --toggle           Toggle a running instance
        --show             Show a running instance
        --hide             Hide a running instance
        --plugins          List discovered plugins
        --plugin-manager   Show the plugin manager overlay (or F2 in the UI)
        --plugin-enable ID Enable a discovered plugin
        --plugin-disable ID Disable a discovered plugin
        --plugin-grant ID CAP Grant a declared capability
        --plugin-revoke ID CAP Revoke a granted capability
        --import-rosa FILE Import a reference rosa-launcher KConfig file
        --menu-editor      Open the KDE menu editor (de-kde plugin)
        --dump-apps        Print the application catalog
        --dump-places      Print places
        --dump-docs        Print recent documents
        --dump-search Q    Run base search for query Q
        --dump-timeline    Print local timeline summary
        --dump-config      Print effective configuration
        --lock             Lock the session
        --logout           Log out of the session
    -V, --version          Print version
    -h, --help             Print this help
"#
    )
}

pub fn version_text() -> String {
    format!("{APP_NAME} {VERSION}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_flags_and_errors() {
        let cli = parse_args([
            "--silent".to_string(),
            "--dump-search".to_string(),
            "fire".to_string(),
        ])
        .unwrap();
        assert!(cli.silent);
        assert_eq!(cli.dump_search.as_deref(), Some("fire"));
        assert!(parse_args(["--unknown".to_string()]).is_err());
        assert!(parse_args(["--toggle".to_string(), "--show".to_string()]).is_err());
        assert!(parse_args(["--dump-search".to_string()]).is_err());
        let cli = parse_args([
            "--plugin-grant".to_string(),
            "media-video".to_string(),
            "run:mpv".to_string(),
        ])
        .unwrap();
        assert_eq!(
            cli.plugin_grant,
            Some(("media-video".to_string(), "run:mpv".to_string()))
        );
        let cli = parse_args([
            "--import-rosa".to_string(),
            "/tmp/rosalauncherrc".to_string(),
        ])
        .unwrap();
        assert_eq!(cli.import_rosa.as_deref(), Some("/tmp/rosalauncherrc"));
        let cli = parse_args(["--menu-editor".to_string()]).unwrap();
        assert!(cli.menu_editor);
        let cli = parse_args(["--plugin-manager".to_string()]).unwrap();
        assert!(cli.plugin_manager);
        assert!(parse_args(["--plugin-enable".to_string()]).is_err());
        assert!(parse_args(["--plugin-grant".to_string(), "id".to_string()]).is_err());
        assert!(parse_args([
            "--plugin-enable".to_string(),
            "a".to_string(),
            "--plugin-disable".to_string(),
            "b".to_string()
        ])
        .is_err());
    }

    #[test]
    fn version_is_workspace_version() {
        assert!(version_text().starts_with("r11-launcher 0.46.0"));
    }
}
