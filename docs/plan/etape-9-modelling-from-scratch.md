# Step 9 — modelling from scratch

The plan of step 9, alive while the step is open (journal/D-001). Lots done move to
`docs/plan/avancement/etape-9.md`. Opened 2026-12-09, beside step 5's end (on the branch `step-5`), worked before
steps 6 to 8, whose numbers stay as the journal cites them.

## Goal

The user's house modelled in home3d alone, with no LH3D import: a new project, its storeys made and set, its
underlays imported and placed, its walls drawn square and on their faces, its openings, rooms, floors, stairs and
roofs, its materials, its dimension lines and texts; and the work of many agents at once on it, each line on its own
branch, without two lines rewriting the same code.

## Why: a reproduction by hand

On 2026-12-09 the user's LH3D project was reproduced by hand in the web build of `master` (`ba9e676`), keeping only
its underlays and its 3D assets. The report and its comparison grid stay with the user's project, outside the
repository (`projects/reproductions/`), to compare with the same exercise at the end of this step (9v).

* **Blocking**: no new project, so the import was the only start and every structural element was deleted by hand;
  storeys neither added, removed, renamed nor set (elevation, height); underlays neither imported nor placed (centre,
  scale by two points and a distance, rotation, opacity, level); no roof drawn (`Roof` keeps LH3D's faces and has no
  generator, D-005), so no roof window and no solar panel either; no stairs; no material set on a wall's face, a
  slab, a room's floor, a roof or a wall's top; no measurement (dimension line), room name or free text made. Objects
  are added from step 5's catalogue (5f), on its branch.
* **Awkward**:
  * one element selected at a time: clearing a level is one tap and one Delete per element;
  * a storey shown empty reframes the plan on the origin, and Reset views fits the elements, never the underlays;
  * a wall is drawn by its axis only;
  * the snap takes a storey below's outer corner or its axis without showing which, leaving walls a few centimetres
    askew, and Align with the storey below does not square them;
  * the side panel's fields move with its header (one line or three) and with an opening's count of leaves, so a value
    typed lands in the wrong field;
  * an opening tapped next to another is refused rather than fitted; default sizes higher than a low wall are
    accepted silently; an opening is selected by its leaf only, and a slab opening over it takes the tap first;
  * Fill from the walls fails on a closed room without showing where it leaks; the Floor tool follows the storey
    below without saying so;
  * no copy of walls to another level; an undo ends the wall chain; once, a length typed then Enter drew nothing,
    without a message (not reproduced);
  * the Elements window cannot be resized nor a category deleted at once; the storey's floor slab is neither listed
    nor selectable; walls hide the underlay under them in the edit mode.
* **Assets beyond step 5's catalogue**: a carport with a curved glazed roof, a pergola with a tiled roof, a garden
  table, a roof window; a sectional garage door, a kind of leaf the kits lack.

## What exists

* The model (D-005) already holds most of what is missing in the UI: a storey's name, elevation and height; an
  underlay's image, centre, size, rotation and opacity; a roof's outline and sides (`RoofSide`: kind, overhang,
  thickness) beside LH3D's faces; a room's name; measurements; materials per element (walls' faces, slabs, rooms'
  floors). What it lacks: a roof's own material (only LH3D's faces carry one), stairs, free text.
* `snap.rs` steps a direction by `ANGLE_STEP` (15°), returns the `Target` it took (a point or a line of an element),
  and slides an opening along its wall's free stretches (`free_spans`, `within_free_span`); it does not tell an axis
  from a face from a corner, has no forced constraint, never shrinks an opening.
* The history (`edit.rs`, D-009) snapshots the levels an edit names (`LevelRef`: the site or a storey); an edit that
  adds or removes a storey has no such level. `Element` covers walls, openings, rooms, slab openings and objects.
* Step 5 (on the branch `step-5`) brings the catalogue and Add > Object (5f), File > Import assets… (5f, kept by
  5k), our doors and windows from kits for any outline (5d), the garden's structures (5l), schema 6; its asset sources
  are `assets/src/<category>/<name>/`.

## Lines, files and waves

A line is one agent in its own workspace and branch (`AGENTS.md`, "Parallel work"), one lot per line. The waves
follow the code every line would otherwise rewrite:

* `h3d-core/src/edit.rs` (the edits, `Element`, `EditError`, `apply`), `app/editing.rs` (the edit mode, its `Tool`),
  `crates/h3d-app/tests/app.rs`: split by 9e, so that each line owns a file;
* the enums every line extends (`Edit`, `Element`, the drawing's `Layer`, `scene.rs`'s surfaces, `Tool`) and the
  bundle's schema: their new variants and fields reserved once, by 9h;
* `plan/level.rs` and `solid/mod.rs` (where a level's drawing and solids are assembled), `app.rs` and `app/menus.rs`:
  a few lines each per line (a match arm, a call, a menu entry), merged by the line that lands second;
* `assets/MANIFEST`: written again by `cargo xtask assets` on the rebased tip;
* `plan/level.rs`, `solid/mod.rs`, `platform.rs`, `app.rs` are also rewritten by step 5: a line from `master` that
  touches them rebases over step 5 before landing.

| Wave | Lots | Starts |
|---|---|---|
| 0 | 9a, 9b, 9c, 9d: the core only, synthetic tests, none of step 5's files but 9a's call in `solid/mod.rs` | at once, from `master` |
| 1 | 9e → 9f → 9g → 9h, one after the other; G1 and G2 beside them | step 5 landed |
| 2 | 9i to 9o, up to seven at once | 9h landed |
| 3 | 9p to 9u | as wave 2 frees agents |
| 4 | 9v, 9w | the rest landed |

At most about four lines build at once on one machine (each workspace has its own `target/`, which costs CPU and
disk).

## Lots

| Lot | Content | Depends on | Done when |
|---|---|---|---|
| **9a** | **roof generator** (`solid/roof.rs`): a roof's faces derived from its outline and its sides, giving gable, hip, shed and flat roofs, with overhang and thickness; LH3D's faces kept until the roof is edited; the faces' colour the front end's until 9h gives a roof its material; D-008 and D-005 revised | — | core tests: `a_roof_of_two_sloped_sides_and_two_gables_meets_at_one_ridge`, `a_hip_roof_s_faces_meet_at_its_top`, `a_flat_roof_is_one_face_at_its_base`; proptest `a_roof_s_faces_cover_its_outline_and_overhang` |
| **9b** | **snap** (`snap.rs`): a `Target` telling a corner, an axis and a face apart; a forced constraint (orthogonal, or a given angle) the caller turns on; an opening that does not fit a free stretch shrunk to it, or the nearest free stretch taken, rather than refused | — | core tests: `a_target_names_a_face_an_axis_or_a_corner`, `a_forced_right_angle_beats_a_nearer_point`, `an_opening_too_wide_for_its_stretch_is_shrunk_to_it` |
| **9c** | **squaring** (`align.rs`): Align with the storey below squaring the walls nearly at right angles and keeping walls nearly in line parallel, the walls joined to them following | — | core tests: `walls_a_degree_off_square_come_out_square`, `a_squared_wall_s_neighbours_stay_joined`; the user's project aligned again in the app by eye, recorded |
| **9d** | **regions** (`plan/regions.rs`): beside `enclosed`, whose signature stays, a function naming where a region leaks; the failure seen in the reproduction (a sliding door or a T joint) reproduced on a synthetic fixture and corrected | — | core tests: `a_room_closed_by_a_sliding_door_is_enclosed`, `a_wall_in_t_closes_a_room`, `a_leaking_region_names_its_gap` |
| **G1** | **outdoor assets**: a carport with a curved glazed roof, a pergola with a tiled roof, a garden table, in `assets/src/<category>/<name>/` | step 5 | `cargo xtask assets` exports them; the catalogue's test lists them; by eye in the web build, recorded |
| **G2** | **building assets**: a roof window; a sectional garage door, a new kind of leaf in the core's kits (`solid/kit.rs`) and its parts in `assets/src/` | step 5 | core test `a_sectional_door_s_leaf_follows_its_opening`; the assets exported and listed; by eye, recorded |
| **9e** | **split for the lines**, no behaviour changed: `app/editing.rs` into a module per tool, `edit.rs` into `edit/` by family of edits, `tests/app.rs` by area | step 5 | every test passes unchanged, moved only; the diff moves code without changing it (the review checks it) |
| **9f** | **a stable side panel**: a header of fixed height, each tool's and element's fields in fixed places whatever the count of leaves; every option shown in a narrow panel (the reserves from 4u's and 4w's reviews below) | 9e | UI tests: `the_wall_tool_s_fields_stay_put_after_a_save`, `an_opening_s_fields_stay_put_from_one_leaf_to_two`, `the_sliding_option_shows_in_a_narrow_panel` |
| **9g** | **the selection a set**: shift or command tap, a rectangle in the plan, several in the Elements list; Delete and the bin on all of them as one edit; `Element` covering roofs, measurements and underlays | 9e | core test `several_elements_removed_as_one_edit_undone_at_once`; UI tests `a_shift_tap_adds_to_the_selection`, `a_rectangle_selects_what_it_holds` |
| **9h** | **the next schema** (after step 5's): `Stair` (straight, L or U: its flights, width, risers, its storey) and `Text` (a point, a string, a size, a turn) whole, a roof's material per side; the new variants of `Edit`, `Element`, `Layer`, the surfaces and `Tool` reserved; a synthetic bundle of the schema committed; D-005 and D-003 revised; the glossary's rows for stair and free text | 9g | core tests: `every_schema_s_bundle_still_opens`, `a_stair_and_a_text_survive_a_bundle`, `a_bundle_of_the_schema_before_opens_without_them` |
| **9i** | **project and storeys**: File > New (the site and one storey, after the question before changes are lost, `app/saving.rs`); a Storeys window: add, remove, rename, elevation and height, the storeys above moved up or down; the history snapshotting the whole project for these edits (D-009 revised); the plan's framing kept per level, and Reset views fitting the underlays too (`app.rs`, `plan/drawing.rs`'s bounds) | 9h | core tests: `a_storey_added_then_undone_leaves_the_project_as_it_was`, `raising_a_storey_moves_the_ones_above`; UI tests `file_new_asks_before_losing_changes`, `an_empty_storey_keeps_the_plan_where_it_was` |
| **9j** | **underlays**: an image imported through 5f's import (kept by 5k); placed by two points and the distance between them, turned, its opacity, its level | 9h, 9i | core test `two_points_and_a_distance_scale_an_underlay`; UI test `an_imported_image_becomes_the_level_s_underlay`; on the iPad, recorded |
| **9k** | **materials**: a picker of the project's materials, a picture imported as a new material's texture; set on a wall's face, a slab, a room's floor, a roof's side, a wall's top | 9h | core test `a_material_set_on_a_wall_face_is_undone_alone`; UI test `the_picker_sets_the_selected_face`; by eye in 3D, recorded |
| **9l** | **the roof tool**: a roof drawn from a storey's walls or rooms, each side set (kind, slope, overhang); roof windows placed on a slope | 9a, 9h, G2 | core test `a_roof_from_four_walls_has_their_outline_and_overhang`; UI test `the_roof_tool_draws_a_gable_roof_on_a_storey`; the user's roof by eye against LH3D, recorded |
| **9m** | **stairs**: straight, L and U; their slab opening made with them in the storey above; drawn in plan, built in 3D | 9h | core tests `a_straight_stair_s_risers_share_its_height`, `a_stair_opens_the_slab_above`; UI test `the_stair_tool_places_a_straight_stair` |
| **9n** | **wall drawing**: by its left face, its right face or its axis; the forced right angle (shift; a toggle for touch); the target snapped and the point's coordinates shown, `x` and `y` typed; an undo keeping the chain; the typed length that drew nothing found or ruled out | 9b, 9e, 9f | UI tests: `a_wall_drawn_by_its_face_lies_beside_the_taps`, `shift_squares_the_next_wall`, `an_undo_keeps_the_chain_going`, `typed_lengths_draw_three_walls_in_a_row` |
| **9o** | **openings**: placed to fit the free stretch (9b); default sizes within the wall's height; selected by a tap in their gap; moved to another wall | 9b, 9e, 9f | UI tests: `a_window_tapped_beside_a_door_fits_between`, `a_door_in_a_low_wall_fits_its_height`, `a_tap_in_the_gap_selects_the_opening`, `an_opening_dragged_onto_another_wall_moves_there` |
| **9p** | **across levels**: the selection copied to another level; a storey's walls drawn from the one below's; 9c's squaring in the UI | 9g, 9c | core test `walls_copied_up_keep_their_openings`; UI test `copy_to_the_storey_above` |
| **9q** | **annotations**: a measurement (dimension line) tool, free (bound ones stay step 6's); a room's name typed and drawn; free text | 9h | core test `a_free_measurement_survives_a_bundle`; UI tests `a_room_s_name_is_drawn_in_plan`, `a_text_is_placed_and_edited` |
| **9r** | **regions in the UI**: the gap shown in plan when a fill fails (9d); the Floor tool saying it follows the storey below | 9d, 9e | UI tests: `a_failed_fill_shows_its_gap`, `the_floor_tool_says_it_follows_the_storey_below` |
| **9s** | **rooms following their walls**: a wall moved or aligned taking the rooms it bounds with it, in the edits' consequences (the reserve from the alignment's review below) | 9e, 9c | core tests: `a_room_follows_the_wall_that_bounds_it`, `aligning_a_storey_keeps_its_rooms_on_their_walls` |
| **9t** | **solar panels on a roof**: `Panel`s laid out on a roof's slope as parametric panels (D-005, R8), from the roadmap's "later" | 9l | core test `panels_laid_on_a_slope_stay_within_it`; the user's panels by eye against LH3D, recorded |
| **9u** | **Elements and the view**: the Elements window resized, a category deleted at once; the storey's floor slab listed and selectable; walls drawn see-through in the edit mode, as a setting | 9g | UI tests: `the_floor_slab_is_listed`, `a_category_is_deleted_at_once`, `walls_see_through_in_the_edit_mode` |
| **9v** | **the reproduction again**: the user's project from a new project in the web build (underlays imported and placed, storeys made, roofs, materials, our assets), against LH3D, the report's grid filled in its new column | the rest | the report written beside the first one, outside the repository; what it still finds routed to the roadmap |
| **9w** | **on the iPad**: the step's tools by touch, frame times with roofs and stairs | 9v | the user's check, recorded in the progress file |

Each lot starts from the tests named in its row, run once failing, and is reviewed by a fresh context before it
closes (`docs/plan/review.md`). The test names are the lot's first guess; a lot may rename them, saying so in the
progress file.

## Landing

Step 5 first. Then 9d, 9b, 9c, 9a (9a rebased over step 5); 9e, 9f, 9g, 9h, with G1 and G2 when ready; 9i, 9n, 9o,
9j, 9k, 9m, 9l; 9p, 9q, 9r, 9s, 9t, 9u; 9v, 9w. Each line rebases onto `master` and replays `cargo xtask ci` before
landing; ADR identifiers stay provisional until `cargo xtask adr land`.

## Reserves treated here

From step 4's row of the roadmap, moved here:

* from the review of the alignment with the storey below: rooms and floor slabs stay as drawn when a wall lines up
  (9s);
* from 4u's and 4w's reviews: the edit mode's tools past a plan shorter than about 180 points or narrower than about
  140, the plan alone or a side panel that folds meanwhile (9f).

## Risks

* **Lines that collide anyway**: a variant forgotten by 9h, or a file a line had not planned to touch.
  Mitigation: before starting, a line reads what the open lines rewrite (`git diff --stat master...<branch>`).
  The second line to land pays the merge.
* **Step 5's end slipping**: waves 1 to 3 wait for it. Mitigation: wave 0 does not.
* **Roofs on the user's house**: LH3D's roofs are not always the simple shapes 9a gives.
  Mitigation: LH3D's faces are kept until a roof is edited; 9l is checked by eye on the user's roof.
* **The schema reserved too early**: 9h may not foresee a field a later lot needs. Such a lot changes the schema
  again, with a bundle of the schema before kept readable (D-003, R2), and says so in the progress file.
