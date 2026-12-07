//! Development automation for `home3d`, run as `cargo xtask <command>`.
//!
//! Kept to the standard library and a few small crates (`unicode-normalization`): it runs before anything else
//! builds, and every step is a plain command that a contributor can copy.

mod arch;
mod assets;
mod serve;
mod web;

use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

/// The definition of done (AGENTS.md): each entry is one `cargo` invocation, replayed identically by CI.
const CI_STEPS: &[&[&str]] = &[
    &["fmt", "--all", "--", "--check"],
    &[
        "clippy",
        "--all-targets",
        "--all-features",
        "--no-deps",
        "--",
        "-D",
        "warnings",
    ],
    &["test", "--all-features"],
    // The core and the app must stay buildable, and clean, for the browser (journal/D-002).
    &[
        "clippy",
        "--package",
        "h3d-core",
        "--package",
        "h3d-app",
        "--package",
        "h3d-lh3d",
        "--target",
        "wasm32-unknown-unknown",
        "--no-deps",
        "--",
        "-D",
        "warnings",
    ],
    // The rules a scan can check: a UI-free core, `cfg(target_arch)` confined, no personal data (journal/D-006).
    &["xtask", "arch"],
];

const USAGE: &str = "usage: cargo xtask <command>

  ci                  the definition of done (AGENTS.md), stops at the first failure
  arch                checks the architecture rules: UI-free core, cfg(target_arch) confined, no personal data
  web                 builds the app for the browser into dist/web/
  serve [--port N]    builds, then serves dist/web/ to the local network (default port 8642)
  assets [<name>…]    exports the assets (all, or those named) with Blender, headless; rewrites assets/MANIFEST";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let root = workspace_root();
    let result = match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["ci"] => ci(&root),
        ["arch"] => arch::run(&root),
        ["web"] => web::build(&root).map(|_| ()),
        ["serve"] => web::build(&root).and_then(|dir| serve::run(&dir, serve::DEFAULT_PORT)),
        ["serve", "--port", port] => port
            .parse()
            .map_err(|_| format!("not a port: {port}"))
            .and_then(|port| web::build(&root).and_then(|dir| serve::run(&dir, port))),
        ["assets", names @ ..] => {
            let names: Vec<String> = names.iter().map(|&name| name.to_owned()).collect();
            assets::build(&root, &names)
        }
        _ => Err(USAGE.to_owned()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("xtask: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Runs every step of the definition of done, stopping at the first failure.
fn ci(root: &Path) -> Result<(), String> {
    for step in CI_STEPS {
        cargo(root, step)?;
    }
    Ok(())
}

/// Runs `cargo` with `args` from the workspace root, echoing the command first.
fn cargo(root: &Path, args: &[&str]) -> Result<(), String> {
    let program = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    run(
        Command::new(program).args(args).current_dir(root),
        &format!("cargo {}", args.join(" ")),
    )
}

/// Runs a prepared command, echoing `display` first and turning a failure into a message.
fn run(command: &mut Command, display: &str) -> Result<(), String> {
    eprintln!("==> {display}");
    let status = command
        .status()
        .map_err(|error| format!("cannot run `{display}`: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("`{display}` failed ({status})"))
    }
}

/// The workspace root, one level above this crate, so the commands run the same from any directory.
fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}
