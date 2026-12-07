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
| **0** — foundation | repository and rules, workspace, CI, stack spike, empty app on desktop and tablet | ⏳ [etape-0](docs/plan/avancement/etape-0.md) |
| **1** — model and import | domain model, native format (D-003), LH3D import of the structure | — |
| **2** — plan view | the imported house drawn per storey, pan, zoom, touch, underlays | — |
| **3** — 3D view | walls with openings, slabs, roofs, furniture meshes; orbit and walk cameras | — |
| **4** — editing | walls, rooms, openings, furniture; undo, save, open on desktop and tablet | — |
| **5** — asset library | Blender sources and export scripts, a first catalogue | — |
| **6** — drawings | plans to scale with dimensions, elevations, sections; SVG and PDF export | — |
| **7** — technical networks | electricity, water, telecom, drainage as graphs of runs and fixtures, in plan and 3D | — |
| **8** — located notes | notes anchored to points or elements, with photos | — |

Details and dependencies: `docs/plan/roadmap.md`.

## Pending lots

### Step 0 — foundation

* **0b** — Cargo workspace (edition 2024, pinned toolchain, workspace lints), `xtask`, GitHub Actions replaying the
  definition of done.
* **0c** — stack spike (D-002): the same minimal scene in Bevy and in `egui` + `wgpu`, native and wasm; measure wasm
  size, start-up, frame time, touch on the tablet; adopt D-002.
* **0d** — the empty app: the chosen front end served locally (`cargo xtask serve`), opened on desktop and tablet;
  the web build added to the definition of done.
* **0e** — Blender pipeline: `cargo xtask assets` drives Blender headless on a sample `.blend` + Python script and
  exports `.glb`.

Acceptance: definition of done green locally and in CI; the empty app runs in a desktop browser, natively, and on the
tablet; D-002 adopted.
