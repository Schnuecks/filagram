use std::{env, path::Path};

fn main() {
    println!("cargo:rustc-link-arg=-Tlinkall.x");
    version();
}

/// `SPOOL_VERSION`: the crate version with the commit, `0.1.0+2096d8d`, and `-dirty` for
/// uncommitted changes; Improv reports it and the install page compares it with its manifest.
/// Without git, just the crate version.
///
/// CI sets `SPOOL_COMMIT` to the commit of the branch, since a pull request is built from a
/// merge commit that exists nowhere else. The web files in `firmware/web` do not count as a
/// change: CI builds them anew from `web/`, which does.
fn version() {
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(args)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
    };
    let mut version = env::var("CARGO_PKG_VERSION").unwrap();
    println!("cargo:rerun-if-env-changed=SPOOL_COMMIT");
    let commit = env::var("SPOOL_COMMIT").ok().filter(|c| c.len() >= 7).map(|c| c[..7].to_string());
    if let Some(hash) = commit.or_else(|| git(&["rev-parse", "--short=7", "HEAD"])) {
        version = format!("{version}+{hash}");
        let changes = git(&["status", "--porcelain", "--untracked-files=no", "--", ":/", ":(exclude,top)firmware/web"]);
        if changes.is_some_and(|s| !s.is_empty()) {
            version.push_str("-dirty");
        }
    }
    println!("cargo:rustc-env=SPOOL_VERSION={version}");
    // A new commit or changed files give a new version
    if let Some(dir) = git(&["rev-parse", "--git-dir"]) {
        let dir = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join(dir);
        println!("cargo:rerun-if-changed={}", dir.join("HEAD").display());
        println!("cargo:rerun-if-changed={}", dir.join("index").display());
    }
}
