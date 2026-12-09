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
| **4** — editing | walls, rooms, openings, furniture; undo, save, open on desktop and tablet | in progress, [etape-4](docs/plan/avancement/etape-4.md) |
| **5** — asset library | Blender sources and export scripts, a first catalogue | in progress, on the branch `step-5` |
| **6** — drawings | plans to scale with dimensions, elevations, sections; PDF, SVG and DXF export | — |
| **7** — technical networks | electricity, water, telecom, drainage as graphs of runs and fixtures, in plan and 3D | — |
| **8** — located notes | notes anchored to points or elements, with photos | — |
| **9** — modelling from scratch | a project modelled in home3d alone: new project, storeys, underlays, roofs, stairs, materials, annotations; drawing and selection made precise; lines for parallel agents | in progress, [plan](docs/plan/etape-9-modelling-from-scratch.md) |

Details and dependencies: `docs/plan/roadmap.md`.

## Pending lots

### Step 4 — editing

Plan: [etape-4-editing.md](docs/plan/etape-4-editing.md). Every lot done, the iPad's figures and the checks of 4k by eye left to the user (roadmap); the step awaits the user's review.

### Step 9 — modelling from scratch

Plan: [etape-9-modelling-from-scratch.md](docs/plan/etape-9-modelling-from-scratch.md). Opened 2026-12-09, worked
before steps 6 to 8. Pending: every lot; 9a to 9d may start at once from `master`, the rest once step 5 has landed.

### Step 5 — asset library

Plan: [etape-5-asset-library.md](docs/plan/etape-5-asset-library.md), on the branch `step-5`. Done: 5a (the asset
library's ADR, D-new-asset-library), 5b (the library drawn), 5c (LH3D's meshes mirrored for their hanging), 5d (our
doors and windows), 5e (trees), 5f (the catalogue), 5k (imported assets kept), 5g (the catalogue, inside), 5h
(furniture, the car), 5l (the garden's structures), 5i (LH3D's texture transforms on meshes, read in part), 5m
(detailed assets for the native app), 5n (their textures). Pending: 5j.
