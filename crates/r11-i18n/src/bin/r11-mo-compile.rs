//! Compile `po/<lang>/<domain>.po` files into `.mo` catalogs.
//!
//! Usage: r11-mo-compile <po-root> <out-locale-dir> [domain]

#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 || args.len() > 3 {
        eprintln!("usage: r11-mo-compile <po-root> <out-locale-dir> [domain]");
        return ExitCode::from(2);
    }
    let po_root = PathBuf::from(&args[0]);
    let out_root = PathBuf::from(&args[1]);
    let domain = args.get(2).map(String::as_str).unwrap_or("r11-launcher");
    match r11_i18n::compile_directory(&po_root, &out_root, domain) {
        Ok(files) => {
            for (lang, path) in &files {
                println!("{lang}: {}", path.display());
            }
            println!("compiled {} locale(s)", files.len());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("r11-mo-compile: {e}");
            ExitCode::from(1)
        }
    }
}
