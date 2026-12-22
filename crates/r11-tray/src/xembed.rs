//! XEmbed system tray fallback (`_NET_SYSTEM_TRAY_S<screen>`).
//!
//! Used when no StatusNotifierWatcher is available (classic KDE4/XFCE trays).
//! Pure Rust on top of `x11rb`; the icon is drawn into a 22x22 (resizable)
//! window, alpha is applied with the XShape extension, and clicks send
//! launcher commands over the shared channel.

use std::sync::mpsc::Sender;
use std::thread::JoinHandle;
use std::time::Duration;

use r11_dbus::LauncherCommand;
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::shape::{self, ConnectionExt as _, SK, SO};
use x11rb::protocol::xproto::{
    Atom, ClientMessageEvent, ConnectionExt as _, CreateGCAux, CreateWindowAux, EventMask,
    Gcontext, ImageFormat, Pixmap, PropMode, Window, WindowClass,
};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;
use x11rb::{COPY_DEPTH_FROM_PARENT, CURRENT_TIME, NONE};

use crate::IconPixmap;

const DEFAULT_ICON_SIZE: u16 = 22;
const SYSTEM_TRAY_REQUEST_DOCK: u32 = 0;

/// Keeps the XEmbed tray icon thread alive.
pub struct XEmbedHandle {
    _join: JoinHandle<()>,
}

struct IconData {
    width: i32,
    height: i32,
    argb: Vec<u8>,
}

impl IconData {
    fn from_pixmap(p: IconPixmap) -> Option<Self> {
        if p.width <= 0 || p.height <= 0 {
            return None;
        }
        let expected = p.width as usize * p.height as usize * 4;
        if p.argb.len() != expected {
            return None;
        }
        Some(Self {
            width: p.width,
            height: p.height,
            argb: p.argb,
        })
    }
}

/// Render the icon into BGRA pixels for a depth-24 window, compositing
/// transparency over black, and build an XShape 1-bit mask (alpha > 16).
fn render_bgra(icon: Option<&IconData>, width: u16, height: u16) -> (Vec<u8>, Vec<u8>) {
    let w = width.max(1) as u32;
    let h = height.max(1) as u32;
    let mut bgra = vec![0u8; (w * h * 4) as usize];
    let row_bytes = (w.div_ceil(32) * 4) as usize;
    let mut mask = vec![0u8; row_bytes * h as usize];
    for y in 0..h {
        for x in 0..w {
            let (r, g, b, a) = match icon {
                Some(ic) => {
                    let sx =
                        ((x as u64 * ic.width as u64) / w as u64).min(ic.width as u64 - 1) as usize;
                    let sy = ((y as u64 * ic.height as u64) / h as u64).min(ic.height as u64 - 1)
                        as usize;
                    let i = (sy * ic.width as usize + sx) * 4;
                    // SNI ARGB32 big-endian: [A, R, G, B].
                    let a = ic.argb[i];
                    let r = ((ic.argb[i + 1] as u32 * a as u32 + 127) / 255) as u8;
                    let g = ((ic.argb[i + 2] as u32 * a as u32 + 127) / 255) as u8;
                    let b = ((ic.argb[i + 3] as u32 * a as u32 + 127) / 255) as u8;
                    (r, g, b, a)
                }
                None => (32, 48, 66, 255),
            };
            let idx = ((y * w + x) * 4) as usize;
            bgra[idx] = b;
            bgra[idx + 1] = g;
            bgra[idx + 2] = r;
            bgra[idx + 3] = 255;
            if a > 16 {
                let byte = y as usize * row_bytes + (x / 8) as usize;
                mask[byte] |= 0x80 >> (x % 8);
            }
        }
    }
    (bgra, mask)
}

fn intern(conn: &RustConnection, name: &[u8]) -> Result<Atom, String> {
    conn.intern_atom(false, name)
        .map_err(|e| e.to_string())?
        .reply()
        .map(|r| r.atom)
        .map_err(|e| e.to_string())
}

/// Spawn the XEmbed tray icon thread. Returns an error when no X11 display or
/// no `_NET_SYSTEM_TRAY_S<screen>` selection owner is available.
pub fn spawn_xembed(
    sender: Sender<LauncherCommand>,
    icon: Option<IconPixmap>,
) -> Result<XEmbedHandle, String> {
    if std::env::var_os("DISPLAY").is_none() {
        return Err("DISPLAY is not set".into());
    }
    // Probe the tray manager selection owner synchronously.
    let (probe, screen_num) = RustConnection::connect(None).map_err(|e| e.to_string())?;
    let selection = intern(&probe, format!("_NET_SYSTEM_TRAY_S{screen_num}").as_bytes())?;
    let owner = probe
        .get_selection_owner(selection)
        .map_err(|e| e.to_string())?
        .reply()
        .map_err(|e| e.to_string())?
        .owner;
    drop(probe);
    if owner == NONE {
        return Err("no XEmbed system tray manager".into());
    }
    let icon = icon.and_then(IconData::from_pixmap);
    let join = std::thread::spawn(move || {
        if let Err(e) = xembed_thread(sender, icon) {
            if std::env::var_os("R11_DEBUG").is_some() {
                eprintln!("r11-launcher: XEmbed tray error: {e}");
            }
        }
    });
    Ok(XEmbedHandle { _join: join })
}

fn xembed_thread(sender: Sender<LauncherCommand>, icon: Option<IconData>) -> Result<(), String> {
    let (conn, screen_num) = RustConnection::connect(None).map_err(|e| e.to_string())?;
    let screen = &conn.setup().roots[screen_num];
    let root = screen.root;
    let depth = screen.root_depth;
    let selection = intern(&conn, format!("_NET_SYSTEM_TRAY_S{screen_num}").as_bytes())?;
    let owner = conn
        .get_selection_owner(selection)
        .map_err(|e| e.to_string())?
        .reply()
        .map_err(|e| e.to_string())?
        .owner;
    if owner == NONE {
        return Err("no XEmbed system tray manager".into());
    }
    let manager_atom = intern(&conn, b"_NET_SYSTEM_TRAY_OPCODE")?;
    let xembed_info = intern(&conn, b"_XEMBED_INFO")?;

    let icon_window = conn.generate_id().map_err(|e| e.to_string())?;
    let aux = CreateWindowAux::new()
        .background_pixel(screen.black_pixel)
        .border_pixel(screen.black_pixel)
        .event_mask(
            EventMask::EXPOSURE
                | EventMask::BUTTON_PRESS
                | EventMask::BUTTON_RELEASE
                | EventMask::STRUCTURE_NOTIFY
                | EventMask::PROPERTY_CHANGE,
        )
        .override_redirect(1);
    conn.create_window(
        COPY_DEPTH_FROM_PARENT,
        icon_window,
        root,
        0,
        0,
        DEFAULT_ICON_SIZE,
        DEFAULT_ICON_SIZE,
        0,
        WindowClass::INPUT_OUTPUT,
        screen.root_visual,
        &aux,
    )
    .map_err(|e| e.to_string())?;
    // _XEMBED_INFO: version 0, flags 0.
    conn.change_property32(
        PropMode::REPLACE,
        icon_window,
        xembed_info,
        xembed_info,
        &[0, 0],
    )
    .map_err(|e| e.to_string())?;
    let gc = conn.generate_id().map_err(|e| e.to_string())?;
    conn.create_gc(gc, icon_window, &CreateGCAux::new())
        .map_err(|e| e.to_string())?;

    // SYSTEM_TRAY_REQUEST_DOCK -> data[2] = icon window.
    let data: [u32; 5] = [CURRENT_TIME, SYSTEM_TRAY_REQUEST_DOCK, icon_window, 0, 0];
    let msg = ClientMessageEvent::new(32, owner, manager_atom, data);
    conn.send_event(false, owner, EventMask::NO_EVENT, msg)
        .map_err(|e| e.to_string())?
        .check()
        .map_err(|e| e.to_string())?;
    conn.flush().map_err(|e| e.to_string())?;

    let mut width = DEFAULT_ICON_SIZE;
    let mut height = DEFAULT_ICON_SIZE;
    let mut mapped = false;

    loop {
        while let Some(event) = conn.poll_for_event().map_err(|e| e.to_string())? {
            match event {
                Event::Expose(ev) if ev.window == icon_window => {
                    draw_icon(&conn, icon_window, gc, depth, width, height, icon.as_ref())?;
                    conn.flush().map_err(|e| e.to_string())?;
                }
                Event::ButtonPress(ev) if ev.event == icon_window => {
                    let cmd = match ev.detail {
                        1 => LauncherCommand::Toggle,
                        2 => LauncherCommand::Show,
                        3 => LauncherCommand::Toggle,
                        _ => continue,
                    };
                    let _ = sender.send(cmd);
                }
                Event::ConfigureNotify(ev) if ev.window == icon_window => {
                    if ev.width > 0 && ev.height > 0 {
                        width = ev.width;
                        height = ev.height;
                    }
                }
                Event::ReparentNotify(ev) if ev.window == icon_window && !mapped => {
                    let _ = conn.map_window(icon_window);
                    let _ = conn.flush();
                    mapped = true;
                }
                _ => {}
            }
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

fn draw_icon(
    conn: &RustConnection,
    window: Window,
    gc: Gcontext,
    depth: u8,
    width: u16,
    height: u16,
    icon: Option<&IconData>,
) -> Result<(), String> {
    let (bgra, mask) = render_bgra(icon, width, height);
    conn.put_image(
        ImageFormat::Z_PIXMAP,
        window,
        gc,
        width,
        height,
        0,
        0,
        0,
        depth,
        &bgra,
    )
    .map_err(|e| e.to_string())?
    .check()
    .map_err(|e| e.to_string())?;

    // Apply alpha mask via XShape (ignore failures on servers without SHAPE).
    if conn
        .extension_information(shape::X11_EXTENSION_NAME)
        .ok()
        .flatten()
        .is_some()
    {
        let mask_pixmap: Pixmap = conn.generate_id().map_err(|e| e.to_string())?;
        let mask_gc = conn.generate_id().map_err(|e| e.to_string())?;
        let _ = conn.create_pixmap(1, mask_pixmap, window, width, height);
        let _ = conn.create_gc(mask_gc, mask_pixmap, &CreateGCAux::new());
        let _ = conn.put_image(
            ImageFormat::XY_BITMAP,
            mask_pixmap,
            mask_gc,
            width,
            height,
            0,
            0,
            0,
            1,
            &mask,
        );
        let _ = conn.shape_mask(SO::SET, SK::BOUNDING, window, 0, 0, mask_pixmap);
        let _ = conn.free_gc(mask_gc);
        let _ = conn.free_pixmap(mask_pixmap);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_bgra_and_mask_from_argb_icon() {
        // 1x1 opaque red pixel in SNI ARGB32 order: A, R, G, B.
        let icon = IconData {
            width: 1,
            height: 1,
            argb: vec![255, 255, 0, 0],
        };
        let (bgra, mask) = render_bgra(Some(&icon), 2, 2);
        assert_eq!(bgra.len(), 16);
        assert_eq!(&bgra[0..4], &[0, 0, 255, 255]);
        assert_eq!(mask.len(), 8);
        assert_eq!(mask[0] & 0b1100_0000, 0b1100_0000);

        // Transparent icon yields zero mask bits and black pixels.
        let transparent = IconData {
            width: 1,
            height: 1,
            argb: vec![0, 0, 0, 0],
        };
        let (bgra, mask) = render_bgra(Some(&transparent), 1, 1);
        assert_eq!(&bgra[0..3], &[0, 0, 0]);
        assert_eq!(mask[0], 0);
    }
}
