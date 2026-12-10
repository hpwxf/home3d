//! Computes the build identifier shown beside the version by the app and the command line
//! (journal/D-new-build-id).
//!
//! Used only from the build scripts of the end crates (`h3d-app`, `h3d-cli`): each calls [`emit`], which sets two
//! compile-time environment variables, `H3D_BUILD_ID` (the short commit hash, suffixed `-dirty` when a tracked file
//! differs from that commit) and `H3D_VERSION` (the package's version, then that identifier). Outside a git
//! checkout, or without `git` on the `PATH`, the identifier is empty and the version stands alone.
//!
//! The repository is read by the `git` binary, which every checkout of it has at hand: no dependency. Cargo reruns
//! the build script only when a path it was given changes: `watch_sources` (an edit to what goes into the binaries)
//! and `watch_git` (a commit, a checkout, a `jj` operation moving `HEAD`) name them.
//!
//! `h3d-core` deliberately does not use this: its tests never depend on the commit being built.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Read from the environment too: a value set there (a CI job, a reproducible build) is taken as is.
const BUILD_ID_VAR: &str = "H3D_BUILD_ID";

/// What clap's `version` and the menu bar show as is: a `&'static str` cannot be formatted at run time.
const VERSION_VAR: &str = "H3D_VERSION";

/// As `git describe --dirty` writes it.
const DIRTY_SUFFIX: &str = "-dirty";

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
    // Only the workspace's own checkout: an archive unpacked inside another repository must not take its commit.
    let Some(root) = workspace_root().filter(|root| root.join(".git").exists()) else {
        return String::new();
    };
    watch_sources(&root);
    let hash = git(&root, &["rev-parse", "--verify", "-q", "--short", "HEAD"])
        .filter(|hash| !hash.is_empty());
    let Some(hash) = hash else {
        // No commit yet, or no `git`: the first commit, or `git` installed, must still rerun the script.
        println!("cargo:rerun-if-changed={}", root.join(".git").display());
        return String::new();
    };
    // Tracked files only (untracked build outputs must not count), as `git describe --dirty` does.
    let dirty = git(&root, &["status", "--porcelain", "--untracked-files=no"])
        .is_some_and(|changes| !changes.is_empty());

    watch_git(&root);
    format_id(&hash, dirty)
}

/// The variables git reads to locate a repository other than the one around the working directory (`git rev-parse
/// --local-env-vars`). Git sets several for its hooks, so a `cargo build` from a hook would inherit them and read the
/// hook's repository, or its temporary index.
const GIT_LOCAL_VARS: &[&str] = &[
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_CONFIG",
    "GIT_CONFIG_PARAMETERS",
    "GIT_CONFIG_COUNT",
    "GIT_OBJECT_DIRECTORY",
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_IMPLICIT_WORK_TREE",
    "GIT_GRAFT_FILE",
    "GIT_INDEX_FILE",
    "GIT_NO_REPLACE_OBJECTS",
    "GIT_REPLACE_REF_BASE",
    "GIT_PREFIX",
    "GIT_SHALLOW_FILE",
    "GIT_COMMON_DIR",
];

/// What `git args` prints in `root`, trimmed, or `None` when it cannot run or fails.
///
/// `--no-optional-locks` keeps `git status` from refreshing the index: a build reads the repository, never writes it.
fn git(root: &Path, args: &[&str]) -> Option<String> {
    let mut command = Command::new("git");
    for var in GIT_LOCAL_VARS {
        command.env_remove(var);
    }
    let output = command
        .arg("--no-optional-locks")
        .args(args)
        .current_dir(root)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8(output.stdout).ok()?.trim().to_owned())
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

/// Reruns the build script when the commit changes: `HEAD` (a checkout, a `jj` operation, which moves it to the
/// working copy's parent), its log (appended at every commit, reset or checkout, even when a packed branch moves),
/// and the current branch's ref when it is loose.
///
/// The index is not watched: under `jj` nearly every command rewrites it, which would recompile the end crates after
/// any edit, tests' and documentation's included. A change only staged shows as `-dirty` from the next rerun.
///
/// Their paths are asked of git (`--git-path`), which knows where a worktree (a `jj` workspace) keeps its `HEAD` and
/// its log apart from the refs it shares.
fn watch_git(root: &Path) {
    let mut names = vec!["HEAD".to_owned(), "logs/HEAD".to_owned()];
    // Detached, as under `jj`, `HEAD` names no ref.
    names.extend(git(root, &["symbolic-ref", "-q", "HEAD"]));
    let mut args = vec!["rev-parse"];
    for name in &names {
        args.extend(["--git-path", name.as_str()]);
    }
    let Some(paths) = git(root, &args) else {
        return;
    };
    for path in paths.lines().map(|path| root.join(path)) {
        if path.exists() {
            println!("cargo:rerun-if-changed={}", path.display());
        }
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
