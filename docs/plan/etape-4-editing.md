# Step 4 — editing

The plan of step 4, alive while the step is open (journal/D-001). Lots done move to
`docs/plan/avancement/etape-4.md`.

## Goal

The user corrects and edits their house in the app, on the desktop and on the iPad, and keeps the result: walls
drawn, moved and deleted with snapping, doors and windows placed and corrected, rooms, floors and slab openings
redrawn where the import gave them loosely, furniture moved and turned; every edit undone and redone; the project
saved and opened again, as a file on the desktop, in the browser's storage on the iPad with an export of the bundle;
the settings kept from one session to the next. The imported walls cleaned up so that each wall's footprint is a
plain shape (simple, overlapping none of its neighbours'). The reserves left by step 3 treated.

## What exists

* The model (D-005): levels of parametric elements, walls by their axis, thickness and heights, openings by their
  wall, position and outline, rooms, floor slabs and slab openings as polygons, objects by position, rotation and
  size; `Project::validate` for the invariants; the bundle (`h3d_core::bundle`, schema 3) read and written.
* Everything drawn is derived (D-007, D-008): the plan's drawing per level, the 3D solids per level (the user's
  project's solids built in 16 ms on the iPad, its textures in about 150 ms, lot 3i).
* The app opens a bundle, an LH3D project or the sample, from a file picked or dropped (`Platform::pick_file`);
  it selects in plan and in 3D, and changes a door's or window's leaves in place (2d), which nothing saves yet; it
  redraws what a counter of changes (`App::generation`) says is stale. The settings (`settings.rs`) last a session.
* No edit is recorded, nothing is saved, the `Platform` trait has no storage.

## Lots

| Lot | Content | Done when |
|---|---|---|
| **4a** | a new ADR, **editing the model**: what an edit is (a named change of the project, applied by the core, `h3d_core::edit`), how it is undone (inverse edits, or snapshots of the levels it changed, by what each costs on the user's project), a drag as one edit; what edits keep valid (an opening on its wall when the wall moves or shortens, a wall's openings removed with it, measurements' bound ends; rooms stay as drawn, the user's choice); an edit mode in the plan, its tools and handles; snapping in the core (candidates, reach in screen points converted once); the cleanup of imported walls run as an edit, on demand; how the derived plan and solids follow an edit | entry adopted, first file of the lot's change; reviewed against this row |
| **4b** | **edits and their history**: the edits the step needs, in the core, each applied to the project and undone exactly, a wall's end carrying what is joined to it; `validate` checking what the edits touch (floor slabs, objects' sizes, walls shorter than the joins' tolerance, points that are not numbers); a history with undo and redo, its memory measured; the app's leaf, count and sliding corrections made through it; Undo and Redo buttons (the iPad has no keys) and the usual shortcuts; the textures built once per project, not at each edit | core tests: `every_edit_undone_gives_the_project_back` and `every_edit_keeps_the_project_valid` (property tests over sequences of edits on the sample), `redo_gives_back_what_undo_took`, `an_edit_after_an_undo_drops_the_redo`, `removing_a_wall_takes_its_openings_and_undo_gives_them_back`, `a_moved_end_carries_the_walls_joined_to_it`, `a_drag_is_recorded_as_one_edit`; `h3d-app/tests/app.rs`: `undo_takes_back_a_flipped_hinge` (the plan drawn as before), `a_flipped_hinge_keeps_the_textures` |
| **4c** | **save and open**: D-002 revised (storage), after a spike on the iPad over the plain HTTP that serves it (no secure context: which of the Origin Private File System, IndexedDB and `localStorage` Safari gives, with what size and eviction); D-003 revised: the bundles the user saves read by every later version (the framing answer of 2026-12-07 no longer holds once the house lives in home3d). Natively, Save and Save as a `.h3d` through the system's dialog, unsaved changes marked and asked about before they are lost; on the web, projects saved by the app in the browser's storage after every edit (the user's choice), a list to open them, Export handing the bundle to the user (Files on the iPad), Import through the file picker as now; an LH3D project saved as a bundle; the settings kept between sessions, on the iPad too; the storage behind `Platform` | the spike's findings in D-002's revision, the revisions first files of the change; `h3d-app/tests/app.rs`, on a test platform keeping files in memory: `a_saved_project_opens_as_it_was` (corrected leaves and sliding windows included), `an_edit_is_saved_by_itself_where_files_are_the_browser_s`, `an_imported_project_saves_as_a_bundle`, `opening_another_file_asks_before_losing_changes`, `the_settings_are_kept_between_sessions`; a core test `every_schema_s_bundle_still_opens` (a synthetic bundle of each schema from this lot on, committed); on the iPad by hand: the user's windows corrected, Safari closed, the project reopened from the list as corrected, exported to Files and imported back; recorded |
| **4d** | **step 3's reserves on selection and roof windows**: a door or window selected in 3D on a storey other than the one shown given its leaf and sliding controls; a selection made in 3D kept when a plan layer is hidden; roof windows drawn in the plan (D-007 revised) and counted by `home3d info` with the panels | `h3d-app/tests/app.rs`: `a_door_selected_in_3d_on_another_storey_flips_its_hinges`, `hiding_a_layer_keeps_a_selection_made_in_3d`; a core test `a_roof_window_is_drawn_in_the_plan_and_selected_by_it`; `h3d-cli/tests/cli.rs`: `info` counts roof windows and panels (its snapshot) |
| **4e** | **select, move and snap in the plan**: an edit mode (the user's choice): outside it one finger pans and a tap selects, as now; in it one finger drags what it starts on, two fingers pan and zoom; handles on the selection (a wall's ends and body, an object, an opening along its wall, a polygon's corners); the Select tool's drag moving what it starts on (a handle, a wall, an opening, an object; a room's inside pans), as one edit, cancelled by Escape or a second finger, the plan redrawn while it moves and the 3D view after, a counter per level deriving again only the levels an edit changed; snapping in the core (ends, axes and faces of walls, corners, angles by 15°, lengths by the centimetre), its guides drawn; values typed in the selection panel (lengths in metres, angles in degrees, converted at the border); Delete | core tests (`h3d_core::snap`): `an_end_snaps_to_a_nearby_end`, `a_point_snaps_onto_a_wall_s_axis_or_face`, `a_direction_snaps_to_fifteen_degrees`, `the_nearest_candidate_wins`, `snapping_never_moves_a_point_beyond_its_reach` (property test); `h3d-app/tests/app.rs`: `dragging_a_wall_end_moves_it_and_its_join_follows`, `a_dragged_end_snaps_to_a_neighbour_s_end`, `a_drag_is_one_step_of_history`, `typing_a_wall_s_thickness_sets_it`, `deleting_a_wall_takes_its_openings`; an edit's redrawing timed on the user's project (progress file) |
| **4f** | **imported walls cleaned up**: one edit, on demand (the user's choice), reporting what it changed: ends a hair apart joined, duplicate walls merged with their openings kept, walls nearly in line put in line, jogs shorter than their thickness removed (the user's choice); each wall's own footprint a plain shape, simple and overlapping none of its neighbours' (the risk of step 3) | core tests: `ends_a_hair_apart_are_joined`, `a_duplicate_wall_is_merged_and_its_openings_kept`, `walls_nearly_in_line_are_put_in_line`, `cleaning_twice_changes_nothing` and `cleaning_keeps_every_opening_on_its_wall` (property tests); the user's project (`h3d-lh3d/tests/`): `cleaned_walls_have_plain_footprints` (counts before and after in `projects/expectations.toml`), one undo giving the import back; the user's project by eye against LH3D, recorded |
| **4g** | **draw walls**: a wall tool, each tap ending a wall and starting the next (a chain), ended by a tap on its last point, a tap on its first (closing it) or Escape; thickness and height from the tool; snapped to existing walls (an end, a face for a T) and to angles; the length shown while drawing, and typed | `h3d-app/tests/app.rs`: `a_chain_of_taps_draws_joined_walls` (footprints mitred at their shared ends), `a_wall_ending_on_another_s_face_joins_it_in_a_t`, `a_typed_length_sets_the_wall_being_drawn`, `a_closed_chain_joins_its_last_wall_to_its_first`; undo taking back the chain's last wall |
| **4h** | **doors and windows**: an opening placed on a wall by a tap (a door, a window, or empty, at default sizes), dragged along it within its ends and snapped to its neighbours, its width, height and sill typed; a door or window duplicated with its mesh and leaves (a new one has no mesh until step 5's catalogue: its symbol in plan, its hole in 3D); a wall moved carrying its openings | core tests: `a_door_placed_on_a_wall_cuts_it` (a segment through it meets no wall), `an_opening_dragged_stays_within_its_wall`, `a_wall_moved_carries_its_openings`; `h3d-app/tests/app.rs`: `a_tap_on_a_wall_places_a_window`, `a_duplicated_window_keeps_its_mesh_and_its_leaves`, `typing_a_sill_raises_the_window` |
| **4i** | **rooms, floors and slab openings**: a room made by a tap inside walls (the region their joined footprints enclose, openings no gaps; a tap in a room makes it again, its name and floor kept), or drawn corner by corner; its corners dragged, snapped to the walls' corners; a storey's floor slab (the Floor tool) and its slab openings drawn and edited the same way (the import's loose floors corrected by hand) | core tests: `a_tap_inside_walls_makes_the_room_their_faces_enclose`, `a_tap_in_a_room_makes_it_again_keeping_its_name`, `a_tap_outside_any_closed_region_makes_nothing`, `a_slab_opening_drawn_opens_the_slab` (volume), `a_storey_s_floor_follows_its_edited_outline`; `h3d-app/tests/app.rs`: `a_room_drawn_corner_by_corner_closes_on_its_first`, `a_room_s_corner_snaps_to_a_wall_corner`; the user's floors corrected by hand, recorded |
| **4j** | **furniture**: objects moved by a drag (their height kept), turned by a handle (snapped by 15°) or a typed angle, raised by a typed height, duplicated with their mesh, deleted; pushed against a wall, standing on its face | `h3d-app/tests/app.rs`: `an_object_dragged_keeps_its_height`, `an_object_turned_by_its_handle_snaps_to_fifteen_degrees`, `a_duplicated_object_keeps_its_mesh`, `an_object_pushed_against_a_wall_stands_on_its_face` |
| **4k** | **LH3D's per-element texture transforms** (`materialTransforms`, a reserve from 3l): a slot's own texture scale and turn read by the importer and kept in the model (D-005 revised), the core's texture coordinates following it | `h3d-lh3d` test on the fixture: `a_slot_s_own_texture_transform_is_read`; a core test `a_slot_s_transform_turns_its_texture`; the user's solar panels by eye against LH3D's reference view, recorded |
| **4l** | **on the iPad**: the user's project edited by touch (a wall moved, a window placed, a room redrawn, undone and redone), saved, the page closed and reopened; frame times view by view (each storey, the site, the walk) with their 95th percentile (a reserve from 3i); an edit's time to redraw the plan and the 3D view; the wasm's size | an `h3d-app` unit test `frame_times_give_their_95th_percentile`; `h3d-app/tests/app.rs`: `the_diagnostics_name_the_view_measured`; the readings on the iPad in the progress file, 30 fps held at worst while editing |

Each lot starts from the tests named in its row, run once failing, and is reviewed by a fresh context before it
closes (`docs/plan/review.md`). The web build is rebuilt and served after each lot that changes the app, for the
user to check on the iPad.

## Risks

* **Storage on the iPad over plain HTTP**: the page is not a secure context there, and the Origin Private File
  System and `navigator.storage.persist()` need one; IndexedDB does not. Safari may also clear a site's data after
  days without a visit. Mitigation: the spike at 4c settles what works; Export to Files kept at hand; HTTPS when the
  repository goes public (roadmap).
* **Bundles saved by the user**: from 4c on the user corrects their house in home3d; a later change of the schema
  must not lose that work. Mitigation: D-003 revised at 4c; fields added with defaults, as so far, or a migration
  from the schema before; a synthetic bundle of each schema read by a test (`every_schema_s_bundle_still_opens`).
* **Redrawing after each edit**: the plan and the solids are derived from scratch; the textures must not be rebuilt
  with them. Mitigation: the plan redrawn while dragging, the 3D view when the drag ends, the level edited only;
  timed at 4e and 4l.
* **Imported walls that are not plain**: an edit near them may join oddly; the cleanup (4f) comes before the drawing
  tools, and keeps the import within one undo.
* **One finger for two things on the iPad**: panning the plan and dragging an element. Settled by an edit mode
  (the user's choice).
* **Rooms are polygons, not derived from walls** (D-005): a moved wall leaves its rooms as they were, as the user
  chose; a room is made again by a tap (4i).

## The user's answers (2026-12-08)

| Question | Answer |
|---|---|
| Saving on the iPad: an explicit Save, or the app saving after every edit? | the app saves after every edit, in the browser's storage; Export to Files by hand |
| When a wall moves, do the rooms it bounds follow, as in LH3D? | no: rooms stay as drawn, made again by a tap |
| On the iPad, one finger dragging what it starts on and panning elsewhere, or an edit mode? | an edit mode of its own |
| The cleanup of imported walls: on demand, or at each import? | on demand, undone at will |
| At 4f: a jog shorter than its thickness between walls nearly in line, which makes footprints overlap: removed by the cleanup, or kept? | removed, its neighbours joined across it |
