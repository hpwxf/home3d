//! `cargo xtask web`: the app built for the browser into `dist/web/` (journal/D-002).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{cargo, run};

const TARGET: &str = "wasm32-unknown-unknown";
/// The Cargo profile of the browser build, in the root `Cargo.toml`.
const PROFILE: &str = "web";
/// The base name of the generated files: `home3d.js`, `home3d_bg.wasm`, which the page imports.
const OUT_NAME: &str = "home3d";

/// Builds the app, binds it with the wasm-bindgen CLI and writes the page; returns the output directory.
pub(crate) fn build(root: &Path) -> Result<PathBuf, String> {
    let locked = fs::read_to_string(root.join("Cargo.lock"))
        .map_err(|error| format!("cannot read Cargo.lock: {error}"))?;
    let wanted = locked_version(&locked, "wasm-bindgen")
        .ok_or("Cargo.lock has no wasm-bindgen")?
        .to_owned();
    check_cli(&wanted)?;

    cargo(
        root,
        &[
            "build",
            "--package",
            "h3d-app",
            "--profile",
            PROFILE,
            "--target",
            TARGET,
        ],
    )?;

    let out = root.join("dist").join("web");
    if out.exists() {
        fs::remove_dir_all(&out)
            .map_err(|error| format!("cannot clear {}: {error}", out.display()))?;
    }
    fs::create_dir_all(&out)
        .map_err(|error| format!("cannot create {}: {error}", out.display()))?;
    let wasm = root
        .join("target")
        .join(TARGET)
        .join(PROFILE)
        .join("h3d-app.wasm");
    run(
        Command::new("wasm-bindgen")
            .args([
                "--target",
                "web",
                "--no-typescript",
                "--remove-name-section",
                "--remove-producers-section",
                "--out-name",
                OUT_NAME,
                "--out-dir",
            ])
            .arg(&out)
            .arg(&wasm),
        "wasm-bindgen",
    )?;
    let page = root
        .join("crates")
        .join("h3d-app")
        .join("web")
        .join("index.html");
    fs::copy(&page, out.join("index.html"))
        .map_err(|error| format!("cannot copy {}: {error}", page.display()))?;

    let size = fs::metadata(out.join(format!("{OUT_NAME}_bg.wasm")))
        .map_err(|error| format!("no wasm in {}: {error}", out.display()))?
        .len();
    eprintln!("==> {}: wasm {} KiB", out.display(), size / 1024);
    Ok(out)
}

/// Checks that the installed wasm-bindgen CLI is the version the crate is locked to: the two must match exactly.
fn check_cli(wanted: &str) -> Result<(), String> {
    let install =
        format!("install it with: cargo install wasm-bindgen-cli --version {wanted} --locked");
    let output = Command::new("wasm-bindgen")
        .arg("--version")
        .output()
        .map_err(|_| format!("no wasm-bindgen CLI found; {install}"))?;
    let found = String::from_utf8_lossy(&output.stdout);
    let found = found.split_whitespace().nth(1).unwrap_or("unknown");
    if found == wanted {
        Ok(())
    } else {
        Err(format!(
            "the wasm-bindgen CLI is {found}, the crate is locked to {wanted}; {install}"
        ))
    }
}

/// The version `Cargo.lock` gives a package, the first one if it is locked twice.
fn locked_version<'a>(lock: &'a str, package: &str) -> Option<&'a str> {
    let name = format!("name = \"{package}\"");
    let mut lines = lock.lines();
    while let Some(line) = lines.next() {
        if line.trim() == name {
            return lines
                .next()?
                .trim()
                .strip_prefix("version = \"")?
                .strip_suffix('"');
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::locked_version;

    const LOCK: &str = r#"
[[package]]
name = "wasm-bindgen-futures"
version = "0.4.56"

[[package]]
name = "wasm-bindgen"
version = "0.2.129"
source = "registry+https://github.com/rust-lang/crates.io-index"
"#;

    #[test]
    fn finds_the_exact_package() {
        assert_eq!(locked_version(LOCK, "wasm-bindgen"), Some("0.2.129"));
        assert_eq!(locked_version(LOCK, "wasm-bindgen-futures"), Some("0.4.56"));
    }

    #[test]
    fn a_missing_package_has_no_version() {
        assert_eq!(locked_version(LOCK, "eframe"), None);
    }
}
