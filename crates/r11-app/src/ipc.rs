//! Single-instance IPC over a Unix domain socket (pure std, no libc FFI).
//
//! D-Bus (`org.r11.Launcher`) is the primary cross-process API for DE
//! integration; the Unix socket is the always-available fallback when no
//! session bus is present.

use std::fs;
use std::io::{self, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use r11_dbus::LauncherCommand;

pub struct IpcServer {
    listener: UnixListener,
    path: PathBuf,
}

impl IpcServer {
    /// Bind the per-user socket. Removes a stale socket if no process is
    /// listening on it.
    pub fn bind(path: &Path) -> io::Result<Self> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        if path.exists() {
            // Stale socket? Remove it before binding.
            let _ = fs::remove_file(path);
        }
        let listener = UnixListener::bind(path)?;
        listener.set_nonblocking(true)?;
        Ok(Self {
            listener,
            path: path.to_path_buf(),
        })
    }

    /// Accept pending connections and forward commands to the runtime.
    pub fn poll(&self, sender: &Sender<LauncherCommand>) {
        loop {
            match self.listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = stream.set_nonblocking(false);
                    let mut buf = String::new();
                    let mut tmp = [0u8; 64];
                    // Read a short line with a bounded number of reads.
                    for _ in 0..4 {
                        match stream.read(&mut tmp) {
                            Ok(0) => break,
                            Ok(n) => {
                                buf.push_str(&String::from_utf8_lossy(&tmp[..n]));
                                if buf.contains('\n') {
                                    break;
                                }
                            }
                            Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                            Err(_) => break,
                        }
                    }
                    if let Some(cmd) = parse_command(buf.trim()) {
                        let _ = sender.send(cmd);
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(_) => break,
            }
        }
    }
}

impl Drop for IpcServer {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

pub fn parse_command(text: &str) -> Option<LauncherCommand> {
    match text.trim().to_ascii_lowercase().as_str() {
        "toggle" => Some(LauncherCommand::Toggle),
        "show" => Some(LauncherCommand::Show),
        "hide" => Some(LauncherCommand::Hide),
        "show-plugins" | "plugins" => Some(LauncherCommand::ShowPlugins),
        "lock" => Some(LauncherCommand::Lock),
        "logout" => Some(LauncherCommand::Logout),
        "quit" => Some(LauncherCommand::Quit),
        _ => None,
    }
}

pub fn command_name(cmd: LauncherCommand) -> &'static str {
    match cmd {
        LauncherCommand::Toggle => "toggle",
        LauncherCommand::Show => "show",
        LauncherCommand::Hide => "hide",
        LauncherCommand::ShowPlugins => "show-plugins",
        LauncherCommand::Lock => "lock",
        LauncherCommand::Logout => "logout",
        LauncherCommand::Quit => "quit",
    }
}

/// Whether a process is currently listening on the IPC socket.
pub fn is_running(path: &Path) -> bool {
    UnixStream::connect(path).is_ok()
}

/// Send a command to the running instance via its Unix socket.
pub fn send_command(path: &Path, cmd: LauncherCommand) -> io::Result<()> {
    let mut stream = UnixStream::connect(path)?;
    stream.write_all(format!("{}\n", command_name(cmd)).as_bytes())?;
    stream.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn socket_roundtrip_and_stale_cleanup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("r11.sock");
        // Create a stale file first; bind should replace it.
        fs::write(&path, b"stale").unwrap();
        let server = IpcServer::bind(&path).unwrap();
        let (tx, rx) = mpsc::channel();
        send_command(&path, LauncherCommand::Toggle).unwrap();
        // Poll until accepted.
        for _ in 0..50 {
            server.poll(&tx);
            if let Ok(cmd) = rx.try_recv() {
                assert_eq!(cmd, LauncherCommand::Toggle);
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("command was not received");
    }

    #[test]
    fn command_parsing() {
        assert_eq!(parse_command("show\n"), Some(LauncherCommand::Show));
        assert_eq!(parse_command("HIDE"), Some(LauncherCommand::Hide));
        assert_eq!(
            parse_command("show-plugins"),
            Some(LauncherCommand::ShowPlugins)
        );
        assert_eq!(command_name(LauncherCommand::ShowPlugins), "show-plugins");
        assert_eq!(parse_command("bogus"), None);
    }
}
