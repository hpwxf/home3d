# Step 10 — the reproduction's blockers

Plan, while the step is open: `docs/plan/etape-10-reproduction-blockers.md`.

## Done

| Lot | Change | Content |
|---|---|---|
| 10a — a roof drawn on any level | its own change, on the line `step-10` | D-005 revised (R-new-roofbase): a roof made in home3d stands on its storey's top where one of the storey's walls stands under it (its footprint within, across or along the outline: its axis no further than half its thickness), on its floor otherwise (`roofing::base_over`). The Roof tool's two new choices: **A rectangle**, two opposite corners along the plan's axes, and **By its corners**, a polygon closed by a tap on its first corner or by **Done** (greyed until three corners, in its place, D-010); the corners snapped as the Wall tool's points, a rectangle's second on what is there only; Backspace, Escape, a drag aiming the next corner, the outline drawn, as the region tools. **Over the walls** on a storey without walls takes the storey below's, the roof on its floor (`roofing::over_walls_of`); **Over a room** stands by the same rule. A roof selected gets **Elevation (m)**, its base above its level's floor (LH3D's Elevation), a drag one edit. Tests: core `a_roof_over_the_walls_below_stands_on_the_floor_of_a_level_without_walls`, `a_roof_drawn_over_walls_stands_on_their_top_and_elsewhere_on_the_floor`; UI `a_roof_drawn_by_two_corners_on_a_level_without_walls`, `a_roof_drawn_corner_by_corner_closes_on_its_first_corner`, `a_roof_s_elevation_typed_raises_it`, `a_roof_s_corners_snap_as_the_wall_tool_s_points`. Reviewed by a fresh Claude Code session (`docs/plan/review.md`): eight points to fix, all fixed in the lot (a wall along the outline's north or east edge not counted under it, nor one whose face only lay under it; the side panel's rows not drawn during an Elevation drag; Over a room not following the rule the docs stated; a rectangle's first corner dropped by a second tap in line with it, the message saying to tap again; elevation missing from the glossary; the layout table of `AGENTS.md`; the plan's row rewritten, below; no test of the snapping); three remarks: two lines past the wrap, fixed; the corner drawing close to `app/regions.rs`'s, left apart (the two tools differ in what closes and makes, a shared helper to weigh when a third tool draws corners); an imported roof's elevation typed drops LH3D's faces, a reserve (below) |

## Corrected

* 10a's row, written before the lot: the Roof tool got two choices (A rectangle, By its corners) rather than one doing
  both; Over the walls looks below on a storey **without walls**, not on one whose walls do not close round the tap
  (walls that leak say where, as before); the decision revised is D-005's (where a roof stands), D-009 keeping no
  tool's detail since its synthesis (`docs/ui.md` holds them).

## Reserves

* An imported roof's elevation typed drops LH3D's faces, as any edit of its sides: its faces could be raised with its
  base, but its roof windows' meshes are in the level's frame with no transform to move them by (`RoofWindow`).
  Routed to step 11 (`docs/plan/roadmap.md`).
