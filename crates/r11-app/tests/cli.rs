use std::fs;
use std::path::Path;
use std::process::{Command, Output};

struct Env {
    dir: tempfile::TempDir,
}

impl Env {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("config")).unwrap();
        fs::create_dir_all(root.join("data/applications")).unwrap();
        fs::create_dir_all(root.join("data-dirs")).unwrap();
        fs::create_dir_all(root.join("cache")).unwrap();
        fs::create_dir_all(root.join("runtime")).unwrap();
        fs::create_dir_all(root.join("home/Pictures")).unwrap();
        fs::create_dir_all(root.join("home/Documents")).unwrap();
        Self { dir }
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn write_app(&self, name: &str, body: &str) {
        fs::write(self.root().join("data/applications").join(name), body).unwrap();
    }

    fn run(&self, args: &[&str]) -> Output {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_r11-launcher"));
        cmd.args(args)
            .env_remove("DISPLAY")
            .env_remove("DBUS_SESSION_BUS_ADDRESS")
            .env_remove("R11_CONFIG_PATH")
            .env("HOME", self.root().join("home"))
            .env("XDG_CONFIG_HOME", self.root().join("config"))
            .env("XDG_DATA_HOME", self.root().join("data"))
            .env("XDG_DATA_DIRS", self.root().join("data-dirs"))
            .env("XDG_CACHE_HOME", self.root().join("cache"))
            .env("XDG_RUNTIME_DIR", self.root().join("runtime"))
            .env("LC_ALL", "C");
        cmd.output().unwrap()
    }

    fn fixture_apps(&self) {
        self.write_app(
            "firefox.desktop",
            "[Desktop Entry]\nType=Application\nName=Firefox\nComment=Web Browser\nIcon=firefox\nExec=firefox %u\n",
        );
        self.write_app(
            "kate.desktop",
            "[Desktop Entry]\nType=Application\nName=Kate\nGenericName=Text Editor\nIcon=kate\nExec=kate %F\n",
        );
        self.write_app(
            "hidden.desktop",
            "[Desktop Entry]\nType=Application\nName=Hidden\nNoDisplay=true\nExec=hidden\n",
        );
    }
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn version_and_help() {
    let env = Env::new();
    let out = env.run(&["--version"]);
    assert!(out.status.success());
    assert_eq!(stdout(&out).trim(), "r11-launcher 0.46.0");
    let out = env.run(&["-h"]);
    assert!(out.status.success());
    let text = stdout(&out);
    assert!(text.contains("--silent"));
    assert!(text.contains("--toggle"));
    assert!(text.contains("--dump-search"));
}

#[test]
fn unknown_argument_exits_2() {
    let env = Env::new();
    let out = env.run(&["--nope"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("unknown argument"));
}

#[test]
fn dump_apps_sorted_and_filters_nodisplay() {
    let env = Env::new();
    env.fixture_apps();
    let out = env.run(&["--dump-apps"]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    let text = stdout(&out);
    let captions: Vec<&str> = text
        .lines()
        .map(|l| l.split('\t').nth(1).unwrap())
        .collect();
    assert_eq!(captions, vec!["Firefox", "Kate"]);
    assert!(text.contains("\tfirefox\tWeb Browser\t"));
    assert!(text.contains("applications/firefox.desktop"));
    assert!(!text.contains("Hidden"));
}

#[test]
fn dump_search_groups() {
    let env = Env::new();
    env.fixture_apps();
    let out = env.run(&["--dump-search", "fire"]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    let text = stdout(&out);
    assert!(text.contains("[shell]"));
    assert!(text.contains("[services]"));
    assert!(text.contains("Firefox"));
    assert!(text.contains("services_firefox.desktop") || text.contains("firefox.desktop"));
}

#[test]
fn dump_places_docs_config_timeline() {
    let env = Env::new();
    env.fixture_apps();
    let home = env.root().join("home");
    // Places XBEL.
    fs::write(
        env.root().join("data/user-places.xbel"),
        "<xbel><bookmark href=\"file:///home/user/Documents\"><title>Documents</title></bookmark></xbel>",
    )
    .unwrap();
    let out = env.run(&["--dump-places"]);
    assert!(out.status.success());
    assert!(stdout(&out).contains("Documents\tfile:///home/user/Documents"));

    // Recent document desktop file.
    let recent_dir = env.root().join("data/RecentDocuments");
    fs::create_dir_all(&recent_dir).unwrap();
    let doc_path = home.join("report.pdf");
    fs::write(&doc_path, b"%PDF").unwrap();
    fs::write(
        recent_dir.join("report.desktop"),
        format!(
            "[Desktop Entry]\nType=Link\nName=Report\nIcon=application-pdf\nURL[$e]=file://{}\n",
            doc_path.display()
        ),
    )
    .unwrap();
    let out = env.run(&["--dump-docs"]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert!(stdout(&out).contains("Report\tfile://"));

    // Config output.
    fs::create_dir_all(env.root().join("config/r11-launcher")).unwrap();
    fs::write(
        env.root().join("config/r11-launcher/config.toml"),
        "background_opacity = 0.75\nrecent_apps = [\"kate\"]\n",
    )
    .unwrap();
    let out = env.run(&["--dump-config"]);
    assert!(out.status.success());
    let cfg = stdout(&out);
    assert!(cfg.contains("background_opacity = 0.75"));
    assert!(cfg.contains("kate"));

    // Timeline index sees a picture in ~/Pictures.
    let pic = home.join("Pictures/photo.jpg");
    fs::write(&pic, b"not-a-real-jpeg").unwrap();
    let out = env.run(&["--dump-timeline"]);
    assert!(out.status.success());
    let tl = stdout(&out);
    assert!(tl.contains("activities\t1"), "timeline: {tl}");
    assert!(tl.contains("days\t1"), "timeline: {tl}");
}

#[test]
fn dump_plugins_discovers_manifest() {
    let env = Env::new();
    let plugin_dir = env.root().join("data/r11-launcher/plugins/de-kde");
    fs::create_dir_all(&plugin_dir).unwrap();
    fs::write(
        plugin_dir.join("plugin.toml"),
        "id = \"de-kde\"\nname = \"KDE Integration\"\nversion = \"0.46.0\"\napi_version = 1\nkind = \"de-integration\"\ncapabilities = [\"run:kmenuedit\", \"dbus:org.kde.KRunner\"]\n",
    )
    .unwrap();
    // A broken manifest is reported but does not break discovery.
    let broken = env.root().join("data/r11-launcher/plugins/broken");
    fs::create_dir_all(&broken).unwrap();
    fs::write(
        broken.join("plugin.toml"),
        "id=\"broken\"\nname=\"B\"\nversion=\"1\"\nkind=\"nope\"\n",
    )
    .unwrap();
    let out = env.run(&["--plugins"]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    let text = stdout(&out);
    assert!(text.contains("de-kde\tKDE Integration\t0.46.0\tde-integration\tenabled=false"));
    assert!(text.contains("ungranted=run:kmenuedit,dbus:org.kde.KRunner"));
    assert!(text.contains("error\t"));
}

#[test]
fn plugin_management_cli_updates_config() {
    let env = Env::new();
    let plugin_dir = env.root().join("data/r11-launcher/plugins/de-kde");
    fs::create_dir_all(&plugin_dir).unwrap();
    fs::write(
        plugin_dir.join("plugin.toml"),
        "id = \"de-kde\"\nname = \"KDE Integration\"\nversion = \"0.46.0\"\napi_version = 1\nkind = \"de-integration\"\ncapabilities = [\"run:kmenuedit\", \"dbus:org.kde.KRunner\"]\n",
    )
    .unwrap();
    let out = env.run(&["--plugin-enable", "de-kde"]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert!(stdout(&out).contains("enabled"));
    // Undeclared capability is rejected with exit code 1.
    let out = env.run(&["--plugin-grant", "de-kde", "run:evil"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("does not declare"));
    let out = env.run(&["--plugin-grant", "de-kde", "run:kmenuedit"]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    let out = env.run(&["--plugins"]);
    let text = stdout(&out);
    assert!(text.contains("de-kde\tKDE Integration\t0.46.0\tde-integration\tenabled=true"));
    assert!(text.contains("ungranted=dbus:org.kde.KRunner"));
    // Revoke the grant and disable the plugin.
    let out = env.run(&["--plugin-revoke", "de-kde", "run:kmenuedit"]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert!(stdout(&out).contains("revoked"));
    let out = env.run(&["--plugins"]);
    let text = stdout(&out);
    assert!(text.contains("ungranted=run:kmenuedit,dbus:org.kde.KRunner"));
    let out = env.run(&["--plugin-disable", "de-kde"]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    let out = env.run(&["--plugins"]);
    assert!(stdout(&out).contains("enabled=false"));
}
