//! D-Bus service `org.r11.Launcher` and desktop-independent session actions.
//!
//! Implemented with `zbus` (pure Rust). The service method names mirror the
//! launcher control API: `Toggle`, `Show`, `Hide`.

#![forbid(unsafe_code)]

use std::sync::mpsc::Sender;

use r11_core::{DBUS_NAME, DBUS_PATH};
use zbus::blocking::Connection;
use zbus::dbus_interface;

pub const DBUS_INTERFACE: &str = "org.r11.Launcher";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LauncherCommand {
    Toggle,
    Show,
    Hide,
    ShowPlugins,
    Lock,
    Logout,
    Quit,
}

/// D-Bus object implementing `org.r11.Launcher`.
pub struct LauncherInterface {
    sender: Sender<LauncherCommand>,
}

impl LauncherInterface {
    pub fn new(sender: Sender<LauncherCommand>) -> Self {
        Self { sender }
    }
}

#[dbus_interface(name = "org.r11.Launcher")]
impl LauncherInterface {
    /// Toggle the launcher window visibility.
    fn toggle(&self) {
        let _ = self.sender.send(LauncherCommand::Toggle);
    }

    /// Show the launcher window.
    fn show(&self) {
        let _ = self.sender.send(LauncherCommand::Show);
    }

    /// Hide the launcher window.
    fn hide(&self) {
        let _ = self.sender.send(LauncherCommand::Hide);
    }

    /// Show the launcher with the plugin manager overlay open.
    fn show_plugins(&self) {
        let _ = self.sender.send(LauncherCommand::ShowPlugins);
    }

    /// Lock the session.
    fn lock(&self) {
        let _ = self.sender.send(LauncherCommand::Lock);
    }

    /// Log out of the session.
    fn logout(&self) {
        let _ = self.sender.send(LauncherCommand::Logout);
    }

    /// Quit the launcher process.
    fn quit(&self) {
        let _ = self.sender.send(LauncherCommand::Quit);
    }
}

/// Register `org.r11.Launcher` on the session bus and serve it in the
/// background. Returns the connection which must be kept alive.
pub fn serve(sender: Sender<LauncherCommand>) -> Result<Connection, zbus::Error> {
    zbus::blocking::ConnectionBuilder::session()?
        .name(DBUS_NAME)?
        .serve_at(DBUS_PATH, LauncherInterface::new(sender))?
        .build()
}

/// Send a control command to a running instance over the session bus.
pub fn send_command(command: LauncherCommand) -> Result<(), zbus::Error> {
    let connection = Connection::session()?;
    let method = match command {
        LauncherCommand::Toggle => "Toggle",
        LauncherCommand::Show => "Show",
        LauncherCommand::Hide => "Hide",
        LauncherCommand::ShowPlugins => "ShowPlugins",
        LauncherCommand::Lock => "Lock",
        LauncherCommand::Logout => "Logout",
        LauncherCommand::Quit => "Quit",
    };
    connection
        .call_method(
            Some(DBUS_NAME),
            DBUS_PATH,
            Some(DBUS_INTERFACE),
            method,
            &(),
        )
        .map(|_| ())
}

/// Desktop-independent session lock.
///
/// Tries logind (`org.freedesktop.login1.Manager.LockSessions`) on the
/// system bus, then the freedesktop ScreenSaver interface and the KDE4
/// screen saver service on the session bus. Never panics on absence.
pub fn lock_session() -> Result<(), String> {
    let mut errors = Vec::new();
    // Reference behavior on KDE4: org.kde.screensaver on the session bus.
    // Also try the freedesktop ScreenSaver interface and logind as
    // desktop-independent fallbacks.
    for (dest, path, iface) in [
        (
            "org.kde.screensaver",
            "/ScreenSaver",
            "org.freedesktop.ScreenSaver",
        ),
        (
            "org.freedesktop.ScreenSaver",
            "/org/freedesktop/ScreenSaver",
            "org.freedesktop.ScreenSaver",
        ),
    ] {
        if let Ok(bus) = Connection::session() {
            match bus.call_method(Some(dest), path, Some(iface), "Lock", &()) {
                Ok(_) => return Ok(()),
                Err(e) => errors.push(format!("{dest}: {e}")),
            }
        }
    }
    if let Ok(sys) = Connection::system() {
        let res = sys.call_method(
            Some("org.freedesktop.login1"),
            "/org/freedesktop/login1",
            Some("org.freedesktop.login1.Manager"),
            "LockSessions",
            &(),
        );
        match res {
            Ok(_) => return Ok(()),
            Err(e) => errors.push(format!("logind: {e}")),
        }
    } else {
        errors.push("logind: system bus unavailable".into());
    }
    Err(format!("cannot lock session ({})", errors.join("; ")))
}

/// Desktop-independent session logout.
///
/// Tries KDE KSMServer (`logout(-1, -1, -1)`) and GNOME SessionManager
/// (`Logout(1)`) on the session bus. DE-specific strategies are provided by
/// integration plugins.
pub fn logout_session() -> Result<(), String> {
    let mut errors = Vec::new();
    let Ok(bus) = Connection::session() else {
        return Err("session bus unavailable".into());
    };
    match bus.call_method(
        Some("org.kde.ksmserver"),
        "/KSMServer",
        Some("org.kde.KSMServerInterface"),
        "logout",
        &(-1i32, -1i32, -1i32),
    ) {
        Ok(_) => return Ok(()),
        Err(e) => errors.push(format!("ksmserver: {e}")),
    }
    match bus.call_method(
        Some("org.gnome.SessionManager"),
        "/org/gnome/SessionManager",
        Some("org.gnome.SessionManager"),
        "Logout",
        &(1u32,),
    ) {
        Ok(_) => return Ok(()),
        Err(e) => errors.push(format!("gnome-session: {e}")),
    }
    Err(format!("cannot log out ({})", errors.join("; ")))
}

/// Execute a desktop action descriptor returned by an integration plugin.
/// Only known safe signatures are accepted: `Lock()` with no arguments,
/// KDE `ksmserver.logout(-1,-1,-1)` and GNOME `SessionManager.Logout(1)`.
pub fn call_desktop_action(
    service: &str,
    path: &str,
    interface: &str,
    method: &str,
) -> Result<(), String> {
    if service.is_empty() || path.is_empty() || interface.is_empty() || method.is_empty() {
        return Err("incomplete desktop action descriptor".into());
    }
    let supported = matches!(
        (service, method),
        ("org.kde.ksmserver", "logout") | ("org.gnome.SessionManager", "Logout") | (_, "Lock")
    );
    if !supported {
        return Err(format!("unsupported desktop action {service}:{method}"));
    }
    let bus = Connection::session().map_err(|e| format!("session bus unavailable: {e}"))?;
    let result = match (service, method) {
        ("org.kde.ksmserver", "logout") => bus.call_method(
            Some(service),
            path,
            Some(interface),
            method,
            &(-1i32, -1i32, -1i32),
        ),
        ("org.gnome.SessionManager", "Logout") => {
            bus.call_method(Some(service), path, Some(interface), method, &(1u32,))
        }
        (_, "Lock") => bus.call_method(Some(service), path, Some(interface), method, &()),
        _ => unreachable!(),
    };
    result.map(|_| ()).map_err(|e| format!("{service}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn desktop_action_rejects_unknown_signatures() {
        assert!(call_desktop_action("", "/x", "i", "Lock").is_err());
        assert!(call_desktop_action("org.example.Evil", "/x", "org.example", "Exec").is_err());
        assert!(call_desktop_action("org.example.Evil", "/x", "org.example", "Lock").is_err());
    }

    #[test]
    fn service_roundtrip_on_session_bus() {
        if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let _conn = serve(tx).expect("serve org.r11.Launcher");
        send_command(LauncherCommand::Toggle).expect("call Toggle");
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            LauncherCommand::Toggle
        );
        send_command(LauncherCommand::Show).expect("call Show");
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            LauncherCommand::Show
        );
        send_command(LauncherCommand::Hide).expect("call Hide");
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            LauncherCommand::Hide
        );
        send_command(LauncherCommand::ShowPlugins).expect("call ShowPlugins");
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            LauncherCommand::ShowPlugins
        );
    }
}
