//! Development automation for `home3d`, run as `cargo xtask <command>`.
//!
//! Kept to the standard library: it runs before anything else builds, and every step is a plain `cargo`
//! invocation that a contributor can copy.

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
    // The core must stay buildable for the browser (journal/D-002).
    &[
        "check",
        "--package",
        "h3d-core",
        "--target",
        "wasm32-unknown-unknown",
    ],
];

fn main() -> ExitCode {
    if env::args().nth(1).as_deref() == Some("ci") {
        ci()
    } else {
        eprintln!("usage: cargo xtask ci");
        ExitCode::FAILURE
    }
}

/// Runs every step of the definition of done, stopping at the first failure.
fn ci() -> ExitCode {
    let root = workspace_root();
    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    for step in CI_STEPS {
        eprintln!("==> cargo {}", step.join(" "));
        let status = Command::new(&cargo).args(*step).current_dir(&root).status();
        match status {
            Ok(status) if status.success() => {}
            Ok(status) => {
                eprintln!("xtask: `cargo {}` failed ({status})", step.join(" "));
                return ExitCode::FAILURE;
            }
            Err(error) => {
                eprintln!("xtask: cannot run cargo: {error}");
                return ExitCode::FAILURE;
            }
        }
    }
    ExitCode::SUCCESS
}

/// The workspace root, one level above this crate, so the commands run the same from any directory.
fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}
