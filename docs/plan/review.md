# Reviewing a lot

The brief for whoever reviews a lot before it closes: a new session of any agent, or a person, with no part in the
lot (journal/D-001, R3). Self-contained: read this, then the inputs, nothing else first.

## Inputs

* The lot's diff: `git diff master...<branch>` or `git show <commit>`; with `jj`, `jj diff -r <change>`.
* The lot's row in the step plan (`docs/plan/etape-N-*.md`, on the lot's branch): its content and "Done when".
* `AGENTS.md`, and the journal entries the diff cites.

## What to check

Skip what the tools already check (formatting, unused dependencies, lints, `cargo xtask arch`,
`cargo xtask adr check`): `cargo xtask ci` has passed.

1. **The lot does what its row says, and no more.** Every "Done when" criterion has its test, or its check recorded
   in the progress file. Each test would fail without the change: it asserts the behaviour, not that the code
   runs. Work outside the row is either needed by it or flagged.
2. **Correctness.** The domain's edge cases: an empty level, a wall of zero length, coincident points, a polygon
   turning clockwise, a file from a newer schema, a missing referenced file. Units and frame (metres, radians, `z`
   up, heights relative to the level). Error paths: a library error keeps its cause, a binary adds context.
3. **The rules no tool checks.**
   * Geometry derived, never stored as the truth (journal/D-003).
   * The core free of UI in what it means, not only in its dependencies: no pixels, screen sizes or palette
     colours in `h3d-core` (journal/D-002); a material's colour is model data (journal/D-005, R4), the colours a
     front end gives what has none are its own.
   * Native and web differences asked of `Platform`, not tested (journal/D-002).
   * Doc comments say why; quantities are newtypes; a silenced lint has a true reason.
   * Personal data: nothing of the user's house in fixtures, docs, snapshots or commit messages, beyond what the
     term list catches; LH3D library content never committed.
4. **Decisions and records.** An architectural choice made in the lot has its journal entry or revision, first file
   of the change. `PLAN.md`, the progress file, the layout table of `AGENTS.md` and the glossary follow what the
   lot changed. A claim, a document or an earlier result the lot corrected is said under "Corrected" in the progress
   file, or in the message for work outside a step.
5. **Tests that will last.** Property tests where an invariant exists; snapshots that show only what home3d
   decides (no sizes from a compressor, no platform noise), read as a diff, not accepted blind.

## The report

One line per finding: `path:line`, what is wrong, the input or state that shows it, and its weight:

* **blocking**: a wrong result, a broken rule, a criterion not checked; fixed before the lot closes;
* **to fix**: a real defect of small consequence; fixed in the lot, or recorded as a reserve with its reason;
* **remark**: a suggestion; the author decides.

No praise, no summary of the diff. An empty report is a valid result: say what was checked.
