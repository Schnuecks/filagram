//! Build helpers, run with `cargo xtask <command>` from anywhere in the repository.
//!
//! - `empty-spools [filaments.json]`: builds `firmware/src/empty_spools.rs` from SpoolmanDB.
//! - `web`: builds the web page (crate `web`) for WebAssembly into `firmware/web/`, where the
//!   firmware takes it from. Needs the target: `rustup target add wasm32-unknown-unknown`.

mod empty_spools;
mod web;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("empty-spools") => empty_spools::run(args.get(1).map(Path::new)),
        Some("web") => web::run(),
        _ => Err("usage: cargo xtask empty-spools [filaments.json] | cargo xtask web".into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

/// Root of the repository.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}
