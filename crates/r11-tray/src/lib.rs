//! StatusNotifierItem (SNI) tray/panel icon.
//!
//! Registers a D-Bus service `org.kde.StatusNotifierItem-<pid>-1` with the
//! `org.kde.StatusNotifierItem` interface and registers it with the
//! `org.kde.StatusNotifierWatcher` when one is available. Clicking the icon
//! (`Activate`) sends a launcher command over the shared channel.
//!
//! Pure Rust on top of `zbus`; no libappindicator/Qt/GTK libraries.

#![forbid(unsafe_code)]

mod xembed;
pub use xembed::{spawn_xembed, XEmbedHandle};

use std::collections::HashMap;
use std::sync::mpsc::Sender;

use r11_dbus::LauncherCommand;
use zbus::blocking::Connection;
use zbus::dbus_interface;
use zvariant::{OwnedObjectPath, OwnedValue, StructureBuilder, Value};

/// D-Bus object path of the SNI item.
pub const SNI_PATH: &str = "/StatusNotifierItem";
/// Interface name defined by the StatusNotifierItem specification.
pub const SNI_INTERFACE: &str = "org.kde.StatusNotifierItem";
/// Watcher service and path.
pub const WATCHER_NAME: &str = "org.kde.StatusNotifierWatcher";
pub const WATCHER_PATH: &str = "/StatusNotifierWatcher";
pub const WATCHER_INTERFACE: &str = "org.kde.StatusNotifierWatcher";
/// Object path of the DBusMenu exported by the tray item.
pub const MENU_PATH: &str = "/MenuBar";
pub const MENU_INTERFACE: &str = "com.canonical.dbusmenu";

/// Pixel data for `IconPixmap`: width, height, ARGB32 big-endian bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconPixmap {
    pub width: i32,
    pub height: i32,
    pub argb: Vec<u8>,
}

impl IconPixmap {
    /// Convert from RGBA8 bytes (as produced by `r11-render`) to SNI ARGB32
    /// network byte order (`AARRGGBB`).
    pub fn from_rgba(width: u32, height: u32, rgba: &[u8]) -> Option<Self> {
        if rgba.len() != (width as usize) * (height as usize) * 4 {
            return None;
        }
        let mut argb = Vec::with_capacity(rgba.len());
        for i in (0..rgba.len()).step_by(4) {
            argb.push(rgba[i + 3]);
            argb.push(rgba[i]);
            argb.push(rgba[i + 1]);
            argb.push(rgba[i + 2]);
        }
        Some(Self {
            width: width as i32,
            height: height as i32,
            argb,
        })
    }
}

type IconPixmaps = Vec<(i32, i32, Vec<u8>)>;
type ToolTip = (String, IconPixmaps, String, String);

struct StatusNotifierItem {
    sender: Sender<LauncherCommand>,
    icon_name: String,
    title: String,
    icon_pixmaps: IconPixmaps,
    catalog: Option<r11_i18n::Catalog>,
}

#[dbus_interface(name = "org.kde.StatusNotifierItem")]
impl StatusNotifierItem {
    #[dbus_interface(property)]
    fn category(&self) -> String {
        "ApplicationStatus".to_string()
    }

    #[dbus_interface(property)]
    fn id(&self) -> String {
        "r11-launcher".to_string()
    }

    #[dbus_interface(property)]
    fn title(&self) -> String {
        self.title.clone()
    }

    #[dbus_interface(property)]
    fn status(&self) -> String {
        "Active".to_string()
    }

    #[dbus_interface(property)]
    fn window_id(&self) -> i32 {
        0
    }

    #[dbus_interface(property)]
    fn icon_theme_path(&self) -> String {
        String::new()
    }

    #[dbus_interface(property)]
    fn icon_name(&self) -> String {
        self.icon_name.clone()
    }

    #[dbus_interface(property)]
    fn icon_pixmap(&self) -> IconPixmaps {
        self.icon_pixmaps.clone()
    }

    #[dbus_interface(property)]
    fn overlay_icon_name(&self) -> String {
        String::new()
    }

    #[dbus_interface(property)]
    fn overlay_icon_pixmap(&self) -> IconPixmaps {
        Vec::new()
    }

    #[dbus_interface(property)]
    fn attention_icon_name(&self) -> String {
        String::new()
    }

    #[dbus_interface(property)]
    fn attention_icon_pixmap(&self) -> IconPixmaps {
        Vec::new()
    }

    #[dbus_interface(property)]
    fn attention_movie_name(&self) -> String {
        String::new()
    }

    #[dbus_interface(property)]
    fn tool_tip(&self) -> ToolTip {
        let description = self
            .catalog
            .as_ref()
            .map(|c| c.gettext("Application Launcher").to_string())
            .unwrap_or_else(|| "Application Launcher".to_string());
        (
            self.icon_name.clone(),
            self.icon_pixmaps.clone(),
            self.title.clone(),
            description,
        )
    }

    #[dbus_interface(property)]
    fn item_is_menu(&self) -> bool {
        false
    }

    #[dbus_interface(property)]
    fn menu(&self) -> OwnedObjectPath {
        OwnedObjectPath::try_from(MENU_PATH).expect("static object path")
    }

    /// Left click on the tray/panel icon: toggle the launcher window.
    fn activate(&self, _x: i32, _y: i32) {
        let _ = self.sender.send(LauncherCommand::Toggle);
    }

    /// Middle click: show the launcher.
    fn secondary_activate(&self, _x: i32, _y: i32) {
        let _ = self.sender.send(LauncherCommand::Show);
    }

    /// Right click: currently toggles as well until the D-Bus menu lands.
    fn context_menu(&self, _x: i32, _y: i32) {
        let _ = self.sender.send(LauncherCommand::Toggle);
    }
}

type MenuProps = HashMap<String, OwnedValue>;
type LayoutTuple = (i32, MenuProps, Vec<OwnedValue>);

const MENU_ITEMS: [(i32, &str); 4] = [
    (1, "Open / Close"),
    (2, "Lock Screen"),
    (3, "Log Out"),
    (4, "Quit"),
];

fn ov_str(value: &str) -> OwnedValue {
    OwnedValue::from(Value::from(value.to_string()))
}

fn standard_props(label: &str) -> MenuProps {
    let mut props = MenuProps::new();
    props.insert("label".into(), ov_str(label));
    props.insert("enabled".into(), OwnedValue::from(true));
    props.insert("visible".into(), OwnedValue::from(true));
    props.insert("type".into(), ov_str("standard"));
    props
}

fn root_props() -> MenuProps {
    let mut props = MenuProps::new();
    props.insert("children-display".into(), ov_str("submenu"));
    props
}

fn layout_owned(id: i32, props: MenuProps, children: Vec<OwnedValue>) -> OwnedValue {
    let structure = StructureBuilder::new()
        .append_field(Value::from(id))
        .append_field(Value::new(props))
        .append_field(Value::new(children))
        .build();
    OwnedValue::from(Value::Structure(structure))
}

/// Minimal `com.canonical.dbusmenu` implementation exposed by the SNI item.
pub struct DbusMenu {
    sender: Sender<LauncherCommand>,
    catalog: Option<r11_i18n::Catalog>,
}

impl DbusMenu {
    fn label(&self, msgid: &str) -> String {
        self.catalog
            .as_ref()
            .map(|c| c.gettext(msgid).to_string())
            .unwrap_or_else(|| msgid.to_string())
    }

    fn props_for_id(&self, id: i32) -> Option<MenuProps> {
        if id == 0 {
            return Some(root_props());
        }
        MENU_ITEMS
            .iter()
            .find(|(item_id, _)| *item_id == id)
            .map(|(_, label)| standard_props(&self.label(label)))
    }
}

#[dbus_interface(name = "com.canonical.dbusmenu")]
impl DbusMenu {
    #[dbus_interface(property)]
    fn version(&self) -> u32 {
        3
    }

    #[dbus_interface(property)]
    fn text_direction(&self) -> String {
        "ltr".to_string()
    }

    #[dbus_interface(property)]
    fn status(&self) -> String {
        "normal".to_string()
    }

    #[dbus_interface(property)]
    fn icon_theme_path(&self) -> Vec<String> {
        Vec::new()
    }

    fn get_layout(
        &self,
        parent_id: i32,
        recursion_depth: i32,
        _property_names: Vec<String>,
    ) -> (u32, LayoutTuple) {
        let props = self.props_for_id(parent_id).unwrap_or_default();
        let children = if parent_id == 0 && recursion_depth != 0 {
            MENU_ITEMS
                .iter()
                .map(|(id, label)| {
                    layout_owned(*id, standard_props(&self.label(label)), Vec::new())
                })
                .collect()
        } else {
            Vec::new()
        };
        (1, (parent_id, props, children))
    }

    fn get_group_properties(
        &self,
        ids: Vec<i32>,
        _property_names: Vec<String>,
    ) -> Vec<(i32, MenuProps)> {
        ids.into_iter()
            .filter_map(|id| self.props_for_id(id).map(|props| (id, props)))
            .collect()
    }

    fn get_property(&self, id: i32, name: String) -> OwnedValue {
        self.props_for_id(id)
            .and_then(|props| props.get(&name).cloned())
            .unwrap_or_else(|| OwnedValue::from(false))
    }

    fn event(&self, id: i32, event_id: String, _data: OwnedValue, _timestamp: u32) {
        if event_id != "clicked" {
            return;
        }
        let command = match id {
            1 => Some(LauncherCommand::Toggle),
            2 => Some(LauncherCommand::Lock),
            3 => Some(LauncherCommand::Logout),
            4 => Some(LauncherCommand::Quit),
            _ => None,
        };
        if let Some(cmd) = command {
            let _ = self.sender.send(cmd);
        }
    }

    fn about_to_show(&self, _id: i32) -> bool {
        true
    }
}

/// Service name for the SNI item of the current process.
pub fn service_name_for_pid(pid: u32) -> String {
    format!("org.kde.StatusNotifierItem-{pid}-1")
}

pub fn default_service_name() -> String {
    service_name_for_pid(std::process::id())
}

/// Handle keeping the SNI service alive. Dropping it closes the D-Bus
/// connection and removes the well-known name.
pub struct TrayHandle {
    _connection: Connection,
    service_name: String,
    registered_with_watcher: bool,
}

impl TrayHandle {
    pub fn service_name(&self) -> &str {
        &self.service_name
    }

    pub fn is_registered_with_watcher(&self) -> bool {
        self.registered_with_watcher
    }
}

/// Publish the StatusNotifierItem and register it with the watcher if one is
/// running. Absence of the watcher is not an error; the item service remains
/// available for DE hosts that discover items directly.
pub fn spawn(
    sender: Sender<LauncherCommand>,
    icon_name: &str,
    title: &str,
    icon: Option<IconPixmap>,
) -> Result<TrayHandle, String> {
    let service_name = default_service_name();
    let icon_pixmaps = icon
        .map(|p| vec![(p.width, p.height, p.argb)])
        .unwrap_or_default();
    let catalog = r11_i18n::load_default(r11_core::I18N_DOMAIN);
    let iface = StatusNotifierItem {
        sender: sender.clone(),
        icon_name: icon_name.to_string(),
        title: title.to_string(),
        icon_pixmaps,
        catalog: catalog.clone(),
    };
    let menu = DbusMenu { sender, catalog };
    let connection = zbus::blocking::ConnectionBuilder::session()
        .map_err(|e| format!("D-Bus session unavailable: {e}"))?
        .name(service_name.as_str())
        .map_err(|e| format!("cannot request SNI name {service_name}: {e}"))?
        .serve_at(SNI_PATH, iface)
        .map_err(|e| format!("cannot export StatusNotifierItem: {e}"))?
        .serve_at(MENU_PATH, menu)
        .map_err(|e| format!("cannot export DBusMenu: {e}"))?
        .build()
        .map_err(|e| format!("cannot start tray D-Bus service: {e}"))?;

    // Register with the watcher if present; ignore absence.
    let registered = connection
        .call_method(
            Some(WATCHER_NAME),
            WATCHER_PATH,
            Some(WATCHER_INTERFACE),
            "RegisterStatusNotifierItem",
            &(service_name.as_str(),),
        )
        .is_ok();

    Ok(TrayHandle {
        _connection: connection,
        service_name,
        registered_with_watcher: registered,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn dbus_menu_labels_use_translation_catalog() {
        let po = "msgid \"Quit\"\nmsgstr \"Выйти\"\n\nmsgid \"Open / Close\"\nmsgstr \"Открыть / Закрыть\"\n";
        let entries = r11_i18n::parse_po(po).unwrap();
        let catalog = r11_i18n::Catalog::parse(&r11_i18n::write_mo(&entries)).unwrap();
        let (tx, _rx) = mpsc::channel();
        let menu = DbusMenu {
            sender: tx,
            catalog: Some(catalog),
        };
        assert_eq!(menu.label("Quit"), "Выйти");
        assert_eq!(menu.label("Lock Screen"), "Lock Screen");
        let props = menu.props_for_id(1).unwrap();
        let label = String::try_from(props.get("label").unwrap().clone()).unwrap();
        assert_eq!(label, "Открыть / Закрыть");
    }

    #[test]
    fn icon_pixmap_converts_rgba_to_argb() {
        let p = IconPixmap::from_rgba(1, 1, &[0x11, 0x22, 0x33, 0x44]).unwrap();
        assert_eq!(p.argb, vec![0x44, 0x11, 0x22, 0x33]);
        assert_eq!((p.width, p.height), (1, 1));
        assert!(IconPixmap::from_rgba(2, 2, &[0; 4]).is_none());
        assert_eq!(service_name_for_pid(42), "org.kde.StatusNotifierItem-42-1");
    }

    #[test]
    fn spawns_and_toggles_only_with_session_bus() {
        if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let handle = spawn(tx, "r11-launcher", "r11 Launcher", None).unwrap();
        let conn = Connection::session().unwrap();
        conn.call_method(
            Some(handle.service_name()),
            SNI_PATH,
            Some(SNI_INTERFACE),
            "Activate",
            &(10i32, 20i32),
        )
        .unwrap();
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            LauncherCommand::Toggle
        );
        conn.call_method(
            Some(handle.service_name()),
            SNI_PATH,
            Some(SNI_INTERFACE),
            "SecondaryActivate",
            &(0i32, 0i32),
        )
        .unwrap();
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            LauncherCommand::Show
        );
        // Read the IconName property through org.freedesktop.DBus.Properties.
        let reply = conn
            .call_method(
                Some(handle.service_name()),
                SNI_PATH,
                Some("org.freedesktop.DBus.Properties"),
                "Get",
                &(SNI_INTERFACE, "IconName"),
            )
            .unwrap();
        let (value,): (zvariant::OwnedValue,) = reply.body().unwrap();
        let name = String::try_from(value).unwrap();
        assert_eq!(name, "r11-launcher");

        // DBusMenu: root layout has four items, clicked items send commands.
        let reply = conn
            .call_method(
                Some(handle.service_name()),
                MENU_PATH,
                Some(MENU_INTERFACE),
                "GetLayout",
                &(0i32, -1i32, Vec::<String>::new()),
            )
            .unwrap();
        let (revision, layout): (u32, LayoutTuple) = reply.body().unwrap();
        assert_eq!(revision, 1);
        assert_eq!(layout.0, 0);
        assert_eq!(layout.1["children-display"], ov_str("submenu"));
        assert_eq!(layout.2.len(), 4);
        conn.call_method(
            Some(handle.service_name()),
            MENU_PATH,
            Some(MENU_INTERFACE),
            "Event",
            &(1i32, "clicked".to_string(), Value::from(false), 0u32),
        )
        .unwrap();
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            LauncherCommand::Toggle
        );
        conn.call_method(
            Some(handle.service_name()),
            MENU_PATH,
            Some(MENU_INTERFACE),
            "Event",
            &(4i32, "clicked".to_string(), Value::from(false), 0u32),
        )
        .unwrap();
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            LauncherCommand::Quit
        );
    }
}
