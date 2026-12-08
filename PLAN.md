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
| **2** — plan view (2026-12-07) | ✅ plan geometry derived in the core (D-007): wall joins as LH3D makes them, door and window symbols, labels, dimensions, underlays; the app opens a `.h3d` or `.lhzd`, draws and selects, 60 fps on the iPad | [etape-2](docs/plan/avancement/etape-2.md) |
| **3** — 3D view (2026-12-08) | ✅ meshes derived in the core (D-008): walls cut by their openings, slabs, roofs with their windows, panels, LH3D's meshes; materials, glass and textures; orbit and walk cameras, selection in 3D, 60 fps on the iPad | [etape-3](docs/plan/avancement/etape-3.md) |
| **4** — editing | walls, rooms, openings, furniture; undo, save, open on desktop and tablet | — |
| **5** — asset library | Blender sources and export scripts, a first catalogue | — |
| **6** — drawings | plans to scale with dimensions, elevations, sections; PDF, SVG and DXF export | — |
| **7** — technical networks | electricity, water, telecom, drainage as graphs of runs and fixtures, in plan and 3D | — |
| **8** — located notes | notes anchored to points or elements, with photos | — |

Details and dependencies: `docs/plan/roadmap.md`.

## In flight

Parallel lines (`AGENTS.md`, "Parallel work"): one row per open line, removed when it lands or is abandoned.

| Branch | Work | Areas it rewrites | State |
|---|---|---|---|
| `step-3` | step 3, the 3D view: lots 3a–3l, closed | `h3d-core` (a 3D module beside `plan/`), `h3d-lh3d` (door, window and roof window meshes, materials, panels), `h3d-app` (`render.rs`, `scene.rs`, `camera.rs`, `settings.rs`, the 3D view, underlays) | done, landing through a pull request; the row goes once it is merged |

## Pending lots

Step 4 is not opened yet: its plan (`docs/plan/etape-4-*.md`) comes first, from `docs/plan/roadmap.md`.
