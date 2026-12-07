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
| **2a** | ADR **D-007, plan geometry and drawing**: what the core derives for a plan (wall joins and footprints, openings cut, a level's walls as one outline, room label anchors, dimension marks), as polygons and triangles independent of egui; the app draws them with egui's painter; crates for polygon booleans and triangulation (`i_overlay`, a triangulator), image decoding for underlays; how files reach the app (native dialog, browser file input, drag and drop) | entry adopted, first file of the lot's change; reviewed against this row |
| **2b** | **wall joins** in `h3d-core`: walls meeting at a point (L, Y, X: faces intersected around the node) and an end on another wall (T: trimmed at its face); each wall's footprint polygon; synthetic tests per case | synthetic cases tested in `h3d_core::plan::joins` (one test per case: `an_l_shares_its_mitre`, `a_t_stops_at_the_face`, `an_x_tiles_around_its_centre`, …); `h3d-lh3d/tests/joins.rs`: `the_fixture_corners_are_read_and_matched`, and `the_user_project_joins_like_lh3d` (skips without `projects/`): 95 % of LH3D's `wallConnect` corners (exposed by the importer for diagnosis) within 1 cm, the rest printed |
| **2c** | **plan geometry**: openings cut out of the footprints, a level's walls merged into one outline with holes, triangulated for drawing; room label anchors inside their polygon; dimension marks (extension lines, ticks, text position) | tests in `h3d_core::plan` on the sample house (`the_ground_floor_draws_its_walls_cut_by_their_openings`, `rooms_are_labelled_inside_with_their_area`, `a_dimension_has_its_value_above_its_line`, `every_level_of_the_sample_draws`; the unit tests of `label` and `shapes`) and on the fixture (`h3d-lh3d/tests/debug_svg.rs`, an `insta` snapshot of the SVG); the user's project redrawn as SVG by `home3d import --svg`, compared by eye with LH3D's plan, recorded in the progress file |
| **2d** | **doors and windows**: D-005 revised with an opening's hinge side and swing side, read from LH3D's door placement (to establish on the user's project); plan symbols: a door's leaf and arc, a window's frame lines, a sliding door's leaves | `h3d-lh3d` tests reading the hinge and swing sides on the fixture's doors (added to it, one per side); a `h3d_core::plan` test per symbol (leaf and arc, window frame, sliding leaves); the user's doors compared by eye with LH3D's plan, recorded in the progress file |
| **2e** | **opening a project in the app**: `.h3d` and `.lhzd` (imported on the fly, its report shown), from a file dialog on the desktop, the file picker on the iPad, and drag and drop; the sample house one click away; a storey selector, the site drawn faded under the storeys | `h3d-app/tests/app.rs` (`egui_kittest`): `the_sample_house_is_one_click_away` (with the storey selector), `a_live_home_3d_project_opens_with_its_report`, `a_file_that_is_no_project_says_why`, `an_unreadable_file_says_why`; the user's `.lhzd` opened on macOS and in Safari on the iPad, recorded in the progress file |
| **2f** | **drawing the plan**: walls (filled outline, openings cut), door and window symbols, rooms (fill, name, area), dimension lines, objects (outline and name), underlays as textures (opacity, toggle), north arrow; a panel of layers; tapping an element shows its properties | `h3d-app/tests/app.rs`: `the_user_project_opens_and_every_level_draws` (skips without `projects/`; its expected values in `projects/expectations.toml`), `hidden_layers_are_not_selected`, `a_tap_on_the_plan_selects_and_describes`; `h3d_core::plan::drawing::a_tap_finds_the_topmost_element`; each storey compared by eye with LH3D's plan, recorded in the progress file |
| **2g** | **on the iPad**: the user's project drawn at 60 fps, underlay textures within the GPU's limit (downscaled when needed); measurements recorded | on the iPad, the user's project: frame times (the app's stats) and underlay texture sizes recorded in the progress file; 60 fps held |
| **2h** | *optional*: the 3D view shows the house's mass until step 3: walls extruded from their joined footprints, floor slabs, per storey | an `h3d-core` test: a level's mass has a closed mesh per wall and a slab per storey; with a project open, the 3D view checked by eye, native and on the iPad, recorded in the progress file |

Each lot starts from the tests named in its row, run once failing, and is reviewed by a fresh context before it
closes (`docs/plan/review.md`). The web build is rebuilt and served after each lot that changes the app, for the
user to check on the iPad.

## Risks

* **Joins**: LH3D's corners come from its own rules (wall types, priorities); some nodes (walls of different
  thicknesses meeting at an angle, short walls) may differ. Mitigation: measure against LH3D's corners in 2b, list
  the outliers, decide case by case.
* **Door swings**: where LH3D keeps the hinge and swing sides is not known yet (the door's `place`, a negative scale,
  `openingOffset`); 2d starts by reading it on the user's doors.
* **Filling concave polygons in egui**: its painter fills convex shapes only; walls with holes need triangles, built
  in the core (2c) and sent as an egui mesh.
* **Large underlays on the iPad**: WebGL2 limits texture size (4096 px on some devices); the user's scans may exceed
  it: downscale at load (2g).
* **Opening files in Safari**: the file picker hands bytes to the page, no path; nothing is saved yet (saving is step
  4).

## Questions for the user

* At 2d: the drawing conventions for doors and windows (French architectural symbols, or LH3D's look).
* At 2f: how walls should look on screen (solid dark fill, hatching by material later).
