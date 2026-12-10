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
* **Asked by the user since the step opened** (2026-12-09): a storey whose floor lies at several heights (a split
  level: rooms each one riser above or below a central landing), which neither the model
  nor the plan held, what stands in a room following its floor; underlays of several levels brought to one scale and
  one place, the storey below seen through while placing one.
* **Assets beyond step 5's catalogue**: a carport with a curved glazed roof, a pergola with a tiled roof, a garden
  table, a roof window; a sectional garage door, a kind of leaf the kits lack.

## What exists

* The model (D-005) already holds most of what is missing in the UI: a storey's name, elevation and height; an
  underlay's image, centre, size, rotation and opacity; a roof's outline and sides (`RoofSide`: kind, overhang,
  thickness) beside LH3D's faces; a room's name; measurements; materials per element (walls' faces, slabs, rooms'
  floors). What it lacks: a roof's own material (only LH3D's faces carry one), stairs, free text, a room's floor
  above or below its storey's (`Room` has a name, an outline and a material; `Storey` one elevation and at most one
  floor slab).
* The edit mode already paints the storey below's walls (`paint_storey_below` in `app.rs`, D-009 R13, a View >
  Layers toggle, the eyes of the Storeys window since 9y); not its underlays, and not outside the edit mode.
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
* the bundle's schema and the core's public enums many lines extend (`Element`, the drawing's `Layer` (`Family` since 9za), `Surface` in
  `solid/mod.rs`): their new fields and variants reserved once, by 9h; `Edit`'s variants (each with its arm in
  `apply`) and the edit mode's `Tool` stay with the lot that gives them a behaviour, merged by the second to land;
* `solid/slab.rs`: rewritten by 9m (the stair's opening in the slab above), 9u (the floor slab selectable) and 9x
  (the slab under a raised or lowered room), landing in that order, the later paying the merge; the storey below's
  painting in `app.rs`: by 9j (its underlays) and 9u (walls see-through), likewise;
* `plan/level.rs` and `solid/mod.rs` (where a level's drawing and solids are assembled), `app.rs` and `app/menus.rs`:
  a few lines each per line (a match arm, a call, a menu entry), merged by the line that lands second;
* `assets/MANIFEST`: written again by `cargo xtask assets` on the rebased tip;
* `plan/level.rs`, `solid/mod.rs`, `platform.rs`, `app.rs` are also rewritten by step 5: a line from `master` that
  touches them rebases over step 5 before landing.

| Wave | Lots | Starts |
|---|---|---|
| 0 | 9a, 9b, 9c, 9d: the core only, signatures kept, none of step 5's code (9a's D-005 revision merged with step 5's at the rebase) | at once, from `master` |
| 1 | 9e → 9f → 9g → 9h, one after the other; G1 beside them, G2 after 9h | step 5 and 9a to 9d landed |
| 2 | 9i to 9o: six at once at most (9j waits for 9i, 9l for G2); 9x if an agent is free | 9h landed |
| 3 | 9p to 9u, 9x; 9y, 9z then 9za, on one line | as wave 2 frees agents; 9y after 9u landed |
| 4 | 9v, 9w | the rest landed |

At most about four lines build at once on one machine (each workspace has its own `target/`, which costs CPU and
disk); more lines at once run on other machines (`AGENTS.md`, "Parallel work").

## Lots

| Lot | Content | Depends on | Done when |
|---|---|---|---|
| **9a** | **roof generator** (`solid/roof.rs`): a roof's faces derived from its outline and its sides, giving gable, hip, shed and flat roofs (flat: every side `Slope` with a pitch of 0, no new kind), with overhang and thickness, for convex or rectilinear outlines (others keep LH3D's faces); LH3D's faces kept until the roof is edited; the faces coloured by the front end until 9h's field and 9k set a side's material; D-008 and D-005 revised; the glossary's hip, shed and ridge | — | core tests: `a_roof_of_two_sloped_sides_and_two_gables_meets_at_one_ridge`, `a_hip_roof_s_faces_meet_at_its_top`, `a_flat_roof_is_one_face_at_its_base`, `an_imported_roof_keeps_its_faces`; proptest `a_rectilinear_roof_s_faces_cover_its_outline_and_overhang` |
| **9b** | **snap** (`snap.rs`), its signatures kept: a `Target` telling a corner, an axis and a face apart by a field (the app's matches use `..`); a forced constraint (orthogonal, or a given angle) and an opening shrunk to a free stretch or moved to the nearest one, as new functions beside `snap` and `within_free_span`; D-009 revised (the order of the snap) | — | core tests: `a_target_names_a_face_an_axis_or_a_corner`, `a_forced_right_angle_beats_a_nearer_point`, `an_opening_too_wide_for_its_stretch_is_shrunk_to_it` |
| **9c** | **squaring** (`align.rs`): `with_below`, behind the existing Align with the storey below, also squaring the walls nearly at right angles and keeping walls nearly in line parallel, the walls joined to them following; D-009 revised (R13's tolerances) | — | core tests: `walls_a_degree_off_square_come_out_square`, `a_squared_wall_s_neighbours_stay_joined`; the user's project aligned again in the app by eye, recorded |
| **9d** | **regions** (`plan/regions.rs`): beside `enclosed`, whose signature stays, a function naming where a region leaks; the failure seen in the reproduction reproduced first on the user's project, its cause then found and kept as a synthetic fixture, and corrected | — | core tests: `the_user_s_extension_redrawn_is_enclosed` (skips without `projects/`, its walls in `projects/expectations.toml`), `a_leaking_region_names_its_gap`; the synthetic fixture's test named at the lot, once the cause is known |
| **G1** | **outdoor assets**: a carport with a curved glazed roof and a pergola with a tiled roof (as parameters of 5l's carport script where its posts and beams serve, else assets of their own), a garden table, in `assets/src/<category>/<name>/` | step 5 | `cargo xtask assets` exports them; `every_asset_has_its_export_and_its_picture`, `every_catalogue_asset_draws`; by eye in the web build, recorded |
| **G2** | **building assets**: a roof window; a sectional garage door, the kind of leaf 9h reserves on a filling, built by the core's kits (`solid/kit.rs`) from its parts in `assets/src/`, chosen in the opening's panel beside sliding | step 5, 9h | core test `a_sectional_door_s_leaf_follows_its_opening`; the assets exported and listed; by eye, recorded |
| **9e** | **split for the lines**, no behaviour changed: `app/editing.rs` into a module per tool, `edit.rs` into `edit/` by family of edits, `tests/app.rs` by area | step 5 | every test passes unchanged, moved only; the diff moves code without changing it (the review checks it with `git diff --color-moved=dimmed-zebra`) |
| **9f** | **a stable side panel**: a header of fixed height, each tool's and element's fields in fixed places whatever the count of leaves; every option shown in a narrow panel (the reserves from 4u's and 4w's reviews below) | 9e | UI tests: `the_wall_tool_s_fields_stay_put_after_a_save`, `an_opening_s_fields_stay_put_from_one_leaf_to_two`, `the_sliding_option_shows_in_a_narrow_panel`, `the_edit_mode_s_tools_stay_reachable_in_a_plan_80_points_wide` (the plan alone, and beside a side panel that folds) |
| **9g** | **the selection a set**: shift or command tap, a rectangle in the plan, several in the Elements list; Delete and the bin on all of them as one edit; `Element` covering roofs, measurements and underlays | 9e | core test `several_elements_removed_as_one_edit_undone_at_once`; UI tests `a_shift_tap_adds_to_the_selection`, `a_rectangle_selects_what_it_holds` |
| **9h** | **the next schema** (after step 5's): `Stair` (straight, L or U: its flights, width and risers, standing on its storey and reaching the next; its slab opening derived, not stored, D-003) and `Text` (a point, a string, a size, a turn) whole; a roof side's material; a filling's kind of leaf (sectional); a panel layout's parameters on a roof's side (for 9t); a room's floor offset, up or down from its storey's floor (for 9x), with D-005's rule that an object's, an opening's and a stair's heights are measured from the floor of the room they stand in (an opening: the lower of the floors on its two sides); a `Surface` for a riser, shared by 9m's stairs and 9x; the new variants of `Element`, `Layer` and `Surface`, each unused one under `#[expect(dead_code, reason = …)]` until its lot; a synthetic bundle of the schema committed; D-005 and D-003 revised; the glossary's stair, flight, riser, step (of a stair: *marche*, beside step as a stage of the plan), free text and split level, and its room corrected (a room's floor lies over the storey's floor slab, it has none of its own) | 9g | core test `the_current_schema_s_bundle_holds_every_field` (`every_field()` holding a stair, a text, a side's material, a sectional leaf, a panel layout and a room's floor offset); the new `schema-N.h3d` read by the existing `every_schema_s_bundle_still_opens` |
| **9i** | **project and storeys**: File > New (the site and one storey, after the question before changes are lost, `app/saving.rs`); a Storeys window: add, remove, rename, elevation and height, the storeys above moved up or down; the history snapshotting the whole project for these edits (D-009 revised); the plan's framing kept per level, and Reset views fitting the underlays when the level draws nothing else (`app.rs`, `plan/drawing.rs`'s bounds) | 9h | core tests: `a_storey_added_then_undone_leaves_the_project_as_it_was`, `raising_a_storey_moves_the_ones_above`; UI tests `file_new_asks_before_losing_changes`, `an_empty_storey_keeps_the_plan_where_it_was` |
| **9j** | **underlays**: an image picked through the platform's file picker, stored in the bundle's `images/`; placed by two points and the distance between them, or by two of its points matched to two points already placed (a wall's corners, a point of the storey below's underlay), which sets its scale, turn and place at once (two coincident points refused); the storey below's underlays seen through beside its walls (already painted in the edit mode), while placing one; turned, its opacity, its level | 9h, 9i | core tests `two_points_and_a_distance_scale_an_underlay`, `two_matched_points_place_an_underlay`; UI tests `an_imported_image_becomes_the_level_s_underlay`, `the_storey_below_shows_through_while_placing_an_underlay`; on the iPad, recorded |
| **9k** | **materials**: a picker of the project's materials, a picture imported as a new material's texture; set on a wall's face, a slab, a room's floor, a roof's side, a wall's top | 9h | core test `a_material_set_on_a_wall_face_is_undone_alone`; UI test `the_picker_sets_the_selected_face`; by eye in 3D, recorded |
| **9l** | **the roof tool**: a roof drawn from a storey's walls or rooms, each side set (kind, slope, overhang); roof windows placed on a slope; from 9h's review: a side's layout and windows are stored by the side's index, so a split edge says which half keeps them, and the slope's frame takes `x` from the side's stored edge (its first point to its second), not from the counter-clockwise order `solid/roof.rs`'s `generated` puts the outline in; a window on a slope removed alone once placed by the tool (9h makes it go only with its roof, as LH3D's); from G2's review: the roof window's kit (`roof-window-kit`, drawn by `solid::meshes::slope_window_kit`) embedded in the app's library (`crates/h3d-app/src/library.rs`) when the tool places one, G2 having left it out of the wasm while nothing draws it; from 9k's review: a side split keeps D-008's rule that a slope in an earlier side's plane takes that side's materials (`solid::roof_sides`' `slope_of`), saying which half keeps the side's materials, and an imported roof generated by the tool takes its faces' materials onto its sides | 9a, 9h, G2 | core test `a_roof_from_four_walls_has_their_outline_and_overhang`; UI test `the_roof_tool_draws_a_gable_roof_on_a_storey`; the user's roof by eye against LH3D, recorded |
| **9m** | **stairs**: straight, L and U; their slab opening in the storey above derived from them (9h); drawn in plan, built in 3D; from 9h's review: a `Put` of a stair among `edit/mod.rs`'s proptests; from 9i's review: a storey removed over a stair's storey makes the stair reach the next one up, its rise per riser growing silently: the rise checked (an issue raised past a steep stair's); from 9k's review: a `MaterialSlot` for a stair's surfaces (9h's `Stair::materials`: treads and landings, risers, the rest), its parts naming it in `Part::slot`, and the Materials window listing them | 9h | core tests `a_straight_stair_s_risers_share_its_height`, `a_stair_opens_the_slab_above`; UI test `the_stair_tool_places_a_straight_stair` |
| **9n** | **wall drawing**: by its left face, its right face or its axis; the forced right angle (shift; a toggle for touch); the target snapped and the point's coordinates shown, `x` and `y` typed; an undo keeping the chain; the typed length that drew nothing found or ruled out; its new Wall tool rows (face or axis, `x` and `y`, the right angle's toggle) always shown while the tool is chosen, greyed where they do not apply, within the side panel's field column, so that the edit mode's panel at 320 points wide covers none (D-010, R6) | 9b, 9e, 9f | UI tests: `a_wall_drawn_by_its_face_lies_beside_the_taps`, `shift_squares_the_next_wall`, `an_undo_keeps_the_chain_going`, `typed_lengths_draw_three_walls_in_a_row` |
| **9o** | **openings**: placed to fit the free stretch (9b); default sizes within the wall's height; selected by a tap in their gap; moved to another wall; default sizes as the tool's fields move the selection's rows when the tool changes, which D-010's R6 allows (a tool's rows the same while it is chosen), within the field column | 9b, 9e, 9f | UI tests: `a_window_tapped_beside_a_door_fits_between`, `a_door_in_a_low_wall_fits_its_height`, `a_tap_in_the_gap_selects_the_opening`, `an_opening_dragged_onto_another_wall_moves_there` |
| **9p** | **across levels**: the selection copied to another level; a storey's walls drawn from the one below's | 9g | core test `walls_copied_up_keep_their_openings`; UI test `copy_to_the_storey_above` |
| **9q** | **annotations**: a measurement (dimension line) tool, free (bound ones stay step 6's); a room's name typed and drawn; free text; from 9h's review: a `Put` of a text among `edit/mod.rs`'s proptests | 9h | core test `a_free_measurement_is_put_and_undone`; UI tests `the_measurement_tool_places_one`, `a_room_s_name_typed_is_drawn_in_plan`, `a_text_is_placed_and_edited` |
| **9r** | **regions in the UI**: the gap shown in plan when a fill fails (9d); the Floor tool saying it follows the storey below | 9d, 9e | UI tests: `a_failed_fill_shows_its_gap`, `the_floor_tool_says_it_follows_the_storey_below` |
| **9s** | **rooms following their walls**: a wall moved or aligned taking the rooms it bounds with it, in the edits' consequences (the reserve from the alignment's review below); D-009 revised (rooms no longer as drawn) | 9e, 9c | core tests: `a_room_follows_the_wall_that_bounds_it`, `aligning_a_storey_keeps_its_rooms_on_their_walls` |
| **9t** | **solar panels as objects**: at the user's check of 2b, a solar panel is an object of the catalogue (D-011: an asset built by Blender with its source), placed and moved as furniture wherever it stands (the ground, a carport, a flat roof or a slope), a field of them by copies, rather than a layout of a roof's side (the first 9t, on its branch, set aside); an object given a tilt, and one placed over a roof's slope laid on it, at its pitch and height (D-005 revised); 9h's layout on a roof's side (`PanelLayout`) left unused, a reserve; from the roadmap's "later" | 9l | UI test `a_solar_panel_placed_on_a_slope_lies_on_it`; core tests `an_object_tilted_turns_about_the_middle_of_its_bottom`, `a_slope_under_a_point_gives_its_height_pitch_and_way_down`; the user's panels by eye against LH3D, recorded |
| **9u** | **Elements and the view**: the Elements window resized, a category deleted at once; the storey's floor slab listed and selectable; walls drawn see-through in the edit mode, as a setting | 9g | UI tests: `the_floor_slab_is_listed`, `a_category_is_deleted_at_once`, `walls_see_through_in_the_edit_mode` |
| **9v** | **the reproduction again**: the user's project from a new project in the web build (underlays imported and placed, storeys made, roofs, materials, our assets), against LH3D, the report's grid filled in its new column | the rest | the report written beside the first one, outside the repository; what it still finds routed to the roadmap |
| **9w** | **on the iPad**: the step's tools by touch, frame times with roofs and stairs | 9v | the user's check, recorded in the progress file |
| **9x** | **split levels**: a room's floor raised or lowered within its storey by 9h's offset, its floor following; the floor slab's top under it following, its underside staying (a room lowered deeper than the slab refused; a storey without a slab moving only the room's floor); what stands in the room following its floor (9h's rule: objects, openings' sills, stairs); a riser along every edge of a room that is not on a wall's face where the floor beside it (another room's, or the bare slab's) lies at another height, typically in a doorway, drawn in plan (`Layer::Rooms`) and built in 3D (9h's riser `Surface`); one riser per edge, several steps within a storey (a half storey) and partial floors joined by stairs left to a design with the user (roadmap, open questions); the offset typed in the room's panel; a room's floor height read from LH3D's file if it holds one (`docs/lh3d-format.md`), else said in the progress file; D-005 (by 9h), D-007 (the riser in plan), D-008 (the slab and the riser in 3D) and D-009 (the offset edit and its consequences) revised; from 9h's review: which room an object stands in where rooms of different offsets overlap, and a wall-mounted object (a socket) standing on a wall, in no room or in both; `merge_rooms` keeping the first room's offset and dropping the second's: rooms of different offsets merged at one, or refused | 9h | core tests `a_room_raised_one_riser_lifts_its_floor_and_slab`, `a_riser_lies_where_floors_of_two_heights_meet_off_the_walls`, `a_sofa_in_a_raised_room_stands_on_its_floor`, `a_room_s_floor_offset_is_undone_alone`; UI test `a_room_s_floor_offset_typed_is_one_edit`; the user's split level by eye in 3D, recorded |
| **9y** | **storeys, layers and what each view shows**, asked by the user after testing 9j and the Slab tool: the Storeys window opened from View > Storeys… (the Level menu keeping the levels and Import underlay…); in it, every level from the top, the site last, each with an eye for the plan and one for the 3D view, under columns named 2D and 3D, the level shown always in both; Follow the level shown bringing back the default (in plan the site and the storey below, faded; in 3D the site and the storeys up to the one shown, every one from the site), a tap on an eye making the choice the user's until then; View's Every storey in 3D gone, and Layers' switches of the storey below and of the site under the storeys, the eyes taking their place, the plan's layers staying in View > Layers; in plan, each other level shown drawn faded (the site as before; a storey by its walls, and by its underlays while the underlays' layer is shown), the storey below snapped to while it is shown; the edit mode's panel: Add and Select first on its first row, before Split and Merge with…, the kinds under them (Wall to Text), a kind tapped after Add choosing its tool, after Select narrowing what a tap or a rectangle selects to that kind, tapped again widening it back; the Elements window ordered By storey too, every level from the top, a level's heading and a category's an eye hiding or showing its elements at once, as one edit (`Edit::SetHiddenSeveral`); every switch of what is shown an eye, drawn by hand and named for accessibility; D-010 and D-009 revised | 9u | core test `several_elements_hidden_as_one_edit_undone_at_once`; UI tests `the_storeys_window_opens_from_view`, `a_storey_hidden_in_3d_leaves_the_scene`, `a_storey_shown_in_plan_is_drawn_faded`, `a_layer_s_eye_hides_it_in_plan`, `select_narrowed_to_doors_takes_the_door_not_its_wall`, `add_then_wall_chooses_the_wall_tool`, `a_storey_s_elements_hidden_at_once_from_elements`; by eye in the web build, recorded |
| **9z** | **underlays in the Storeys window**, the user's *calques* (the glossary's word for an underlay), asked with 9y and after testing 9j (the roadmap's "storeys and underlays handled from one place"): under each level of the Storeys window, its underlays, each with its eye (its hidden mark, one edit, as the Elements list's) and its name tapped showing its level and selecting it, its fields then in the side panel as since 9j; Import underlay… for the level shown there too; Replace picture… in an underlay's fields, a new picture through the platform's picker kept in place, size and turn (one edit); an underlay of another level seen as 9y draws it, with its storey's eye in plan | 9y | UI tests `the_storeys_window_lists_each_level_s_underlays`, `an_underlay_hidden_from_the_storeys_window_is_marked_hidden`, `an_underlay_s_picture_is_replaced_in_place`; by eye in the web build, recorded |
| **9za** | **layers of the project's own**, asked with 9y: layers the user names (an existing state, the electricity, the water…), shared by every level (the user's choice), each element on one, the first, `Main`, by default; the word *layer* theirs, the drawing's layers renamed families (`plan::Family`) and View > Layers Plan content (the user's choice); the next schema: the project's layers and each level's map from an element to its layer (D-005 revised, D-new-layers, a bundle of schema 9 committed, the older ones read with Main); the edits (D-009): a layer added, renamed, removed (its elements to the first), elements put on one, and what an edit adds put on the layer chosen as one edit; the Storeys window listing the layers under the levels, each with its eyes in 2D and 3D (the views' choice for the session), one chosen for what is added next, renamed, added, removed (D-010); an element's layer set in the side panel; the Elements window by layer within the level shown | 9z | core tests `an_element_s_layer_survives_the_bundle`, `a_layer_removed_gives_its_elements_to_the_first`, `what_an_edit_adds_goes_on_the_layer_chosen`; UI tests `a_layer_hidden_leaves_the_plan_and_the_3d_view`, `a_new_element_lands_on_the_layer_chosen`, `a_layer_is_removed_its_elements_going_to_the_first`, `the_elements_list_orders_the_level_by_layer` |

Each lot starts from the tests named in its row, run once failing, and is reviewed by a fresh context before it
closes (`docs/plan/review.md`). The test names are the lot's first guess; a lot may rename them, saying so in the
progress file.

## Landing

Step 5 first. Then 9d, 9b, 9c, 9a (9a rebased over step 5); 9e, 9f, 9g, 9h, with G1 when ready and G2 after 9h; 9i, 9n, 9o,
9j, 9k, 9m, 9l; 9p, 9q, 9r, 9s, 9t, 9u, 9x; 9y, then 9z, then 9za; 9v, 9w. Each line rebases onto `master` and replays `cargo xtask ci` before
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
