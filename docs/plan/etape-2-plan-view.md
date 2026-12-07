# Step 2 — the plan view in the app

The plan of step 2, alive while the step is open (journal/D-001). Lots done move to
`docs/plan/avancement/etape-2.md`.

## Goal

The user opens their house in the app, on the desktop and on the iPad, and reads each storey's plan as LH3D shows
it: walls joined at their corners with openings cut, doors and windows drawn with their symbols, rooms with their
names and areas, dimension lines, objects, the scanned underlay aligned beneath, north. Read-only: editing is step 4.

## What exists

* The model and its bundle (D-005, D-003), the importer on bytes (`h3d-lh3d`), the sample house
  (`h3d_core::sample`).
* The app's plan view draws a grid with egui's painter and pans and zooms by mouse and touch (`h3d-app`).
* The debug SVG (`h3d_lh3d::debug_svg`) draws walls as plain rectangles, without joins: the reference to beat.

## Lots

| Lot | Content | Done when |
|---|---|---|
| **2g** | **on the iPad**: the user's `.lhzd` opened in Safari (a reserve from 2e); the user's project drawn at 60 fps, underlay textures within the GPU's limit (downscaled at load since 2f), with mipmaps and decoded off the frame; the tap's tolerance for a finger (8 points at 2f); measurements recorded | on the iPad, the user's project: frame times (the app's stats) and underlay texture sizes recorded in the progress file; 60 fps held |
| **2h** | *optional*: the 3D view shows the house's mass until step 3: walls extruded from their joined footprints, floor slabs, per storey | an `h3d-core` test: a level's mass has a closed mesh per wall and a slab per storey; with a project open, the 3D view checked by eye, native and on the iPad, recorded in the progress file |

Each lot starts from the tests named in its row, run once failing, and is reviewed by a fresh context before it
closes (`docs/plan/review.md`). The web build is rebuilt and served after each lot that changes the app, for the
user to check on the iPad.

## Risks

* **Joins**: LH3D's corners come from its own rules (wall types, priorities); some nodes (walls of different
  thicknesses meeting at an angle, short walls) may differ. Mitigation: measure against LH3D's corners in 2b, list
  the outliers, decide case by case.
* **Door swings**: read from the side of LH3D's symbol; a mirrored hinge, if LH3D stores one, is not read yet: the
  user names the doors still wrong by their identifier, and flips them (D-005 R2).
* **Filling concave polygons in egui**: its painter fills convex shapes only; walls with holes need triangles, built
  in the core (2c) and sent as an egui mesh.
* **Large underlays on the iPad**: WebGL2 limits texture size (4096 px on some devices); the user's scans may exceed
  it: downscaled at load (2f), measured at 2g.
* **Opening files in Safari**: the file picker hands bytes to the page, no path; nothing is saved yet (saving is step
  4).

## Questions for the user

* At 2d: the drawing conventions for doors and windows. Answered (2026-12-07): French architectural symbols by
  default, LH3D's look as a display option.
* At 2f: how walls should look on screen. Drawn with a solid dark fill for now; hatching by material later, if wanted.
