//! Builds the web page for WebAssembly into `firmware/web/`: `index.html`, `app.js` (the
//! loader wasm-bindgen generates) and `app_bg.wasm`.

use std::process::Command;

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
    std::fs::create_dir_all(&out)?;
    Bindgen::new()
        .input_path(&wasm)
        .web(true)?
        .typescript(false)
        .omit_default_module_path(false)
        .out_name("app")
        .generate(&out)?;
    std::fs::copy(root.join("web/index.html"), out.join("index.html"))?;

    for name in ["index.html", "app.js", "app_bg.wasm"] {
        println!("{}: {} bytes", out.join(name).display(), std::fs::metadata(out.join(name))?.len());
    }
    Ok(())
}
