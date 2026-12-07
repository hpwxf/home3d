# Plan: `home3d`, a 3D house modelling tool in Rust

> Executed step by step, one change per lot; each lot starts from its acceptance tests and is reviewed by a fresh
> context before it closes, and the user reviews between steps (`AGENTS.md`). **Rule for the executor**: never move
> to the next step until every acceptance criterion of the current one holds: its test passes, or its check is
> recorded in the step's progress file.

## Document map

This file is the entry point, deliberately short: one line per step and the pending lots (journal/D-001).

| Document | Content |
|---|---|
| `AGENTS.md` | rules for every agent |
| `journal/` | ADRs; `README.md`: format and **the index of decisions in force** |
| `docs/plan/roadmap.md` | steps to come in detail, open questions to the user |
| `docs/plan/avancement/etape-N.md` | one step: lots done, measurements, reserves |
| `docs/plan/review.md` | the brief for reviewing a lot |
| `docs/lh3d-format.md` | the Live Home 3D format, as observed |
| `docs/GLOSSARY.md` | terms, English ↔ French |

## Context

Model the user's house (four storeys, existing as a Live Home 3D project) and go further than LH3D: printable
2D plans, sections, technical networks, located notes with photos. Rust, on a computer and a tablet; web first
through WebAssembly, unless the step-0 spike says otherwise (D-002).

## Progress

| Step | In one line | Status |
|---|---|---|
| **0** — foundation (2026-12-07) | ✅ rules and journal, workspace and CI, egui chosen by spike (D-002), app skeleton native and web, Blender asset pipeline (D-004) | [etape-0](docs/plan/avancement/etape-0.md) |
| **1** — model and import (2026-12-07) | ✅ domain model (D-005) and `.h3d` bundle, LH3D importer and `home3d import`: structure, measurements, underlays, objects with their meshes | [etape-1](docs/plan/avancement/etape-1.md) |
| **2** — plan view | the imported house drawn per storey, pan, zoom, touch, underlays | — |
| **3** — 3D view | walls with openings, slabs, roofs, furniture meshes; orbit and walk cameras | — |
| **4** — editing | walls, rooms, openings, furniture; undo, save, open on desktop and tablet | — |
| **5** — asset library | Blender sources and export scripts, a first catalogue | — |
| **6** — drawings | plans to scale with dimensions, elevations, sections; PDF, SVG and DXF export | — |
| **7** — technical networks | electricity, water, telecom, drainage as graphs of runs and fixtures, in plan and 3D | — |
| **8** — located notes | notes anchored to points or elements, with photos | — |

Details and dependencies: `docs/plan/roadmap.md`.

## In flight

Parallel lines (`AGENTS.md`, "Parallel work"): one row per open line, removed when it lands or is abandoned.

| Branch | Working tree | Work | Areas it rewrites | State |
|---|---|---|---|---|
| `step-2` | `../home3d-step-2` | step 2, plan view: its plan, lots 2a–2f | `h3d-core` (`plan/`), `h3d-lh3d` (`debug_svg.rs`, joins), `h3d-app` | paused until the code conventions (D-006) settle on `master`; then rebases onto `master`, renumbers its plan-geometry entry (its D-006) to the next free number, and adopts D-006's lints, checks and tests |

## Pending lots

Step 2 runs on the `step-2` line (above); its plan and pending lots live there until it lands.
