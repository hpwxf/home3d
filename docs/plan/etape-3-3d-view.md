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
| **3k** | **textures** (the user's choice, 2026-12-07): each material's texture, with its tile size, on walls, floors, roofs and meshes (their UVs kept from LH3D's meshes); textures in the bundle; mipmaps made as 3h makes them, within WebGL2 | core tests of UVs on a wall's face by a material's tile size (`surfaces_have_their_texture_coordinates_in_metres`, `a_textured_material_s_parts_sample_its_layer`); `h3d-lh3d`: `a_mesh_keeps_its_uvs`; the user's project by eye against LH3D's reference view, on the iPad, recorded |
| **3g** | **cameras and selection**: a walk camera at eye height (drag to look; on the desktop the arrow keys or WASD, on the iPad two fingers to move), switching with the orbit, the slab of the storey above drawn as its ceiling; a list of a level's elements (kind, name, short identifier) with a search by identifier or name, a click selecting the element in plan and 3D (the user's request, for finding an element and, later, giving elements properties); a tap in 3D selects the element under it, the same selection as the plan's; a settings panel (the user's request, 2026-12-08): the door and window convention, and the keyboard's layout, AZERTY walking with Z Q S D | `h3d-app` unit tests of the walk camera (`walking_keeps_the_eye_height`, `looking_round_keeps_the_horizon`); a core test `a_ray_finds_the_nearest_element`; `h3d-app/tests/app.rs`: `a_tap_in_3d_selects_what_the_plan_selects`, `the_element_list_finds_an_identifier_and_selects_it`; on the iPad by hand, recorded |
| **3h** | **underlays with mipmaps** (the reserve from 2g): the plan's underlays with mipmaps made at upload without compute (successive halving on the CPU), in a texture of our own that egui paints (D-007, R7; first planned as a paint callback of their own) | an `h3d-app` unit test of the mip chain's sizes (`a_picture_gets_its_whole_mip_chain`); the user's underlays by eye at small zoom, native and on the iPad (no shimmer), recorded |
| **3l** | **wall panels** (the user's remark, 2026-12-08: the solar panels are missing): LH3D's `WallPanel`s, flat panels of an outline and a thickness placed with a whole rotation (solar panels on a roof's slope), read by the importer, kept in the model, drawn in 3D in their materials (textured) and in plan by their outline | `h3d-lh3d` test on the fixture: `a_wall_panel_is_read` (its outline in space, its thickness, its materials); a core test `a_panel_is_a_closed_slab_of_its_outline`; the user's solar panels by eye against LH3D's reference view, recorded |
| **3i** | **on the iPad**: the user's project in 3D at 60 fps (30 at worst) on every storey and outside; measurements recorded, and the underlays' mipmaps by eye natively, left from 3h (frame times, triangles, GPU memory for meshes, the scene's memory on the CPU, which keeps the solids for picking beside what it packs (3g) and its texture layers after their upload (3k), the time the textures take to prepare when a project opens (3k), wasm size) | frame times and counts in the progress file, from the app's diagnostics on the iPad; 30 fps held at worst |
| **3j** | **roof windows** (required: the user's roofs hold seven, windows, solar panels and glazed bays; brought before 3g after the user asked when it would come): LH3D's openings in roofs (`Roof/products`), read, cut through their roof face and filled with their mesh | `h3d-lh3d` test on the fixture: `a_roof_window_is_read`; a core test `a_roof_window_cuts_its_face`; the user's roof windows by eye, recorded |

Each lot starts from the tests named in its row, run once failing, and is reviewed by a fresh context before it
closes (`docs/plan/review.md`). The web build is rebuilt and served after each lot that changes the app, for the
user to check on the iPad.

## Risks

* **Joined footprints that are not plain shapes** (step 2: some walls' own footprints irregular where LH3D's long
  mitres apply, their union right): a wall extruded alone may show slivers. Mitigation: build walls from their own
  footprints (closed meshes, measurable) and list the irregular ones; the cleanup of imported walls stays at step 4.
* **Openings past their wall**: an opening placed on a joined corner overruns its own wall; every wall its cut
  crosses is cut, as the plan's merged outline is (3c, D-008 R4).
* **Mesh size on the iPad**: furniture meshes may hold far more triangles than the house; measured at 3e and 3i,
  with a level of detail or a merge per material if 60 fps does not hold.
* **WebGL2**: no compute, no storage buffers, 16 uniform buffers at most, multisampling only on render targets;
  the pipeline keeps to it (3a), checked on the iPad in plain HTTP at each lot that changes the renderer.
* **The `gltf` crate's cost in wasm**: measured at 3a's spike; our own reader if it is large, our files being
  simple (the importer's and Blender's exports).
* **Materials**: HLMS JSON varies by datablock kind; read what the user's project holds, a plain colour elsewhere.
* **The reference**: LH3D's 3D view of the user's project (a capture the user keeps in `projects/`, not committed)
  shows tiled roofs with roof windows, glazed roofs, walls with a coloured top, furniture and trees, the terrain and
  paved paths; the terrain and paths are left to the roadmap.

## Questions for the user

* At 3d: on the user's project, the lowest storey's two slab openings (about 41 m²) lie under three of its four
  rooms, two of them wholly, which then have no floor; the next storey's opening lies over the lowest storey's rooms,
    as a stair void would. Is that how LH3D shows them, or does an opening of a storey cut another slab? Answered
  (2026-12-07): the import's floors may be wrong on any storey; they are corrected by hand once projects can be
  edited and saved (step 4).

* At 3b: how the 3D view should show storeys. Answered (2026-12-07): the one chosen and those below, the upper ones
  hidden (D-008, R1).
* At 3g: the walk camera's controls on the iPad. Answered (2026-12-07): two fingers to move (D-008, R1).
* At 3f: whether textures matter at this step, or plain colours suffice until renders through Blender. Answered
  (2026-12-07): colours, glass and textures; textures in a lot of their own, 3k, after 3h's mipmaps.
