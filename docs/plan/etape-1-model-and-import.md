# Step 1 — the model and the Live Home 3D import

The plan of step 1, alive while the step is open (journal/D-001). Lots done move to
`docs/plan/avancement/etape-1.md`.

## Goal

The user's house, read from their `.lhzd`, held in our own model and saved in our own bundle (D-003), with what
matters to the user (2026-12-07):

* **the structure**: storeys, walls, openings (doors, windows), floor slabs and rooms with their areas, slab openings,
  roofs;
* **the measurements**: dimension lines, free or bound to an element;
* **the underlays**: scanned or drawn plans placed under the plan view, per storey or for the whole site, with their
  position, size and opacity;
* **one reference object**: the car that sizes the garage, its placement and size; its mesh comes from LH3D's library
  and stays in the user's own bundle, never in the repository.

Out of scope for now: materials and textures, terrain, garden paths (`PathBasedBlock`), sprites, lights, render
settings. They are recorded by the importer as skipped, so a later step knows what it left behind.

## Constraints

* The user's project and anything derived from it (dimensions, areas, names, images) never enter the repository
  (`AGENTS.md`). Tests on it skip when `projects/` is absent; the values they check (expected areas, counts) come from
  an untracked file in `projects/`, not from the code.
* Committed fixtures are synthetic: a small `.lhzd`-like XML written by hand, describing an invented house.
* The core stays free of UI and of I/O tied to a platform (D-002): the model and the bundle format build for wasm32.

## Lots

| Lot | Content | Done when |
|---|---|---|
| **1a** | ADR **D-005, the domain model**: entities and their stable identifiers, units and frame (metres, `z` up), storeys and elevations, walls as axis + thickness + height with their joins, openings hosted by a wall, rooms from slab polygons, roofs, measurements bound to elements, underlays, objects referencing an asset; which crate holds what (`h3d-core`, an `h3d-lh3d` importer crate) | entry adopted with the user |
| **1b** | the model in `h3d-core`: types, invariants (a wall's opening fits in it, a room's polygon is simple), derived values (a room's area, a wall's length); tests on synthetic houses | tests green, wasm32 clean |
| **1c** | the bundle (D-003): `.h3d` = zip with `model.json` (versioned schema), `images/`, `meshes/`; write and read back, schema version checked; round-trip tests | a synthetic house round-trips byte-for-byte in its JSON |
| **1d** | `h3d-lh3d`, reading: the zip, `project.xml` into a raw object tree (classes, GUIDs, lists `_0…`, places, contours `F1M…`), images and meshes listed; `docs/lh3d-format.md` completed as it goes | the synthetic fixture parses; on the real file (skipped when absent), every object is either read or reported as skipped |
| **1e** | conversion of the structure: storeys and elevations, walls (thickness, height, joins), openings and their kind, slabs and rooms (areas), slab openings, roofs | on the real file: the counts and areas match the expectations file in `projects/` (the areas LH3D displays) |
| **1f** | measurements (free and bound) and underlays (image copied into the bundle, placement, size, opacity, storey); the compass (the plan's north) | the real file's dimension lines read their LH3D values; underlays land where LH3D draws them |
| **1g** | the reference object: placement and bounding box from `project.xml`; its Ogre-Next mesh (`MeshSerializer_v1.8`, gzip) converted to `.glb` into the bundle; a bounding box stands in if a mesh cannot be read | the car's box matches its LH3D size; its mesh converts, or the reason it does not is recorded |
| **1h** | the converter `lh3d2home3d <in.lhzd> <out.h3d>` (native), with a report of what was read and skipped; a debug SVG of each storey's plan (walls, rooms, measurements, underlay frame) to check by eye against LH3D | the user's house converts; the SVG matches LH3D's plan to the eye |

The plan view drawing the house in the app is step 2; the SVG of 1h is the check until then.

## Risks

* **Roofs**: LH3D builds them from roof sides and faces (`Roof`, `RoofSide`, `roofFaces`); their parameters are not
  understood yet. If 1e cannot rebuild them, they are imported as their contours and slopes only, refined at step 3.
* **Wall joins**: `wallConnect0/1` give neighbours and corner points; whether our derived joins reproduce LH3D's
  exactly is checked on the plan SVG.
* **The Ogre-Next mesh format** has no specification beyond Ogre's source; 1g may end with bounding boxes only.
* **Units and frames**: images carry `scale="0.01"` and rectangles in metres; storeys nest; each transform is checked
  against a value LH3D displays.

## Questions for the user

* At 1a: the model's vocabulary and what a room is (a slab polygon, or derived from the walls around it).
* At 1h: whether the debug SVG is enough to check the import, or the app should show the house before step 2.
