# Step 2 — the plan view in the app

Plan, alive while the step is open: [`etape-2-plan-view.md`](../etape-2-plan-view.md).

## Done

| Lot | Change | Content |
|---|---|---|
| 2a — plan geometry and drawing | its own change | D-007 adopted: plan geometry derived in `h3d-core` as a drawing of primitives (fills with their triangles, lines, arcs, text) tagged by layer and element; wall joins derived per node; `i_overlay` and `i_triangle`, after a spike (four walls merged, a door cut, the result triangulated, wasm32 build; errors below 10 nm); room labels at the pole of inaccessibility; egui's painter in the app; `image` for underlays; files through the `Platform` trait with `rfd` and drag and drop; glossary terms added. **Review** (a fresh Claude Code subagent, `docs/plan/review.md`): no blocking finding; fixed: sizes defined as output points (1/72 inch, on paper or screen) and why they belong to the drawing, the arc's sign convention, the north arrow left to the front end, the selection tolerance in metres, "mitre"; kept: the spike's figures in the ADR, as the reason for the crates |
| 2b — wall joins | its own change | `h3d_core::plan::joins`: wall ends grouped into nodes (closer than half the thicker wall; free ends whose axes cross within a thickness), corners by intersecting neighbours' faces (L, Y, X, with the node's centre from three walls), T at the face of a wall running through, walls in line in a long mitre or narrowed to the thinner one, acute angles cut square; each wall's footprint; 17 synthetic tests. The importer reads LH3D's corners (`wallConnect0/1`) for diagnosis, `h3d_lh3d::joins::compare` measures ours against them, `home3d import` prints the result; the debug SVG draws joined footprints. D-005 and D-007 revised (R1). **Review** (a fresh Claude Code subagent): fixed: a side whose corners cross (long mitres from both ends of a short wall, or an acute angle on a short wall) is cut square, found by property tests (`proptest`: footprints simple and tiling a room, moved with their walls, the same whatever a wall's direction; any angle; walls nearly in line at both ends), LH3D's crossed sides untangled the same way before comparing (still 96.8 %); stale docs of the node rule. Kept: `NODE_TOLERANCE` a bare `f64` (a float slack, not a length of the model); a malformed `wallConnect` dropped without a line in the report (diagnosis only) |

## Measured

* Wall joins on the user's project, against LH3D's corners within 1 cm: 74.7 % with ends joined within 1 mm (the
  rule first written in D-005), 89.5 % with ends joined within half the thicker wall, 94.7 % with overshooting L
  corners and walls in line, **96.8 %** with long mitres for walls in line (lot 2b). The 6 corners left: two walls in
  line of different thicknesses at a node of three (LH3D puts their corner on the axis), and duplicated walls on top
  of each other.

* The user's underlays are PNG pictures of about 3300 × 2300 px: within a 4096 px texture limit, without
  downscaling.
