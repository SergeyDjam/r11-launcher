//! X11 platform integration built directly on the X11 wire protocol
//! (`x11rb`), without libX11/libxcb or any C FFI.
//!
//! 0.1.0 scope: frameless launcher window on the monitor with the cursor,
//! EWMH skip-taskbar/above hints, focus/close/key/mouse/wheel events,
//! `Alt+F1` global key grab, software image presentation via `PutImage`.

#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::io;

use r11_render::Image;
use x11rb::connection::Connection;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::xkb::ConnectionExt as _;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ClientMessageEvent, ConnectionExt as _, CreateWindowAux, EventMask, Gcontext,
    GrabMode, ImageFormat, KeyButMask, ModMask, PropMode, Rectangle, SelectionNotifyEvent,
    SelectionRequestEvent, Window, WindowClass, SELECTION_NOTIFY_EVENT,
};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;
use x11rb::{COPY_DEPTH_FROM_PARENT, CURRENT_TIME, NONE};

pub const XK_ESCAPE: u32 = 0xff1b;
pub const XK_SPACE: u32 = 0x0020;
pub const XK_RETURN: u32 = 0xff0d;
pub const XK_LEFT: u32 = 0xff51;
pub const XK_UP: u32 = 0xff52;
pub const XK_RIGHT: u32 = 0xff53;
pub const XK_DOWN: u32 = 0xff54;
pub const XK_PAGE_UP: u32 = 0xff55;
pub const XK_PAGE_DOWN: u32 = 0xff56;
pub const XK_HOME: u32 = 0xff50;
pub const XK_END: u32 = 0xff57;
pub const XK_F1: u32 = 0xffbe;
pub const XK_F2: u32 = 0xffbf;
pub const XK_BACKSPACE: u32 = 0xff08;
pub const XK_TAB: u32 = 0xff09;
pub const XK_DELETE: u32 = 0xffff;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenGeometry {
    pub x: i16,
    pub y: i16,
    pub width: u16,
    pub height: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlatformEvent {
    Expose,
    KeyPress {
        keycode: u8,
        state: u16,
    },
    ButtonPress {
        button: u8,
        x: i16,
        y: i16,
        state: u16,
    },
    ButtonRelease {
        button: u8,
        x: i16,
        y: i16,
    },
    Motion {
        x: i16,
        y: i16,
    },
    FocusIn,
    FocusOut,
    CloseRequested,
    Configure {
        width: u16,
        height: u16,
    },
    Hotkey,
    PasteText(String),
}

#[derive(Debug)]
pub enum PlatformError {
    Connect(x11rb::errors::ConnectError),
    Connection(x11rb::errors::ConnectionError),
    Reply(x11rb::errors::ReplyError),
    ReplyOrId(x11rb::errors::ReplyOrIdError),
    Io(io::Error),
}

impl From<x11rb::errors::ConnectError> for PlatformError {
    fn from(e: x11rb::errors::ConnectError) -> Self {
        Self::Connect(e)
    }
}
impl From<x11rb::errors::ConnectionError> for PlatformError {
    fn from(e: x11rb::errors::ConnectionError) -> Self {
        Self::Connection(e)
    }
}
impl From<x11rb::errors::ReplyError> for PlatformError {
    fn from(e: x11rb::errors::ReplyError) -> Self {
        Self::Reply(e)
    }
}
impl From<x11rb::errors::ReplyOrIdError> for PlatformError {
    fn from(e: x11rb::errors::ReplyOrIdError) -> Self {
        Self::ReplyOrId(e)
    }
}
impl From<io::Error> for PlatformError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

impl std::fmt::Display for PlatformError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PlatformError::Connect(e) => write!(f, "cannot connect to X11 display: {e}"),
            PlatformError::Connection(e) => write!(f, "X11 connection error: {e}"),
            PlatformError::Reply(e) => write!(f, "X11 request failed: {e}"),
            PlatformError::ReplyOrId(e) => write!(f, "X11 request failed: {e}"),
            PlatformError::Io(e) => write!(f, "X11 I/O error: {e}"),
        }
    }
}

impl std::error::Error for PlatformError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HotkeyGrab {
    pub keycode: u8,
    pub combinations_grabbed: usize,
    pub conflict: bool,
}

struct Atoms {
    net_wm_state: Atom,
    net_wm_state_skip_taskbar: Atom,
    net_wm_state_above: Atom,
    net_wm_window_type: Atom,
    net_wm_window_type_normal: Atom,
    motif_wm_hints: Atom,
    net_wm_name: Atom,
    wm_protocols: Atom,
    wm_delete_window: Atom,
    utf8_string: Atom,
    wm_class: Atom,
    xdnd_selection: Atom,
    xdnd_aware: Atom,
    xdnd_enter: Atom,
    xdnd_position: Atom,
    xdnd_status: Atom,
    xdnd_drop: Atom,
    xdnd_finished: Atom,
    xdnd_leave: Atom,
    xdnd_action_list: Atom,
    xdnd_action_copy: Atom,
    xdnd_action_move: Atom,
    xdnd_action_link: Atom,
    text_uri_list: Atom,
    text_plain: Atom,
    text_plain_utf8: Atom,
    text: Atom,
    clipboard: Atom,
    targets: Atom,
    clipboard_prop: Atom,
    net_workarea: Atom,
    net_current_desktop: Atom,
}

#[derive(Debug, Clone)]
struct XdndSource {
    target: Option<Window>,
    version: u8,
    accepted: bool,
    /// Action selected by the target in `XdndStatus` (Copy/Move/Link).
    action: Atom,
}

pub struct X11Window {
    conn: RustConnection,
    screen_num: usize,
    root: Window,
    window: Window,
    gc: Gcontext,
    depth: u8,
    atoms: Atoms,
    width: u16,
    height: u16,
    visible: bool,
    keysym_to_keycode: HashMap<u32, u8>,
    keycode_to_keysyms: HashMap<u8, Vec<u32>>,
    xkb_enabled: bool,
    xkb_group: u8,
    hotkey: Option<HotkeyGrab>,
    /// XDND source state while an outgoing drag is in progress.
    xdnd: Option<XdndSource>,
    /// `text/uri-list` payload kept owned on `XdndSelection` for targets.
    xdnd_url: Option<String>,
    /// Override-redirect drag icon window following the pointer during XDND.
    xdnd_icon: Option<(Window, Gcontext, u16, u16)>,
    /// Owned CLIPBOARD text (UTF-8).
    clipboard_text: Option<String>,
    clipboard_pending: bool,
}

impl X11Window {
    /// Connect to `$DISPLAY` and create the launcher window (hidden).
    pub fn new() -> Result<Self, PlatformError> {
        let (conn, screen_num) = RustConnection::connect(None)?;
        let setup = conn.setup();
        let screen = &setup.roots[screen_num];
        let root = screen.root;
        let depth = screen.root_depth;
        let width = screen.width_in_pixels;
        let height = screen.height_in_pixels;

        let atom = |name: &[u8]| -> Result<Atom, PlatformError> {
            Ok(conn.intern_atom(false, name)?.reply()?.atom)
        };
        let atoms = Atoms {
            net_wm_state: atom(b"_NET_WM_STATE")?,
            net_wm_state_skip_taskbar: atom(b"_NET_WM_STATE_SKIP_TASKBAR")?,
            net_wm_state_above: atom(b"_NET_WM_STATE_ABOVE")?,
            net_wm_window_type: atom(b"_NET_WM_WINDOW_TYPE")?,
            net_wm_window_type_normal: atom(b"_NET_WM_WINDOW_TYPE_NORMAL")?,
            motif_wm_hints: atom(b"_MOTIF_WM_HINTS")?,
            net_wm_name: atom(b"_NET_WM_NAME")?,
            utf8_string: atom(b"UTF8_STRING")?,
            wm_protocols: atom(b"WM_PROTOCOLS")?,
            wm_delete_window: atom(b"WM_DELETE_WINDOW")?,
            wm_class: atom(b"WM_CLASS")?,
            xdnd_selection: atom(b"XdndSelection")?,
            xdnd_aware: atom(b"XdndAware")?,
            xdnd_enter: atom(b"XdndEnter")?,
            xdnd_position: atom(b"XdndPosition")?,
            xdnd_status: atom(b"XdndStatus")?,
            xdnd_drop: atom(b"XdndDrop")?,
            xdnd_finished: atom(b"XdndFinished")?,
            xdnd_leave: atom(b"XdndLeave")?,
            xdnd_action_list: atom(b"XdndActionList")?,
            xdnd_action_copy: atom(b"XdndActionCopy")?,
            xdnd_action_move: atom(b"XdndActionMove")?,
            xdnd_action_link: atom(b"XdndActionLink")?,
            text_uri_list: atom(b"text/uri-list")?,
            text_plain: atom(b"text/plain")?,
            text_plain_utf8: atom(b"text/plain;charset=utf-8")?,
            text: atom(b"TEXT")?,
            clipboard: atom(b"CLIPBOARD")?,
            targets: atom(b"TARGETS")?,
            clipboard_prop: atom(b"R11_CLIPBOARD")?,
            net_workarea: atom(b"_NET_WORKAREA")?,
            net_current_desktop: atom(b"_NET_CURRENT_DESKTOP")?,
        };

        let window = conn.generate_id()?;
        let colormap = conn.generate_id()?;
        conn.create_colormap(
            x11rb::protocol::xproto::ColormapAlloc::NONE,
            colormap,
            root,
            screen.root_visual,
        )?;
        let event_mask = EventMask::EXPOSURE
            | EventMask::KEY_PRESS
            | EventMask::BUTTON_PRESS
            | EventMask::BUTTON_RELEASE
            | EventMask::POINTER_MOTION
            | EventMask::FOCUS_CHANGE
            | EventMask::STRUCTURE_NOTIFY
            | EventMask::ENTER_WINDOW
            | EventMask::LEAVE_WINDOW;
        let aux = CreateWindowAux::new()
            .background_pixel(screen.black_pixel)
            .border_pixel(screen.black_pixel)
            .event_mask(event_mask)
            .colormap(colormap)
            .override_redirect(0);
        conn.create_window(
            COPY_DEPTH_FROM_PARENT,
            window,
            root,
            0,
            0,
            width,
            height,
            0,
            WindowClass::INPUT_OUTPUT,
            screen.root_visual,
            &aux,
        )?;

        // No window manager decorations (frameless).
        let hints: [u32; 5] = [2, 0, 0, 0, 0];
        conn.change_property32(
            PropMode::REPLACE,
            window,
            atoms.motif_wm_hints,
            atoms.motif_wm_hints,
            &hints,
        )?;
        // EWMH states: skip taskbar and keep above (as the reference UI).
        conn.change_property32(
            PropMode::REPLACE,
            window,
            atoms.net_wm_state,
            AtomEnum::ATOM,
            &[atoms.net_wm_state_skip_taskbar, atoms.net_wm_state_above],
        )?;
        conn.change_property32(
            PropMode::REPLACE,
            window,
            atoms.net_wm_window_type,
            AtomEnum::ATOM,
            &[atoms.net_wm_window_type_normal],
        )?;
        conn.change_property32(
            PropMode::REPLACE,
            window,
            atoms.wm_protocols,
            AtomEnum::ATOM,
            &[atoms.wm_delete_window],
        )?;
        conn.change_property8(
            PropMode::REPLACE,
            window,
            atoms.net_wm_name,
            atoms.utf8_string,
            b"r11-launcher",
        )?;
        conn.change_property8(
            PropMode::REPLACE,
            window,
            atoms.wm_class,
            AtomEnum::STRING,
            b"r11-launcher\0r11-launcher\0",
        )?;

        let gc = conn.generate_id()?;
        conn.create_gc(gc, window, &x11rb::protocol::xproto::CreateGCAux::new())?;

        let (keysym_to_keycode, keycode_to_keysyms) = load_keymap(&conn)?;
        // XKB requests such as GetState require UseExtension first; without it
        // the server answers BadAccess and the active keyboard group stays 0
        // (Cyrillic/other layouts never produce their keysyms).
        let xkb_enabled = conn
            .xkb_use_extension(1, 0)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .map(|reply| reply.supported)
            .unwrap_or(false);

        let mut this = Self {
            conn,
            screen_num,
            root,
            window,
            gc,
            depth,
            atoms,
            width,
            height,
            visible: false,
            keysym_to_keycode,
            keycode_to_keysyms,
            xkb_enabled,
            xkb_group: 0,
            hotkey: None,
            xdnd: None,
            xdnd_url: None,
            xdnd_icon: None,
            clipboard_text: None,
            clipboard_pending: false,
        };
        // Layout uses the available work area of the monitor with the cursor
        // (reference `availableGeometry`), not the panel-covered screen.
        let geo = this.available_geometry();
        this.width = geo.width;
        this.height = geo.height;
        this.conn.configure_window(
            this.window,
            &x11rb::protocol::xproto::ConfigureWindowAux::new()
                .x(geo.x as i32)
                .y(geo.y as i32)
                .width(geo.width as u32)
                .height(geo.height as u32),
        )?;
        this.conn.flush()?;
        Ok(this)
    }

    pub fn screen_num(&self) -> usize {
        self.screen_num
    }

    pub fn window_id(&self) -> Window {
        self.window
    }

    pub fn size(&self) -> (u16, u16) {
        (self.width, self.height)
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Geometry of the monitor that currently contains the pointer.
    pub fn cursor_screen_geometry(&self) -> ScreenGeometry {
        let root = self.root;
        let (cx, cy) = self
            .conn
            .query_pointer(root)
            .ok()
            .and_then(|c| c.reply().ok())
            .map(|p| (p.root_x as i32, p.root_y as i32))
            .unwrap_or((0, 0));
        if let Ok(cookie) = self.conn.randr_get_monitors(root, true) {
            if let Ok(reply) = cookie.reply() {
                for m in reply.monitors {
                    let x = m.x as i32;
                    let y = m.y as i32;
                    let w = m.width as i32;
                    let h = m.height as i32;
                    if cx >= x && cy >= y && cx < x + w && cy < y + h {
                        return ScreenGeometry {
                            x: m.x,
                            y: m.y,
                            width: m.width,
                            height: m.height,
                        };
                    }
                }
            }
        }
        let screen = &self.conn.setup().roots[self.screen_num];
        ScreenGeometry {
            x: 0,
            y: 0,
            width: screen.width_in_pixels,
            height: screen.height_in_pixels,
        }
    }

    /// Available work area of the monitor containing the cursor: its
    /// screen geometry intersected with `_NET_WORKAREA` of the current
    /// desktop (reference `QDesktopWidget::availableGeometry`).
    pub fn available_geometry(&self) -> ScreenGeometry {
        let monitor = self.cursor_screen_geometry();
        let current_desktop = self
            .conn
            .get_property(
                false,
                self.root,
                self.atoms.net_current_desktop,
                AtomEnum::CARDINAL,
                0,
                1,
            )
            .ok()
            .and_then(|c| c.reply().ok())
            .and_then(|r| {
                if r.format == 32 && r.value.len() >= 4 {
                    Some(u32::from_ne_bytes([
                        r.value[0], r.value[1], r.value[2], r.value[3],
                    ]))
                } else {
                    None
                }
            })
            .unwrap_or(0) as usize;
        let work = self
            .conn
            .get_property(
                false,
                self.root,
                self.atoms.net_workarea,
                AtomEnum::CARDINAL,
                0,
                64,
            )
            .ok()
            .and_then(|c| c.reply().ok())
            .and_then(|r| {
                let values: Vec<u32> = r
                    .value
                    .chunks(4)
                    .filter_map(|b| <[u8; 4]>::try_from(b).ok())
                    .map(u32::from_ne_bytes)
                    .collect();
                if values.len() < 4 {
                    return None;
                }
                let desktops = values.len() / 4;
                let idx = current_desktop.min(desktops - 1) * 4;
                Some((
                    values[idx] as i32,
                    values[idx + 1] as i32,
                    values[idx + 2] as i32,
                    values[idx + 3] as i32,
                ))
            });
        match work {
            Some((wx, wy, ww, wh)) if ww > 0 && wh > 0 => {
                intersect_work_area(monitor, wx, wy, ww, wh)
            }
            _ => monitor,
        }
    }

    /// Show the window on the monitor with the cursor (using its available
    /// work area) and focus it.
    pub fn show(&mut self) -> Result<(), PlatformError> {
        let geo = self.available_geometry();
        self.width = geo.width;
        self.height = geo.height;
        self.conn.configure_window(
            self.window,
            &x11rb::protocol::xproto::ConfigureWindowAux::new()
                .x(geo.x as i32)
                .y(geo.y as i32)
                .width(geo.width as u32)
                .height(geo.height as u32),
        )?;
        self.conn.map_window(self.window)?;
        self.conn.flush()?;
        self.conn.set_input_focus(
            x11rb::protocol::xproto::InputFocus::POINTER_ROOT,
            self.window,
            CURRENT_TIME,
        )?;
        self.conn.flush()?;
        self.visible = true;
        Ok(())
    }

    pub fn hide(&mut self) -> Result<(), PlatformError> {
        self.conn.unmap_window(self.window)?;
        self.conn.flush()?;
        self.visible = false;
        Ok(())
    }

    pub fn toggle(&mut self) -> Result<bool, PlatformError> {
        if self.visible {
            self.hide()?;
        } else {
            self.show()?;
        }
        Ok(self.visible)
    }

    pub fn resize(&mut self, width: u16, height: u16) -> Result<(), PlatformError> {
        if width != self.width || height != self.height {
            self.width = width;
            self.height = height;
            self.conn.configure_window(
                self.window,
                &x11rb::protocol::xproto::ConfigureWindowAux::new()
                    .width(width as u32)
                    .height(height as u32),
            )?;
            self.conn.flush()?;
        }
        Ok(())
    }

    /// Present a rendered RGBA image in the window using `PutImage`.
    pub fn put_image(&self, image: &Image) -> Result<(), PlatformError> {
        let w = image.width.min(u16::MAX as u32) as u16;
        let h = image.height.min(u16::MAX as u32) as u16;
        let data = image.to_bgra();
        self.conn
            .put_image(
                ImageFormat::Z_PIXMAP,
                self.window,
                self.gc,
                w,
                h,
                0,
                0,
                0,
                self.depth,
                &data,
            )?
            .check()?;
        self.conn.flush()?;
        Ok(())
    }

    /// Grab `Alt+F1` on the root window for all combinations of Lock and
    /// NumLock. A BadAccess conflict is reported and never panics.
    pub fn grab_alt_f1(&mut self) -> Result<HotkeyGrab, PlatformError> {
        let Some(&keycode) = self.keysym_to_keycode.get(&XK_F1) else {
            return Ok(HotkeyGrab {
                keycode: 0,
                combinations_grabbed: 0,
                conflict: true,
            });
        };
        let lock = ModMask::LOCK;
        let num = ModMask::M2;
        let masks = [
            ModMask::M1,
            ModMask::M1 | lock,
            ModMask::M1 | num,
            ModMask::M1 | lock | num,
        ];
        let mut grabbed = 0usize;
        let mut conflict = false;
        for mask in masks {
            let result = self
                .conn
                .grab_key(
                    false,
                    self.root,
                    mask,
                    keycode,
                    GrabMode::ASYNC,
                    GrabMode::ASYNC,
                )
                .map_err(PlatformError::from)
                .and_then(|cookie| cookie.check().map_err(PlatformError::from));
            match result {
                Ok(()) => grabbed += 1,
                Err(_) => conflict = true,
            }
        }
        self.conn.flush()?;
        let info = HotkeyGrab {
            keycode,
            combinations_grabbed: grabbed,
            conflict,
        };
        self.hotkey = Some(info);
        Ok(info)
    }

    pub fn hotkey_grab(&self) -> Option<HotkeyGrab> {
        self.hotkey
    }

    /// Keycode for an X11 keysym from the current keyboard mapping.
    pub fn keycode_for_keysym(&self, keysym: u32) -> Option<u8> {
        self.keysym_to_keycode.get(&keysym).copied()
    }

    pub fn keysym_of_keycode(&self, keycode: u8) -> Option<u32> {
        self.keycode_to_keysyms
            .get(&keycode)
            .and_then(|syms| syms.iter().copied().find(|&s| s != 0))
    }

    /// Effective keysym for a key press, taking the active XKB group,
    /// Shift and Caps Lock into account (for Unicode text input / shortcuts).
    pub fn keysym_for_keycode(&self, keycode: u8, state: u16) -> Option<u32> {
        let syms = self.keycode_to_keysyms.get(&keycode)?;
        let shift = (state & u16::from(KeyButMask::SHIFT)) != 0;
        let caps = (state & u16::from(KeyButMask::LOCK)) != 0;
        keysym_from_keymap(syms, self.xkb_group as usize, shift, caps)
    }

    pub fn keycode_for(&self, keysym: u32) -> Option<u8> {
        self.keycode_for_keysym(keysym)
    }

    /// Take ownership of the X11 CLIPBOARD selection with UTF-8 text.
    pub fn set_clipboard(&mut self, text: &str) -> Result<(), PlatformError> {
        self.clipboard_text = Some(text.to_string());
        self.conn
            .set_selection_owner(self.window, self.atoms.clipboard, CURRENT_TIME)?;
        self.conn.flush()?;
        Ok(())
    }

    /// Request UTF-8 text from the current CLIPBOARD owner. The result is
    /// delivered later as `PlatformEvent::PasteText`.
    pub fn request_clipboard(&mut self) -> Result<(), PlatformError> {
        let owner = self
            .conn
            .get_selection_owner(self.atoms.clipboard)?
            .reply()?
            .owner;
        if owner == NONE {
            return Ok(());
        }
        if owner == self.window {
            if let Some(text) = self.clipboard_text.clone() {
                self.conn.change_property8(
                    PropMode::REPLACE,
                    self.window,
                    self.atoms.clipboard_prop,
                    self.atoms.utf8_string,
                    text.as_bytes(),
                )?;
                self.conn.flush()?;
                self.clipboard_pending = true;
            }
            return Ok(());
        }
        self.conn.convert_selection(
            self.window,
            self.atoms.clipboard,
            self.atoms.utf8_string,
            self.atoms.clipboard_prop,
            CURRENT_TIME,
        )?;
        self.conn.flush()?;
        self.clipboard_pending = true;
        Ok(())
    }

    /// Drain queued X11 events without blocking. Errors on the connection
    /// are returned to the caller.
    pub fn poll_events(&mut self) -> Result<Vec<PlatformEvent>, PlatformError> {
        let mut out = Vec::new();
        while let Some(event) = self.conn.poll_for_event()? {
            match event {
                Event::Expose(ev) if ev.window == self.window => out.push(PlatformEvent::Expose),
                Event::MappingNotify(_) => {
                    // Reload the core mapping when xmodmap/setxkbmap changes it.
                    if let Ok((sym_to_code, code_to_syms)) = load_keymap(&self.conn) {
                        self.keysym_to_keycode = sym_to_code;
                        self.keycode_to_keysyms = code_to_syms;
                    }
                }
                Event::KeyPress(ev) => {
                    let state: u16 = ev.state.into();
                    if self.xkb_enabled {
                        if let Ok(cookie) = self.conn.xkb_get_state(0x0100) {
                            if let Ok(reply) = cookie.reply() {
                                self.xkb_group = u8::from(reply.group) & 0x0f;
                            }
                        }
                    }
                    // Global Alt+F1 grab delivered to the root window.
                    if ev.detail == self.hotkey.map(|h| h.keycode).unwrap_or(0)
                        && (state & u16::from(KeyButMask::MOD1)) != 0
                    {
                        out.push(PlatformEvent::Hotkey);
                    } else {
                        out.push(PlatformEvent::KeyPress {
                            keycode: ev.detail,
                            state,
                        });
                    }
                }
                Event::ButtonPress(ev) => out.push(PlatformEvent::ButtonPress {
                    button: ev.detail,
                    x: ev.event_x,
                    y: ev.event_y,
                    state: ev.state.into(),
                }),
                Event::ButtonRelease(ev) => out.push(PlatformEvent::ButtonRelease {
                    button: ev.detail,
                    x: ev.event_x,
                    y: ev.event_y,
                }),
                Event::MotionNotify(ev) => out.push(PlatformEvent::Motion {
                    x: ev.event_x,
                    y: ev.event_y,
                }),
                Event::FocusIn(ev) if ev.event == self.window => out.push(PlatformEvent::FocusIn),
                Event::FocusOut(ev) if ev.event == self.window => out.push(PlatformEvent::FocusOut),
                Event::ClientMessage(ev) if ev.window == self.window => {
                    if ev.format == 32 {
                        let data = ev.data.as_data32();
                        if ev.type_ == self.atoms.xdnd_status {
                            if let Some(src) = self.xdnd.as_mut() {
                                if data[0] as Window == self.window {
                                    src.accepted = (data[1] & 1) != 0;
                                    src.action = xdnd_resolve_action(
                                        data[4],
                                        self.atoms.xdnd_action_copy,
                                        self.atoms.xdnd_action_move,
                                        self.atoms.xdnd_action_link,
                                    );
                                }
                            }
                        } else if ev.type_ == self.atoms.xdnd_finished {
                            if let Some(src) = self.xdnd.as_mut() {
                                if data[0] as Window == self.window {
                                    src.accepted = false;
                                }
                            }
                        } else if ev.type_ == self.atoms.wm_protocols
                            && data.first() == Some(&self.atoms.wm_delete_window)
                        {
                            out.push(PlatformEvent::CloseRequested);
                        }
                    }
                }
                Event::SelectionRequest(ev) => {
                    self.answer_selection_request(&ev)?;
                }
                Event::SelectionClear(ev) => {
                    if ev.selection == self.atoms.xdnd_selection && ev.owner != self.window {
                        self.xdnd_url = None;
                    } else if ev.selection == self.atoms.clipboard && ev.owner != self.window {
                        self.clipboard_text = None;
                    }
                }
                Event::ConfigureNotify(ev) if ev.window == self.window => {
                    self.width = ev.width;
                    self.height = ev.height;
                    out.push(PlatformEvent::Configure {
                        width: ev.width,
                        height: ev.height,
                    });
                }
                _ => {}
            }
        }
        if self.clipboard_pending {
            if let Ok(cookie) = self.conn.get_property(
                true,
                self.window,
                self.atoms.clipboard_prop,
                AtomEnum::ANY,
                0,
                65536,
            ) {
                if let Ok(reply) = cookie.reply() {
                    if reply.type_ != NONE && reply.format == 8 {
                        let text = String::from_utf8_lossy(&reply.value).into_owned();
                        self.clipboard_pending = false;
                        if !text.is_empty() {
                            out.push(PlatformEvent::PasteText(text));
                        }
                    }
                }
            }
        }
        Ok(out)
    }

    pub fn sync(&self) -> Result<(), PlatformError> {
        self.conn.flush()?;
        Ok(())
    }

    fn send_xdnd_message(
        &self,
        target: Window,
        type_: Atom,
        data: [u32; 5],
    ) -> Result<(), PlatformError> {
        let event = ClientMessageEvent::new(32, target, type_, data);
        self.conn
            .send_event(false, target, EventMask::NO_EVENT, event)?;
        self.conn.flush()?;
        Ok(())
    }

    fn answer_selection_request(&self, ev: &SelectionRequestEvent) -> Result<(), PlatformError> {
        let property = if ev.property == NONE {
            ev.target
        } else {
            ev.property
        };
        let is_uri = ev.target == self.atoms.text_uri_list;
        let is_xdnd = ev.selection == self.atoms.xdnd_selection
            && self.xdnd_url.is_some()
            && (is_uri
                || ev.target == self.atoms.text_plain
                || ev.target == self.atoms.text_plain_utf8
                || ev.target == self.atoms.text
                || ev.target == self.atoms.utf8_string);
        let is_clipboard = ev.selection == self.atoms.clipboard && self.clipboard_text.is_some();
        let notify = if is_xdnd {
            let data = self.xdnd_url.as_deref().unwrap_or_default();
            let prop_type = if is_uri {
                self.atoms.text_uri_list
            } else {
                self.atoms.utf8_string
            };
            self.conn.change_property8(
                PropMode::REPLACE,
                ev.requestor,
                property,
                prop_type,
                data.as_bytes(),
            )?;
            SelectionNotifyEvent {
                response_type: SELECTION_NOTIFY_EVENT,
                sequence: 0,
                time: ev.time,
                requestor: ev.requestor,
                selection: ev.selection,
                target: ev.target,
                property,
            }
        } else if is_clipboard {
            if ev.target == self.atoms.targets {
                self.conn.change_property32(
                    PropMode::REPLACE,
                    ev.requestor,
                    property,
                    AtomEnum::ATOM,
                    &[
                        self.atoms.targets,
                        self.atoms.utf8_string,
                        self.atoms.text_plain_utf8,
                        self.atoms.text_plain,
                        self.atoms.text,
                        AtomEnum::STRING.into(),
                    ],
                )?;
            } else if ev.target == self.atoms.utf8_string
                || ev.target == self.atoms.text_plain_utf8
                || ev.target == self.atoms.text_plain
                || ev.target == self.atoms.text
                || ev.target == AtomEnum::STRING.into()
            {
                self.conn.change_property8(
                    PropMode::REPLACE,
                    ev.requestor,
                    property,
                    self.atoms.utf8_string,
                    self.clipboard_text.as_deref().unwrap_or("").as_bytes(),
                )?;
            } else {
                self.conn.delete_property(ev.requestor, property)?;
                self.conn.send_event(
                    false,
                    ev.requestor,
                    EventMask::NO_EVENT,
                    SelectionNotifyEvent {
                        response_type: SELECTION_NOTIFY_EVENT,
                        sequence: 0,
                        time: ev.time,
                        requestor: ev.requestor,
                        selection: ev.selection,
                        target: ev.target,
                        property: NONE,
                    },
                )?;
                self.conn.flush()?;
                return Ok(());
            }
            SelectionNotifyEvent {
                response_type: SELECTION_NOTIFY_EVENT,
                sequence: 0,
                time: ev.time,
                requestor: ev.requestor,
                selection: ev.selection,
                target: ev.target,
                property,
            }
        } else {
            SelectionNotifyEvent {
                response_type: SELECTION_NOTIFY_EVENT,
                sequence: 0,
                time: ev.time,
                requestor: ev.requestor,
                selection: ev.selection,
                target: ev.target,
                property: NONE,
            }
        };
        self.conn
            .send_event(false, ev.requestor, EventMask::NO_EVENT, notify)?;
        self.conn.flush()?;
        Ok(())
    }

    fn find_xdnd_target(&self) -> Option<(Window, u8)> {
        let pointer = self.conn.query_pointer(self.root).ok()?.reply().ok()?;
        let mut win = pointer.child;
        if win == NONE || win == self.window {
            return None;
        }
        for _ in 0..16 {
            if let Ok(cookie) =
                self.conn
                    .get_property(false, win, self.atoms.xdnd_aware, AtomEnum::ATOM, 0, 1)
            {
                if let Ok(prop) = cookie.reply() {
                    if prop.format == 32 && prop.value.len() >= 4 {
                        let version = u32::from_ne_bytes([
                            prop.value[0],
                            prop.value[1],
                            prop.value[2],
                            prop.value[3],
                        ]);
                        return Some((win, version.clamp(1, 5) as u8));
                    }
                }
            }
            if win == self.root {
                break;
            }
            match self.conn.query_tree(win).ok().and_then(|c| c.reply().ok()) {
                Some(tree) if tree.parent != NONE && tree.parent != win => win = tree.parent,
                _ => break,
            }
        }
        None
    }

    /// Start an outgoing XDND drag for `url`. The launcher window becomes the
    /// owner of `XdndSelection` and the pointer is grabbed on the root window
    /// so motion/release events keep arriving even after the launcher is hidden.
    pub fn xdnd_begin(&mut self, url: &str, icon: Option<&Image>) -> Result<(), PlatformError> {
        self.xdnd_url = Some(format!("{url}\r\n"));
        self.xdnd = Some(XdndSource {
            target: None,
            version: 5,
            accepted: false,
            action: self.atoms.xdnd_action_copy,
        });
        if let Some(icon) = icon {
            let _ = self.create_xdnd_icon(icon);
        }
        self.conn
            .set_selection_owner(self.window, self.atoms.xdnd_selection, CURRENT_TIME)?;
        // Advertise Copy/Move/Link like the reference QDrag
        // (`exec(Copy | Move | Link, Copy)`).
        self.conn.change_property32(
            PropMode::REPLACE,
            self.window,
            self.atoms.xdnd_action_list,
            AtomEnum::ATOM,
            &[
                self.atoms.xdnd_action_copy,
                self.atoms.xdnd_action_move,
                self.atoms.xdnd_action_link,
            ],
        )?;
        let mask = EventMask::POINTER_MOTION | EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE;
        let _ = self
            .conn
            .grab_pointer(
                false,
                self.root,
                mask,
                GrabMode::ASYNC,
                GrabMode::ASYNC,
                NONE,
                NONE,
                CURRENT_TIME,
            )?
            .reply()?;
        // Grab the keyboard so Escape can cancel an outgoing drag even while
        // the launcher window is hidden.
        if let Ok(cookie) = self.conn.grab_keyboard(
            false,
            self.window,
            CURRENT_TIME,
            GrabMode::ASYNC,
            GrabMode::ASYNC,
        ) {
            let _ = cookie.reply();
        }
        self.conn.flush()?;
        Ok(())
    }

    /// Action currently negotiated with the XDND target (Copy by default).
    pub fn xdnd_action(&self) -> Option<Atom> {
        self.xdnd.as_ref().map(|s| s.action)
    }

    fn create_xdnd_icon(&mut self, image: &Image) -> Result<(), PlatformError> {
        self.destroy_xdnd_icon();
        let screen = &self.conn.setup().roots[self.screen_num];
        let win = self.conn.generate_id()?;
        let gc = self.conn.generate_id()?;
        let w = image.width.clamp(1, u16::MAX as u32) as u16;
        let h = image.height.clamp(1, u16::MAX as u32) as u16;
        let pointer = self.conn.query_pointer(self.root)?.reply()?;
        let x = (pointer.root_x as i32 - w as i32 / 2).max(0) as i16;
        let y = (pointer.root_y as i32 - h as i32 / 2).max(0) as i16;
        let aux = CreateWindowAux::new()
            .background_pixel(screen.black_pixel)
            .border_pixel(screen.black_pixel)
            .override_redirect(1)
            .event_mask(EventMask::NO_EVENT);
        self.conn.create_window(
            COPY_DEPTH_FROM_PARENT,
            win,
            self.root,
            x,
            y,
            w,
            h,
            0,
            WindowClass::INPUT_OUTPUT,
            screen.root_visual,
            &aux,
        )?;
        self.conn
            .create_gc(gc, win, &x11rb::protocol::xproto::CreateGCAux::new())?;
        let data = image.to_bgra();
        self.conn
            .put_image(
                ImageFormat::Z_PIXMAP,
                win,
                gc,
                w,
                h,
                0,
                0,
                0,
                self.depth,
                &data,
            )?
            .check()?;
        self.conn.map_window(win)?;
        self.conn.flush()?;
        self.xdnd_icon = Some((win, gc, w, h));
        Ok(())
    }

    fn move_xdnd_icon(&mut self, root_x: i16, root_y: i16) -> Result<(), PlatformError> {
        if let Some((win, _, w, h)) = self.xdnd_icon {
            let x = (root_x as i32 - w as i32 / 2).max(0);
            let y = (root_y as i32 - h as i32 / 2).max(0);
            self.conn.configure_window(
                win,
                &x11rb::protocol::xproto::ConfigureWindowAux::new().x(x).y(y),
            )?;
            self.conn.flush()?;
        }
        Ok(())
    }

    fn destroy_xdnd_icon(&mut self) {
        if let Some((win, gc, _, _)) = self.xdnd_icon.take() {
            let _ = self.conn.destroy_window(win);
            let _ = self.conn.free_gc(gc);
            let _ = self.conn.flush();
        }
    }

    pub fn xdnd_active(&self) -> bool {
        self.xdnd.is_some()
    }

    /// Find the XDND-aware window under the pointer and send `XdndEnter` /
    /// `XdndPosition`. Call on every pointer motion during an outgoing drag.
    pub fn xdnd_update(&mut self) -> Result<(), PlatformError> {
        if self.xdnd.is_none() {
            return Ok(());
        }
        let expected = self.find_xdnd_target();
        let pointer = self.conn.query_pointer(self.root)?.reply()?;
        if self.xdnd_icon.is_some() {
            self.move_xdnd_icon(pointer.root_x, pointer.root_y)?;
        }
        let new_target = expected.map(|(w, _)| w);
        let current_target = self.xdnd.as_ref().and_then(|s| s.target);
        if current_target != new_target {
            if let Some(old) = current_target {
                let _ =
                    self.send_xdnd_message(old, self.atoms.xdnd_leave, [self.window, 0, 0, 0, 0]);
            }
            if let Some((target, version)) = expected {
                if let Some(src) = self.xdnd.as_mut() {
                    src.target = Some(target);
                    src.version = version;
                    src.accepted = false;
                }
                let enter = [
                    self.window,
                    (version as u32) << 24,
                    self.atoms.text_uri_list,
                    self.atoms.text_plain,
                    self.atoms.text_plain_utf8,
                ];
                self.send_xdnd_message(target, self.atoms.xdnd_enter, enter)?;
            } else if let Some(src) = self.xdnd.as_mut() {
                src.target = None;
                src.accepted = false;
            }
        }
        if let Some((target, _)) = expected {
            let x = pointer.root_x.max(0) as u32;
            let y = pointer.root_y.max(0) as u32;
            let pos = [
                self.window,
                0,
                (x << 16) | y,
                CURRENT_TIME,
                self.atoms.xdnd_action_copy,
            ];
            self.send_xdnd_message(target, self.atoms.xdnd_position, pos)?;
        }
        self.conn.flush()?;
        Ok(())
    }

    /// Finish the outgoing drag: send `XdndDrop` when the target accepted the
    /// position (otherwise `XdndLeave`), release the pointer grab and return
    /// whether the drop was delivered.
    pub fn xdnd_finish(&mut self) -> Result<bool, PlatformError> {
        let Some(src) = self.xdnd.take() else {
            self.conn.ungrab_pointer(CURRENT_TIME)?;
            self.conn.flush()?;
            return Ok(false);
        };
        let mut dropped = false;
        if let Some(target) = src.target {
            if src.accepted {
                self.send_xdnd_message(
                    target,
                    self.atoms.xdnd_drop,
                    [self.window, 0, CURRENT_TIME, 0, 0],
                )?;
                dropped = true;
            } else {
                let _ = self.send_xdnd_message(
                    target,
                    self.atoms.xdnd_leave,
                    [self.window, 0, 0, 0, 0],
                );
            }
        }
        self.destroy_xdnd_icon();
        let _ = self.conn.ungrab_keyboard(CURRENT_TIME);
        self.conn.ungrab_pointer(CURRENT_TIME)?;
        self.conn.flush()?;
        Ok(dropped)
    }

    /// Cancel the outgoing XDND drag (Escape): send `XdndLeave` to the
    /// current target, release the keyboard/pointer grabs and clear the
    /// selection owner.
    pub fn xdnd_cancel(&mut self) -> Result<(), PlatformError> {
        if let Some(src) = self.xdnd.take() {
            if let Some(target) = src.target {
                let _ = self.send_xdnd_message(
                    target,
                    self.atoms.xdnd_leave,
                    [self.window, 0, 0, 0, 0],
                );
            }
        }
        self.xdnd_url = None;
        self.destroy_xdnd_icon();
        let _ = self
            .conn
            .set_selection_owner(NONE, self.atoms.xdnd_selection, CURRENT_TIME);
        let _ = self.conn.ungrab_keyboard(CURRENT_TIME);
        self.conn.ungrab_pointer(CURRENT_TIME)?;
        self.conn.flush()?;
        Ok(())
    }

    /// Root window id (used by tests/tools).
    pub fn root(&self) -> Window {
        self.root
    }

    /// Atom ids for diagnostics.
    pub fn ewmh_atoms(&self) -> (Atom, Atom, Atom) {
        (
            self.atoms.net_wm_state,
            self.atoms.net_wm_state_skip_taskbar,
            self.atoms.net_wm_state_above,
        )
    }

    /// X11 connection file descriptor is owned by `x11rb`; this method
    /// verifies the connection is still alive.
    pub fn check_connection(&self) -> Result<(), PlatformError> {
        self.conn
            .get_input_focus()?
            .reply()
            .map(|_| ())
            .map_err(PlatformError::from)
    }

    /// Optional rectangle helper for future hit-testing.
    pub fn window_rect(&self) -> Rectangle {
        Rectangle {
            x: 0,
            y: 0,
            width: self.width,
            height: self.height,
        }
    }

    /// Close the X11 connection cleanly (window is destroyed by the server
    /// when the connection closes, but we do it explicitly).
    pub fn close(&mut self) {
        let _ = self.conn.destroy_window(self.window);
        let _ = self.conn.free_gc(self.gc);
        let _ = self.conn.flush();
    }
}

impl Drop for X11Window {
    fn drop(&mut self) {
        let _ = self.conn.unmap_window(self.window);
        let _ = self.conn.destroy_window(self.window);
        let _ = self.conn.free_gc(self.gc);
        let _ = self.conn.flush();
    }
}

type KeycodeKeysyms = HashMap<u8, Vec<u32>>;
type LoadedKeymap = (HashMap<u32, u8>, KeycodeKeysyms);

fn load_keymap(conn: &RustConnection) -> Result<LoadedKeymap, PlatformError> {
    let setup = conn.setup();
    let min = setup.min_keycode;
    let max = setup.max_keycode;
    let count = max - min + 1;
    let reply = conn.get_keyboard_mapping(min, count)?.reply()?;
    let per = reply.keysyms_per_keycode.max(1) as usize;
    let mut sym_to_code = HashMap::new();
    let mut code_to_syms = HashMap::new();
    for (i, chunk) in reply.keysyms.chunks(per).enumerate() {
        let keycode = min + i as u8;
        let syms: Vec<u32> = chunk.to_vec();
        if syms.iter().any(|&s| s != 0) {
            code_to_syms.insert(keycode, syms.clone());
        }
        for sym in syms {
            if sym != 0 {
                sym_to_code.entry(sym).or_insert(keycode);
            }
        }
    }
    Ok((sym_to_code, code_to_syms))
}

fn intersect_work_area(
    monitor: ScreenGeometry,
    wx: i32,
    wy: i32,
    ww: i32,
    wh: i32,
) -> ScreenGeometry {
    let mx0 = monitor.x as i32;
    let my0 = monitor.y as i32;
    let mx1 = mx0 + monitor.width as i32;
    let my1 = my0 + monitor.height as i32;
    let x0 = mx0.max(wx);
    let y0 = my0.max(wy);
    let x1 = mx1.min(wx + ww);
    let y1 = my1.min(wy + wh);
    if x1 <= x0 || y1 <= y0 {
        return monitor;
    }
    ScreenGeometry {
        x: x0 as i16,
        y: y0 as i16,
        width: (x1 - x0) as u16,
        height: (y1 - y0) as u16,
    }
}

/// Pick the keysym for a key from its core keyboard mapping columns
/// (`[group0, group0+Shift, group1, group1+Shift, ...]`), applying the XKB
/// group and Caps Lock. Unknown/empty groups fall back to group 0.
pub fn keysym_from_keymap(syms: &[u32], group: usize, shift: bool, caps: bool) -> Option<u32> {
    if syms.is_empty() {
        return None;
    }
    let mut index = group.saturating_mul(2) + usize::from(shift);
    if index >= syms.len() {
        index = usize::from(shift).min(syms.len() - 1);
    }
    let mut sym = syms[index];
    if sym == 0 {
        sym = syms.iter().copied().find(|&s| s != 0).unwrap_or(0);
    }
    if sym == 0 {
        return None;
    }
    // Caps Lock affects alphabetic keysyms (and Shift inverts it).
    if caps {
        if let Some(ch) = keysym_char(sym) {
            if ch.is_alphabetic() {
                let mapped = if shift {
                    ch.to_lowercase().next()
                } else {
                    ch.to_uppercase().next()
                };
                if let Some(cased) = mapped {
                    if cased != ch {
                        return Some(0x0100_0000 + cased as u32);
                    }
                }
            }
        }
    }
    Some(sym)
}

/// Convert an X11 keysym to the Unicode character it produces. Supports
/// ASCII, Latin-1, Unicode keysyms (`0x01000000 + codepoint`), the legacy
/// Cyrillic keysym range (Russian/Ukrainian/etc. layouts) and keypad digits.
pub fn keysym_char(keysym: u32) -> Option<char> {
    match keysym {
        0x0020..=0x007e => char::from_u32(keysym),
        0x00a0..=0x00ff => char::from_u32(keysym),
        0x0100_0000..=0x0110_ffff => char::from_u32(keysym - 0x0100_0000),
        0xffb0..=0xffb9 => char::from_u32(b'0' as u32 + (keysym - 0xffb0)),
        0x06a0..=0x06ff => CYRILLIC_KEYSYMS
            .binary_search_by_key(&(keysym as u16), |&(k, _)| k)
            .ok()
            .map(|idx| CYRILLIC_KEYSYMS[idx].1),
        _ => None,
    }
}

static CYRILLIC_KEYSYMS: &[(u16, char)] = &[
    (0x06a1, '\u{0452}'),
    (0x06a2, '\u{0453}'),
    (0x06a3, '\u{0451}'),
    (0x06a4, '\u{0454}'),
    (0x06a5, '\u{0455}'),
    (0x06a6, '\u{0456}'),
    (0x06a7, '\u{0457}'),
    (0x06a8, '\u{0458}'),
    (0x06a9, '\u{0459}'),
    (0x06aa, '\u{045a}'),
    (0x06ab, '\u{045b}'),
    (0x06ac, '\u{045c}'),
    (0x06ad, '\u{0491}'),
    (0x06ae, '\u{045e}'),
    (0x06af, '\u{045f}'),
    (0x06b0, '\u{2116}'),
    (0x06b1, '\u{0402}'),
    (0x06b2, '\u{0403}'),
    (0x06b3, '\u{0401}'),
    (0x06b4, '\u{0404}'),
    (0x06b5, '\u{0405}'),
    (0x06b6, '\u{0406}'),
    (0x06b7, '\u{0407}'),
    (0x06b8, '\u{0408}'),
    (0x06b9, '\u{0409}'),
    (0x06ba, '\u{040a}'),
    (0x06bb, '\u{040b}'),
    (0x06bc, '\u{040c}'),
    (0x06bd, '\u{0490}'),
    (0x06be, '\u{040e}'),
    (0x06bf, '\u{040f}'),
    (0x06c0, '\u{044e}'),
    (0x06c1, '\u{0430}'),
    (0x06c2, '\u{0431}'),
    (0x06c3, '\u{0446}'),
    (0x06c4, '\u{0434}'),
    (0x06c5, '\u{0435}'),
    (0x06c6, '\u{0444}'),
    (0x06c7, '\u{0433}'),
    (0x06c8, '\u{0445}'),
    (0x06c9, '\u{0438}'),
    (0x06ca, '\u{0439}'),
    (0x06cb, '\u{043a}'),
    (0x06cc, '\u{043b}'),
    (0x06cd, '\u{043c}'),
    (0x06ce, '\u{043d}'),
    (0x06cf, '\u{043e}'),
    (0x06d0, '\u{043f}'),
    (0x06d1, '\u{044f}'),
    (0x06d2, '\u{0440}'),
    (0x06d3, '\u{0441}'),
    (0x06d4, '\u{0442}'),
    (0x06d5, '\u{0443}'),
    (0x06d6, '\u{0436}'),
    (0x06d7, '\u{0432}'),
    (0x06d8, '\u{044c}'),
    (0x06d9, '\u{044b}'),
    (0x06da, '\u{0437}'),
    (0x06db, '\u{0448}'),
    (0x06dc, '\u{044d}'),
    (0x06dd, '\u{0449}'),
    (0x06de, '\u{0447}'),
    (0x06df, '\u{044a}'),
    (0x06e0, '\u{042e}'),
    (0x06e1, '\u{0410}'),
    (0x06e2, '\u{0411}'),
    (0x06e3, '\u{0426}'),
    (0x06e4, '\u{0414}'),
    (0x06e5, '\u{0415}'),
    (0x06e6, '\u{0424}'),
    (0x06e7, '\u{0413}'),
    (0x06e8, '\u{0425}'),
    (0x06e9, '\u{0418}'),
    (0x06ea, '\u{0419}'),
    (0x06eb, '\u{041a}'),
    (0x06ec, '\u{041b}'),
    (0x06ed, '\u{041c}'),
    (0x06ee, '\u{041d}'),
    (0x06ef, '\u{041e}'),
    (0x06f0, '\u{041f}'),
    (0x06f1, '\u{042f}'),
    (0x06f2, '\u{0420}'),
    (0x06f3, '\u{0421}'),
    (0x06f4, '\u{0422}'),
    (0x06f5, '\u{0423}'),
    (0x06f6, '\u{0416}'),
    (0x06f7, '\u{0412}'),
    (0x06f8, '\u{042c}'),
    (0x06f9, '\u{042b}'),
    (0x06fa, '\u{0417}'),
    (0x06fb, '\u{0428}'),
    (0x06fc, '\u{042d}'),
    (0x06fd, '\u{0429}'),
    (0x06fe, '\u{0427}'),
    (0x06ff, '\u{042a}'),
];

/// Resolve the action chosen by an XDND target in `XdndStatus`; unknown or
/// zero actions fall back to Copy (the reference drag default).
fn xdnd_resolve_action(chosen: Atom, copy: Atom, mov: Atom, link: Atom) -> Atom {
    if chosen == mov {
        mov
    } else if chosen == link {
        link
    } else {
        copy
    }
}

/// Convert X11 key state to whether Shift is held (helper for text input).
pub fn shift_held(state: u16) -> bool {
    (state & u16::from(KeyButMask::SHIFT)) != 0
}

pub fn ctrl_held(state: u16) -> bool {
    (state & u16::from(KeyButMask::CONTROL)) != 0
}

pub fn alt_held(state: u16) -> bool {
    (state & u16::from(KeyButMask::MOD1)) != 0
}

/// Map wheel button numbers (X11: 4/5 vertical, 6/7 horizontal) to a
/// direction; other buttons return `None`.
pub fn wheel_direction(button: u8) -> Option<WheelDirection> {
    match button {
        4 => Some(WheelDirection::Up),
        5 => Some(WheelDirection::Down),
        6 => Some(WheelDirection::Left),
        7 => Some(WheelDirection::Right),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WheelDirection {
    Up,
    Down,
    Left,
    Right,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wheel_and_modifier_helpers() {
        assert_eq!(wheel_direction(4), Some(WheelDirection::Up));
        assert_eq!(wheel_direction(5), Some(WheelDirection::Down));
        assert_eq!(wheel_direction(1), None);
        assert!(shift_held(u16::from(KeyButMask::SHIFT)));
        assert!(ctrl_held(u16::from(KeyButMask::CONTROL)));
        assert!(alt_held(u16::from(KeyButMask::MOD1)));
    }

    #[test]
    fn keysym_char_supports_ascii_latin_cyrillic_and_unicode() {
        assert_eq!(keysym_char(0x63), Some('c'));
        assert_eq!(keysym_char(0x41), Some('A'));
        assert_eq!(keysym_char(0x00e9), Some('é'));
        // Legacy X11 Russian keysyms.
        assert_eq!(keysym_char(0x06c1), Some('а'));
        assert_eq!(keysym_char(0x06d1), Some('я'));
        assert_eq!(keysym_char(0x06e1), Some('А'));
        assert_eq!(keysym_char(0x06f1), Some('Я'));
        assert_eq!(keysym_char(0x06a3), Some('ё'));
        assert_eq!(keysym_char(0x06b3), Some('Ё'));
        assert_eq!(keysym_char(0x06b0), Some('№'));
        // Unicode keysyms (0x01000000 + codepoint).
        assert_eq!(keysym_char(0x0100_0000 + 'ж' as u32), Some('ж'));
        assert_eq!(keysym_char(0x0100_0000 + 'Ω' as u32), Some('Ω'));
        assert_eq!(keysym_char(0xffff), None);
    }

    #[test]
    fn keymap_group_selects_cyrillic_layout() {
        // Typical core keymap for keycode 38 with us+ru groups.
        let syms = [0x61, 0x41, 0x06c6, 0x06e6];
        assert_eq!(keysym_from_keymap(&syms, 0, false, false), Some(0x61));
        assert_eq!(keysym_from_keymap(&syms, 0, true, false), Some(0x41));
        let ru = keysym_from_keymap(&syms, 1, false, false).unwrap();
        assert_eq!(keysym_char(ru), Some('ф'));
        let ru_shift = keysym_from_keymap(&syms, 1, true, false).unwrap();
        assert_eq!(keysym_char(ru_shift), Some('Ф'));
        let ru_caps = keysym_from_keymap(&syms, 1, false, true).unwrap();
        assert_eq!(keysym_char(ru_caps), Some('Ф'));
        let ru_caps_shift = keysym_from_keymap(&syms, 1, true, true).unwrap();
        assert_eq!(keysym_char(ru_caps_shift), Some('ф'));
        // Missing group falls back to the first group.
        assert_eq!(keysym_from_keymap(&syms, 3, false, false), Some(0x61));
        assert_eq!(keysym_from_keymap(&[], 0, false, false), None);
    }

    #[test]
    fn xdnd_negotiates_copy_move_and_link_actions() {
        // XDND target may choose Move or Link from the action list; unknown
        // or zero actions default to Copy.
        assert_eq!(xdnd_resolve_action(11, 10, 11, 12), 11);
        assert_eq!(xdnd_resolve_action(12, 10, 11, 12), 12);
        assert_eq!(xdnd_resolve_action(10, 10, 11, 12), 10);
        assert_eq!(xdnd_resolve_action(0, 10, 11, 12), 10);
        assert_eq!(xdnd_resolve_action(99, 10, 11, 12), 10);
    }

    #[test]
    fn work_area_intersects_monitor_and_handles_panels() {
        let monitor = ScreenGeometry {
            x: 0,
            y: 0,
            width: 1280,
            height: 1024,
        };
        let full = intersect_work_area(monitor, 0, 0, 1280, 1024);
        assert_eq!(full, monitor);
        let bottom_panel = intersect_work_area(monitor, 0, 0, 1280, 984);
        assert_eq!(
            bottom_panel,
            ScreenGeometry {
                x: 0,
                y: 0,
                width: 1280,
                height: 984
            }
        );
        let top_and_bottom = intersect_work_area(monitor, 0, 30, 1280, 970);
        assert_eq!(
            top_and_bottom,
            ScreenGeometry {
                x: 0,
                y: 30,
                width: 1280,
                height: 970
            }
        );
        // A work area on another monitor does not shrink the current one.
        let other = intersect_work_area(monitor, 2000, 0, 1920, 1080);
        assert_eq!(other, monitor);
        let monitor2 = ScreenGeometry {
            x: 1920,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let second = intersect_work_area(monitor2, 1920, 0, 1920, 1040);
        assert_eq!(
            second,
            ScreenGeometry {
                x: 1920,
                y: 0,
                width: 1920,
                height: 1040
            }
        );
    }
}
