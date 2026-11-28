//! Builds the web page for WebAssembly into `firmware/web/`: `index.html`, `app.js` (the
//! loader wasm-bindgen generates), `app_bg.wasm`, and their gzip-compressed `.gz` copies
//! that the firmware embeds and serves.

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

use wasm_bindgen_cli_support::Bindgen;

use crate::Result;

const TARGET: &str = "wasm32-unknown-unknown";

pub fn run() -> Result {
    let root = crate::root();
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let status = Command::new(cargo)
        .current_dir(&root)
        .args(["build", "--locked", "--release", "--lib", "--package", "spoolstation-web", "--target", TARGET])
        .status()?;
    if !status.success() {
        return Err("building the web crate failed".into());
    }

    let target_dir = std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), Into::into);
    let wasm = target_dir.join(TARGET).join("release/spoolstation_web.wasm");
    let out = root.join("firmware/web");
    fs::create_dir_all(&out)?;
    Bindgen::new()
        .input_path(&wasm)
        .web(true)?
        .typescript(false)
        .omit_default_module_path(false)
        .out_name("app")
        .generate(&out)?;
    fs::copy(root.join("web/index.html"), out.join("index.html"))?;

    // Shrink the wasm further when Binaryen's wasm-opt is installed
    let wasm_out = out.join("app_bg.wasm");
    if let Ok(status) = Command::new("wasm-opt").args(["-Oz", "-o"]).arg(&wasm_out).arg(&wasm_out).status()
        && !status.success()
    {
        return Err("wasm-opt failed".into());
    }

    for name in ["index.html", "app.js", "app_bg.wasm"] {
        let src = out.join(name);
        let gz = out.join(format!("{name}.gz"));
        gzip(&src, &gz)?;
        let raw_len = fs::metadata(&src)?.len();
        let gz_len = fs::metadata(&gz)?.len();
        println!("{}: {raw_len} bytes ({gz_len} bytes gzip)", src.display());
    }
    Ok(())
}

/// Deterministic maximum gzip compression (`-9 -n`) via the system `gzip` tool.
fn gzip(src: &Path, dst: &Path) -> Result {
    let input = fs::File::open(src)?;
    let output = fs::File::create(dst)?;
    let status =
        Command::new("gzip").args(["-9", "-n", "-c"]).stdin(Stdio::from(input)).stdout(Stdio::from(output)).status()?;
    if !status.success() {
        return Err(format!("gzip failed for {}", src.display()).into());
    }
    Ok(())
}
