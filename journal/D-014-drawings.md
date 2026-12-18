# D-014 — Drawings for print: sheets derived at export, plans, sections and elevations to scale, SVG and PDF

| | |
|---|---|
| **Identifier** | D-014 |
| **Date** | 2026-12-18 (last revision, [R-new-roofplan](#r-new-roofplan)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Changes** | step 6's plan ([R0](#r0)); lots 6a to 6g; adopted at the user's check, 6h ([R1](#r1)); a section's segments cut at each other's ends, solids meeting joined, at 11c ([R-new-joined](#r-new-joined)); a roof plan, at 11k ([R-new-roofplan](#r-new-roofplan)) |
| **Relations** | D-002 (the core knows no UI; the `Platform` trait; wasm32 first); D-003 (geometry derived, never stored); D-005 (measurements and their bindings); D-006 (the architecture rules, the definition of done); D-007 (the plan's drawing of primitives, sized in metres or output points); D-008 (the solids, tagged by element and surface) |

## 1. Context

Step 6 prints what the app shows: a level's plan to scale, with its dimensions, and the views the app does not have
yet, sections and elevations, on a sheet with a frame and a title block, exported for print and for sharing. The
user's answers (2026-12-10):

* the usual French architectural conventions (NF EN ISO 128 for lines): cut walls heavy and filled (poché), what lies
  beyond thin, chained dimensions outside the façades, a simple title block;
* a first draft: sheets made at export, nothing stored in the project, so that no schema is changed and no layout
  decided before it is needed;
* PDF and SVG; DXF later;
* sections and elevations both, hidden lines removed approximately at first.

What exists:

* the plan of a level as a `plan::Drawing` (D-007): fills with their triangles, lines, arcs, texts and pictures, in
  metres with `y` up, widths and text heights in metres or in output points (1/72 inch on the medium), each tagged by
  family and element; the app paints it with egui, `h3d_lh3d::debug_svg` writes it at a fixed 1:100, not for print;
* the solids of a level (D-008): `solid::Solids`, parts of one surface of one element each, absolute metres, `z` up;
  walls and slabs meant closed, not every part guaranteed so;
* measurements (D-005): two points and an offset, with bindings to elements kept, never solved;
* `Platform::save_file` (D-002), which writes or downloads a project's bundle only, its extension forced.

## 2. Options considered

* **Whether a sheet is stored**:
  * a sheet of the project's own (views placed at their scale, a title block's fields, dimensions on it), as a
    TechDraw page: re-exported after an edit, but a schema change, a layout editor and decisions on what a sheet
    holds before any has been printed;
  * **made at export from the export's settings** (view, level, scale, paper), never stored: fresh after every
    edit, no schema; a stored sheet later keeps these settings and adds to them.
* **What a sheet is to the writers**:
  * each writer (egui preview, SVG, PDF) laying out the view, the frame and the title block itself;
  * **a `plan::Drawing` in paper space**, built once by the core (metres on paper, `y` up; widths and texts in
    points, which are paper points there): every writer paints primitives it already knows.
* **How lines get their weight**:
  * widths chosen in the core per primitive, as on screen: the plan's 1-point hairlines print too light for a cut
    wall and too heavy for a hatch;
  * **a print style by family** (and, in a section, by the cut surface): the pens of ISO 128 (0.13, 0.18, 0.25,
    0.35, 0.5, 0.7 mm), applied when the sheet is made, the screen's style untouched.
* **How a section is cut**:
  * from the parametric elements (a wall's footprint, its heights and openings; a slab's outline and thickness):
    exact, but each kind cut by its own code, roofs and stairs again;
  * **from the solids**: the plane cuts each part's triangles into segments, chained into loops per part, filled
    when closed; one code for every kind, as good as the meshes are closed.
* **What lies beyond the plane** (and an elevation, which is a view without a cut):
  * exact hidden lines: each face, front to back, less the union of the faces before it (`i_overlay`): clean lines,
    costly to write and to run;
  * **the painter's order**: the faces facing the viewer projected, drawn back to front, each filled white with its
    edges drawn where it creases (an angle over about 20°) or ends: right for walls, slabs and roofs that do not
    cross each other; the files hold hidden faces under the visible ones;
  * edges only, nothing hidden: unreadable past one wall.
* **Dimensions**:
  * the user's measurements only, as the plan draws them;
  * **those, and the façades' chained dimensions generated at export** (wall corners and openings' edges along each
    outer face, then the overall length), derived, never stored.
* **Where the writers live**:
  * in `h3d-core`: one crate less, but the PDF crate and its fonts in every build of the core;
  * in `h3d-app`: the command line could not print;
  * **a crate of their own, `h3d-print`**, UI-free, used by the app and the command line.
* **The PDF writer**: `printpdf`; **`krilla`** (on `pdf-writer`, Typst's exporter: fonts subset and embedded, MIT OR
  Apache-2.0); `pdf-writer` alone (the fallback: fonts by hand).
* **The font**: the reader's (SVG naming a family: the texts' widths unknown); **one font embedded in
  `h3d-print`**, the one egui shows, so that the preview and the paper agree.
* **Where a PDF is written** (the user's choice, 2026-12-10, once 6b measured `krilla`'s weight in the web build):
  everywhere, the web build about 1.5 MiB heavier; **natively only**, a browser exporting the SVG, which it prints to
  a PDF itself; `pdf-writer` alone in both, the font's subsetting ours to write.
* **Where a section's line comes from**: stored on its level (a schema change, a mark A–A in the plan); **placed in
  the plan for the session** (two taps and a side), offered by the export window.

## 3. Decision

Settled by step 6's lots and adopted at the user's check (6h, 2026-12-11).

* **Sheets are made at export, never stored** (D-003): `h3d_core::sheet` makes a `Sheet` from a view and a `Layout`
  (a scale, 1:20 to 1:200 usually, any 1:n; a paper, A4 to A1, portrait or landscape), in paper space (metres on
  paper, `y` up, from its bottom-left corner): the view as a `plan::Drawing` moved there to scale, its families kept
  and its widths the print style's; the frame as primitives in black: a border inside margins of 20 mm on the left
  (ISO 5457) and 10 mm elsewhere, the title block in its bottom right corner (the project, the view's title, its level,
  the scale, the date the caller gives, the build, D-012), a north arrow beside it. The view is centred in the room
  the frame and the title block leave, a free text counted by the box its letters take; a view too large for it at
  its scale is refused, saying by how much. The
  underlays and the identifiers are not printed.
* **A print style by family and cut surface** (`sheet::pen`), ISO 128's pens, for what the screen draws a point wide
  (a line twice as wide prints twice as wide): walls 0.5 mm and filled black (poché); doors and windows, stairs, slab
  openings and roofs 0.18 mm; rooms, objects, dimensions and texts 0.13 mm; nothing else filled; everything in black
  (to tune at the user's check). Cut slabs and roofs, in a section, filled grey. The screen's style is untouched; a
  `plan::Primitive` gains no field unless a hatch is wanted (then D-007 is revised).
* **Views**:
  * a level's plan: its drawing (D-007), its stairs whole for now: cutting them at a height needs a stair's riser
    height in the plan's drawing (the roadmap's step 6 row);
  * a **section** (`section::drawing`, `sheet::section_drawing`): a vertical plane by two points in plan, looking
    to the left of the first to the second (the first on the paper's left), within a depth or not, cutting the
    solids of every level (`solid::project`), each element's parts together: each triangle's segment directed so
    that its solid lies on its left, an edge on the plane counted only when triangles on both sides have it (a solid
    touching the plane by a face is not cut), opposite pairs cancelled, once each cut at the others' ends lying on it
    ([R-new-joined](#r-new-joined)); the pieces of walls, or of slabs, left open where they meet joined, as one solid
    (a roof and its slope windows' linings); the segments chained into loops (on a
    micrometre grid) and merged as they turn (`shapes::wound`: holes kept), walls filled black, slabs, roofs and
    stairs grey, what does not close drawn as lines each once (an imported roof's faces, which LH3D gives open);
    rooms' floors and meshes outlined thin; beyond the plane, each part's faces turned to the viewer clipped to what
    is seen, merged plane by plane (a mesh's part whole, as its outline), filled white and outlined, far first by
    their nearest corner, then their mean distance (the painter's order: an eave before a wall over it); each storey's floor marked with its elevation (+0.00) at the left; its families
    `Family::SECTION` (D-007);
  * an **elevation** (`section::elevation`, `sheet::elevation_drawing`): the same view without a cut, looking along
    any direction in plan (the plan's axis nearest a point of the compass, so that the house stands square on the
    paper; square to a wall chosen), from a plane a metre before the nearest corner; titled by the point of the
    compass it faces, to the nearest of eight, the project's north given (`section::wind`), the model's frame
    untouched (D-005); the ground a heavy line at the project's zero; the storeys' level marks;
  * the site's elements (fences, trees, cars, which may stand far before or beyond the house) in a section or an
    elevation only when asked;
  * a **roof plan** (`roof_plan::drawing`, `sheet::roof_plan_drawing`; [R-new-roofplan](#r-new-roofplan)): the tops
    of the project's roofs, of every level, seen from above, their families `Family::Roofs`: each roof's top as
    generated alone, its faces in one plane merged, its edges drawn (the eaves and gables, its ridges and hips, the
    holes of its windows), and where another roof cut it ([D-008](D-008-3d-geometry-and-rendering.md)), its valley;
    an edge's part under another roof's top dashed: the part of a roof another took, or a roof under another's
    eaves, or under a roof keeping LH3D's faces, which nothing joins; north as a plan's;
* **Dimensions**: the user's measurements as drawn; on a plan's sheet, the façades' chained dimensions generated
  (`plan::facade_dimensions`, `sheet::plan_drawing`): a façade is a straight side of the outer outline of the walls
  merged; its first row runs corner to corner through the sides of the openings of the walls whose outer face it is,
  its second the whole side; a façade without an opening gets its whole side once; the rows 8 mm apart on paper at
  every scale, tied to no element.
* **Writers in `h3d-print`**: SVG of our own, everywhere; PDF with `krilla`, behind the crate's feature `pdf`, built
  natively only (the command line; the native app). Its texts in Ubuntu Light, egui's own font
  (`epaint_default_fonts`, the Ubuntu Font Licence 1.0), subset and embedded, centred with the font's advances; one
  glyph a character, no shaping. `h3d-print` joins the UI-free crates of `cargo xtask arch` and the wasm32 clippy step
  (`CI_STEPS`, `ci.yml` and `AGENTS.md` together, D-006), without its feature.
* **The app**: File > Export drawing… (`app/exporting.rs`, D-010), a window choosing the view (the level shown's
  plan, a section line placed in the plan for the session by two taps, an elevation by a point of the compass or
  square to the wall selected, the roof plan), the scale, the paper, the site's elements and the format, with the sheet's preview
  painted as printed (`Painting`'s print mode: the pens' greys, paper points scaled); the platform writes it
  (`Platform::export_file`: a file chosen natively, a download of the format's media type in a browser,
  `Delivery::Exported`, the project's Save untouched), PDF where it says it can (`Capabilities::pdf`,
  `Platform::write_pdf`, natively: `h3d-print`'s feature `pdf` on the native target only), dated by its clock
  (`Platform::now`); SVG everywhere (D-002: a native-only feature adds, never is required).

## 4. Why

* **Sheets made at export rather than stored**: a first draft prints today's model without deciding what a sheet
  holds; nothing is lost, since a stored sheet later starts from the same settings.
* **A drawing in paper space rather than a layout per writer**: the preview, the SVG and the PDF agree by
  construction, and tests read one value.
* **A print style rather than the screen's widths**: paper needs pens a hairline cannot give; the screen keeps its
  look.
* **Sections cut from the solids rather than from the elements**: one code for walls, slabs, roofs and stairs, which
  the solids already join and cut by their openings.
* **The painter's order rather than exact hidden lines**: PDF and SVG paint over, so it reads right for a house's
  solids at a fraction of the work; DXF, which needs lines alone, is not wanted yet.
* **Chained dimensions generated rather than drawn by hand**: they are the convention of a plan and follow every
  edit without bindings to solve.
* **A crate of its own rather than the core or the app**: the core stays light, and the command line prints too.
* **`krilla` rather than `printpdf` or `pdf-writer` alone**: fonts subset and embedded, maintained for Typst.
* **A PDF natively only rather than everywhere**: `krilla` builds for wasm32 but adds about 1.5 MiB (500 KiB
  compressed) to a web build of 9.5 MB, the font aside; a browser prints the SVG to a PDF itself.
* **An embedded font rather than the reader's**: texts are centred with known widths, and the paper looks as the
  preview; egui's own font costs the native app nothing more.
* **Section lines for the session rather than stored**: no schema change in a first draft.

## 5. What would change our mind

* Sheets edited after export by hand, or several views to a sheet: a stored sheet.
* Faces crossing each other in a section or an elevation drawn wrong, or files too large: exact hidden lines.
* A DXF asked for (by whoever takes the drawings into a CAD tool): lines alone, so exact hidden lines first.
* A PDF wanted from the iPad without the browser's printing: `krilla` in the web build, loaded on demand, or
  `pdf-writer` alone.
* Section lines wanted again from one session to the next: stored on their level, with their mark in the plan.

## Revisions

<a id="r0"></a>
### R0 — 2026-12-10

Proposed with step 6's plan: sheets made at export from a view, a scale and a paper, as a drawing in paper space;
a print style of ISO 128's pens; plans, sections cut from the solids and elevations, beyond the cut in the painter's
order; the façades' chained dimensions generated; SVG and PDF (`krilla`) written by a crate of their own,
`h3d-print`; an export window in the app.

<a id="r1"></a>
### R1 — 2026-12-11

Adopted at the user's check (6h), as built by lots 6a to 6g: PDF natively only, after 6b measured its writer's weight
in the web build; sections cut element by element, their holes kept, a solid touching the plane not cut (6d's
review); elevations titled by the compass; the painter's order by each face's nearest corner (6e's review); the app's
export window (6f). What the check left to look at is in the roadmap's "after 6" row.

<a id="r-new-joined"></a>
### R-new-joined — 2026-12-16

Lot 11c, on the user's roofs generated: a face between two pieces of one wall (a wall cut along a roof's edge, its
strip under the roof lower) is triangulated differently on either side, so its segments did not pair and cancel;
each segment is now cut at the ends of the others lying on it first. A roof's hole for a window on its slope is
closed by the window's lining, a part of the window's: the pieces of walls, or of slabs, left open where they meet
are joined, as one solid, named after the one with the most segments.

<a id="r-new-roofplan"></a>
### R-new-roofplan — 2026-12-18

Lot 11k, asked at 11i: once roofs meeting are joined, the level's plan, which dashes each roof's outline, no longer says
where they meet nor what one hides of another. A roof plan draws the project's roofs from above, as a roofer's plan
does: each roof's top generated alone gives its lines (faces in one plane merged first, so that only a crease or an end
is a line; an edge's pieces along one line merged), and the valleys are the edges another roof cut it along. A line's
part is dashed where it lies in the region another roof took from it, with no tolerance, or where another roof's top
passes over it by more than a millimetre (two roofs not joined: one under the other's eaves, or one keeping LH3D's
faces, whose top is its faces facing up that no face of its own covers); a line under its own roof's top is no line of
the top and is not drawn. The roofs the levels hide are left out, as in 3D. The holes of a slope's windows are lines of
its top, dashed where another roof took their slope, though the 3D view no longer draws those windows: the plan says
what lies hidden. The app shows it in the plan's pane, chosen in the View menu, the level's plan put back when it is
unticked or when an underlay's placing begins; nothing in it is tapped, the edit mode closing and the selection
forgotten as it shows (the 3D view still selects). It prints as any view: File > Export drawing…'s Roof plan, `home3d
drawing --roof-plan`.
