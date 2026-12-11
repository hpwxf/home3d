//! Development automation for `home3d`, run as `cargo xtask <command>`.
//!
//! Kept to the standard library and a few small crates (`anyhow`, `unicode-normalization`; journal/D-006): it runs
//! before anything else builds, and every step is a plain command that a contributor can copy.

mod adr;
mod arch;
mod assets;
mod messages;
mod repo;
mod serve;
mod web;

use anyhow::{Context as _, Result, anyhow};
use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

/// The commands of the definition of done (AGENTS.md), which also asks for acceptance tests and a review: each
/// entry is one `cargo` invocation, replayed identically by CI. `AGENTS.md` and `.github/workflows/ci.yml` copy
/// the list, in order; the tests below fail when either differs (journal/D-006, R2).
const CI_STEPS: &[&[&str]] = &[
    &["fmt", "--all", "--", "--check"],
    // No dependency declared and unused (cargo-machete 0.9 or later: 0.7 fails on `resolver = "3"`).
    &["machete"],
    &[
        "clippy",
        "--locked",
        "--all-targets",
        "--all-features",
        "--no-deps",
        "--",
        "-D",
        "warnings",
    ],
    &["test", "--locked", "--all-features"],
    // The core and the app must stay buildable, and clean, for the browser (journal/D-002).
    &[
        "clippy",
        "--locked",
        "--package",
        "h3d-core",
        "--package",
        "h3d-app",
        "--package",
        "h3d-lh3d",
        "--package",
        "h3d-print",
        "--package",
        "h3d-l10n",
        "--target",
        "wasm32-unknown-unknown",
        "--no-deps",
        "--",
        "-D",
        "warnings",
    ],
    // The rules a scan can check: a UI-free core, `cfg(target_arch)` confined, no personal data (journal/D-006).
    &["xtask", "arch"],
    // The journal's numbers, and no provisional identifier bound for `master` (journal/D-001, journal/D-006).
    &["xtask", "adr", "check"],
];

const USAGE: &str = "usage: cargo xtask <command>

  ci                  the commands of the definition of done (AGENTS.md), stops at the first failure
  arch                checks the architecture rules: UI-free core, cfg(target_arch) confined, no personal data,
                      every t! naming a message of the English pack with its arguments
  adr check           checks the journal: numbers without gap, provisional identifiers (D-new-…, R-new-…) that
                      name something, none bound for master
  adr land            numbers a line's provisional identifiers, its last change before landing
  web                 builds the app for the browser into dist/web/
  serve [--port N]    builds, then serves dist/web/ to the local network (default port 8642)
  assets [<name>…]    exports the assets (all, or those named) with Blender, headless; rewrites assets/MANIFEST
  assets --detail [<name>…]
                      exports them at the high level of detail into assets-hd/, for the native app: local, never
                      committed";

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
        ["adr", "check"] => adr::check(&root),
        ["adr", "land"] => adr::land(&root),
        ["web"] => web::build(&root).map(|_| ()),
        ["serve"] => web::build(&root).and_then(|dir| serve::run(&dir, serve::DEFAULT_PORT)),
        ["serve", "--port", port] => port
            .parse()
            .with_context(|| format!("not a port: {port}"))
            .and_then(|port| web::build(&root).and_then(|dir| serve::run(&dir, port))),
        ["assets", rest @ ..] if rest.contains(&"--detail") => {
            let names: Vec<String> = rest
                .iter()
                .filter(|&&arg| arg != "--detail")
                .map(|&name| name.to_owned())
                .collect();
            assets::build_detailed(&root, &names)
        }
        ["assets", names @ ..] => {
            let names: Vec<String> = names.iter().map(|&name| name.to_owned()).collect();
            assets::build(&root, &names)
        }
        _ => Err(anyhow!(USAGE)),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        // `{:#}` prints the chain of causes on one line.
        Err(error) => {
            eprintln!("xtask: {error:#}");
            ExitCode::FAILURE
        }
    }
}

/// Runs every command of the definition of done, stopping at the first failure.
fn ci(root: &Path) -> Result<()> {
    for step in CI_STEPS {
        cargo(root, step)?;
    }
    Ok(())
}

/// Runs `cargo` with `args` from the workspace root, echoing the command first.
fn cargo(root: &Path, args: &[&str]) -> Result<()> {
    let program = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut command = Command::new(program);
    command.args(args).current_dir(root);
    // `cargo run` describes xtask's own package in the environment; a step must run as it does from a shell
    // (`cargo machete` reads `CARGO_PKG_NAME` and then takes its own name for a path).
    for (name, _) in env::vars_os() {
        if let Some(name) = name.to_str()
            && is_package_variable(name)
        {
            command.env_remove(name);
        }
    }
    run(&mut command, &format!("cargo {}", args.join(" ")))
}

/// Whether `name` is one of the variables `cargo run` sets to describe the package it runs.
fn is_package_variable(name: &str) -> bool {
    name.starts_with("CARGO_PKG_")
        || matches!(
            name,
            "CARGO_MANIFEST_DIR"
                | "CARGO_MANIFEST_PATH"
                | "CARGO_CRATE_NAME"
                | "CARGO_BIN_NAME"
                | "CARGO_PRIMARY_PACKAGE"
        )
}

/// Runs a prepared command, echoing `display` first and turning a failure into a message.
fn run(command: &mut Command, display: &str) -> Result<()> {
    eprintln!("==> {display}");
    let status = command
        .status()
        .with_context(|| format!("cannot run `{display}`"))?;
    if status.success() {
        Ok(())
    } else {
        Err(anyhow!("`{display}` failed ({status})"))
    }
}

/// The workspace root, one level above this crate, so the commands run the same from any directory.
fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    //! The definition of done is written three times: `CI_STEPS`, `.github/workflows/ci.yml` and `AGENTS.md`. Kept
    //! equal by hand, such copies drift; these tests fail when they part (journal/D-006, R2), at `cargo xtask ci`
    //! before a push. CI alone would see it late: a change to `AGENTS.md` only does not run CI.
    //!
    //! The workflow is read line by line, not parsed: it is held to a plain form, and anything else fails. Every
    //! `cargo` command is a plain `run:` value starting with `cargo`, one per step, in `CI_STEPS`' order; no other
    //! `run` calls `cargo` (a block, `RUSTFLAGS=x cargo …`, `env cargo …`), and a line it cannot read (a value
    //! continued on the next line, a flow mapping anywhere) fails. Nothing the reader sees can skip a step or change
    //! what it runs: no `if`, `continue-on-error`, `working-directory`, `shell`, `defaults`, no `env` but
    //! `CARGO_TERM_COLOR`, no write to `$GITHUB_ENV`/`$GITHUB_PATH`. It runs on pushes to `master`. Actions (`uses:`)
    //! and other shell commands are left to review.

    use super::{CI_STEPS, is_package_variable, workspace_root};
    use std::fs;

    /// Keys that can make a step not run, run elsewhere or fail quietly.
    const FORBIDDEN_KEYS: &[&str] = &[
        "if",
        "continue-on-error",
        "working-directory",
        "shell",
        "defaults",
    ];

    /// The variables an `env` block may set: none that changes what cargo builds or checks.
    const ALLOWED_ENV: &[&str] = &["CARGO_TERM_COLOR"];

    fn steps() -> Vec<String> {
        CI_STEPS
            .iter()
            .map(|args| format!("cargo {}", args.join(" ")))
            .collect()
    }

    fn words(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    fn indent_of(line: &str) -> usize {
        line.len() - line.trim_start().len()
    }

    /// A line's key, as GitHub reads it (a list item's `- `, quotes and spaces before the colon dropped), and its
    /// value with a trailing comment and quotes dropped. `None` for a comment, a blank line or a line with no key.
    fn key_value(line: &str) -> Option<(String, String)> {
        let text = line.trim().trim_start_matches("- ").trim_start();
        if text.is_empty() || text.starts_with('#') {
            return None;
        }
        let (key, value) = text.split_once(':')?;
        let key = key
            .trim()
            .trim_matches(|quote| quote == '"' || quote == '\'');
        if key.is_empty() || key.contains(' ') {
            return None;
        }
        let value = value.split(" #").next().unwrap_or(value).trim();
        let value = value.trim_matches(|quote| quote == '"' || quote == '\'');
        Some((key.to_owned(), value.to_owned()))
    }

    /// Whether a shell line calls `cargo` anywhere (`RUSTFLAGS=x cargo test`, `env cargo …`, `bash -c "cargo …"`,
    /// `$HOME/.cargo/bin/cargo`), not only first: any word `cargo` between characters a name cannot hold.
    fn mentions_cargo(text: &str) -> bool {
        text.split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_'))
            .any(|word| word == "cargo")
    }

    /// Whether a shell line writes GitHub's files that change the environment or `PATH` of every later step.
    fn sets_later_steps(text: &str) -> bool {
        text.contains("GITHUB_ENV") || text.contains("GITHUB_PATH")
    }

    /// Whether a value is a flow mapping, alone or in a flow sequence (`{run: …}`, `[{run: …}]`), which the reader
    /// would not look into; GitHub's `${{ … }}` expressions are not one.
    fn flow_mapping(value: &str) -> bool {
        value.starts_with('{') || (value.starts_with('[') && value.replace("${{", "").contains('{'))
    }

    /// What the workflow runs, and what breaks the plain form.
    #[derive(Debug, Default)]
    struct Workflow {
        commands: Vec<String>,
        problems: Vec<String>,
    }

    fn read_workflow(yaml: &str) -> Workflow {
        let lines: Vec<&str> = yaml.lines().collect();
        let mut workflow = Workflow::default();
        let mut on_master = false;
        // The block below the current key (a `run: |`, an `env:`), with its indent and kind.
        let mut block: Option<(usize, &str)> = None;
        for line in &lines {
            if let Some((indent, kind)) = block {
                if line.trim().is_empty() || indent_of(line) > indent {
                    let text = line.trim();
                    if kind == "run" && mentions_cargo(text) {
                        workflow
                            .problems
                            .push(format!("a cargo command inside a run block: {text}"));
                    }
                    if kind == "run" && sets_later_steps(text) {
                        workflow
                            .problems
                            .push(format!("a run block changes later steps: {text}"));
                    }
                    if kind == "env"
                        && let Some((name, _)) = key_value(line)
                        && !ALLOWED_ENV.contains(&name.as_str())
                    {
                        workflow.problems.push(format!("env sets {name}"));
                    }
                    continue;
                }
                block = None;
            }
            let text = line.trim().trim_start_matches("- ").trim_start();
            if text.starts_with('{') {
                workflow
                    .problems
                    .push(format!("a flow mapping: {}", line.trim()));
                continue;
            }
            let Some((key, value)) = key_value(line) else {
                // Outside a block, a line with no key continues the value above it (`|| true`, `>> $GITHUB_ENV`).
                if !text.is_empty() && !text.starts_with('#') {
                    workflow
                        .problems
                        .push(format!("a line with no key: {}", line.trim()));
                }
                continue;
            };
            let indent = indent_of(line)
                + if line.trim_start().starts_with("- ") {
                    2
                } else {
                    0
                };
            if FORBIDDEN_KEYS.contains(&key.as_str()) {
                workflow
                    .problems
                    .push(format!("the key `{key}`: {}", line.trim()));
            }
            if flow_mapping(&value) {
                workflow
                    .problems
                    .push(format!("a flow mapping: {}", line.trim()));
                continue;
            }
            match key.as_str() {
                "run" if value.starts_with('|') || value.starts_with('>') => {
                    block = Some((indent, "run"));
                }
                "run" if sets_later_steps(&value) => workflow
                    .problems
                    .push(format!("a step changes later steps: {value}")),
                "run" if value.starts_with("cargo") => workflow.commands.push(words(&value)),
                "run" if mentions_cargo(&value) => workflow
                    .problems
                    .push(format!("cargo run behind something else: {value}")),
                "env" if value.is_empty() => block = Some((indent, "env")),
                "env" => workflow.problems.push(format!("an inline env: {value}")),
                "branches" => on_master |= value == "[master]",
                _ => {}
            }
        }
        if !on_master {
            workflow
                .problems
                .push("no `branches: [master]` trigger".to_owned());
        }
        workflow
    }

    /// The commands of `AGENTS.md`'s definition of done: the first `sh` block after "**Definition of done**".
    fn agents_commands(agents: &str) -> Vec<String> {
        let (_, after) = agents
            .split_once("**Definition of done**")
            .expect("AGENTS.md has a definition of done");
        let (_, block) = after
            .split_once("```sh\n")
            .expect("the definition of done has an sh block");
        let (block, _) = block.split_once("```").expect("the sh block ends");
        block
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(words)
            .collect()
    }

    #[test]
    fn the_workflow_runs_exactly_the_steps_in_order_and_nothing_skips_them() {
        let yaml = fs::read_to_string(workspace_root().join(".github/workflows/ci.yml")).unwrap();
        let workflow = read_workflow(&yaml);
        assert_eq!(
            workflow.problems,
            Vec::<String>::new(),
            "ci.yml leaves its plain form"
        );
        assert_eq!(
            workflow.commands,
            steps(),
            "ci.yml's cargo commands and CI_STEPS differ: change both, in the same order"
        );
    }

    #[test]
    fn agents_md_lists_exactly_the_steps_in_order() {
        let agents = fs::read_to_string(workspace_root().join("AGENTS.md")).unwrap();
        assert_eq!(
            agents_commands(&agents),
            steps(),
            "AGENTS.md's definition of done and CI_STEPS differ: change both, in the same order"
        );
    }

    #[test]
    fn a_step_runs_without_the_variables_cargo_run_sets_for_xtask() {
        for name in [
            "CARGO_PKG_NAME",
            "CARGO_PKG_VERSION",
            "CARGO_MANIFEST_DIR",
            "CARGO_CRATE_NAME",
        ] {
            assert!(is_package_variable(name), "{name}");
        }
        for name in ["CARGO", "CARGO_HOME", "CARGO_TERM_COLOR", "RUSTFLAGS"] {
            assert!(!is_package_variable(name), "{name}");
        }
    }

    const PLAIN: &str = "on:\n  push:\n    branches: [master]\nenv:\n  CARGO_TERM_COLOR: always\njobs:\n  check:\n    steps:\n      - name: headers\n        run: |\n          sudo apt-get update\n      - name: fmt\n        run: cargo   fmt --all  # format\n      - run: \"cargo test\"\n      # run: cargo commented\n";

    #[test]
    fn the_reader_takes_the_plain_form() {
        let workflow = read_workflow(PLAIN);
        assert_eq!(workflow.problems, Vec::<String>::new());
        assert_eq!(workflow.commands, ["cargo fmt --all", "cargo test"]);
    }

    #[test]
    fn the_reader_refuses_what_can_skip_or_change_a_step() {
        let cases = [
            ("      - run: \"cargo test\"\n", "        if: false\n"),
            ("      - run: \"cargo test\"\n", "        \"if\": false\n"),
            ("      - run: \"cargo test\"\n", "        if : false\n"),
            (
                "      - run: \"cargo test\"\n",
                "        'continue-on-error': true\n",
            ),
            (
                "      - run: \"cargo test\"\n",
                "        working-directory: crates\n",
            ),
            ("      - run: \"cargo test\"\n", "        shell: bash {0}\n"),
            (
                "  check:\n",
                "    defaults:\n      run:\n        working-directory: crates\n",
            ),
            (
                "  CARGO_TERM_COLOR: always\n",
                "  RUSTFLAGS: --cap-lints=warn\n",
            ),
            (
                "      - run: \"cargo test\"\n",
                "        env:\n          RUSTUP_TOOLCHAIN: stable\n",
            ),
            (
                "      - run: \"cargo test\"\n",
                "        env: { RUSTFLAGS: x }\n",
            ),
        ];
        for (after, added) in cases {
            let yaml = PLAIN.replacen(after, &format!("{after}{added}"), 1);
            assert!(
                !read_workflow(&yaml).problems.is_empty(),
                "accepted:\n{yaml}"
            );
        }
        let blocks = [
            "          set +e\n          cargo fmt --all\n          exit 0\n",
            "          if false; then\n            cargo fmt --all\n          fi\n",
        ];
        for block in blocks {
            let yaml = PLAIN.replacen("          sudo apt-get update\n", block, 1);
            assert!(
                !read_workflow(&yaml).problems.is_empty(),
                "accepted:\n{yaml}"
            );
        }
        let folded = PLAIN.replacen(
            "run: |\n          sudo apt-get update",
            "run: >\n          cargo fmt\n          cargo test",
            1,
        );
        assert!(
            !read_workflow(&folded).problems.is_empty(),
            "accepted:\n{folded}"
        );
        let flows = [
            (
                "  check:\n",
                "  hidden: {runs-on: x, steps: [{run: cargo test, if: false}]}\n",
            ),
            ("  check:\n", "  hidden:\n    steps: [{run: cargo test}]\n"),
        ];
        for (after, added) in flows {
            let yaml = PLAIN.replacen(after, &format!("{added}{after}"), 1);
            assert!(
                !read_workflow(&yaml).problems.is_empty(),
                "accepted:\n{yaml}"
            );
        }
        let main = PLAIN.replacen("[master]", "[main]", 1);
        assert!(
            !read_workflow(&main).problems.is_empty(),
            "accepted:\n{main}"
        );
    }

    #[test]
    fn the_reader_refuses_a_step_that_changes_the_others_or_hides_cargo() {
        let hidden = [
            "      - run: echo \"RUSTFLAGS=--cap-lints=warn\" >> \"$GITHUB_ENV\"\n",
            "      - run: echo /tmp/fake >> $GITHUB_PATH\n",
            "      - run: RUSTFLAGS=x cargo test\n",
            "      - run: env cargo test\n",
            "      - run: bash -c \"cargo test\"\n",
            "      - run: $HOME/.cargo/bin/cargo test\n",
            "      - {run: cargo test, if: false}\n",
            "      - name: flow\n        with: {run: cargo test}\n",
        ];
        for step in hidden {
            let yaml = PLAIN.replacen(
                "      - name: fmt\n",
                &format!("{step}      - name: fmt\n"),
                1,
            );
            assert!(
                !read_workflow(&yaml).problems.is_empty(),
                "accepted:\n{yaml}"
            );
        }
        let continued = [
            "        run: cargo   fmt --all  # format\n          || true\n",
            "        run: cargo   fmt --all  # format\n          >> $GITHUB_ENV\n",
        ];
        for step in continued {
            let yaml = PLAIN.replacen("        run: cargo   fmt --all  # format\n", step, 1);
            assert!(
                !read_workflow(&yaml).problems.is_empty(),
                "accepted:\n{yaml}"
            );
        }
        let in_block = [
            "          RUSTFLAGS=x cargo test\n",
            "          echo \"RUSTFLAGS=x\" >> \"$GITHUB_ENV\"\n",
        ];
        for block in in_block {
            let yaml = PLAIN.replacen("          sudo apt-get update\n", block, 1);
            assert!(
                !read_workflow(&yaml).problems.is_empty(),
                "accepted:\n{yaml}"
            );
        }
    }
}
