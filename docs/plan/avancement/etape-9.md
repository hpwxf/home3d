# Step 9 — modelling from scratch

Plan: [etape-9-modelling-from-scratch.md](../etape-9-modelling-from-scratch.md), while the step is open.

## Done

None yet.

## Awaiting the user

| Lot | Change | Content |
|---|---|---|
| 9d — regions | its own change | **Awaiting the user's reproduction**: its first criterion, `the_user_s_extension_redrawn_is_enclosed` failing before this lot and passing after on the user's walls, has not run (see Left to the user). D-009 revised (R-new-region-leaks). **The cause**, found on synthetic rooms like the report's: a wall standing on another's face (a T) is trimmed at that face and its footprint only touches the other's; turned off the plan's axes (a wall drawn a few centimetres askew is enough), the union in `plan::regions` rounded the two to its grid apart, and the room leaked through a hairline: a room closed by walls standing on a turned wall was missed about one time in two (a synthetic sweep, 20 000 rooms at any turn, ends on the axis or the face; none missed square to the axes). **The correction**: the footprints grown by two micrometres before the union (`GROWN`), then every point of the union put back on the footprints' own corners and faces (`put_back`): a grown corner on its corner, a crossing of grown sides where the footprints' sides cross, so that a room's outline lies on its walls' faces at any angle. **Where a region leaks**: `regions::gaps(level, point)` beside `enclosed`, whose signature stays: crossings that close the region, a minimal set (none needless), narrow ones first, so not always the fewest (from a corner of the walls' outline to the nearest point of another part, through no wall, wider than the footprints grown twice over, at most `GAP_REACH`, a metre), found by halving the crossings sorted by width; empty where the point is enclosed, in a wall, or open wider. `Gap` (its two ends on the walls' faces, its width as a `Length`). Tests: `a_leaking_region_names_its_gap` (a square room whose east wall stops 3 cm short of the south wall's face, which runs on; failed first on a `gaps` that named nothing), `walls_standing_on_a_turned_wall_close_the_room` and the property test `a_room_standing_on_a_wall_is_enclosed_however_turned` (the cause's synthetic fixture, an invented extension against a wall running past it; failed first at 0.01 rad, and the property test from a turn of -0.66 rad, its regression committed), `the_user_s_extension_redrawn_is_enclosed` (`crates/h3d-core/tests/regions.rs`, on the walls of `projects/expectations.toml`'s `[extension]`; skips without the file or the section); from the review: `a_region_s_corners_lie_on_its_walls_faces`, `the_gaps_named_are_a_minimal_set_narrow_first`, `a_gap_wider_than_the_reach_is_not_named`, `a_slit_of_micrometres_is_named_where_it_is`, and each gap test checks that the gaps named seal the region. **Review** (a fresh Claude Opus 5.5 subagent, `docs/plan/review.md`, 2026-12-09), its probes in a scratch crate: blocking, fixed: 9d marked done though its first criterion never ran (now awaiting the user, in `PLAN.md` and the roadmap under step 9); fixed: "rooms and floors keep their outlines" was false, a corner put back only within a hundredth of a millimetre of a footprint corner, so acute corners and crossings of two footprints moved by micrometres (every point now put back, `a_region_s_corners_lie_on_its_walls_faces` failing first at a 20° partition); "the fewest gaps" was false (the wording now says a minimal set, narrow first; the behaviour kept, `the_gaps_named_are_a_minimal_set_narrow_first`); a slit between 4 and 10 µm was never a crossing and a wrong gap was named beside it (crossings now from twice the growth, `a_slit_of_micrometres_is_named_where_it_is` failing first); widths in metres as `f64` (now `Length`); no test of two gaps, of a gap beyond the reach, nor of the gaps sealing the region (added). Nothing set aside. **Second review** (a fresh Claude Opus 5.5 subagent, `docs/plan/review.md`, 2026-12-09, on `put_back`), its property tests and probes in a scratch crate (the turned T and random near-orthogonal houses sound, 3000 cases each): fixed: a point sent to where two exact sides cross however far, at a hair's angle past a side's end, the floor's outline running back over itself (now only within a millimetre and on both sides, else onto one side; the wedges of 10⁻⁶ and 10⁻² rad added to `a_region_s_corners_lie_on_its_walls_faces`, which now also asks for a simple outline, as does the property test, failing first); the revision stating the turned T as the reproduction's cause (now a cause found on synthetic rooms, awaiting the user's walls); taken: hairline spikes of the footprints (walls overlapping in line where another meets them, `joins.rs`), kept by the growth and flattened by `put_back`, now dropped (`without_spikes`; the reviewer's input added to the same test, failing first); `put_back` quadratic, now among the footprints whose bounds hold the point (`enclosed` 0.9 ms at 128 walls, 6 ms at 450, release). Nothing set aside. |

## Left to the user

* 9d: the reproduction's project, kept only in the browser's storage, saved as a `.h3d` (File > Save as) into
  `projects/`; the extension's walls and the point tapped copied into `[extension]` of `projects/expectations.toml`
  (a commented template is there); then `cargo test -p h3d-core --test regions` must pass, and fail on `master`
  before this lot if the cause found here is the reproduction's. Until then the cause is the one found by sweeping
  synthetic rooms like those the report describes, not confirmed on the user's walls (roadmap, step 9).

## Corrected

* 9d's row: "the failure seen in the reproduction reproduced first on the user's project". It could not be: the
  reproduction was kept in the browser's storage only (no `.h3d` saved beside its report), and reading that storage
  from the lot's session was refused by its permissions. The cause was found instead on synthetic rooms matching the
  report (walls a few centimetres askew, rooms closed by walls standing on others), kept as the fixture named above.
* 9d: `align.rs`'s outer faces (`outer_side`) read the same union (`regions::walls`), now of grown footprints put
  back: its tests pass unchanged.

## Measured

* `regions::gaps` on the user's imported project (natively, release build): at most 0.8 ms per point on its largest
  level (27 walls), 25 points per level; 6 ms in a debug build.
* 9d against `master` on the user's imported project: 3600 taps over its levels, a room and a floor each, give the
  same regions, every outline simple; their areas within 1.4 × 10⁻⁸ m² of `master`'s, whose crossings of two
  footprints were rounded to the union's grid and now lie where the sides cross.
* `enclosed` on a grid of square rooms (release build): 0.2 ms at 32 walls, 0.9 ms at 128, 6.2 ms at 450.
