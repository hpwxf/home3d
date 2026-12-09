# Step 5 — asset library

The plan of step 5, alive while the step is open (journal/D-001). Lots done move to
`docs/plan/avancement/etape-5.md`.

## Goal

home3d has objects of its own, modelled with Blender from sources kept in the repository (journal/D-004), and the
user places them: a first catalogue of doors, windows, sanitary fixtures, kitchen units, sockets, switches, lights,
basic furniture, trees and a car, browsed and placed in the app, on the desktop and on the iPad. Doors and windows
show in 3D the leaves the user sets: their hinges and the side they open to, their count, swinging or sliding. The
trees LH3D drew as upright pictures (`Sprite`, skipped by the importer) come in as trees of the catalogue, at their
size. The reserve of 4k on LH3D's texture transforms treated.

## What exists

* The pipeline (D-004, lot 0e): `assets/src/<name>/build.py` run by Blender headless through `cargo xtask assets`,
  the export tracked as `assets/<name>.glb`, `assets/MANIFEST` checked by a test without Blender. One asset so far,
  `door` (a frame, a leaf, two lever handles, materials named `frame`, `leaf`, `handle`), parametric in width and
  height at export time, used by nothing.
* The model (D-005): an object (`Object`) has a name, a mesh (`AssetRef`), a position, a turn about `z` and the size
  of its box; an opening's filling has a mesh baked into the opening's frame, the outline it was made for
  (`fitted`, R10), its leaves (count, sliding, hinges, the face it opens to). `AssetRef::Library(name)` names one of
  our assets, and is drawn by nothing: `solid::meshes` returns no piece for it, and its object's box stands in.
* In 3D (D-008), a door's or window's mesh is LH3D's, stretched onto its outline; flipping a leaf in the app turns
  its plan symbol, never its mesh (D-005, R3). A door or window placed by the user has no mesh: its symbol in plan,
  its hole in 3D. In plan, an object is its box from above and its name.
* Editing (D-009, D-010): objects moved, turned, raised, duplicated, deleted; no object added, none replaced. The
  edit mode's Add group draws walls, openings, rooms, slab openings and floors.
* The importer skips `Sprite`, `PathBasedBlock`, `PlanarTerrain` and `WallPanel` outside roofs. A tree sprite gives
  its place, a plan symbol (a circle, its `rect` the crown's width) and, in its slot's `materialTransforms`, the
  picture's width and height. The fixture `house.xml` has one sprite, with a place only.
* Bundles: schema 5, read from schema 3 on (D-003, R2).

## Lots

| Lot | Content | Done when |
|---|---|---|
| **5a** | a new ADR, **the asset library**: a library a directory tree of exports describing themselves (kind, label, placement: on the floor, on a wall's face at a height, under the ceiling, on the site; plan symbol; former names), an asset named by its file's stem and kept forever; how the app holds it (the user's answer: a few basic assets in the binary and the wasm, within a size budget; the others imported on demand from the disk, natively also a directory of assets; how an imported asset is kept, and carried by a project that uses it); which copy wins when a name is in several places; an object's mesh scaled onto its box (a tree sized from its sprite), standing by its bounds' bottom centre; doors and windows built by the core from kits exported by Blender, for any outline, one to three leaves, swinging or sliding, hinged at either end, opening to either face; LH3D's door and window meshes mirrored in their opening's frame when the user flips a leaf, replaced by ours when the count of leaves or sliding changes; a picture of each asset rendered by Blender; an object's plan symbol; materials named by role. D-004 and D-005 revised where they change | entry adopted, first file of its change; D-004 and D-005 revised; index current |
| **5b** | **the library drawn** (D-new-asset-library): `h3d_core::library`, a library read from `(path, bytes)` pairs, each export's `extras` its metadata (`gltf`'s `extras` feature), a name or alias twice left out, a stem breaking the rule left out, other files ignored; `assets/` and `assets/src/` moved into a tree of categories (`AGENTS.md`'s layout and rules following), `door` with its metadata; the bundle accepting a `library/` folder; `AssetRef::Library` resolved for objects from the bundle's `library/` then the embedded assets, in 3D (scaled onto its object's box), a door's or window's left to its kit (5d); the embedded subset in the app, within 1 MiB; `cargo xtask assets` rendering each asset's picture, the manifest covering it; the wasm's size measured | core tests: `a_library_is_read_from_a_tree_of_exports`, `a_name_twice_in_a_library_is_refused`, `a_library_object_is_drawn_at_its_box_s_size`, `a_name_carried_by_the_bundle_is_drawn`, `an_unknown_library_name_draws_the_box`; `xtask` test `every_asset_has_its_export_and_its_picture`; app test `the_embedded_assets_stay_within_their_budget`; the wasm's size recorded |
| **5c** | **hanging of LH3D's doors and windows**: first the count, in the import's report, of the openings whose hanging the import could not read (windows, and doors without a symbol); the hanging the mesh shows kept with it (schema 6), or said by the user in the selection's panel where the import could not read it; a flip of hinges mirrors the mesh along the opening's width about the outline's middle, after its stretch, a flip of side across the wall's axis, normals and windings following | core tests: `flipping_hinges_mirrors_a_door_s_mesh`, `flipping_the_side_mirrors_it_across_the_wall`, `a_mirrored_mesh_faces_outwards` (normals against windings); `h3d-lh3d`: `the_report_counts_hangings_not_read`; the user's project in `projects/expectations.toml` |
| **5d** | **our own doors and windows**: the parts in `assets/src/` (doors: frame, leaf, handle; windows: frame, sash, glass, handle; a sliding rail); the core building a door or window from them for its outline, leaves, sliding, hinges and side; the kit implied for any door or window with no asset, so that one placed by the user is built so (closing 4h's "no mesh until step 5"); the door's parts renamed by role (`handle_…`); an imported one switched to ours, its asset dropped, when its count of leaves or sliding changes, a save dropping the mesh no element names | core tests: `a_door_is_built_for_its_outline` (its bounds the outline's), `two_leaves_split_the_width`, `a_sliding_window_s_sashes_overlap_on_their_rails`, `flipping_hinges_moves_the_handle`; `h3d-app/tests/app.rs`: `a_placed_door_has_its_mesh`, `changing_the_leaves_of_an_imported_window_builds_ours` |
| **5e** | **trees**: a deciduous broadleaf, a large oak, a weeping willow, a conifer, a fruit tree, a shrub, a hedge (stretched along its length), each under a triangle budget; LH3D's tree sprites imported as broadleaf trees, crown width and height from the sprite; the plan's `round` symbol (a circle for a crown) | `xtask` test `every_asset_has_its_export_and_its_picture` (every tree there); `h3d-lh3d` test on the fixture (a sprite given its symbol and transform): `a_sprite_becomes_a_tree_of_its_size`; the user's two trees in `projects/expectations.toml` |
| **5f** | **adding from the catalogue**: Add > Object in the edit mode opening the catalogue (categories, pictures, a search; no kit), a tap in the plan placing the asset chosen as the catalogue says (on the floor; on the wall's face tapped, at its height, its front facing out; under the ceiling; on the site), as one edit; Replace with… on a selected object, keeping its place and turn (an imported car replaced by ours); an asset not embedded copied into the bundle when placed (outside the edit); File > Import assets… (`.glb` files or a `.zip` of a tree) for the session; the library the views draw with (in plan, a round symbol) the embedded assets, the imported ones and the project's copies | `h3d-app/tests/app.rs`: `the_catalogue_lists_its_categories_and_searches`, `a_tap_places_the_chosen_object_on_the_floor`, `a_socket_placed_on_a_wall_stands_on_its_face`, `replace_with_keeps_the_place_and_the_turn`, `a_project_using_an_imported_asset_opens_without_it`; core: `adding_an_object_is_undone`, `a_library_merged_keeps_its_own_first`, `a_zip_of_a_tree_is_a_library` |
| **5k** | **imported assets kept** (from 5f): the assets imported kept from one session to the next, in the browser's storage beside the projects, natively in the app's data folder; natively also a directory named in the settings, read in place at each start; D-002 revised for it; the bundle's schema at least 6 once it carries `library/` (an older reader refusing it as from a newer home3d) | `h3d-app/tests/app.rs`: `an_imported_asset_is_listed_in_the_next_session` (in a browser, natively); `a_directory_of_assets_is_read_at_start` |
| **5g** | **the catalogue, inside**: sanitary (WC, washbasin, shower tray, bathtub), kitchen (sink unit, hob, oven, fridge, base and wall cabinets), utility (washing machine, boiler, a fireplace), electrical (socket, switch), lights (ceiling and wall) | `every_asset_has_its_export_and_its_picture`; each asset placed on the sample (a core test drawing them all: `every_catalogue_asset_draws`); pictures by eye |
| **5h** | **the catalogue, furniture and car**: bed, table, chair, sofa, wardrobe, desk; a compact electric car, generic (no maker's marks), at about 4.2 × 1.8 × 1.5 m, its dimensions parameters of its script | as 5g; the car by eye |
| **5l** | **the garden's structures** (the user's request, 2026-12-09, with a photo of their garden): a carport (posts, beams, a single-pitch corrugated roof; its width, depth and height parameters of its script), a pond (water a little below the ground, its edge, clumps of reeds and grasses round it; an irregular outline), a slatted garden bench, a pile of logs, a swing gate and a sliding gate; Replace with… offering to keep the object's size, so that one of ours takes the exact place of LH3D's carport or pond | `every_asset_has_its_export_and_its_picture`; `every_catalogue_asset_draws`; app `replace_with_can_keep_the_size`; by eye at 5j, against LH3D's and the photo |
| **5i** | **LH3D's texture transforms on meshes** (4k's review): what a slot's `materialTransforms` means on a mesh's parts (a scale of 0.01), and the pivot of a slot's turn and shift; read on the user's project as far as data go, the rest compared by eye with LH3D at 5j | the reading recorded in `docs/lh3d-format.md`; what the data cannot settle a reserve in the roadmap |
| **5m** | **detailed assets for the native app** (the user's request, 2026-12-09: the low-poly ones suit the web, the native app deserves more): each asset's script given a level of detail, `low` as now (tracked, embedded or imported on the web) and `high`: refined shapes (rounded edges, smooth shading, more segments, finer crowns), the textures at 5n; `cargo xtask assets --detail` writes the detailed exports into a local folder ignored by git, never committed (the user's answer), which the native app reads as its detailed library; a detailed export standing in, natively, for the low one of its name, the bundle's copies and the embedded ones included, both of one size; D-new-asset-library revised (a level of detail), D-004 revised (the local export, the bake) | `xtask` tests on the detailed tree's layout (one export per asset, no picture needed, outside the tracked tree); core `a_detailed_asset_stands_in_for_its_low_one` (precedence, same box); app `a_detailed_library_is_read_from_the_settings`; the detailed exports by eye, natively, recorded |
| **5n** | **detailed assets' textures** (from 5m, the user's answer: shapes and textures): at the high level, the procedural materials their roles name (wood, fabric, bark, stone, water, foliage) baked by Cycles into pictures the export embeds; the core reading a library export's embedded pictures and the 3D view drawing them, as LH3D's textures are; each detailed export's picture rendered beside it, textured, and shown by the native catalogue (the user's question, 2026-12-09) | core `a_library_mesh_s_picture_is_read`, `a_detailed_asset_s_picture_stands_in_for_its_low_one`; app `the_texture_array_holds_a_detailed_asset_s_picture`; xtask `detailed_exports_lie_beside_the_tracked_tree_and_are_ignored`; by eye natively, left to the user (5j) |
| **5j** | **on the iPad**: the catalogue browsed and an object placed by touch, a door's leaves flipped and seen in 3D (an imported door against LH3D's, from 5c; our kits, from 5d), the trees (from 5e, the frame time with them); an asset imported, listed again after the page is reloaded, the browser's storage upgraded with projects kept (from 5k); the solar panels and the 11 textured mesh slots against LH3D's 3D view (from 5i); our carport and pond put in the place of LH3D's, keeping their size, against LH3D's and the photo (from 5l: the pond's box, reeds included, squashed onto a flat one); frame times with the catalogue placed; the wasm's size; natively, the detailed assets, textured, in the 3D view and the catalogue (from 5m, 5n) | recorded in the progress file |

Each lot starts from the tests named in its row, run once failing, and is reviewed by a fresh context before it
closes (`docs/plan/review.md`). The web build is rebuilt and served after each lot that changes the app, for the
user to check on the iPad.

## Risks

* **The wasm's size**: every export in the binary grows what the iPad downloads. Mitigation: a few basic assets
  embedded within a budget set at 5a, the others imported on demand from the disk (the user's answer); measured at
  5b and 5j; low-poly assets.
* **Frame time with vegetation**: trees and hedges are many triangles, and a garden may hold many. Mitigation: a
  triangle budget per tree, crowns as clusters of a few low-poly shapes; measured on the iPad at 5e.
* **Mirrored meshes**: a mirror turns triangles inside out. Mitigation: windings reversed with it, tested against
  the normals (5c).
* **Names in saved bundles**: a project names library assets; a renamed or removed asset must not break it.
  Mitigation: names kept forever once released, an unknown name drawn as its box (5b).
* **Assets modelled by script only**: organic shapes (trees, the car) are hard to describe in code. Mitigation:
  stylised, low-poly shapes; a `.blend` modelled by hand stays possible (D-004).
* **Likenesses of real products**: the repository is meant to be public. Mitigation: generic models, no maker's
  names or marks in assets.

## The user's answers (2026-12-09)

| Question | Answer |
|---|---|
| Trees, the user's request: LH3D's are pictures, skipped by the import and ugly anyway | trees of our own, modelled with Blender; LH3D's tree sprites imported as such (5e) |
| Which trees? | a deciduous broadleaf, a conifer, a fruit tree, shrubs and a hedge, a large oak, a weeping willow |
| A car, the user's request | a compact electric car of the size the user named, generic (5h) |
| A carport and a pond, the user's request with a photo of the garden, and what else the user's LH3D project places | 5l: a carport, a pond, a garden bench, a pile of logs, gates; 5g: a washing machine, a boiler, a fireplace; generic, no dimension of the user's garden in the repository |
| Which families beyond doors, windows, sockets, switches, sanitary, trees and the car? | kitchen, basic furniture, lights |
| More elaborate models for the native app (2026-12-09)? | yes: built locally from the same scripts, never committed; refined shapes and baked textures (5m) |
| The wasm's size, with the catalogue in it | some basic items embedded, the others imported on demand from the disk; natively, a directory of assets indexed, a file tree perhaps being enough |
