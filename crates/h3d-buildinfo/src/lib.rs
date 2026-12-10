//! Computes the build identifier shown beside the version by the app and the command line
//! (journal/D-new-build-id).
//!
//! Used only from the build scripts of the end crates (`h3d-app`, `h3d-cli`): each calls [`emit`], which sets two
//! compile-time environment variables, `H3D_BUILD_ID` (the short commit hash, suffixed `-dirty` when a tracked file
//! differs from that commit) and `H3D_VERSION` (the package's version, then that identifier). Outside a git
//! checkout the identifier is empty and the version stands alone.
//!
//! The repository is read by [`vergen_gix`] (gitoxide, pure Rust): no `git` binary is needed. vergen only reruns
//! the build script when `HEAD` or the current ref moves, so an edit would leave the identifier clean until the next
//! commit; `watch_sources` (edits not staged, as most edits under `jj` are) and `watch_index` (anything staged)
//! close that gap.
//!
//! `h3d-core` deliberately does not use this: its tests never depend on the commit being built.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use vergen_gix::{Emitter, Gix};

/// Read from the environment too: a value set there (a CI job, a reproducible build) is taken as is.
const BUILD_ID_VAR: &str = "H3D_BUILD_ID";

/// What clap's `version` and the menu bar show as is: a `&'static str` cannot be formatted at run time.
const VERSION_VAR: &str = "H3D_VERSION";

/// As `git describe --dirty` writes it.
const DIRTY_SUFFIX: &str = "-dirty";

/// What vergen reports in place of a value it could not compute (outside a git checkout, for instance).
const VERGEN_DEFAULT: &str = "VERGEN_IDEMPOTENT_OUTPUT";

/// Sets `H3D_BUILD_ID` and `H3D_VERSION` for the calling crate and tells Cargo when to rerun.
///
/// Call it from `build.rs`; read the values with `env!("H3D_BUILD_ID")` and `env!("H3D_VERSION")`.
pub fn emit() {
    // An `H3D_BUILD_ID` from the environment (a CI job, a reproducible build) wins over git, so the identifier can
    // be imposed rather than computed.
    println!("cargo:rerun-if-env-changed={BUILD_ID_VAR}");
    let id = env::var(BUILD_ID_VAR).unwrap_or_else(|_| compute());
    let version = env::var("CARGO_PKG_VERSION").unwrap_or_default();
    println!("cargo:rustc-env={BUILD_ID_VAR}={id}");
    println!(
        "cargo:rustc-env={VERSION_VAR}={}",
        format_version(&version, &id)
    );
}

/// The identifier of the repository around the calling crate, or an empty string if it cannot be read. Also emits
/// the `rerun-if-changed` lines.
fn compute() -> String {
    // Short SHA, and dirty on tracked files only (untracked build outputs must not count), as `git describe --dirty`
    // does.
    let gix = Gix::builder().sha(true).dirty(false).build();
    let emitted = Emitter::default()
        .quiet()
        .add_instructions(&gix)
        .and_then(|emitter| emitter.emit_and_set());
    if emitted.is_err() {
        return String::new();
    }

    let (Ok(sha), Ok(dirty)) = (env::var("VERGEN_GIT_SHA"), env::var("VERGEN_GIT_DIRTY")) else {
        return String::new();
    };
    if sha.is_empty() || sha == VERGEN_DEFAULT {
        // Outside a checkout vergen still succeeds, with its placeholder; watching the sources would then only
        // recompile the end crates for nothing.
        return String::new();
    }

    if let Some(root) = workspace_root() {
        watch_sources(&root);
        watch_index(&root);
    }
    format_id(&sha, dirty == "true")
}

/// `hash`, or `hash-dirty`.
#[must_use]
pub fn format_id(hash: &str, dirty: bool) -> String {
    if dirty {
        format!("{hash}{DIRTY_SUFFIX}")
    } else {
        hash.to_owned()
    }
}

/// `version id`, or the version alone when the identifier is empty (outside a git checkout).
#[must_use]
pub fn format_version(version: &str, id: &str) -> String {
    if id.is_empty() {
        version.to_owned()
    } else {
        format!("{version} {id}")
    }
}

/// The nearest ancestor of the calling crate whose `Cargo.toml` declares a `[workspace]`.
fn workspace_root() -> Option<PathBuf> {
    let manifest_dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR")?);
    manifest_dir.ancestors().find_map(|dir| {
        let manifest = fs::read_to_string(dir.join("Cargo.toml")).ok()?;
        manifest
            .lines()
            .any(|line| line.trim() == "[workspace]")
            .then(|| dir.to_path_buf())
    })
}

/// Reruns the build script when a source of the workspace changes, so an edit that is not staged still turns the
/// identifier `-dirty`.
///
/// Cargo recompiles a package each time its build script reruns, even to the same output, so only what goes into
/// the binaries is listed: the manifests, the toolchain, each crate's sources and page, and `assets/`, the library
/// the app embeds (it changes only through `cargo xtask assets`). Tests, benches, `xtask` and documentation are not
/// watched: an edit to them shows as `-dirty` from the next build that reruns this script, rather than recompiling
/// the app at each edit. Never a directory a build writes into (`target/`, `dist/`, `assets-hd/`), or every build
/// would retrigger the next.
fn watch_sources(root: &Path) {
    let mut paths = vec![
        root.join("Cargo.toml"),
        root.join("Cargo.lock"),
        root.join("rust-toolchain.toml"),
        root.join(".cargo/config.toml"),
        root.join("assets"),
    ];

    for package in subdirectories(&root.join("crates")) {
        for entry in ["Cargo.toml", "build.rs", "src", "web"] {
            paths.push(package.join(entry));
        }
    }

    for path in paths.iter().filter(|path| path.exists()) {
        println!("cargo:rerun-if-changed={}", path.display());
    }
}

/// Reruns the build script when the git index changes, so a staged change (`git add`, documentation included) turns
/// the identifier `-dirty`; vergen itself only watches `HEAD` and the current ref.
///
/// Found without the `git` binary: `.git` is a directory in a plain clone, and a file holding `gitdir: <path>` in a
/// worktree (a `jj` workspace) or a submodule.
fn watch_index(root: &Path) {
    let dot_git = root.join(".git");
    let git_dir = if dot_git.is_dir() {
        Some(dot_git)
    } else {
        fs::read_to_string(&dot_git).ok().and_then(|text| {
            let path = PathBuf::from(text.trim().strip_prefix("gitdir:")?.trim());
            Some(if path.is_absolute() {
                path
            } else {
                root.join(path)
            })
        })
    };
    if let Some(index) = git_dir
        .map(|dir| dir.join("index"))
        .filter(|index| index.exists())
    {
        println!("cargo:rerun-if-changed={}", index.display());
    }
}

/// The subdirectories of `dir`, in order, or none if it cannot be read.
fn subdirectories(dir: &Path) -> Vec<PathBuf> {
    let Ok(read) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = read
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.is_dir())
        .collect();
    paths.sort();
    paths
}

#[cfg(test)]
mod tests {
    use super::{DIRTY_SUFFIX, format_id, format_version};

    #[test]
    fn a_clean_tree_shows_the_hash_alone() {
        assert_eq!(format_id("a1b2c3d", false), "a1b2c3d");
    }

    #[test]
    fn a_dirty_tree_is_flagged() {
        assert_eq!(format_id("a1b2c3d", true), format!("a1b2c3d{DIRTY_SUFFIX}"));
    }

    #[test]
    fn the_identifier_follows_the_version() {
        assert_eq!(
            format_version("0.1.0", "a1b2c3d-dirty"),
            "0.1.0 a1b2c3d-dirty"
        );
    }

    #[test]
    fn outside_a_checkout_the_version_stands_alone() {
        assert_eq!(format_version("0.1.0", ""), "0.1.0");
    }
}
