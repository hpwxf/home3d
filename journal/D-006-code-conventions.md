# D-006 — Code conventions enforced by tools: lints, errors, tests, architecture checks

| | |
|---|---|
| **Identifier** | D-006 |
| **Date** | 2026-12-08 ([R-new-checks](#r-new-checks), [R-new-workflow](#r-new-workflow)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Changes** | this entry; then one change each: `AGENTS.md` without state, lints, `cargo xtask arch`, errors, tests, examples; [R2](#r2): its own change; [R-new-checks](#r-new-checks): the change numbering ADRs on landing; [R-new-workflow](#r-new-workflow): the change hardening the definition of done |
| **Relations** | D-001 (the agent guide and the definition of done); D-002 (the core knows no UI; `cfg(target_arch)` confined); D-005 (units and frame) |

## 1. Context

`AGENTS.md` had grown rules that only prose enforced: every `pub` item documented, every `#[allow]` justified, the
core free of UI crates, `cfg(target_arch)` confined to three files, personal data out of the repository. A session
that does not read a rule, or reads it and forgets, breaks it silently; a reviewer finds it late, if at all. The
guide also said nothing on errors and tests, so each crate made its own choice, and it carried project state
("step 0") that rotted within a day.

The definition of done itself was written three times, kept equal by hand: `CI_STEPS` in `xtask`, the CI workflow,
and `AGENTS.md` ([R2](#r2)). Copies kept by hand drift, and a workflow step can be silenced (an `if:`, an `env`
that caps the lints) while the commands still read the same. The same reader, copied to `../slidekit`, was found
there to let a step change the later ones unseen: a write to `$GITHUB_ENV` or `$GITHUB_PATH`, or `cargo` called
behind something (`RUSTFLAGS=x cargo test`). That repository's definition of done also refused unused dependencies
and a stale `Cargo.lock`; this one did not ([R-new-workflow](#r-new-workflow)).

ADR numbers are given when a line lands (D-001, R-new-lines): by hand, a citation is missed and a gap or a repeat
goes unseen. A session often runs `cargo test` alone, and misses a breach only an `xtask` command reports; the
journal's checks, for their part, are not architecture ([R-new-checks](#r-new-checks)).

## 2. Options considered

**How a rule is enforced:**

* prose in `AGENTS.md`, checked by review;
* a lint, a test or a check in the definition of done, with the prose saying why.

**Where the checks on the repository run:**

* ordinary tests, run by `cargo test`;
* a step of `cargo xtask ci` (`cargo xtask arch`), replayed by CI;
* external tools (`cargo-deny`, a pre-push hook);
* split by hermeticity: the logic in pure functions; what reads only the files committed also a test on the tree;
  the rest an `xtask` step ([R-new-checks](#r-new-checks)).

**How the copies of the definition of done stay equal** ([R2](#r2)):

* by hand, the prose saying "a change to one changes all three";
* CI running `cargo xtask ci` as its only step, so the workflow holds no copy;
* tests in `xtask` comparing the copies with `CI_STEPS`, the workflow held to a plain form they can read.

**What the definition of done checks beyond formatting, lints and tests** ([R-new-workflow](#r-new-workflow)):

* nothing more;
* `--locked` on the commands that build, and `cargo machete` for unused dependencies;
* `cargo udeps` (exact, but a nightly toolchain and a full build) or `cargo-deny` (licences, advisories, a
  configuration to keep).

**How ADRs get their numbers** ([R-new-checks](#r-new-checks)):

* by hand on rebase, the rules saying which files to touch;
* `cargo xtask adr land` numbering provisional identifiers and rewriting their citations.

**Where the journal's checks run** ([R-new-checks](#r-new-checks)):

* inside `cargo xtask arch`;
* their own command, `cargo xtask adr check`, a step of its own in the definition of done.

**Errors:**

* hand-written error enums in libraries, `String` in binaries, no dependency;
* `thiserror` in libraries, `anyhow` in binaries and `xtask`.

**Tests:**

* `#[test]` with hand-written cases only;
* plus `proptest` for invariants and `insta` for snapshots of text outputs.

## 3. Decision

* **A rule a tool can check is checked by a tool.** The prose says why and points to the check.
* **Lints** (workspace): `missing_docs`, `unsafe_code = "deny"`, `clippy::allow_attributes_without_reason`,
  `clippy::allow_attributes`, `clippy::unwrap_used` (allowed in tests by `clippy.toml`) ([R1](#r1)).
  A lint is silenced with `#[expect(lint, reason = "…")]`, so a silencing that no longer applies fails;
  an inner `#![allow(lint, reason = "…")]` only where an expectation cannot hold (a module shared by several test
  files, helpers of integration tests).
* **Architecture checks**: `cargo xtask arch`, a step of the definition of done (D-001), checks that `h3d-core`
  and `h3d-lh3d` depend on no UI crate (every feature, every target; egui's own type crates included), that a
  `cfg` on the target stays in the files D-002 allows, and that no term of an ignored list
  (`projects/private-terms.txt`) appears in a file that would be committed or in an unpushed commit message. The
  last check skips when the list is absent, as on CI, and fails when the list is unreadable.
* **Tests or commands, by hermeticity** ([R-new-checks](#r-new-checks)). A rule on the repository keeps its logic in
  pure functions, tested on synthetic cases. Its hermetic part, what reads only the files git lists for a commit,
  also runs as a test on the tree itself (`cfg(target_arch)` confined, the journal's consistency), so that
  `cargo test` alone sees a breach; outside a git work tree (an archive) such a test skips. What depends on the
  environment (git history, CI's variables, an ignored file) or costs too much for `cargo test` (`cargo tree`
  resolving the dependency graph) is an `xtask` command only, a step of the definition of done, which runs the
  hermetic part too, for its line in CI's log.
* **The journal's checks** ([R-new-checks](#r-new-checks)): `cargo xtask adr check`, a step of its own in the
  definition of done, checks numbered entries from D-001, and each entry's revisions from r0, with neither gap nor
  repeat; each provisional token (`D-new-<slug>`, `R-new-<word>`) within its grammar and naming an entry or an
  anchor defined once; none bound for `master` (a pull request into it, a push to it, as GitHub's variables say; a
  git branch `master` checked out); none in an unpushed commit message, which no tool rewrites.
* **`cargo xtask adr land`** ([R-new-checks](#r-new-checks)) numbers a rebased line's provisional
  identifiers: entries after the last numbered one, in the order of the index; revisions after their entry's last.
  It renames the files, rewrites every citation in the files git would commit, prints the numbers, then checks
  that none is left; run again, it changes nothing. Its grammar and its tests are in `xtask/src/adr.rs`, the one
  file left out of the journal's scan.
* **One definition of done** ([R2](#r2)): `CI_STEPS` in `xtask` is the list; `AGENTS.md` and the workflow copy it,
  in order, and `xtask`'s tests fail when a copy differs. The workflow keeps a plain form: every `cargo` command a
  plain `run:` value starting with `cargo`, and no other `run` calling `cargo` (in a block, behind a variable or
  `env`); no key that can skip a step or change what it runs (`if`, `continue-on-error`, `working-directory`,
  `shell`, `defaults`, an `env` but `CARGO_TERM_COLOR`), no write to `$GITHUB_ENV` or `$GITHUB_PATH`
  ([R-new-workflow](#r-new-workflow)); triggered on `master`. Its actions (`uses:`) and other shell commands are
  left to review. The commands that build take `--locked`, and `cargo machete` refuses a dependency declared and
  unused ([R-new-workflow](#r-new-workflow)). `cargo xtask ci` runs each step without the variables `cargo run`
  sets for `xtask`'s own package, as from a shell.
* **Errors**: libraries expose `thiserror` enums and keep the cause chain (`#[from]`, `#[source]`); binaries and
  `xtask` use `anyhow` with context. No `unwrap` in library code outside tests; `expect` only for an invariant,
  its message stating it.
* **Tests**: unit tests in `mod tests`, integration tests in `tests/`, fixtures synthetic; `proptest` for
  geometric and numeric invariants; `insta` snapshots for text outputs (SVG, reports, JSON), committed and reviewed
  like code.
* **`AGENTS.md` holds rules and routes, never state**: the state is `PLAN.md`'s.

## 4. Why

* **Tools rather than prose.** Many sessions share no context (D-001); a check fails for all of them, a sentence
  only for those that read it.
* **`#[expect]` rather than `#[allow]`.** An `allow` outlives the code it excused; an `expect` that no longer
  applies is itself a warning.
* **`unsafe_code` denied rather than forbidden** ([R1](#r1)). `forbid` cannot be lifted on one item, and a crate
  cannot override a workspace lint while inheriting the others; `deny` lets a future need be met by a narrow
  `#[expect(unsafe_code, reason = "…")]`, as for any lint.
* **Split by hermeticity rather than all in commands or all in tests** ([R-new-checks](#r-new-checks)). A named
  `xtask` step appears in the definition of done and in CI's log, where a test's failure is one name among
  hundreds; but a session often runs `cargo test` alone, and a hermetic rule tested on the tree fails there, at no
  cost but milliseconds run twice. A test whose result changes with the machine, the branch or the history would
  be flaky, so the rest stays in commands.
* **Tests on the copies rather than CI running `cargo xtask ci` alone** ([R2](#r2)). One step per command keeps
  CI's log readable (which command failed, how long each took); the tests cost less than that readability is
  worth. A plain form read line by line rather than a YAML parser: no dependency, and a form the tests cannot
  read fails rather than passes.
* **The reader refuses what it cannot follow** ([R-new-workflow](#r-new-workflow)). A step that writes
  `$GITHUB_ENV` changes every later step without a key the reader sees, and `RUSTFLAGS=x cargo test` runs a
  command it would not count; refusing both keeps "nothing changes what a step runs" true of what it checks.
* **`--locked` and `cargo machete` rather than nothing or `cargo udeps`** ([R-new-workflow](#r-new-workflow)).
  CI building with a lock file other than the one committed tests code no one ran; an unused dependency costs build
  time on every machine. `cargo machete` reads the manifests and the sources in a second, with no nightly
  toolchain; it reports as unused a dependency named only inside a macro, which an ignore entry in the manifest
  then records. Locally, `cargo xtask` is itself a `cargo run` and refreshes a stale `Cargo.lock` before the steps
  run, so `--locked` fails only on CI, where the lock committed is the one checked. It is one tool to install, the
  first the definition of done needs beyond the toolchain; CI installs it, `AGENTS.md` says how locally.
* **An `xtask` step rather than `cargo-deny` and hooks.** No tool to install, nothing a contributor can skip by not
  installing a hook; `cargo tree` and a scan of the sources are enough for three rules.
* **A term list ignored rather than committed.** The list is itself personal data.
* **A tool numbering ADRs rather than renumbering by hand** ([R-new-checks](#r-new-checks)). A substitution of
  tokens unique in the tree misses no citation; the same scan, in `adr check`, catches a gap, a repeat or a dead
  citation on every line, before landing. Only provisional tokens are checked for dead citations: the journal
  cites other repositories' entries by number (D-002).
* **The journal's checks as a command of their own rather than in `arch`** ([R-new-checks](#r-new-checks)). The
  journal is not architecture, and a step of its own names it in CI's log.
* **`thiserror` and `anyhow` rather than hand-written errors.** The hand-written enums dropped their cause
  (`source()` was never implemented); the derive keeps it for less code. `anyhow` in binaries gives context at each
  step without a type per failure. Both build for wasm32.
* **`proptest` and `insta` rather than hand-written cases only.** Geometry fails on the inputs nobody thought of;
  text outputs (SVG, reports) are long to assert by hand and easy to review as a diff.

## 5. What would change our mind

* A check that fails without a real breach more than once: fix the check, or drop it back to prose.
* `cargo xtask arch` becoming slow (over a few seconds) or needing a parser: move to `cargo-deny` or a library.
* `insta` snapshots changed in most changes without being read: narrow them to stable outputs.
* The workflow needing a form the tests refuse (a matrix, a second job): parse it, or run `cargo xtask ci` as
  one step ([R2](#r2)).
* `proptest` regressions that are noise (float tolerance): bound the generators rather than skip the property.
* `cargo machete` reporting a dependency that is used, more than once: ignore it in the manifest, or drop the step
  for `cargo udeps` ([R-new-workflow](#r-new-workflow)).
* A provisional token matched where no one meant one, or a citation form `adr land` misses: tighten the grammar
  in `adr.rs` ([R-new-checks](#r-new-checks)).

## Revisions

<a id="r0"></a>
### R0 — 2026-12-07

Initial decision, after a review of `AGENTS.md`: rules moved from prose to lints and an `xtask` step; errors with
`thiserror` and `anyhow`; tests with `proptest` and `insta`; no state in `AGENTS.md`.

<a id="r1"></a>
### R1 — 2026-12-07

After a review of the series: two rules still in prose become lints (`clippy::allow_attributes`,
`clippy::unwrap_used`, the latter allowed in tests); `unsafe_code` is denied rather than forbidden, since the
escape the comment described did not exist. `cargo xtask arch` covers every feature and egui's type crates,
any `cfg` on the target outside comments, and only unpushed commit messages; it fails on an unreadable term list
or a term under 4 characters.

<a id="r2"></a>
### R2 — 2026-12-07

The definition of done stood in three places kept equal by hand (`CI_STEPS`, the workflow, `AGENTS.md`). Tests in
`xtask` now compare the copies with `CI_STEPS`, in order, and hold the workflow to a plain form: no `cargo` command
in a block, no key that skips a step or changes what it runs, an `env` limited to `CARGO_TERM_COLOR`, the trigger
on `master`. D-001's field 3 names the commands the decision started with; the list in force is `CI_STEPS`.

<a id="r-new-checks"></a>
### R-new-checks — 2026-12-08

A rule on the repository splits by hermeticity: what reads only the files committed is also a test on the tree, the
rest an `xtask` command. ADR numbers are given on landing (D-001, R-new-lines). `cargo xtask adr check`, a new step
of the definition of done, checks the journal: numbers without gap or repeat, provisional citations that name
something, none bound for `master` or in an unpushed commit message. `cargo xtask adr land` numbers a rebased
line's provisional identifiers and rewrites their citations.

<a id="r-new-workflow"></a>
### R-new-workflow — 2026-12-08

The workflow's reader, copied to `../slidekit`, was found there to accept a step writing `$GITHUB_ENV` or
`$GITHUB_PATH` and `cargo` called behind something; it now refuses both, as slidekit's does. The definition of done
gains `cargo machete` and `--locked` on the commands that build; `cargo xtask ci` runs each step without the
variables `cargo run` sets for `xtask`.
