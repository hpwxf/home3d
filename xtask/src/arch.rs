//! `cargo xtask arch`: the rules of `AGENTS.md` that a scan can check (journal/D-006).
//!
//! Each check is a pure function on text, tested below; `run` only gathers the text (`cargo tree`, the sources,
//! `git`, `jj` when present) and reports.

use std::collections::BTreeSet;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use anyhow::{Context as _, Result, anyhow};
use unicode_normalization::UnicodeNormalization as _;

use crate::messages::{
    ENGLISH_PACK, MIGRATED, is_migrated, is_scanned, literal_breaches, message_breaches,
    number_field_breaches,
};
use crate::repo::{output, tracked_files, unpushed_messages};

/// The crates that must know no UI and no browser API (journal/D-002): the model, the importer, the drawings for
/// print (journal/D-014) and the app's messages (journal/D-new-localisation) build for any front end.
const UI_FREE_CRATES: &[&str] = &["h3d-core", "h3d-lh3d", "h3d-print", "h3d-l10n"];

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

/// Runs the five checks, reporting every breach before failing.
pub(crate) fn run(root: &Path) -> Result<()> {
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
    breaches.extend(target_cfg_breaches(root, &files)?);

    eprintln!("==> arch: messages named by t! exist in {ENGLISH_PACK}, with their arguments");
    let english = fs::read_to_string(root.join(ENGLISH_PACK))
        .with_context(|| format!("cannot read {ENGLISH_PACK}"))?;
    let mut sources = Vec::new();
    for file in files.iter().filter(|file| is_scanned(file)) {
        let text =
            fs::read_to_string(root.join(file)).with_context(|| format!("cannot read {file}"))?;
        sources.push((file.clone(), text));
    }
    breaches.extend(message_breaches(&english, &sources));
    eprintln!("==> arch: no literal text in the widgets of {MIGRATED}");
    for (file, text) in sources.iter().filter(|(file, _)| is_migrated(file)) {
        breaches.extend(literal_breaches(file, text));
        breaches.extend(number_field_breaches(file, text));
    }

    match fs::read(root.join(PRIVATE_TERMS)) {
        Err(error) if error.kind() == ErrorKind::NotFound => {
            eprintln!("==> arch: personal data: skipped, no {PRIVATE_TERMS}");
        }
        Err(error) => {
            return Err(error).with_context(|| format!("cannot read {PRIVATE_TERMS}"));
        }
        Ok(bytes) => {
            let list = String::from_utf8(bytes)
                .with_context(|| format!("{PRIVATE_TERMS} is not UTF-8: save it as UTF-8"))?;
            let terms = parse_terms(&list)?;
            eprintln!("==> arch: personal data: {} terms", terms.len());
            for file in &files {
                let bytes =
                    fs::read(root.join(file)).with_context(|| format!("cannot read {file}"))?;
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
        Err(anyhow!(
            "{} breach(es) of the architecture rules",
            breaches.len()
        ))
    }
}

/// The sources of `files` that test the target outside [`PLATFORM_FILES`]. Hermetic, so a test runs it on the
/// tree too (journal/D-006).
fn target_cfg_breaches(root: &Path, files: &[String]) -> Result<Vec<String>> {
    let mut breaches = Vec::new();
    for file in files.iter().filter(|file| {
        file.starts_with("crates/") && Path::new(file).extension().is_some_and(|ext| ext == "rs")
    }) {
        let text =
            fs::read_to_string(root.join(file)).with_context(|| format!("cannot read {file}"))?;
        if let Some(key) = misplaced_target_cfg(file, &text) {
            breaches.push(format!(
                "{file} tests {key}: ask h3d_app::platform::Platform instead (journal/D-002)"
            ));
        }
    }
    Ok(breaches)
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

/// The terms of the list: one per line, blank lines and `#` comments skipped, compared in NFC and without case.
/// A term shorter than [`MIN_TERM_CHARS`] is refused rather than matched everywhere.
fn parse_terms(list: &str) -> Result<Vec<String>> {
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
        Some(short) => Err(anyhow!(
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
        misplaced_target_cfg, parse_terms, private_terms_in, target_cfg_breaches, ui_dependencies,
    };
    use crate::repo::{in_git_work_tree, tracked_files};
    use crate::workspace_root;

    /// The hermetic part of `cargo xtask arch`, on the tree itself, so that `cargo test` alone sees a breach.
    #[test]
    fn the_tree_confines_its_target_cfg() {
        let root = workspace_root();
        if !in_git_work_tree(&root) {
            return;
        }
        let files = tracked_files(&root).unwrap();
        assert_eq!(
            target_cfg_breaches(&root, &files).unwrap(),
            Vec::<String>::new()
        );
    }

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
