//! Pure-Rust build tool that emits the sandboxed social stub WASM plugin.
//!
//! The plugin has no host imports (no filesystem/network/environment access)
//! and implements only ABI v1 (`r11_api_version`, `r11_call`, `memory`,
//! `r11_message_ptr`, `r11_message_len`). Social networks are stubs: login is
//! rejected and no tokens or network calls exist.

#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;

const MESSAGE: &str = "social networks are not implemented in this build";

fn main() {
    let wat = format!(
        r#"(module
  (memory (export "memory") 1)
  (data (i32.const 0) "{MESSAGE}")
  (func (export "r11_api_version") (result i32)
    i32.const 1
  )
  (func (export "r11_call") (param $op i32) (result i32)
    (if (result i32) (i32.eq (local.get $op) (i32.const 0))
      (then (i32.const 42))
      (else
        (if (result i32) (i32.eq (local.get $op) (i32.const 1))
          (then (i32.const 1))
          (else
            (if (result i32) (i32.eq (local.get $op) (i32.const 2))
              (then (i32.const 0))
              (else
                (if (result i32) (i32.eq (local.get $op) (i32.const 3))
                  (then (i32.const 1))
                  (else (i32.const -1))
                )
              )
            )
          )
        )
      )
    )
  )
  (func (export "r11_message_ptr") (result i32)
    i32.const 0
  )
  (func (export "r11_message_len") (result i32)
    i32.const {len}
  )
)"#,
        len = MESSAGE.len()
    );
    let bytes = wat::parse_str(&wat).expect("valid WAT");
    let out: PathBuf = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../plugins/social-stub/plugin.wasm");
    if let Some(parent) = out.parent() {
        fs::create_dir_all(parent).expect("create plugin dir");
    }
    fs::write(&out, bytes).expect("write plugin.wasm");
    println!("wrote {}", out.display());
}
