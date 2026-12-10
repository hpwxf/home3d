# Step 6 — drawings

Plan: `docs/plan/etape-6-drawings.md`, while the step is open. Decision: journal/D-new-drawings.

## Done

| Lot | Change | Content |
|---|---|---|
| 6a — a plan's sheet, in SVG | its own change, on the line `step-6` | `h3d_core::sheet` (`sheet.rs`): `Paper` (A4 to A1), `Orientation`, `Scale` (1:n, `Scale::USUAL` 1:20 to 1:200), `Layout`, `Title`; `sheet::plan(drawing, layout, north, title)` gives a `Sheet` in paper space (metres on paper, `y` up): the view, the plan's drawing moved there to scale and centred in the room the frame and the title block leave, its families kept, each line's width its family's pen (`sheet::pen`, ISO 128: walls 0.5 mm and filled black, doors and windows, stairs, slab openings and roofs 0.18 mm, the rest 0.13 mm; a line the screen draws two points wide prints two pens wide); the frame in black: its border inside margins of 20 mm on the left and 10 mm elsewhere, the title block (120 mm wide, four rows: the project; the view; the level and the scale; the date and the build), a text too long for its cell cut with an ellipsis (its width estimated as the plan's texts are), a north arrow beside it. A view larger than its room at its scale is refused (`SheetError::TooLarge`, saying both sizes in millimetres). The underlays and the identifiers are not printed (`sheet::printed`). A new crate, `h3d-print`, UI-free: `svg::write(sheet)`, millimetres on paper with `y` down, each family's ink and fill, a fill stroked a hair wide in its own colour so that two walls' fills meet without a seam, pictures not written. `home3d drawing <project> [--level <name>] [--scale 100] [--paper a3] [--portrait] [--date …] -o <file.svg>`: a bundle or a `.lhzd`, the first storey by default, `site` for the site, A3 landscape at 1:100 by default, the date today's in UTC, the build `H3D_VERSION`; another extension refused before anything is read. `h3d-print` among the UI-free crates of `cargo xtask arch` and in the wasm32 clippy step (`CI_STEPS`, `ci.yml`, `AGENTS.md`). Tests: `sheet::tests::a_wall_of_4_m_measures_40_mm_on_a_sheet_at_1_100`, `a_view_too_large_for_its_paper_is_refused`, `the_title_block_names_the_level_and_the_scale`, `a_long_project_name_is_cut_to_its_cell`, `identifiers_and_underlays_are_not_printed`; `h3d-print`'s snapshot `svg__sample_ground_floor_a3_1_100.snap`, read by eye rendered (`rsvg-convert`); `a_free_text_running_past_the_plan_counts_in_the_view_s_size`, `the_north_arrow_points_north`; `svg::tests::a_full_circle_is_written_as_two_halves`; the CLI's `drawing_writes_an_svg` (renamed `drawing_writes_an_svg_or_a_pdf` at 6b). **Reviewed** by a fresh context (a subagent given `docs/plan/review.md`): fixed in the lot: a whole circle (a stair's foot) written by SVG as nothing, its ends one point (now two halves); a free text, sized in metres, counted by its anchor only in the view's size, so a long one at the plan's edge ran into the frame (now by the box its letters take); the north arrow's turn and the underlays left out untested (tests added); a storey named `site` unreachable from `home3d drawing` (a storey's name first); `--date` missing from `AGENTS.md`'s commands. Nothing set aside |
| 6b — PDF | its own change, on the line `step-6` | D-new-drawings' open points on the PDF settled (still proposed: 6d's loops). `h3d-print`'s `pdf::write(sheet)`, behind the crate's feature `pdf`: one page of the paper's size, with `krilla` 0.8.2 (no default feature: no raster images, no shaping); points with `y` down as `krilla`'s page has it; fills in their grey, stroked in it a hair wide (0.1 mm, now the SVG's too, so that two walls' fills meet without a seam at a viewer's zoom); lines in their pen, round ends and joins, dashed 2 mm and 1 mm; arcs as cubic Bézier curves of a quarter turn at most; texts in Ubuntu Light, egui's own font (`epaint_default_fonts`, the Ubuntu Font Licence 1.0, 362 KB, subset by `krilla`; the fixture's plan at 1:50, font included, a PDF of 13.5 KB), its glyphs and advances read with `skrifa` 0.42 (`krilla`'s own; the native app, which `epaint` gives `skrifa` 0.49, will build both at 6f), one glyph a character, centred with the font's advances, turned as the plan's texts. `paper.rs`: what the SVG and the PDF share (a point in millimetres, a size on paper, the baselines of a text's lines). `home3d drawing -o x.pdf` (the command line enables `pdf`); another extension refused, naming `.svg or .pdf`. At the user's choice once the weight was measured (below): **PDF natively only**, the web build exporting SVG; 6f's row and D-new-drawings say so. Tests: `the_pdf_page_is_a3_in_points` (the page box, the font named and embedded), `a4_upright_is_a_page_of_a4`, `pdf::tests::the_page_s_y_runs_down_from_its_top_in_points`, `an_arc_turns_its_way_and_keeps_to_its_circle`, `a_text_turned_a_quarter_counter_clockwise_runs_up_the_page`, the CLI's `drawing_writes_an_svg_or_a_pdf`; the fixture's plan rendered from its PDF and its SVG, compared by eye (the same drawing; the PDF in Ubuntu Light). The ruler's check on paper moved to 6h (see Corrected). **Reviewed** by a fresh context (a subagent given `docs/plan/review.md`), who also rendered a turned text from both writers: fixed in the lot: the ruler's check marked done while not made (moved to 6h, the user's); nothing tested what is drawn on the page (the page's frame, the arcs' direction and pieces, the texts' turn now unit-tested, on functions drawn out of the writer for it); `PdfError`'s docs (a page too large is `krilla`'s refusal; the font's error listed) and the font's cause kept as its source; this row's claims on the PDF's size and on `skrifa`; 6a's test renamed in its row; the seam's widening said under Corrected. Set aside: the weight measured by a probe outside the repository (described below, enough to redo it) |
| 6c — the façades' chained dimensions | its own change, on the line `step-6` | `plan::facade_dimensions(drawing, level, spacing)` (`plan/facades.rs`): the walls' footprints merged (`shapes::union`), the outer contour of each shape turned counter-clockwise, the points where it goes on nearly straight dropped (a turn within a sine of 0.05, about 3°, as walls nearly in line join, D-007; each turn measured from the last point kept, from the sharpest corner, so that a gentle curve keeps points); each side 30 cm long or more a façade; its stops the side's ends and the sides of the openings in the walls whose outer face it is (their axis along it within a sine of 0.05, the opening along its wall, and the wall's outer face within a centimetre of the outline as it runs at both of the opening's sides: both or neither), two stops within 5 mm one; a first row of dimensions through the stops and a second, farther out, of the whole side, or the whole side alone on the first row for a façade without an opening; drawn by `level.rs`'s dimension, drawn out of a measurement's as `dimension_line` (the same extension lines, ticks and value), on the right of the side, outside, tied to no element. `sheet::plan_drawing(level, symbols, scale)`: the plan's drawing and its façades' dimensions, the rows 8 mm apart on paper at every scale; the command line and the print tests use it. `home3d drawing --level` also takes a storey's number from 0 (`import --svg`'s), a storey without a name titled `Storey N` (the user's storeys have none), the error listing them numbered (`a_storey_without_a_name_is_named_by_its_number`, the CLI test). Tests: `plan::facades::tests::each_facade_gets_a_chain_through_its_openings` (a box with a window and a partition: the south chain 2.50, 1.20, 2.50 below the wall's face, its whole 6.20 a row farther, the three other façades once), `the_overall_dimension_matches_the_outer_faces` (the sample: 9.25 and 7.25 twice each), `walls_nearly_in_line_make_one_facade` (a side turning by about 1° halfway: one façade, written after the user's project showed such a side cut in two), `a_long_side_turning_slightly_keeps_its_openings` (two walls of 10 m turning by 2.5°, two windows in the first: both in the chain), `a_level_without_walls_has_no_facade`; `sheet::tests::the_facades_rows_stand_8_mm_apart_on_paper` (1:50 and 1:100); the sample's snapshot updated and rendered by eye. **Reviewed** by a fresh context (a subagent given `docs/plan/review.md`, with a probe of its own): fixed in the lot: on a façade merged across a slight turn, the openings were measured against the façade's straight line, which strays from the walls on long sides (about 20 cm for two walls of 10 m turning 2.5°), and dropped whole or by one side (now against the outline as it runs, both sides or neither; test added); the plan's row and the work outside it said under Corrected; the CLI's comment on the order of `--level`'s readings; figures of the user's house taken out of this file. Left to 6h: walls in a ring with a gap make one open shape whose inner faces are taken for façades (below); a gentle curve dimensioned chord by chord |

## Left to the user

* 6a: the sample's sheet by eye: the walls black, the rooms' outlines thin along the walls' inner faces (drawn as the
  plan draws them; whether a printed plan keeps them is for 6h), the room labels at 12 points.
* 6h (from 6c): the façades' chains beside the user's own measurements: on the sample at 1:100, its measurement of
  9.00 m, 0.8 m under the south wall's axis, writes its value over the south chain's (generated dimensions do not
  avoid the user's).
* 6h (from 6c): the user's storeys drawn at 1:100 (by the command line, locally): one dimension a façade on the upper
  storey; on the ground floor, its many short jogs dimensioned one by one, their values crowding and overlapping:
  whether short sides are left out or grouped, and the user's measurement kept far from the house widening the view,
  to decide at the check. Also from 6c's review: walls in a ring that do not quite meet make one open shape, its inner
  faces then taken for façades, their chains inside the rooms; a curve of short walls dimensioned chord by chord.
* 6h (from 6b): a sheet printed at 100 % from its PDF, a wall measured with a ruler (`home3d drawing <project>
  --scale 50 -o plan.pdf`).

## Corrected

* 6c's row named `align::outer_side` for the outer faces and the sample for its first test: the façades come from the
  walls' footprints merged (their union's outer contour), which needs no storey below, and the first test runs on a
  synthetic box with a window and a partition, the sample on the second. Outside the row, at the user's project
  (storeys without names): `home3d drawing --level` takes a storey's number, an unnamed storey titled by it.

* 6b's ruler check (a sheet printed at 100 %, a wall measured) moved to 6h, the user's check, where sheets are printed
  anyway: the lot closes on its tests and the by-eye comparison of its PDF with its SVG.
* The seam round a fill, 0.05 mm at 6a, is 0.1 mm in both writers: at 0.05 mm a viewer's anti-aliasing still showed a
  light line where two walls' fills meet at a mitre (the SVG rendered at 1 600 pixels for A3); 6a's snapshot changes
  by that width only.

* The step plan's 6b and 6f rows: PDF natively only, at the user's choice after 6b's measurement; the web build
  exports SVG, which Safari prints to a PDF; 6f's checks follow.

* D-new-drawings (proposed): a sheet is not one `plan::Drawing` but the view's drawing in paper space and the frame
  beside it, so that `plan::Family` gains no family for the frame; the pens as built, the underlays and identifiers
  not printed; written in field 3 before the entry lands.

## Measured

* 6a: nothing; the web build is unchanged (`h3d-print` is not in the app until 6f).
* 6b, `krilla`'s weight in a web build (2026-12-10): a probe outside the repository, a `cdylib` for
  `wasm32-unknown-unknown` (`opt-level = "s"`, fat LTO, one codegen unit, as the `web` profile; no `wasm-opt`) drawing
  the sample's ground floor as a sheet, written as SVG or as PDF:

  | | SVG | PDF | the PDF's cost |
  |---|---|---|---|
  | `.wasm` | 547 419 B | 2 525 779 B | 1 978 360 B |
  | gzip -9 | 183 208 B | 870 201 B | 686 993 B |

  Less the font, which the app already holds through egui (361 676 B, 170 539 B compressed): about 1.54 MiB, or
  504 KiB compressed, against an app of 9 537 741 B (`dist/web/home3d_bg.wasm` of `master`): about +17 %. The user
  chose PDF natively only.
