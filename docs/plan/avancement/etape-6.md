# Step 6 — drawings

Plan: `docs/plan/etape-6-drawings.md`, while the step is open. Decision: journal/D-new-drawings.

## Done

| Lot | Change | Content |
|---|---|---|
| 6a — a plan's sheet, in SVG | its own change, on the line `step-6` | `h3d_core::sheet` (`sheet.rs`): `Paper` (A4 to A1), `Orientation`, `Scale` (1:n, `Scale::USUAL` 1:20 to 1:200), `Layout`, `Title`; `sheet::plan(drawing, layout, north, title)` gives a `Sheet` in paper space (metres on paper, `y` up): the view, the plan's drawing moved there to scale and centred in the room the frame and the title block leave, its families kept, each line's width its family's pen (`sheet::pen`, ISO 128: walls 0.5 mm and filled black, doors and windows, stairs, slab openings and roofs 0.18 mm, the rest 0.13 mm; a line the screen draws two points wide prints two pens wide); the frame in black: its border inside margins of 20 mm on the left and 10 mm elsewhere, the title block (120 mm wide, four rows: the project; the view; the level and the scale; the date and the build), a text too long for its cell cut with an ellipsis (its width estimated as the plan's texts are), a north arrow beside it. A view larger than its room at its scale is refused (`SheetError::TooLarge`, saying both sizes in millimetres). The underlays and the identifiers are not printed (`sheet::printed`). A new crate, `h3d-print`, UI-free: `svg::write(sheet)`, millimetres on paper with `y` down, each family's ink and fill, a fill stroked a hair wide in its own colour so that two walls' fills meet without a seam, pictures not written. `home3d drawing <project> [--level <name>] [--scale 100] [--paper a3] [--portrait] [--date …] -o <file.svg>`: a bundle or a `.lhzd`, the first storey by default, `site` for the site, A3 landscape at 1:100 by default, the date today's in UTC, the build `H3D_VERSION`; another extension refused before anything is read. `h3d-print` among the UI-free crates of `cargo xtask arch` and in the wasm32 clippy step (`CI_STEPS`, `ci.yml`, `AGENTS.md`). Tests: `sheet::tests::a_wall_of_4_m_measures_40_mm_on_a_sheet_at_1_100`, `a_view_too_large_for_its_paper_is_refused`, `the_title_block_names_the_level_and_the_scale`, `a_long_project_name_is_cut_to_its_cell`, `identifiers_and_underlays_are_not_printed`; `h3d-print`'s snapshot `svg__sample_ground_floor_a3_1_100.snap`, read by eye rendered (`rsvg-convert`); `a_free_text_running_past_the_plan_counts_in_the_view_s_size`, `the_north_arrow_points_north`; `svg::tests::a_full_circle_is_written_as_two_halves`; the CLI's `drawing_writes_an_svg`. **Reviewed** by a fresh context (a subagent given `docs/plan/review.md`): fixed in the lot: a whole circle (a stair's foot) written by SVG as nothing, its ends one point (now two halves); a free text, sized in metres, counted by its anchor only in the view's size, so a long one at the plan's edge ran into the frame (now by the box its letters take); the north arrow's turn and the underlays left out untested (tests added); a storey named `site` unreachable from `home3d drawing` (a storey's name first); `--date` missing from `AGENTS.md`'s commands. Nothing set aside |

## Left to the user

* 6a: the sample's sheet by eye: the walls black, the rooms' outlines thin along the walls' inner faces (drawn as the
  plan draws them; whether a printed plan keeps them is for 6h), the room labels at 12 points.

## Corrected

* D-new-drawings (proposed): a sheet is not one `plan::Drawing` but the view's drawing in paper space and the frame
  beside it, so that `plan::Family` gains no family for the frame; the pens as built, the underlays and identifiers
  not printed; written in field 3 before the entry lands.

## Measured

Nothing in 6a: the web build is unchanged (`h3d-print` is not in the app until 6f).
