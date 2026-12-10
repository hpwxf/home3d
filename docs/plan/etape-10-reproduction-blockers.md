# Step 10 — the reproduction's blockers

The plan of step 10, alive while the step is open (journal/D-001). Lots done move to
`docs/plan/avancement/etape-10.md`. Opened 2026-12-10, after step 9's close, on the line `step-10`
(`../home3d-10`).

## Goal

What the reproduction of 2026-12-10 (9v) found impossible, even by a detour, made possible with the least: a roof on a
level without walls, its gables closed by walls, in which a window or a door goes as in any wall. Roofs as a whole (every LH3D roof imported and
editable, segments, any outline, dormers, and our own way of making them) are step 11's (`docs/plan/roadmap.md`,
`docs/research/lh3d-roofs.md`); this step changes no schema and keeps the generator's outlines (convex, or of right
angles).

## Why: the blockers of 9v

The report and its inventory stay with the user's project (`projects/reproductions/2026-12-10-master-8ed2ea1/`). Of
its four blockers:

* **no roof on a level without walls**: the Roof tool takes the outline from the walls or a room of the storey
  shown; LH3D's main roof stands on a storey of its own, without walls, drawn there as a rectangle (a custom roof).
  The reproduction put it on the storey below's top instead;
* **no window in a gable**: the Window tool places a window on a slope only; and, found since, a generated gable is
  open under the slopes (a band of the roof's thickness along the rake, `SideSurfaces`' "a gable's edge alone").
  LH3D closes it with a slab of the roof's own (`docs/lh3d-format.md`, "Roof faces"), which takes only a roof window;
  the user wants a door or a window in it as in any wall (2026-12-10): here, walls close it, their tops following the
  roof (walls with sloped tops, which openings and the 3D view already take);
* the objects without an equivalent: corrected at 9v's close, they are in our library under other names (awkward,
  in the roadmap's "after 9" row);
* the site's terrain and LH3D's paths: still "to decide" in the roadmap.

The awkward findings of 9v stay in the roadmap's "after 9" row; lots for them may join this step after 10c, chosen
with the user.

## What exists

* `roofing::over(id, outline, base, settings)` makes a roof over any outline, its base above its level's floor;
  `roofing::over_walls` and `roofing::over_room` give the outline from the level's walls or a room. The Roof tool
  (`app/roofs.rs`, `docs/ui.md`) has two choices, Over the walls and Over a room, on the storey shown, the roof at the
  storey's height (D-005: on its top). A roof selected shows its sides one at a time; no field sets its base.
* The generator (`solid/roof.rs`, D-008) pushes each edge out by its side's overhang, gives each sloped side a plane
  and closes the solid with edges round the pushed-out outline: over a gable, a band between the top and the
  underside. `roof_sides` lists the faces each side draws for the Materials window (a gable's edge alone).
* A wall's top slopes from `height_start` to `height_end`; an opening is fitted to the wall's height where it lies
  (`app/openings.rs`) and cut under a sloped top (`solid/wall.rs`). LH3D's upright window in a gable is imported as a
  `RoofWindow` in space and cuts its roof's faces (D-008, R7).

## Lines

One line, `step-10`, its lots in order: 10a and 10b both change `app/roofs.rs`. It lands when the user asks, after
10c.

## Lots

| Lot | Content | Depends on | Done when |
|---|---|---|---|
| **10a** | **a roof drawn on any level** (`app/roofs.rs`, `roofing.rs`): two more choices of the Roof tool: **A rectangle**, by two opposite corners, and **By its corners**, a polygon tapped corner by corner, closed by a tap on its first corner (or Done, for a finger); the corners snapped as the Wall tool's points; its sides from the tool's shape, generated as the other choices are, the generator's refusal said. Over the walls on a storey without walls takes the storey below's (their outer faces). A roof made on a storey without walls under its outline stands on its floor (base 0), else on its top; a roof selected gets an **Elevation** field, its base above its level's floor (LH3D's Elevation), a drag one edit. D-005 revised (where a roof made stands), `docs/ui.md` | — | core test `a_roof_over_the_walls_below_stands_on_the_floor_of_a_level_without_walls`; UI tests `a_roof_drawn_by_two_corners_on_a_level_without_walls`, `a_roof_drawn_corner_by_corner_closes_on_its_first_corner`, `a_roof_s_elevation_typed_raises_it` |
| **10b** | **gables closed by walls** (`edit/gables.rs`, `solid/wall.rs`, `app/roofs.rs`): a wall's top may turn once, at an **apex** (`Wall::apex`, schema 10), so that a gable is one wall, a door or a window going anywhere in it, under the ridge included (the user's choice over two walls cut at the ridge, 2026-12-10; walls derived from their roof are step 11's). On a generated roof selected, **Close the gables with walls**, one edit (`Edit::CloseGables`): along each gable side's edge, on the roof's level, the walls standing there (their outer face on the edge, within a centimetre) rise to the roof's underside, never lowered, cut where their new top turns past what one apex holds; where none stands (and no wall's footprint covers the edge), walls are put, their outer face on the edge, the side's thickness, from the level's floor up to the underside, stopping where it comes within a centimetre of the floor. They are walls like any: openings, materials and the plan take them. Stored, not derived: a roof edited later leaves them as they are (said when closing; closing again raises them). D-005 (the apex) and D-009 (the edit) revised, `docs/ui.md` | 10a | core tests `closing_a_gable_on_a_level_without_walls_puts_walls_up_to_the_underside`, `closing_a_gable_raises_the_walls_under_it_to_the_underside`, `a_door_goes_in_a_gable_s_wall`, `a_wall_with_an_apex_rises_to_it_and_takes_an_opening_across_it`; the schema-10 bundle read by `every_schema_s_bundle_still_opens`; UI test `close_the_gables_puts_walls_under_them`; by eye in the web build against LH3D's 3D view, recorded |
| **10d** | **the ridge turned on the roof selected** (`roofing.rs`, `app/roofs.rs`), asked by the user after 10b: the Roof tool's Turn the ridge, set before the roof is made, is hard to foresee; it goes to the roof selected, a button **Turn the ridge** on a roof of two slopes and two gables alternating: each side takes what the one before it held (kind and pitch, overhang, thickness, materials, windows), as if the roof turned a quarter on its outline, one edit; a window turns with its slope, at the same share of its length and height (the user's wish, rather than refusing the turn), the generator's refusal said where it no longer fits; greyed on an imported roof, whose windows stay in space; the walls closing its gables following in the same edit (`Edit::TurnRidge`: those raised brought back down, those put removed, the new gables closed, each wall keeping what the closing changed, `Wall::closes`; the user's check). D-005 (R-new-closes) and D-009 (R-new-gables) revised, `docs/ui.md` | 10b | core tests `turning_the_ridge_swaps_slopes_and_gables`, `the_walls_closing_the_gables_follow_the_ridge_turned`, `closing_turning_and_closing_again_leaves_no_stub_at_the_corners`, `turning_the_ridge_gives_back_only_the_walls_the_closing_changed`, `turning_the_ridge_says_what_became_of_the_openings`; UI test `a_roof_s_ridge_is_turned_from_its_panel` |
| **10e** | **a roof over regions chosen** (`plan/regions.rs`, `app/roofs.rs`), asked by the user at 10c: Over the walls takes the whole outline of the walls joined, so a garage against the house had to be drawn corner by corner, and Close the gables then found its walls only if the corners lay on their faces. A fifth choice of the Roof tool, **Over regions**: taps choosing the regions the walls enclose, then Done; one roof over them together: each side of a region kept straight, at the face of the wall along it where a region left out lies beyond any stretch of it (the roof stops at the face of the wall they share), else moved out to the outer face of the thickest wall along it (the walls between regions chosen taken in), the corners where those lines cross, so that its edges lie on the walls' faces, skewed or of any thickness, for Close the gables, and a convex region stays convex for the generator. Over the walls unchanged (a whole house's roof in one tap). `docs/ui.md` | 10a | core test `a_roof_over_regions_goes_out_to_the_outer_faces_and_stops_at_a_wall_shared`; UI test `a_roof_over_regions_covers_a_garage_and_its_utility_room` |
| **10c** | **the user's check**: the roofs of the 9v reproduction (kept in the browser) redone in the web build: the main roof drawn on its level without walls as LH3D's, its gables closed by walls, the window of its gable placed by the Window tool; compared by eye with LH3D's 3D view | 10a, 10b, 10d | recorded in the progress file, with what is left routed to the roadmap |

## Reserves treated here

From the roadmap's "after 9" row (Roofs) and the user's checks, moved here: no roof on a storey without walls (10a); no
window in a roof's gable (10b); Turn the ridge only before placing (10d); Over the walls taking every wall joined, not
the region tapped (10e, a choice of its own, Over regions); a roof drawn corner by corner (10a; its outline still convex
or of right angles, the generator for others staying in step 11).

## Risks

* **Walls that no longer fit their roof**: a gable's walls are stored, so a pitch or an outline changed later leaves
  them as they were. Mitigation: Close the gables again raises them to the new underside (never lowers them); the
  status bar says so when they are closed; walls attached to their roof are step 11's.
* **A gable the generator closes with sides of different pitches**: its underside along the edge is not one ridge.
  Mitigation: the walls follow the underside whatever its turns, a wall per stretch that turns once at most, at an
  apex.
* **The user's roofs in LH3D's faces**: an imported roof keeps LH3D's faces, its gables among them, until edited;
  Close the gables is for a generated roof (one edited, or made in home3d).
