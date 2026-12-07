# Plan: `home3d`, a 3D house modelling tool in Rust

> Executed step by step, one session per lot, reviewed between steps. **Rule for the executor**: never move to the
> next step until every acceptance criterion of the current one holds and is reported with the commands' output.

## Document map

This file is the entry point, deliberately short: one line per step and the pending lots (journal/D-001).

| Document | Content |
|---|---|
| `AGENTS.md` | rules for every agent |
| `journal/` | ADRs; `README.md`: format and **the index of decisions in force** |
| `docs/plan/roadmap.md` | steps to come in detail, open questions to the user |
| `docs/plan/avancement/etape-N.md` | one step: lots done, measurements, reserves |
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
| **1** — model and import | domain model, native bundle (D-003), LH3D import of the structure, measurements, underlays and the reference car | ⏳ |
| **2** — plan view | the imported house drawn per storey, pan, zoom, touch, underlays | — |
| **3** — 3D view | walls with openings, slabs, roofs, furniture meshes; orbit and walk cameras | — |
| **4** — editing | walls, rooms, openings, furniture; undo, save, open on desktop and tablet | — |
| **5** — asset library | Blender sources and export scripts, a first catalogue | — |
| **6** — drawings | plans to scale with dimensions, elevations, sections; PDF, SVG and DXF export | — |
| **7** — technical networks | electricity, water, telecom, drainage as graphs of runs and fixtures, in plan and 3D | — |
| **8** — located notes | notes anchored to points or elements, with photos | — |

Details and dependencies: `docs/plan/roadmap.md`.

## Pending lots

### Step 1 — the model and the Live Home 3D import

Plan: [etape-1-model-and-import.md](docs/plan/etape-1-model-and-import.md); done so far:
[etape-1](docs/plan/avancement/etape-1.md). Pending: 1b (the model in `h3d-core`), 1c (the bundle), 1d (reading the
`.lhzd`), 1e (structure), 1f (measurements, underlays, compass), 1g (the reference object), 1h (the converter and a
debug SVG per storey).
