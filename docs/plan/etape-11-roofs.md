# Step 11 — roofs

The plan of step 11, alive while the step is open (journal/D-001). Lots done move to
`docs/plan/avancement/etape-11.md`. Opened 2026-12-15, after step 12's close, on the line `step-11`
(`../home3d-11`).

## Goal

Every roof Live Home 3D can make imported and kept editable, and our own way of making and shaping them, quicker on a
tablet than LH3D's (`docs/research/lh3d-roofs.md`, the roadmap's row 11). The roof drawn over any simple outline, not
only a convex one or one of right angles; the walls under it rising to it; its outline and its sides shaped by hand in
the plan and in 3D; then the sides' stacks of segments (gambrel, mansard, jerkinhead, Dutch gable), templates and roofs meeting roofs;
last, vertical steps between sides and outlines with holes.

## The user's answers (2026-12-15)

* **In waves**: wave 1 what the user's project needs and what bars any outline (the generator for any outline, the
  user's roofs imported generated and editable, walls rising to their roof, the outline and the sides shaped by hand);
  wave 2 the segments and the templates; wave 3, soffits, fascias, dormers and openings drawn on a roof side, planned
  when wave 2 closes, in this step or the next.
* **Every gesture offered**: the sides tapped in the plan (a slope made a gable and back, its fields in the side
  panel), handles in the plan (a corner dragged, added, removed), templates applied to the roof selected, the sides
  tapped in the 3D view.
* **Gables are walls, imported ones too**: an LH3D gable is imported as walls closing it (10b's choice, rather than
  LH3D's gable of the roof's own), so that there is one way, a door or a window going in it as in any wall.
* **Sides that do not join are refused, by name** (asked at 11a's review): two sides in line of different pitches, or
  a gable in line with a slope (the planes part there; two roofs with a wall between join them), and a gable within
  about 6° of in line with a slope, rather than an algorithm covering them silently; to be reworked later (a vertical
  step drawn by the roof, for instance).
* **The shapes wave 1 leaves out** (2026-12-18, asked whether the plan covers the variety of roofs, curves aside):
  roofs meeting roofs (a wing's ridge running into the main slope, a porch under higher eaves: each roof generated
  alone, their solids crossing) join wave 2, as the gap real houses show most; a vertical step between sides (the
  refusals `InLine` and `NearGable` lifted) and an outline with holes (a roof round a courtyard) join wave 3. A
  butterfly roof, sawtooth roofs and a flat roof's parapet stay made of several roofs, or of walls.
* **Walls rise to their roof**: a wall may be bound to the roof over it, its top derived from the roof's underside and
  following it when the roof changes; no wall of a type of its own (LH3D's loft walls).

## What the user's project holds

Four roofs, all LH3D custom roofs, every side one segment (`docs/lh3d-format.md`, "Roof"): the main roof, a rectangle,
two slopes and two gables; three lean-tos, one slope and gables, two of them over outlines a hair off square (an edge
turned a few degrees, a side under two centimetres long), one left open on a side (LH3D's hole); soffit types 2 and 3; seven
roof windows (`projects/expectations.toml`). None needs a segment, a template or a dormer: wave 1 is enough for it.

## What exists

* **The model** (D-005): a `Roof` is an outline, a base above its level's floor, and a side per edge (`Slope` with its
  pitch, `Gable`, or `Other` keeping LH3D's code; an overhang; a thickness; its materials, panels and windows on its
  slope); an imported roof keeps LH3D's faces and its windows in space, drawn instead until the roof is edited.
* **The generator** (`solid/roof.rs`, D-008, R12): a plane per sloped side; over a convex outline the lowest of them,
  over an outline of right angles the highest of its largest rectangles' roofs; any other outline or mix refused
  (`Refused`). The weighted straight skeleton D-008 names as the general way is not written.
* **The Roof tool** (`app/roofs.rs`, `docs/ui.md`): over the walls, a room, regions chosen, a rectangle, or corner by
  corner; a shape (gable, hip, shed, flat), a pitch, an overhang, a thickness; an outline neither convex nor of right
  angles squared within 2° (`roofing::squared`), else refused. A roof selected shows its sides one at a time, its
  elevation, **Turn the ridge**, **Close the gables with walls**.
* **Gables closed by walls** (`edit/gables.rs`, 10b and 10d): walls raised or put up to the roof's underside, a wall's
  top turning once at an apex (`Wall::apex`), what the closing changed kept on each wall (`Wall::closes`) to give it
  back when the ridge turns or the roof goes. Their tops are stored: a pitch changed later leaves them.
* **The importer** (`h3d-lh3d`): a roof's outline and its sides' first segment (kind, pitch, overhang, thickness), its
  faces and its windows; a gable is the roof's, in its faces.

## Lines

One line, `step-11`, its lots in order within a wave: 11a and 11b change the generator and the walls that 11c's
import uses; 11d and 11e share `app/roofs.rs`. A wave lands when the user asks, after its check.

## Lots

### Wave 1 — any outline, the user's roofs, walls rising to the roof, shaped by hand

| Lot | Content | Depends on | Done when |
|---|---|---|---|
| **11a** | **the generator for any simple outline** (`solid/roof.rs`): a weighted straight skeleton, each sloped side's edge moving inwards at the cotangent of its pitch, a gable's at none (its neighbours' planes running on over it), the overhang pushing the eaves out first and the underside the same roof under the planes lowered by each side's thickness, as the envelopes do now; the envelopes replaced (a crate or our own, chosen in the lot by licence, robustness and wasm size); no tolerance added for near-collinear edges (the user's rule): such an outline gives faces however small. Windows on a slope cut as before. D-008 revised | — | `a_roof_over_any_simple_outline_is_closed_and_its_faces_planar` (proptest: random simple outlines at a house's scale, one pitch or several, gables among them: closed solid, planar faces, the top's faces covering the eaves once); the generator's tests so far, their expectations unchanged (`a_convex_roof_closes_whatever_its_sides`: the lowest of the planes; `a_rectilinear_roof_s_faces_cover_its_outline_and_overhang`: the L∞ distance to the eaves); `a_roof_over_an_outline_a_hair_off_straight_is_built` (10e's garage: a jog of 3 cm, a bend of 0.02°); `an_l_at_95_degrees_is_roofed` (step 9's reserve); `a_saltbox_and_a_lean_to_on_any_outline` (pitches mixed, gables); the time to generate a roof of 40 sides natively in the progress file, in the browser at 11f |
| **11b** | **walls rising to their roof** (`model.rs`, `solid/wall.rs`, `edit/`): a wall may be bound to a roof of its level or of the level above standing on its top (`Wall::roof`, schema 12); where the roof lies over it, its top is the roof's underside along it (turning as often as the underside does: under a hip, a partition's top rises, runs along the ridge and falls), its stored height elsewhere; a door's or a window's fit takes the lowest top over its stretch. **Close the gables with walls** binds the walls it raises or puts, 10b's apex then unused by it (kept for a wall shaped by hand); Turn the ridge and a roof removed give back what the closing changed, as `Wall::closes` keeps it (D-005, D-009 revised). A wall selected gets **Up to the roof**, greyed where no roof lies over it | 11a | `a_wall_bound_to_its_roof_follows_its_underside` (a pitch changed, an overhang, a base raised); `a_partition_under_a_hip_roof_turns_at_each_of_its_hips`; `a_wall_bound_to_a_roof_on_the_level_above`; `an_opening_fits_under_a_derived_top`; `closing_the_gables_binds_its_walls` (10b's and 10d's tests kept); the schema-12 bundle, and schema 11 read; UI `up_to_the_roof_binds_the_wall_selected` |
| **11c** | **LH3D's roofs generated** (`h3d-lh3d`): a roof whose sides are one segment each is generated from its outline and sides, and compared with LH3D's faces (each sloped side's top plane against the face LH3D gave it, the eaves' height, the ridge's): alike, the faces are dropped and the roof is ours, editable without changing its look; else they are kept, the import report saying where they differ. Its gables become walls bound to it on its level, LH3D's window in a gable a window of that wall; its windows on a slope `SlopeWindow`s placed by the slope's frame; a side of a hole a gable left open, no wall put on it. The faces stay the exception (D-005) for what the generator cannot make yet (segments, wave 2). D-003, D-005 revised | 11a, 11b | on the user's project (skipping without `projects/`): `the_user_s_roofs_are_generated_as_lh3d_drew_them` (`projects/expectations.toml`: four roofs generated, their top planes within a centimetre of LH3D's), `the_user_s_gables_are_walls_bound_to_their_roof`, `the_user_s_roof_windows_are_on_their_slopes_or_gables` (seven); synthetic: `an_imported_gable_roof_is_generated_with_walls_on_its_gables` (the fixture's roof rewritten by the test); by eye against LH3D's 3D view at 11f |
| **11d** | **the outline shaped by handles** (`roofing.rs`, `edit/`, `app/roofs.rs`): a roof selected shows a handle on each corner and on each side's middle in the plan; a corner dragged (snapped as the Wall tool's points) moves it, one edit; a side's middle dragged adds a corner there (`roofing::split_side`, both halves keeping the side's settings); a corner selected and **Remove the corner** joins its two sides, the first's settings kept; the windows on a slope keep their place along their edge's share, the walls bound follow by themselves; an outline crossing itself, or that the generator refuses, refused and said. A roof stays where it was made: its outline is stored, not following the walls (an auto roof that follows them is not made; asked again at 11f) | 11a | core `a_roof_s_corner_moved_keeps_its_sides`, `a_corner_added_splits_a_side`, `a_corner_removed_joins_two_sides`, `a_roof_s_outline_changed_keeps_its_windows_on_their_slopes`; UI `a_roof_s_corner_is_dragged_in_the_plan`, `a_corner_is_added_by_dragging_a_side_s_middle`, `a_roof_s_corner_is_removed_from_the_panel` |
| **11e** | **the sides tapped** (`app/roofs.rs`, `app/side.rs`, `scene.rs`): a roof selected by a tap in the plan (step 9's reserve); on a roof selected, a tap near a side's edge in the plan, or on its face in the 3D view (`solid::roof_side_at`, `Solids::hit_part`), shows that side in the side panel, outlined; **Gable** and **Slope** switch it (the walls closing it put or let go as Close the gables does); a roof selected first shows its first sloped side (10c's reserve); **Pitch of every slope** sets them at once (10c's request). The side's own fields as now | 11a | UI `a_roof_is_selected_by_a_tap_in_the_plan`, `a_side_tapped_in_the_plan_is_shown_and_made_a_gable`, `a_side_tapped_in_the_3d_view_is_shown`, `a_roof_selected_shows_its_first_sloped_side`, `the_pitch_of_every_slope_is_set_at_once` |
| **11f** | **the user's check of wave 1**: the user's LH3D project imported in the web build (a LAN address, WebGL2), its roofs compared with LH3D's 3D view (`projects/vue3d_reference.PNG`); a roof edited by each gesture (a corner, a side made a gable, a pitch, a wall up to the roof); on the iPad, a roof's corner dragged by a finger | 11a–11e | recorded in the progress file, with what is left routed to wave 2 or the roadmap |

### Wave 2 — segments, templates, roofs meeting roofs

| Lot | Content | Depends on | Done when |
|---|---|---|---|
| **11g** | **a side's stack of segments** (`model.rs`, `solid/roof.rs`, `h3d-lh3d`, `app/roofs.rs`): a side holds segments from the eaves up, each a slope at its pitch, a vertical side of the roof's own (LH3D's Gable segment: a slab of the side's thickness, in the side's materials; a slope at 90°, the user's wish of 2026-12-15, beside our gables closed by walls), a gable (the first segment only) or a hole, with its height (but the top one's) and thickness (LH3D's `roofAttributes`; the overhang the side's), schema 13; the generator builds them as bands of one skeleton, each edge changing speed at the height its next segment starts; a gable closed by walls bound to the roof as 11b's, a hole leaving that band of the side open; the importer reads every segment, so LH3D's gambrel, mansard, jerkinhead and Dutch gable are generated as 11c compares them. A side selected lists its segments: **Add above**, **Add below**, **Remove**, each segment's fields. D-005, D-008 revised | wave 1 | `a_gambrel_a_mansard_a_jerkinhead_and_a_dutch_gable_are_generated` (closed, planar, the bands meeting at their heights); `a_hole_segment_leaves_its_band_open`; `a_jerkinhead_s_gable_is_closed_by_a_wall_bound_to_it`; the schema-13 bundle, and schema 12 read; `an_imported_gambrel_is_generated` (synthetic fixture); UI `a_segment_is_added_above_and_its_pitch_set` |
| **11h** | **templates** (`roofing.rs`, `app/roofs.rs`): a gallery of shapes (flat, shed, gable, hip, gambrel, mansard, jerkinhead, Dutch gable, saltbox), each a rule giving a side's segments from its edge, offered by the Roof tool in place of its shape row and applied to a roof selected, one edit, its materials and the windows that still fit kept, those that do not said; a quarter turn, generalising Turn the ridge to any template | 11g | core `each_template_is_generated_over_a_rectangle_an_l_and_a_skewed_outline`, `a_template_applied_keeps_the_materials_and_the_windows_that_fit`, `a_quarter_turn_four_times_gives_the_roof_back`; UI `a_template_is_applied_to_the_roof_selected` |
| **11i** | **roofs meeting roofs** (`solid/roof.rs`, `plan/`, `h3d-lh3d`): two roofs of a level, or of a level and the one above, whose solids cross are joined: the part of each lying under the other's top dropped, a valley where they meet (a wing's ridge running into the main slope, a porch under higher eaves); roofs apart untouched; how LH3D shows two roofs crossing checked first, and how the plan draws the part hidden asked in the lot (the user's answer: a roof plan, 11k). D-008 revised | 11g | `a_wing_s_roof_running_into_the_main_slope_stops_at_their_valley`, `a_porch_roof_under_higher_eaves_is_cut_by_them`, `roofs_apart_are_untouched` (closed solids, planar faces) |
| **11k** | **a roof plan** (`plan/`, `sheet.rs`, `app/views.rs`), asked at 11i: the tops of a project's roofs seen from above, their ridges, hips and valleys and where two roofs meet in full lines, the parts hidden under another roof dashed; shown in the app and printed (`home3d drawing`) | 11i | the roof plan of the roofs demo and of a wing meeting a main roof (`insta`); UI: the roof plan shown; printed |
| **11j** | **the user's check of wave 2**: templates, segments and roofs meeting tried in the web build, an LH3D project with a gambrel or a jerkinhead imported (one the user makes in LH3D, kept in `projects/`), the roof plan | 11g–11i, 11k | recorded in the progress file |

### Wave 3 — planned when wave 2 closes

LH3D's soffit types and fascia, kept and drawn; dormers (a small roof of segments on a roof side, its window);
openings, niches and panels drawn on a roof side in an elevation (with step 6's elevations); a vertical step between
sides, two sides in line at different pitches or a gable in line with a slope (the refusals `InLine` and `NearGable`
lifted); an outline with holes, a roof round a courtyard. Their lots are written
with the user when wave 2 closes; what this step does not take goes to the roadmap.

## Reserves treated here

From the roadmap's row 11 (from 10c, 10e and step 9), moved here: an outline neither convex nor of right angles
refused, an L at 95°, walls a hair off straight leaving a region chosen not strictly convex (11a); walls attached to
their roof, their tops derived (11b); LH3D's gables imported as walls (11c, the user's choice); an outline edited by
its corners, `roofing::split_side` unused by the UI (11d); a roof not selected by a tap in the plan, a roof selected
showing its first side even when a gable, a pitch for all its slopes at once (11e); LH3D's hole (11c a whole side, 11g
a segment); a side's segments (11g); the Roof tool to revisit (11e, 11h); a side made a gable only once another slopes (11a's generator, 11e); the refusals of sides that do not join, to
rework (wave 3). The
row's other reserves stay in the roadmap until a lot takes them (an imported roof's elevation typed dropping LH3D's
faces, which 11c makes rare; the gable roof's ridge along the longest side by default; the panel running the
generator every frame, measured at 11a; LH3D's middle control point read as an apex; the Materials window's own side picker; the eaves cut plumb and the 75°
cap, seen right at 11f).

## Risks

* **The skeleton's degenerate events** (edges in line, several events at one instant, a gable meeting a gable, sides
  of different speeds meeting in line): the literature's known traps, and the user refuses tolerances added for them.
  Mitigation: exact or adaptive predicates where an event's order is decided, property tests over random outlines with
  near-collinear edges, and a refusal named (`Refused`) rather than a wrong roof.
* **LH3D's faces not matching ours** (a convention of LH3D's for pitches meeting, an overhang at a gable): a roof
  generated unlike LH3D's would change the user's house on import. Mitigation: 11c compares and keeps LH3D's faces
  where they differ, the report saying where; 11f by eye.
* **Walls bound to a roof that moves away from them**: a roof's outline dragged off a wall leaves it bound with
  nothing over it. Mitigation: its stored height applies where no roof lies over it; the binding stays, said in its
  panel.
* **The wasm size and the frame time**: the skeleton runs where the envelopes ran, every edit and, now, the side
  panel's frame. Mitigation: measured at 11a; the generated roof cached by the scene as the other solids are.
