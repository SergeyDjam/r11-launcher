//! Pure-Rust build tool that emits sandboxed WASM action plugins.
//!
//! Plugins have no host imports and implement ABI v1:
//! `r11_api_version`, `r11_call`, `memory`, plus the optional structured text
//! request/response exports (`r11_request_ptr/cap`,
//! `r11_response_ptr/len`). They only return command templates; the host
//! checks grants and executes allowed programs.

#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;

fn write_plugin(dir: &str, wat: &str) {
    // Keep the text WAT source next to the generator as well: text files
    // survive source packaging that may skip binary assets, and tests can
    // regenerate equivalent WASM from them if needed.
    let wat_out: PathBuf = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("wat")
        .join(format!("{dir}.wat"));
    if let Some(parent) = wat_out.parent() {
        fs::create_dir_all(parent).expect("create wat dir");
    }
    fs::write(&wat_out, wat).expect("write wat");
    let bytes = wat::parse_str(wat).expect("valid WAT");
    let out: PathBuf = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../plugins")
        .join(dir)
        .join("plugin.wasm");
    if let Some(parent) = out.parent() {
        fs::create_dir_all(parent).expect("create plugin dir");
    }
    fs::write(&out, bytes).expect("write plugin.wasm");
    println!("wrote {} and {}", wat_out.display(), out.display());
}

fn media_video() -> String {
    let response = "argv=mpv\narg=--\narg={path}\n";
    let escaped = response.replace('\n', "\\n");
    format!(
        r#"(module
  (memory (export "memory") 1)
  (data (i32.const 0) "{escaped}")
  (func (export "r11_api_version") (result i32) i32.const 1)
  (func (export "r11_call") (param i32) (result i32) i32.const 0)
  (func (export "r11_request_ptr") (result i32) i32.const 1024)
  (func (export "r11_request_cap") (result i32) i32.const 1024)
  (func (export "r11_response_ptr") (result i32) i32.const 0)
  (func (export "r11_response_len") (result i32) i32.const {len})
)"#,
        len = response.len()
    )
}

fn preview_extra() -> String {
    let pdf = "argv=pdftoppm\narg=-png\narg=-singlefile\narg=-scale-to\narg=480\narg=-f\narg=1\narg=-l\narg=1\narg={path}\narg={out}\n";
    let video = "argv=ffmpeg\narg=-y\narg=-ss\narg=1\narg=-i\narg={path}\narg=-frames:v\narg=1\narg=-vf\narg=scale=480:-2\narg={out}.png\n";
    let pdf_escaped = pdf.replace('\n', "\\n");
    let video_escaped = video.replace('\n', "\\n");
    format!(
        r#"(module
  (memory (export "memory") 1)
  (data (i32.const 0) "{pdf_escaped}")
  (data (i32.const 512) "{video_escaped}")
  (func (export "r11_api_version") (result i32) i32.const 1)
  (func (export "r11_call") (param i32) (result i32) i32.const 0)
  (func (export "r11_request_ptr") (result i32) i32.const 1024)
  (func (export "r11_request_cap") (result i32) i32.const 1024)
  (func (export "r11_response_ptr") (result i32)
    (if (result i32)
      (i32.eq (i32.load8_u (i32.const 1029)) (i32.const 112))
      (then i32.const 0)
      (else i32.const 512)
    )
  )
  (func (export "r11_response_len") (result i32)
    (if (result i32)
      (i32.eq (i32.load8_u (i32.const 1029)) (i32.const 112))
      (then i32.const {pdf_len})
      (else i32.const {video_len})
    )
  )
)"#,
        pdf_len = pdf.len(),
        video_len = video.len()
    )
}

fn static_response_plugin(response: &str) -> String {
    let escaped = response.replace('\n', "\\n");
    format!(
        r#"(module
  (memory (export "memory") 1)
  (data (i32.const 0) "{escaped}")
  (func (export "r11_api_version") (result i32) i32.const 1)
  (func (export "r11_call") (param i32) (result i32) i32.const 0)
  (func (export "r11_request_ptr") (result i32) i32.const 1024)
  (func (export "r11_request_cap") (result i32) i32.const 1024)
  (func (export "r11_response_ptr") (result i32) i32.const 0)
  (func (export "r11_response_len") (result i32) i32.const {len})
)"#,
        len = response.len()
    )
}

fn de_kde() -> String {
    let lock = "status=ok\nservice=org.kde.screensaver\npath=/ScreenSaver\ninterface=org.freedesktop.ScreenSaver\nmethod=Lock\n";
    let logout = "status=ok\nservice=org.kde.ksmserver\npath=/KSMServer\ninterface=org.kde.KSMServerInterface\nmethod=logout\n";
    let menu = "argv=kmenuedit\n";
    let background = "status=ok\ndir=/usr/share/backgrounds\n";
    let klook = "argv=klook\narg={path}\n";
    let lock_w = lock.replace('\n', "\\n");
    let logout_w = logout.replace('\n', "\\n");
    let menu_w = menu.replace('\n', "\\n");
    let background_w = background.replace('\n', "\\n");
    let klook_w = klook.replace('\n', "\\n");
    format!(
        r#"(module
  (memory (export "memory") 1)
  (data (i32.const 0) "{lock_w}")
  (data (i32.const 512) "{logout_w}")
  (data (i32.const 2048) "{menu_w}")
  (data (i32.const 3072) "{background_w}")
  (data (i32.const 3584) "{klook_w}")
  (func (export "r11_api_version") (result i32) i32.const 1)
  (func (export "r11_call") (param i32) (result i32) i32.const 0)
  (func (export "r11_request_ptr") (result i32) i32.const 1024)
  (func (export "r11_request_cap") (result i32) i32.const 1024)
  (func (export "r11_response_ptr") (result i32)
    (if (result i32)
      (i32.eq (i32.load8_u (i32.const 1035)) (i32.const 98))
      (then i32.const 3072)
      (else
        (if (result i32)
          (i32.eq (i32.load8_u (i32.const 1035)) (i32.const 107))
          (then i32.const 3584)
          (else
            (if (result i32)
              (i32.eq (i32.load8_u (i32.const 1035)) (i32.const 109))
              (then i32.const 2048)
              (else
                (if (result i32)
                  (i32.eq (i32.load8_u (i32.const 1038)) (i32.const 107))
                  (then i32.const 0)
                  (else i32.const 512)
                )
              )
            )
          )
        )
      )
    )
  )
  (func (export "r11_response_len") (result i32)
    (if (result i32)
      (i32.eq (i32.load8_u (i32.const 1035)) (i32.const 98))
      (then i32.const {background_len})
      (else
        (if (result i32)
          (i32.eq (i32.load8_u (i32.const 1035)) (i32.const 107))
          (then i32.const {klook_len})
          (else
            (if (result i32)
              (i32.eq (i32.load8_u (i32.const 1035)) (i32.const 109))
              (then i32.const {menu_len})
              (else
                (if (result i32)
                  (i32.eq (i32.load8_u (i32.const 1038)) (i32.const 107))
                  (then i32.const {lock_len})
                  (else i32.const {logout_len})
                )
              )
            )
          )
        )
      )
    )
  )
)"#,
        lock_len = lock.len(),
        logout_len = logout.len(),
        menu_len = menu.len(),
        background_len = background.len(),
        klook_len = klook.len()
    )
}

fn de_gnome() -> String {
    let lock = "status=ok\nservice=org.gnome.ScreenSaver\npath=/org/gnome/ScreenSaver\ninterface=org.gnome.ScreenSaver\nmethod=Lock\n";
    let logout = "status=ok\nservice=org.gnome.SessionManager\npath=/org/gnome/SessionManager\ninterface=org.gnome.SessionManager\nmethod=Logout\n";
    let background = "status=ok\ndir=/usr/share/backgrounds\n";
    let lock_w = lock.replace('\n', "\\n");
    let logout_w = logout.replace('\n', "\\n");
    let background_w = background.replace('\n', "\\n");
    format!(
        r#"(module
  (memory (export "memory") 1)
  (data (i32.const 0) "{lock_w}")
  (data (i32.const 512) "{logout_w}")
  (data (i32.const 1024) "{background_w}")
  (func (export "r11_api_version") (result i32) i32.const 1)
  (func (export "r11_call") (param i32) (result i32) i32.const 0)
  (func (export "r11_request_ptr") (result i32) i32.const 2048)
  (func (export "r11_request_cap") (result i32) i32.const 1024)
  (func (export "r11_response_ptr") (result i32)
    (if (result i32)
      (i32.eq (i32.load8_u (i32.const 2059)) (i32.const 98))
      (then i32.const 1024)
      (else
        (if (result i32)
          (i32.eq (i32.load8_u (i32.const 2062)) (i32.const 107))
          (then i32.const 0)
          (else i32.const 512)
        )
      )
    )
  )
  (func (export "r11_response_len") (result i32)
    (if (result i32)
      (i32.eq (i32.load8_u (i32.const 2059)) (i32.const 98))
      (then i32.const {background_len})
      (else
        (if (result i32)
          (i32.eq (i32.load8_u (i32.const 2062)) (i32.const 107))
          (then i32.const {lock_len})
          (else i32.const {logout_len})
        )
      )
    )
  )
)"#,
        lock_len = lock.len(),
        logout_len = logout.len(),
        background_len = background.len()
    )
}

fn search_extra() -> String {
    static_response_plugin(
        "status=ok\nrunner=web\ncaption=Search the web\nurl=https://duckduckgo.com/?q={query}\ndescription=Open web search\n",
    )
}

fn import_rosa_launcher() -> String {
    static_response_plugin("status=ok\nimporter=rosa-launcher\n")
}

fn main() {
    write_plugin("media-video", &media_video());
    write_plugin("preview-extra", &preview_extra());
    write_plugin("import-rosa-launcher", &import_rosa_launcher());
    write_plugin("de-kde", &de_kde());
    write_plugin("de-gnome", &de_gnome());
    write_plugin("search-extra", &search_extra());
}
