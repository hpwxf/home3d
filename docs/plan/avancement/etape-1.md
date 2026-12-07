# Step 1 — the model and the Live Home 3D import (2026-12-07)

Plan, removed at the step's close: `git show 621bec89:docs/plan/etape-1-model-and-import.md`.

## Summary

**1** — the model and the LH3D import (2026-12-07): ✅ the domain model (D-005) in `h3d-core` with the `.h3d` bundle
(D-003); the `h3d-lh3d` importer, on bytes: storeys, walls, openings, rooms, slab openings, roofs (with LH3D's faces
as an imported shape), measurements, underlays, north, and objects with their meshes converted from Ogre to glTF;
the converter (`home3d import`, see Corrected) with its report and a debug SVG per level. On the user's project the storeys, room areas
and dimension lines match what LH3D displays, and the plan lies on its scanned underlay. Carried to the roadmap: roof
windows, door and window meshes, materials, wall joins against LH3D's corners, the sign of north.

## Done

| Lot | Change | Content |
|---|---|---|
| 1a — domain model | its own change | D-005 adopted: levels (site, storeys) of parametric elements, joins and areas derived, rooms as polygons (the user's choice), imported roof faces kept until we generate roofs, UUIDs kept from LH3D, `h3d-core` and `h3d-lh3d`; glossary terms added |
| 1b — the model | its own change | `h3d-core`: `Length`, `Angle`, `Id` (UUIDs, LH3D's braces accepted), `Polygon` (area, bounds, simplicity), the model of D-005 (project, storeys, levels, walls, openings with their derived extent, rooms with their area, slab openings, roofs with imported faces, measurements with bindings, underlays, objects), `Project::validate`; `h3d_core::sample::house()`, an invented two-storey house; 16 tests, wasm32 clean |
| 1c — the bundle | its own change | `h3d_core::bundle`: `.h3d` = zip of `model.json` (pretty JSON under a `format`/`version` header, deflated) and `images/`, `meshes/` (stored); works on bytes (wasm32 clean); the same project gives the same bytes; refuses another zip, a newer schema, a file outside the two directories or a referenced file that is missing; `zip` 9 with pure-Rust deflate only |
| 1d — reading the `.lhzd` | its own change | new crate `h3d-lh3d` (on bytes, wasm32 clean): the archive, `project.xml` with `roxmltree`, the inventory of classes; `xml.rs`: objects in their containers, GUIDs, places (rotation about `z`), numbers (signs glued as LH3D writes them), contours `F1M…`; an invented fixture project; on the user's project, every class is converted or skipped on purpose; `docs/lh3d-format.md` completed; the wasm check covers the importer |
| 1e — structure | its own change | `h3d_lh3d::import`: storeys with elevation, height and the floor slab before each, walls (axis, thickness, sloped tops; curved tops noted), openings in their walls (position along the wall, sill from the placement, arched outlines kept; a wall found by geometry when LH3D lists the opening under another storey), rooms (floors; ceilings skipped), slab openings, roofs (sides by index, pitch from LH3D's cotangent, gables, imported faces through the side's base and orientation); a `Report` counts what is converted and skipped, with notes; `Polygon::new` drops repeats within 0.01 mm. On the user's project: storeys and the room areas LH3D labels match (`projects/expectations.toml`), the imported project validates |
| 1f — measurements, underlays, north | its own change | dimension lines (ends in the level's frame, bound to an element or free, offset), underlays (picture copied into the bundle's `images/`, rectangle around its place, rotation, opacity) for the site and each storey, north from `worldOrientationAngle`; an import saves as a bundle; `serde_json`'s `float_roundtrip`, found by the round-trip test: a project read back holds the very same numbers. On the user's project, the three dimension lines read the lengths LH3D labels |
| 1g — objects and their meshes | its own change | `ogre.rs`: Ogre's `MeshSerializer_v1.8` (gzip, nested chunks, per-submesh geometry, positions and normals); `glb.rs`: a minimal glTF binary writer (one primitive and a plain material per part, `z` up turned `y` up); furniture on the site and in storeys become objects: place, rotation, the mesh baked with LH3D's item transform and the object's scale into `meshes/<id>.glb`, the size from it, LH3D's bounding box standing in when a mesh cannot be read. On the user's project, every object's mesh converts (the car included) |
| 1h — converter and debug drawings | its own change | `lh3d2home3d <in.lhzd> <out.h3d> [--svg <dir>]` (since replaced by `home3d import`, see Corrected): the bundle, a report (converted, skipped and why, notes), and a debug SVG per level (the underlay embedded under walls, openings by kind, rooms with their areas, slab openings, roof outlines, measurements, objects); `h3d_lh3d::debug_svg`. On the user's project the ground floor's SVG lies on its scanned plan as LH3D draws it, and the car's converted mesh renders upright at its real size (checked in Blender) |

## Measured

* On the user's project (values kept out of the repository): the area of a room's floor polygon equals the one LH3D
  displays; roof pitches are stored as cotangents (a face tilted by 10° has 5.671 in its side's attributes).
* Roof faces: placed through their side's base point and orientation, then their matrix (row-major), every point of
  the user's roofs lands inside its roof's outline widened by the overhang; the other frames tried did not.
* Openings: LH3D's `place` `z` is the sill; one door of the user's project is listed by a wall of another storey.
* The user's project converts in 0.45 s (debug build) into a 3.4 MiB bundle: every storey, wall, room, measurement,
  underlay and object; left out on purpose: roof windows, wall panels, ceilings, garden paths, terrain, sprites.
* The car's mesh, converted, measures 1.90 × 4.87 × 1.48 m.

## Corrected

* The converter's command line matched its arguments by position: `--help` was taken for the output file and written
  as such (reported by the user). Replaced by `home3d`, a clap command line in its own native crate `h3d-cli`:
  `import` (output beside the input by default, never overwritten without `--force`, `--svg`) and `info`; its tests
  run the binary, `--help` included, and check that it writes nothing.
