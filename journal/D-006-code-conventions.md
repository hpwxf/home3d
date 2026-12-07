# D-006 — Code conventions enforced by tools: lints, errors, tests, architecture checks

| | |
|---|---|
| **Identifier** | D-006 |
| **Date** | 2026-12-07 ([R2](#r2)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Changes** | this entry; then one change each: `AGENTS.md` without state, lints, `cargo xtask arch`, errors, tests, examples; [R2](#r2): its own change |
| **Relations** | D-001 (the agent guide and the definition of done); D-002 (the core knows no UI; `cfg(target_arch)` confined); D-005 (units and frame) |

## 1. Context

`AGENTS.md` had grown rules that only prose enforced: every `pub` item documented, every `#[allow]` justified, the
core free of UI crates, `cfg(target_arch)` confined to three files, personal data out of the repository. A session
that does not read a rule, or reads it and forgets, breaks it silently; a reviewer finds it late, if at all. The
guide also said nothing on errors and tests, so each crate made its own choice, and it carried project state
("step 0") that rotted within a day.

The definition of done itself was written three times, kept equal by hand: `CI_STEPS` in `xtask`, the CI workflow,
and `AGENTS.md` ([R2](#r2)). Copies kept by hand drift, and a workflow step can be silenced (an `if:`, an `env`
that caps the lints) while the commands still read the same.

## 2. Options considered

**How a rule is enforced:**

* prose in `AGENTS.md`, checked by review;
* a lint, a test or a check in the definition of done, with the prose saying why.

**Where architecture checks run:**

* ordinary tests, run by `cargo test`;
* a step of `cargo xtask ci` (`cargo xtask arch`), replayed by CI;
* external tools (`cargo-deny`, a pre-push hook).

**How the copies of the definition of done stay equal** ([R2](#r2)):

* by hand, the prose saying "a change to one changes all three";
* CI running `cargo xtask ci` as its only step, so the workflow holds no copy;
* tests in `xtask` comparing the copies with `CI_STEPS`, the workflow held to a plain form they can read.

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
* **One definition of done** ([R2](#r2)): `CI_STEPS` in `xtask` is the list; `AGENTS.md` and the workflow copy it,
  in order, and `xtask`'s tests fail when a copy differs. The workflow keeps a plain form: every `cargo` command a
  plain `run:` value, in no block; no key that can skip a step or change what it runs (`if`, `continue-on-error`,
  `working-directory`, `shell`, `defaults`, an `env` but `CARGO_TERM_COLOR`); triggered on `master`. Its actions
  (`uses:`) are left to review.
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
* **An `xtask` step rather than ordinary tests.** The checks are about the repository, not a crate's behaviour; as a
  named step they appear in the definition of done and in CI's log, where a reader looks for the rules.
* **Tests on the copies rather than CI running `cargo xtask ci` alone** ([R2](#r2)). One step per command keeps
  CI's log readable (which command failed, how long each took); the tests cost less than that readability is
  worth. A plain form read line by line rather than a YAML parser: no dependency, and a form the tests cannot
  read fails rather than passes.
* **An `xtask` step rather than `cargo-deny` and hooks.** No tool to install, nothing a contributor can skip by not
  installing a hook; `cargo tree` and a scan of the sources are enough for three rules.
* **A term list ignored rather than committed.** The list is itself personal data.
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
