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
| **4** — editing (2026-12-10) | ✅ edits as values applied by the core and undone by snapshots (D-009); save, open and keeping in the browser; walls, openings, rooms, floors, slab openings and furniture drawn, moved, cut and merged; imported walls cleaned up; snapping; the element list, a menu bar, the edit mode's panel and a status bar (D-010) | [etape-4](docs/plan/avancement/etape-4.md) |
| **5** — asset library (2026-12-09) | ✅ a library of self-describing `.glb` exports built by Blender from tracked sources (D-011), embedded or imported and kept; a catalogue placing them; trees for LH3D's pictures; doors and windows from kits, LH3D's mirrored to their hanging; detailed, textured assets natively | [etape-5](docs/plan/avancement/etape-5.md) |
| **6** — drawings (2026-12-11) | ✅ sheets to scale made at export (D-014): a level's plan with its façades' chained dimensions, sections cut from the solids, elevations; ISO 128's pens, a frame and a title block; SVG everywhere and PDF natively (`h3d-print`); `home3d drawing`; File > Export drawing… previewed as printed; measurements following their walls | [etape-6](docs/plan/avancement/etape-6.md) |
| **7** — technical networks | electricity, water, telecom, drainage as graphs of runs and fixtures, in plan and 3D | — |
| **8** — located notes | notes anchored to points or elements, with photos | — |
| **9** — modelling from scratch (2026-12-10) | ✅ a project modelled in home3d alone: a new project and its storeys, underlays placed by two points, walls by a face or the axis and squared, openings fitted, rooms and slabs from the walls, stairs, split levels, roofs generated and edited, roof windows, solar panels as objects, materials, annotations, copies across levels, the selection a set, layers; reproduced again from scratch (9v) and checked on the iPad (9w) | [etape-9](docs/plan/avancement/etape-9.md) |
| **10** — the reproduction's blockers (2026-12-11) | ✅ a roof drawn on any level, gables closed by walls with an apex that take doors and windows, the ridge turned on the roof made, a roof over regions chosen; Live Home 3D's roofs studied for step 11 | [etape-10](docs/plan/avancement/etape-10.md) |
| **11** — roofs | every LH3D roof imported and editable, made our own way, in waves: any outline, walls rising to their roof, the outline and sides shaped by hand; then segments and templates: on the line `step-11` | [plan](docs/plan/etape-11-roofs.md) |
| **12** — localisation (2026-12-11) | ✅ the app in the user's language (D-017): Fluent packs in a UI-free crate `h3d-l10n`, English and French built in, the browser's language by default or one chosen in the settings; every text of the app, the core's errors and problems, the drawings' words; numbers with the language's decimal separator, typed with a point or a comma; storeys without a name called by their rank (R+1); literal texts and number fields checked by `cargo xtask arch` | [etape-12](docs/plan/avancement/etape-12.md) |

Details and dependencies: `docs/plan/roadmap.md`.

## Pending lots

Step 11, on the line `step-11` ([its plan](docs/plan/etape-11-roofs.md)): wave 1 done (11a–11f, any outline, walls
rising to their roof, LH3D's roofs generated, the outline and sides shaped by hand, the user's check;
[progress](docs/plan/avancement/etape-11.md)). Wave 2: 11g–11i and 11k done (a side's stack of segments, templates, roofs
meeting roofs joined, a roof plan); 11j the user's check. Wave 3 (soffits, fascias, dormers, vertical steps between
sides, outlines with holes) after it.
