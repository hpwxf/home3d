# Step 6 — drawings

The plan of step 6, alive while the step is open (journal/D-001). Lots done move to
`docs/plan/avancement/etape-6.md`. Opened 2026-12-10 on the line `step-6` (`../home3d-6`), while step 10 runs on
`step-10`.

## Goal

What the app shows, printed to scale, and what it does not show yet: a level's plan with its dimensions, sections
and elevations, each on a sheet with a frame and a title block, exported as PDF and SVG, by the app (natively and in
a browser) and by the command line. A first draft (the user, 2026-12-10): sheets made at export, nothing stored in
the project, no schema change; the usual French conventions; DXF later. The decision is
journal/D-new-drawings, proposed until its open points are settled here.

## The user's answers (2026-12-10)

* **Conventions**: the usual French architectural ones (NF EN ISO 128 for lines): cut walls heavy and filled (poché),
  what lies beyond thin, the façades' chained dimensions outside, a simple title block.
* **Sheets**: made at export from the export's settings, never stored; stored sheets, if wanted, later.
* **Formats**: PDF and SVG; DXF to the roadmap's "later".
* **Views**: sections and elevations both; hidden lines by the painter's order first, exact ones later if needed.

## What exists

* `plan::drawing(level, symbols)` (`plan/level.rs`) gives a level's `plan::Drawing` (D-007): `Fill`, `Line`, `Arc`,
  `Text`, `Image`, in metres with `y` up, widths and text heights as `Size::Metres` or `Size::Points`, each tagged by
  `Family` and element. The app's `painting.rs` paints it with a colour per family; `h3d_lh3d::debug_svg` writes it
  at a fixed 1:100, "not a drawing for print".
* `solid::level`, `solid::project` (D-008) give `Solids`: parts of one surface (`Surface`) of one element, absolute
  metres, `z` up; walls and slabs are meant closed (`Mesh::is_closed`). No plane cut exists.
* `Measurement` (D-005): two points, an offset, `bindings` kept from LH3D (`isBoundToElement`,
  `measurementPointIndex`), never solved: an edit leaves the points where they are (D-009). What a point index
  means for each kind of element is not yet observed (`docs/lh3d-format.md`).
* `Platform::save_file` (`platform.rs`) writes or downloads a project's bundle, its extension forced; the web's
  download is typed `application/octet-stream`.
* The File menu (`app/menus.rs`) has no export of a drawing. `home3d` (`h3d-cli`) has `import --svg` (the debug SVG)
  and `info`.
* Crates in view (`docs/research/similar-projects.md`): `krilla` for PDF, `i_overlay` for the cuts' booleans if
  wanted.

## Lines

One line, `step-6`, its lots in order; 6c, 6d and 6g depend on 6a only and may become lines of their own if the user
wants them in parallel. Step 10's line (`step-10`) changes the roofs' tool and generator and adds gables' walls; this
step reads the solids without changing them. Files both lines touch, text only: `app/menus.rs`, `Cargo.toml` and
`Cargo.lock`, `AGENTS.md`'s layout table, `journal/README.md`'s index, `docs/GLOSSARY.md`, `docs/ui.md`,
`docs/plan/roadmap.md`, `PLAN.md`; the line that lands second pays the merge (`AGENTS.md`, "Parallel work").

## Lots

| Lot | Content | Depends on | Done when |
|---|---|---|---|
| **6a** | **a plan's sheet, in SVG** (`h3d-core`'s `sheet`, a new crate `h3d-print`, `h3d-cli`): `Sheet` from a view, a scale (1:20, 1:50, 1:100, 1:200) and a paper (A4 to A1, portrait or landscape), as a `plan::Drawing` in paper space: the frame, the view placed to scale and centred, the title block (project, view's title, level, scale, date, north, build identifier); a view too large refused, saying by how much; the print style (ISO 128's pens by family); `h3d-print`'s SVG writer; `home3d drawing <project> --level <name> --scale 100 --paper a3 [--portrait] -o <file.svg>`. `h3d-print` in `cargo xtask arch`'s UI-free crates and in the wasm32 clippy step (`CI_STEPS`, `ci.yml`, `AGENTS.md` together). `AGENTS.md`'s layout and commands | — | core tests `a_wall_of_4_m_measures_40_mm_on_a_sheet_at_1_100`, `a_view_too_large_for_its_paper_is_refused`, `the_title_block_names_the_level_and_the_scale`; insta snapshot `sample_ground_floor_a3_1_100.svg` (`h3d-print`); CLI test `drawing_writes_an_svg` (now `drawing_writes_an_svg_or_a_pdf`) |
| **6b** | **PDF** (`h3d-print`): `krilla`, the font embedded (its choice and licence recorded; the one egui shows by default); built for wasm32; the size it adds to the web build, in the progress file. D-new-drawings' first open points settled: at the user's choice (2026-12-10), PDF natively only, behind `h3d-print`'s feature `pdf` | 6a | tests `the_pdf_page_is_a3_in_points` (the page box read back), `a4_upright_is_a_page_of_a4`; `home3d drawing -o x.pdf` CLI test; the page's frame, arcs and turned texts by unit tests; printed at 100 %, a wall measured with a ruler, recorded at 6h |
| **6c** | **the façades' chained dimensions** (core, derived at export): along each outer face of the level's outer walls (`align::outer_side`), a chain through its corners and its openings' edges, then the overall length, outside the walls, on the plan's sheet; never stored | 6a | core tests on `sample`: `each_facade_gets_a_chain_through_its_openings`, `the_overall_dimension_matches_the_outer_faces`; snapshot updated |
| **6d** | **sections** (core `section`): a vertical plane (two points in plan, the side looked at, a depth) cutting `Solids` part by part, segments chained into loops (a tolerance at the meshes' noise), filled by the cut surface's style when closed, lines otherwise; beyond the plane, faces facing the viewer projected and drawn back to front, filled white, their creases and outlines drawn; level marks (+0.00) for each storey's floor; the stairs' cut height in plan fixed here (D-007) | 6a | core tests `a_section_through_a_wall_gives_its_thickness_and_height`, `a_slab_cut_is_closed`, `a_window_cut_leaves_its_sill_and_head`; on the user's project (skips without `projects/`): every wall and slab a section crosses gives closed loops; snapshot `sample_section_a3_1_50.svg` |
| **6e** | **elevations**: 6d's view without a cut, from `±x`, `±y` or square to a wall chosen; a ground line, the level marks | 6d | core test `an_elevation_shows_a_window_at_its_sill_and_size`; snapshot `sample_elevation_south_a3_1_100.svg` |
| **6f** | **the app** (`app/exporting.rs`, `app/menus.rs`, `platform.rs`): File > Export drawing…, a window choosing the view (a level's plan, a section, an elevation, by a point of the compass or square to a wall selected), the level, the scale, the paper and the format, the sheet's preview painted by `painting.rs`, the refusal of a view too large said; a section line placed in the plan by two taps and a side, kept for the session, named A, B…; `Platform::save_file` given the extension and the media type (native: a dialog filtered to it; web: a download typed `image/svg+xml`); PDF offered where the platform says it writes one (natively: `h3d-print`'s feature `pdf` on the native target only), SVG everywhere. D-010 revised (the menu), `docs/ui.md` | 6b, 6d, 6e | UI tests `export_drawing_saves_a_pdf_of_the_level_shown`, `a_platform_without_pdf_offers_svg_only`, `a_section_line_placed_in_the_plan_is_offered_for_export`, `a_view_too_large_says_so_in_the_export_window`; the web build on the iPad: an SVG downloaded, printed to a PDF by Safari, recorded |
| **6g** | **measurements following what they are bound to** (`edit/follow.rs`): a measurement's end bound to a wall follows it when the wall is moved, once the point indices of LH3D's `measurementPointIndex` for a wall are observed on the user's project and written in `docs/lh3d-format.md`; if they cannot be, the lot is routed to the roadmap. D-009 revised | 6a | core test `a_measurement_bound_to_a_wall_follows_it_when_moved` |
| **6h** | **the user's check**: the user's project, each storey on A3 at 1:50 (or 1:100 when too large), a section through the stair, the four elevations, printed and compared with LH3D's views and the house, a wall of a sheet printed at 100 % from its PDF measured with a ruler (6b's check); what is left routed to the roadmap; D-new-drawings adopted, or revised | 6a–6g | recorded in the progress file |

## Reserves treated here

From the roadmap's step 6 row: sheets with scale and title block; dimensions bound to the elements they measure
(6c generates the façades' and 6g makes bound ones follow walls); plan, elevation and section by cutting the 3D model
with a plane; PDF and SVG export (DXF moved to "later"). From D-007: the stairs' cut height in plan (6d; not done there, routed to the roadmap's step 6 row: a plan's drawing knows no riser height).

## Risks

* **`krilla` too large for the web build**: measured at 6b (about 1.5 MiB); PDF natively only, at the user's choice,
  the web build exporting SVG (D-new-drawings).
* **Open meshes**: a part whose cut does not close is drawn as lines, not filled; 6d's test on the user's project
  counts them.
* **The painter's order wrong** where parts cross each other (an object through a wall, a roof into a wall): accepted
  in a first draft; exact hidden lines are a later step's, with DXF.
* **Section lines lost on reload**: accepted; stored on their level later if wanted (D-new-drawings, field 5).
* **The title block's text too long for its cells** (a project's name): laid out with the font's advances, cut with an
  ellipsis.
