# Step 3 — the 3D view

The plan of step 3, alive while the step is open (journal/D-001). Lots done move to
`docs/plan/avancement/etape-3.md`.

## Goal

The user opens their house in the app, on the desktop and on the iPad, and walks around it and through it in 3D as
LH3D shows it: walls joined at their corners with their openings cut, floor slabs with their voids, roofs, doors,
windows and furniture with their meshes, coloured after LH3D's materials; seen from outside with an orbit camera,
from inside at eye height with a walk camera, storey by storey; an element tapped in 3D is the one selected in plan.
Read-only: editing is step 4.

## What exists

* The model (D-005): walls (axis, thickness, sloping top), openings with their outline in the wall's plane and their
  filling, rooms, slab openings, roofs with LH3D's faces kept as an imported shape, objects with a mesh in the bundle
  (`meshes/<id>.glb`, written by `h3d_lh3d::glb`: positions, normals, indices, a plain material per part).
* Plan geometry derived in the core (D-007): each wall's joined footprint (`h3d_core::plan::footprints`), polygon
  booleans (`i_overlay`) and triangles (`i_triangle`).
* The app's 3D view: an orbit camera (`h3d_app::camera::Orbit`) and our `wgpu` pipeline in an egui paint callback
  drawing a ground grid (`h3d_app::render`), within WebGL2's limits.
* Not imported yet: door and window meshes (their filling's `asset` stays empty), LH3D's materials (HLMS JSON).

## Lots

| Lot | Content | Done when |
|---|---|---|
| **3a** | ADR **D-008, 3D geometry and rendering**: what the core derives for 3D (a level's meshes: positions, normals, triangles, tagged by element and by surface for a material), independent of `wgpu`; how walls are built from their footprints and cut by openings; how meshes in the bundle and in our library are read (`gltf` or our own reader, after a spike: the wasm size it costs); the renderer's pipeline (lit triangles, depth, multisampling, within WebGL2); picking by a ray in the core; the walk camera; which storeys show | entry adopted, first file of the lot's change; the spike's figures in it; reviewed against this row |
| **3b** | **the house's mass** (lot 2h, carried): walls extruded from their joined footprints between the floor and their sloping top, floor slabs with their slab openings, per storey at its elevation; the 3D view draws them lit, the storeys up to the one chosen in the side panel | tests in the core's 3D module: `every_wall_is_a_closed_mesh` (each edge shared by two triangles, outward normals), `a_wall_holds_its_footprint_times_its_height` (volume; property test over walls and joins), `a_slab_per_storey_with_its_voids`, `storeys_stand_at_their_elevation`; `h3d-app/tests/app.rs`: `the_3d_view_draws_the_sample_house` (triangles handed to the renderer, counted); the user's project by eye, native and on the iPad, recorded in the progress file |
| **3c** | **openings cut**: each wall's faces less its openings, the reveals (jambs, sill, head) closing the hole; an opening that overruns its wall's end (the reserve from 2c) | `an_opening_takes_its_volume_out_of_its_wall` (closed mesh, volume less the opening's; property test over positions along the wall), `a_door_cuts_down_to_the_floor`, `an_opening_past_the_wall_end_is_clipped`; the user's project by eye against LH3D's 3D view, recorded |
| **3d** | **roofs and floors**: roofs from their imported faces (planar polygons, concave ones triangulated in their plane, both sides); rooms' floors as surfaces on their slab; ceilings under the slab above | `a_roof_face_is_triangulated_in_its_plane` (area kept, normal against the face's), `every_imported_face_is_drawn`, `a_room_has_its_floor`; the user's roofs by eye against LH3D, recorded |
| **3e** | **meshes**: objects' `.glb` read and placed (position, rotation, scale); door and window meshes converted by the importer like the objects', placed in their opening; from those meshes, the windows that slide (the reserve from 2d), where LH3D's symbols do not tell | `h3d-lh3d` tests on the fixture with synthetic Ogre meshes (`write_for_tests`): `a_door_gets_its_mesh`, `a_sliding_window_is_told_by_its_mesh`; a core test `an_object_stands_where_it_is_placed` (bounds of the placed mesh); `h3d-app/tests/app.rs`: `the_user_project_draws_every_mesh` (skips without `projects/`; counts in `projects/expectations.toml`); the user's windows by eye, recorded |
| **3f** | **materials**: LH3D's HLMS JSON read for each part's colour (diffuse, or a texture's mean colour), and the materials of walls' faces, floors and roofs; a plain palette by element kind where none is read | `h3d-lh3d` tests on synthetic HLMS JSON: `a_datablock_gives_its_diffuse_colour`, `a_textured_datablock_gives_its_mean_colour`, `a_wall_face_takes_its_material`; the bundle keeps colours across a round trip; the user's project by eye against LH3D, recorded |
| **3g** | **cameras and selection**: a walk camera at eye height (drag to look; on the desktop the arrow keys or WASD, on the iPad two fingers to move), switching with the orbit; a tap in 3D selects the element under it, the same selection as the plan's; the orbit fitted to the project when it opens | `h3d-app` unit tests of the walk camera (`walking_keeps_the_eye_height`, `looking_round_keeps_the_horizon`); a core test `a_ray_finds_the_nearest_element`; `h3d-app/tests/app.rs`: `a_tap_in_3d_selects_what_the_plan_selects`; on the iPad by hand, recorded |
| **3h** | **underlays with mipmaps** (the reserve from 2g): the plan's underlays drawn by our own renderer, through a paint callback, with mipmaps made at upload without compute (successive downsampling passes) | an `h3d-app` unit test of the mip chain's sizes (`a_picture_gets_its_whole_mip_chain`); the user's underlays by eye at small zoom, native and on the iPad (no shimmer), recorded |
| **3i** | **on the iPad**: the user's project in 3D at 60 fps (30 at worst) on every storey and outside; measurements recorded (frame times, triangles, GPU memory for meshes, wasm size) | frame times and counts in the progress file, from the app's diagnostics on the iPad; 30 fps held at worst |
| **3j** | *optional*: roof windows, LH3D's openings in roofs (`Roof/products`), read, cut through their roof face and filled with their mesh | `h3d-lh3d` test on the fixture: `a_roof_window_is_read`; a core test `a_roof_window_cuts_its_face`; the user's roof windows by eye, recorded |

Each lot starts from the tests named in its row, run once failing, and is reviewed by a fresh context before it
closes (`docs/plan/review.md`). The web build is rebuilt and served after each lot that changes the app, for the
user to check on the iPad.

## Risks

* **Joined footprints that are not plain shapes** (step 2: some walls' own footprints irregular where LH3D's long
  mitres apply, their union right): a wall extruded alone may show slivers. Mitigation: build walls from their own
  footprints (closed meshes, measurable) and list the irregular ones; the cleanup of imported walls stays at step 4.
* **Openings past their wall**: an opening placed on a joined corner overruns its own wall; clipped to the wall's
  footprint (3c), as a single wall cannot cut its neighbour.
* **Mesh size on the iPad**: furniture meshes may hold far more triangles than the house; measured at 3e and 3i,
  with a level of detail or a merge per material if 60 fps does not hold.
* **WebGL2**: no compute, no storage buffers, 16 uniform buffers at most, multisampling only on render targets;
  the pipeline keeps to it (3a), checked on the iPad in plain HTTP at each lot that changes the renderer.
* **The `gltf` crate's cost in wasm**: measured at 3a's spike; our own reader if it is large, our files being
  simple (the importer's and Blender's exports).
* **Materials**: HLMS JSON varies by datablock kind; read what the user's project holds, a plain colour elsewhere.

## Questions for the user

* At 3b: how the 3D view should show storeys: those up to the one chosen (LH3D's way, the upper ones hidden), or all
  with the upper ones faded.
* At 3g: the walk camera's controls on the iPad (two fingers to move, or an on-screen stick).
* At 3f: whether textures matter at this step, or plain colours suffice until renders through Blender.
