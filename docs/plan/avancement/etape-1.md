# Step 1 — the model and the Live Home 3D import (2026-12-07 →)

Plan: [etape-1-model-and-import.md](../etape-1-model-and-import.md).

## Done

| Lot | Change | Content |
|---|---|---|
| 1a — domain model | its own change | D-005 adopted: levels (site, storeys) of parametric elements, joins and areas derived, rooms as polygons (the user's choice), imported roof faces kept until we generate roofs, UUIDs kept from LH3D, `h3d-core` and `h3d-lh3d`; glossary terms added |
| 1b — the model | its own change | `h3d-core`: `Length`, `Angle`, `Id` (UUIDs, LH3D's braces accepted), `Polygon` (area, bounds, simplicity), the model of D-005 (project, storeys, levels, walls, openings with their derived extent, rooms with their area, slab openings, roofs with imported faces, measurements with bindings, underlays, objects), `Project::validate`; `h3d_core::sample::house()`, an invented two-storey house; 16 tests, wasm32 clean |
| 1c — the bundle | its own change | `h3d_core::bundle`: `.h3d` = zip of `model.json` (pretty JSON under a `format`/`version` header, deflated) and `images/`, `meshes/` (stored); works on bytes (wasm32 clean); the same project gives the same bytes; refuses another zip, a newer schema, a file outside the two directories or a referenced file that is missing; `zip` 9 with pure-Rust deflate only |
| 1d — reading the `.lhzd` | its own change | new crate `h3d-lh3d` (on bytes, wasm32 clean): the archive, `project.xml` with `roxmltree`, the inventory of classes; `xml.rs`: objects in their containers, GUIDs, places (rotation about `z`), numbers (signs glued as LH3D writes them), contours `F1M…`; an invented fixture project; on the user's project, every class is converted or skipped on purpose; `docs/lh3d-format.md` completed; the wasm check covers the importer |

## Measured

* On the user's project (values kept out of the repository): the area of a room's floor polygon equals the one LH3D
  displays; roof pitches are stored as cotangents (a face tilted by 10° has 5.671 in its side's attributes).
