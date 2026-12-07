# Step 0 — foundation (2026-12-07 →)

## Done

| Lot | Change | Content |
|---|---|---|
| 0a — repository and rules | the opening change | `jj` colocated with git, `AGENTS.md`, `PLAN.md`, `docs/plan/`, journal with D-001 adopted and D-002, D-003 proposed, glossary, observed LH3D format, `.gitignore` keeping `projects/` out |
| — framing answers | its own change | the user's answers recorded: D-002 revised (R1), D-003 adopted, roadmap, README, MIT OR Apache-2.0 |
| 0b — workspace and CI | its own change | Cargo workspace (toolchain 1.100.0, edition 2024, pedantic lints), placeholder `h3d-core`, `cargo xtask ci`, GitHub Actions; the wasm check added to the definition of done |

## Measured

* `cargo xtask ci` on the empty workspace (warm cache): every step under a second.
