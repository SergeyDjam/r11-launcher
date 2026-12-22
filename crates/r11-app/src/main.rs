//! r11-launcher entry point.

#![forbid(unsafe_code)]

mod cli;
mod data;
mod ipc;
mod plugins;
mod runtime;
mod video;

use std::process::ExitCode;
use std::sync::mpsc;

use r11_config::paths;
use r11_dbus::LauncherCommand;

use crate::cli::{help_text, parse_args, version_text};
use crate::data::AppData;
use crate::ipc::{is_running, send_command, IpcServer};

fn action_result(result: Result<String, String>) -> ExitCode {
    match result {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("r11-launcher: {error}");
            ExitCode::from(1)
        }
    }
}

fn main() -> ExitCode {
    let cli = match parse_args(std::env::args().skip(1)) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("r11-launcher: {e}");
            eprintln!("Try 'r11-launcher --help' for usage.");
            return ExitCode::from(2);
        }
    };

    if cli.version {
        println!("{}", version_text());
        return ExitCode::SUCCESS;
    }
    if cli.help {
        print!("{}", help_text());
        return ExitCode::SUCCESS;
    }
    if cli.lock {
        return match r11_dbus::lock_session() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("r11-launcher: {e}");
                ExitCode::from(1)
            }
        };
    }
    if cli.logout {
        return match r11_dbus::logout_session() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("r11-launcher: {e}");
                ExitCode::from(1)
            }
        };
    }
    if let Some(id) = &cli.plugin_enable {
        return action_result(crate::plugins::cli_set_plugin_enabled(id, true));
    }
    if let Some(id) = &cli.plugin_disable {
        return action_result(crate::plugins::cli_set_plugin_enabled(id, false));
    }
    if let Some((id, cap)) = &cli.plugin_grant {
        return action_result(crate::plugins::cli_set_plugin_grant(id, cap, true));
    }
    if let Some((id, cap)) = &cli.plugin_revoke {
        return action_result(crate::plugins::cli_set_plugin_grant(id, cap, false));
    }
    if let Some(path) = &cli.import_rosa {
        return action_result(crate::plugins::cli_import_rosa(std::path::Path::new(path)));
    }
    if cli.menu_editor {
        return action_result(crate::plugins::cli_menu_editor());
    }

    let diagnostic = cli.plugins
        || cli.dump_apps
        || cli.dump_places
        || cli.dump_docs
        || cli.dump_search.is_some()
        || cli.dump_timeline
        || cli.dump_config;
    if diagnostic {
        let data = AppData::load();
        if let Some(w) = &data.config_warning {
            eprintln!("r11-launcher: {} ({w})", data.tr("Configuration error"));
        }
        if cli.plugins {
            print!("{}", data.dump_plugins());
        } else if cli.dump_apps {
            print!("{}", data.dump_apps());
        } else if cli.dump_places {
            print!("{}", data.dump_places());
        } else if cli.dump_docs {
            print!("{}", data.dump_docs());
        } else if let Some(q) = &cli.dump_search {
            print!("{}", data.dump_search(q));
        } else if cli.dump_timeline {
            print!("{}", data.dump_timeline());
        } else if cli.dump_config {
            print!("{}", data.dump_config());
        }
        return ExitCode::SUCCESS;
    }

    // Explicit control commands: forward to the running instance if any.
    let explicit = if cli.toggle {
        Some(LauncherCommand::Toggle)
    } else if cli.show {
        Some(LauncherCommand::Show)
    } else if cli.hide {
        Some(LauncherCommand::Hide)
    } else if cli.plugin_manager {
        Some(LauncherCommand::ShowPlugins)
    } else {
        None
    };
    let socket_path = paths::runtime_socket_path();
    if let Some(cmd) = explicit {
        if forward_command(&socket_path, cmd) {
            return ExitCode::SUCCESS;
        }
        if cmd == LauncherCommand::Hide {
            // Nothing to hide; not an error.
            return ExitCode::SUCCESS;
        }
        // Otherwise start a fresh instance in the requested visible state.
        return start_instance(false, &socket_path, cmd == LauncherCommand::ShowPlugins);
    }

    // Default start / silent autostart.
    if cli.silent {
        if is_running(&socket_path) {
            return ExitCode::SUCCESS;
        }
    } else if socket_path.exists() {
        if forward_command(&socket_path, LauncherCommand::Toggle) {
            return ExitCode::SUCCESS;
        }
        if is_running(&socket_path) {
            return ExitCode::SUCCESS;
        }
        let _ = std::fs::remove_file(&socket_path);
    }
    start_instance(cli.silent, &socket_path, false)
}

fn forward_command(socket_path: &std::path::Path, cmd: LauncherCommand) -> bool {
    if r11_dbus::send_command(cmd).is_ok() {
        return true;
    }
    send_command(socket_path, cmd).is_ok()
}

fn start_instance(silent: bool, socket_path: &std::path::Path, show_plugins: bool) -> ExitCode {
    let data = AppData::load();
    if let Some(w) = &data.config_warning {
        eprintln!("r11-launcher: {} ({w})", data.tr("Configuration error"));
    }
    let ipc = match IpcServer::bind(socket_path) {
        Ok(server) => server,
        Err(e) => {
            // Another instance may have won the race.
            if send_command(socket_path, LauncherCommand::Toggle).is_ok()
                || r11_dbus::send_command(LauncherCommand::Toggle).is_ok()
            {
                return ExitCode::SUCCESS;
            }
            eprintln!("r11-launcher: cannot bind {}: {e}", socket_path.display());
            return ExitCode::from(1);
        }
    };
    let (tx, rx) = mpsc::channel();
    let _dbus_connection = match r11_dbus::serve(tx.clone()) {
        Ok(conn) => Some(conn),
        Err(e) => {
            if std::env::var_os("R11_DEBUG").is_some() {
                eprintln!(
                    "r11-launcher: D-Bus service unavailable ({}): {e}",
                    r11_core::DBUS_NAME
                );
            }
            None
        }
    };
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("r11-launcher: DISPLAY is not set; cannot open a window");
        return ExitCode::from(1);
    }
    match runtime::run(data, ipc, tx, rx, silent, show_plugins) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("r11-launcher: {e}");
            ExitCode::from(1)
        }
    }
}
