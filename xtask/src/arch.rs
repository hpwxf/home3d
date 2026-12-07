//! `cargo xtask arch`: the rules of `AGENTS.md` that a scan can check (journal/D-006).
//!
//! Each check is a pure function on text, tested below; `run` only gathers the text (`cargo tree`, the sources,
//! `git`) and reports.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::Command;

/// The crates that must know no UI and no browser API (journal/D-002): the model and the importer build for any
/// front end.
const UI_FREE_CRATES: &[&str] = &["h3d-core", "h3d-lh3d"];

/// Crates that would tie a UI-free crate to egui, the renderer, a window or the browser.
const UI_CRATES: &[&str] = &[
    "eframe",
    "egui",
    "egui-wgpu",
    "egui-winit",
    "egui_kittest",
    "wgpu",
    "winit",
    "web-sys",
];

/// The files where `cfg(target_arch)` may appear (journal/D-002, R3); the rest asks `Platform` for capabilities.
const TARGET_ARCH_FILES: &[&str] = &[
    "crates/h3d-app/src/platform.rs",
    "crates/h3d-app/src/stats.rs",
    "crates/h3d-app/src/main.rs",
];

/// The user's list of terms that must never be committed: ignored with the rest of `projects/`, since the list is
/// itself personal data.
const PRIVATE_TERMS: &str = "projects/private-terms.txt";

/// Runs the three checks, reporting every breach before failing.
pub(crate) fn run(root: &Path) -> Result<(), String> {
    let mut breaches = Vec::new();

    eprintln!("==> arch: UI-free crates ({})", UI_FREE_CRATES.join(", "));
    for krate in UI_FREE_CRATES {
        let tree = output(
            root,
            "cargo",
            &[
                "tree",
                "--package",
                krate,
                "--edges",
                "normal",
                "--prefix",
                "none",
                "--target",
                "all",
            ],
        )?;
        for dependency in ui_dependencies(&tree) {
            breaches.push(format!(
                "{krate} depends on {dependency}, a UI crate (journal/D-002)"
            ));
        }
    }

    eprintln!(
        "==> arch: cfg(target_arch) confined to {}",
        TARGET_ARCH_FILES.join(", ")
    );
    let files = tracked_files(root)?;
    for file in files.iter().filter(|file| {
        file.starts_with("crates/") && Path::new(file).extension().is_some_and(|ext| ext == "rs")
    }) {
        let text = fs::read_to_string(root.join(file))
            .map_err(|error| format!("cannot read {file}: {error}"))?;
        if misplaced_target_arch(file, &text) {
            breaches.push(format!(
                "{file} tests target_arch: ask h3d_app::platform::Platform instead (journal/D-002)"
            ));
        }
    }

    match fs::read_to_string(root.join(PRIVATE_TERMS)) {
        Err(_) => eprintln!("==> arch: personal data: skipped, no {PRIVATE_TERMS}"),
        Ok(list) => {
            let terms = parse_terms(&list);
            eprintln!("==> arch: personal data: {} terms", terms.len());
            for file in &files {
                let bytes = fs::read(root.join(file))
                    .map_err(|error| format!("cannot read {file}: {error}"))?;
                for term in private_terms_in(&terms, &String::from_utf8_lossy(&bytes)) {
                    breaches.push(format!("{file} contains the private term {term:?}"));
                }
            }
            let log = output(root, "git", &["log", "--format=%x1e%h%n%B", "HEAD"])?;
            for (commit, message) in commit_messages(&log) {
                for term in private_terms_in(&terms, message) {
                    breaches.push(format!(
                        "commit {commit}'s message contains the private term {term:?}"
                    ));
                }
            }
        }
    }

    if breaches.is_empty() {
        Ok(())
    } else {
        for breach in &breaches {
            eprintln!("    {breach}");
        }
        Err(format!(
            "{} breach(es) of the architecture rules",
            breaches.len()
        ))
    }
}

/// The files `jj` or git would commit: tracked, or new and not ignored (a `jj` change not yet exported to git's
/// index is still checked).
fn tracked_files(root: &Path) -> Result<Vec<String>, String> {
    let list = output(
        root,
        "git",
        &["ls-files", "--cached", "--others", "--exclude-standard"],
    )?;
    Ok(list
        .lines()
        .filter(|file| root.join(file).is_file())
        .map(str::to_owned)
        .collect())
}

/// Runs `program` from the workspace root and returns what it printed.
fn output(root: &Path, program: &str, args: &[&str]) -> Result<String, String> {
    let display = format!("{program} {}", args.join(" "));
    let output = Command::new(program)
        .args(args)
        .current_dir(root)
        .output()
        .map_err(|error| format!("cannot run `{display}`: {error}"))?;
    if output.status.success() {
        String::from_utf8(output.stdout)
            .map_err(|error| format!("`{display}` printed non-UTF-8: {error}"))
    } else {
        Err(format!(
            "`{display}` failed ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

/// The UI crates in the output of `cargo tree --prefix none` (one `name vX.Y.Z …` per line).
fn ui_dependencies(tree: &str) -> BTreeSet<&str> {
    tree.lines()
        .filter_map(|line| line.split_whitespace().next())
        .filter(|name| UI_CRATES.contains(name))
        .collect()
}

/// Whether `file` mentions `target_arch` without being one of the files allowed to.
fn misplaced_target_arch(file: &str, text: &str) -> bool {
    !TARGET_ARCH_FILES.contains(&file) && text.contains("target_arch")
}

/// Each commit of `git log --format=%x1e%h%n%B` with its message.
fn commit_messages(log: &str) -> impl Iterator<Item = (&str, &str)> {
    log.split('\x1e').filter_map(|entry| entry.split_once('\n'))
}

/// The terms of the list: one per line, blank lines and `#` comments skipped, compared without case.
fn parse_terms(list: &str) -> Vec<String> {
    list.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_lowercase)
        .collect()
}

/// The terms (already lower case) that `text` contains, whatever its case.
fn private_terms_in<'a>(terms: &'a [String], text: &str) -> Vec<&'a str> {
    let text = text.to_lowercase();
    terms
        .iter()
        .filter(|term| text.contains(term.as_str()))
        .map(String::as_str)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{
        commit_messages, misplaced_target_arch, parse_terms, private_terms_in, ui_dependencies,
    };

    #[test]
    fn a_ui_crate_in_the_tree_is_found() {
        let tree =
            "h3d-core v0.1.0 (/x/crates/h3d-core)\nglam v0.34.3\negui v0.38.0\negui v0.38.0 (*)\n";
        assert_eq!(
            ui_dependencies(tree).into_iter().collect::<Vec<_>>(),
            ["egui"]
        );
    }

    #[test]
    fn a_name_that_only_starts_like_a_ui_crate_is_not() {
        assert!(ui_dependencies("egui_extras_like v1.0.0\nwgpu-types v30.0.0\n").is_empty());
    }

    #[test]
    fn target_arch_is_allowed_in_the_listed_files_only() {
        let text = "#[cfg(target_arch = \"wasm32\")]";
        assert!(!misplaced_target_arch(
            "crates/h3d-app/src/platform.rs",
            text
        ));
        assert!(misplaced_target_arch("crates/h3d-app/src/app.rs", text));
        assert!(!misplaced_target_arch(
            "crates/h3d-app/src/app.rs",
            "fn nothing() {}"
        ));
    }

    #[test]
    fn the_log_splits_into_commits() {
        let log = "\x1eabc1234\nFirst\n\nbody\n\x1edef5678\nSecond\n";
        let commits: Vec<_> = commit_messages(log).collect();
        assert_eq!(
            commits,
            [("abc1234", "First\n\nbody\n"), ("def5678", "Second\n")]
        );
    }

    #[test]
    fn terms_skip_comments_and_blanks_and_ignore_case() {
        let terms = parse_terms("# the user's street\n\n  Rue Imaginaire  \nTOWNVILLE\n");
        assert_eq!(terms, ["rue imaginaire", "townville"]);
        assert_eq!(
            private_terms_in(&terms, "Somewhere near rue IMAGINAIRE"),
            ["rue imaginaire"]
        );
        assert_eq!(private_terms_in(&terms, "nothing here"), Vec::<&str>::new());
    }
}
