//! `cargo xtask arch`: the rules of `AGENTS.md` that a scan can check (journal/D-006).
//!
//! Each check is a pure function on text, tested below; `run` only gathers the text (`cargo tree`, the sources,
//! `git`, `jj` when present) and reports.

use std::collections::BTreeSet;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::process::Command;

use unicode_normalization::UnicodeNormalization as _;

/// The crates that must know no UI and no browser API (journal/D-002): the model and the importer build for any
/// front end.
const UI_FREE_CRATES: &[&str] = &["h3d-core", "h3d-lh3d"];

/// Crates that would tie a UI-free crate to egui and its types, the renderer, a window or the browser's APIs.
/// `wasm-bindgen` and `js-sys` are not among them: `getrandom` needs them on wasm32, and they give no browser API.
const UI_CRATES: &[&str] = &[
    "eframe",
    "egui",
    "egui-wgpu",
    "egui-winit",
    "egui-glow",
    "egui_extras",
    "egui_kittest",
    "epaint",
    "emath",
    "ecolor",
    "glow",
    "wgpu",
    "wgpu-core",
    "wgpu-hal",
    "wgpu-types",
    "naga",
    "winit",
    "raw-window-handle",
    "web-sys",
];

/// The files where a `cfg` on the target may appear (journal/D-002, R3); the rest asks `Platform` for capabilities.
const PLATFORM_FILES: &[&str] = &[
    "crates/h3d-app/src/platform.rs",
    "crates/h3d-app/src/stats.rs",
    "crates/h3d-app/src/main.rs",
];

/// The `cfg` keys that tell native from web.
const TARGET_KEYS: &[&str] = &["target_arch", "target_family", "target_os"];

/// The user's list of terms that must never be committed: ignored with the rest of `projects/`, since the list is
/// itself personal data.
const PRIVATE_TERMS: &str = "projects/private-terms.txt";

/// A shorter term would match hashes, UUIDs and binary files by chance.
const MIN_TERM_CHARS: usize = 4;

/// Runs the three checks, reporting every breach before failing.
pub(crate) fn run(root: &Path) -> Result<(), String> {
    let mut breaches = Vec::new();

    eprintln!("==> arch: UI-free crates ({})", UI_FREE_CRATES.join(", "));
    for krate in UI_FREE_CRATES {
        // Every feature and every target: an optional or wasm-only dependency counts too.
        let tree = output(
            root,
            "cargo",
            &[
                "tree",
                "--package",
                krate,
                "--edges",
                "normal",
                "--all-features",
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
        "==> arch: cfg on the target confined to {}",
        PLATFORM_FILES.join(", ")
    );
    let files = tracked_files(root)?;
    for file in files.iter().filter(|file| {
        file.starts_with("crates/") && Path::new(file).extension().is_some_and(|ext| ext == "rs")
    }) {
        let text = fs::read_to_string(root.join(file))
            .map_err(|error| format!("cannot read {file}: {error}"))?;
        if let Some(key) = misplaced_target_cfg(file, &text) {
            breaches.push(format!(
                "{file} tests {key}: ask h3d_app::platform::Platform instead (journal/D-002)"
            ));
        }
    }

    match fs::read(root.join(PRIVATE_TERMS)) {
        Err(error) if error.kind() == ErrorKind::NotFound => {
            eprintln!("==> arch: personal data: skipped, no {PRIVATE_TERMS}");
        }
        Err(error) => return Err(format!("cannot read {PRIVATE_TERMS}: {error}")),
        Ok(bytes) => {
            let list = String::from_utf8(bytes)
                .map_err(|_| format!("{PRIVATE_TERMS} is not UTF-8: save it as UTF-8"))?;
            let terms = parse_terms(&list)?;
            eprintln!("==> arch: personal data: {} terms", terms.len());
            for file in &files {
                let bytes = fs::read(root.join(file))
                    .map_err(|error| format!("cannot read {file}: {error}"))?;
                for term in private_terms_in(&terms, &String::from_utf8_lossy(&bytes)) {
                    breaches.push(format!("{file} contains the private term {term:?}"));
                }
            }
            for (commit, message) in unpushed_messages(root)? {
                for term in private_terms_in(&terms, &message) {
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

/// The files git or `jj` would commit: tracked, or new and not ignored (a `jj` change not yet exported to git's
/// index is still checked). NUL-separated, so that a path with accents is not quoted and lost.
fn tracked_files(root: &Path) -> Result<Vec<String>, String> {
    let list = output(
        root,
        "git",
        &[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ],
    )?;
    Ok(list
        .split('\0')
        .filter(|file| !file.is_empty() && root.join(file).is_file())
        .map(str::to_owned)
        .collect())
}

/// The messages not yet pushed: git's commits that no remote branch holds, and, with `jj`, the working-copy
/// change, whose description git does not see until the next `jj new`. Pushed history is left alone: a term found
/// there could not be removed without rewriting it.
fn unpushed_messages(root: &Path) -> Result<Vec<(String, String)>, String> {
    let log = output(
        root,
        "git",
        &["log", "--format=%x1e%h%n%B", "HEAD", "--not", "--remotes"],
    )?;
    let mut messages: Vec<(String, String)> = commit_messages(&log)
        .map(|(commit, message)| (commit.to_owned(), message.to_owned()))
        .collect();
    if root.join(".jj").is_dir() {
        let description = output(
            root,
            "jj",
            &["log", "--no-graph", "-r", "@", "-T", "description"],
        )?;
        messages.push(("@ (jj working copy)".to_owned(), description));
    }
    Ok(messages)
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

/// The target key a `cfg` tests in `file`'s code, if `file` is not one of the files allowed to. Comments are left
/// out, so a doc may name the rule.
fn misplaced_target_cfg(file: &str, text: &str) -> Option<&'static str> {
    if PLATFORM_FILES.contains(&file) {
        return None;
    }
    text.lines()
        .map(|line| line.split_once("//").map_or(line, |(code, _)| code))
        .find_map(|code| TARGET_KEYS.iter().copied().find(|key| code.contains(key)))
}

/// Each commit of `git log --format=%x1e%h%n%B` with its message.
fn commit_messages(log: &str) -> impl Iterator<Item = (&str, &str)> {
    log.split('\x1e').filter_map(|entry| entry.split_once('\n'))
}

/// The terms of the list: one per line, blank lines and `#` comments skipped, compared in NFC and without case.
/// A term shorter than [`MIN_TERM_CHARS`] is refused rather than matched everywhere.
fn parse_terms(list: &str) -> Result<Vec<String>, String> {
    let terms: Vec<String> = list
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(normalised)
        .collect();
    match terms
        .iter()
        .find(|term| term.chars().count() < MIN_TERM_CHARS)
    {
        Some(short) => Err(format!(
            "{PRIVATE_TERMS}: {short:?} is shorter than {MIN_TERM_CHARS} characters; write it with its context"
        )),
        None => Ok(terms),
    }
}

/// The terms (already normalised) that `text` contains, whatever its case or Unicode form.
fn private_terms_in<'a>(terms: &'a [String], text: &str) -> Vec<&'a str> {
    let text = normalised(text);
    terms
        .iter()
        .filter(|term| text.contains(term.as_str()))
        .map(String::as_str)
        .collect()
}

/// `text` in NFC and lower case, so that `é` typed as one character or as `e` and an accent compare equal.
fn normalised(text: &str) -> String {
    text.nfc().collect::<String>().to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::{
        commit_messages, misplaced_target_cfg, parse_terms, private_terms_in, ui_dependencies,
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
    fn egui_s_own_types_count_as_ui() {
        let tree = "ecolor v0.38.0\nemath v0.38.0\nwgpu-types v30.0.0\n";
        assert_eq!(ui_dependencies(tree).len(), 3);
    }

    #[test]
    fn a_name_that_only_starts_like_a_ui_crate_is_not() {
        assert!(
            ui_dependencies("egui_like v1.0.0\nwasm-bindgen v0.2.0\njs-sys v0.3.0\n").is_empty()
        );
    }

    #[test]
    fn a_target_cfg_is_allowed_in_the_listed_files_only() {
        let text = "#[cfg(target_arch = \"wasm32\")]";
        assert_eq!(
            misplaced_target_cfg("crates/h3d-app/src/platform.rs", text),
            None
        );
        assert_eq!(
            misplaced_target_cfg("crates/h3d-app/src/app.rs", text),
            Some("target_arch")
        );
        let family = "if cfg!(target_family = \"wasm\") {}";
        assert_eq!(
            misplaced_target_cfg("crates/h3d-app/src/app.rs", family),
            Some("target_family")
        );
    }

    #[test]
    fn a_comment_may_name_the_rule() {
        let text = "/// Never test `cfg(target_arch)` here.\nfn nothing() {} // nor target_os\n";
        assert_eq!(
            misplaced_target_cfg("crates/h3d-app/src/app.rs", text),
            None
        );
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
        let terms = parse_terms("# the user's street\n\n  Rue Imaginaire  \nTOWNVILLE\n").unwrap();
        assert_eq!(terms, ["rue imaginaire", "townville"]);
        assert_eq!(
            private_terms_in(&terms, "Somewhere near rue IMAGINAIRE"),
            ["rue imaginaire"]
        );
        assert_eq!(private_terms_in(&terms, "nothing here"), Vec::<&str>::new());
    }

    #[test]
    fn a_short_term_is_refused() {
        assert!(parse_terms("Rue Imaginaire\n12\n").is_err());
    }

    #[test]
    fn composed_and_decomposed_accents_match() {
        let composed = parse_terms("Allée des Érables\n").unwrap();
        let decomposed = "alle\u{301}e des e\u{301}rables";
        assert_eq!(
            private_terms_in(&composed, decomposed),
            ["allée des érables"]
        );
    }
}
