# D-007 — Plan geometry and drawing: derived in the core as a drawing of primitives, painted by each front end

| | |
|---|---|
| **Identifier** | D-007 |
| **Date** | 2026-12-10 (last revision, [R-new-sectionfamilies](#r-new-sectionfamilies)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Changes** | lot 2a; the code from 2b; joins as LH3D makes them at 2b ([R1](#r1)); underlays and text anchors in the drawing at 2c ([R2](#r2)); files through an inbox at 2e ([R3](#r3)); selection at 2f ([R4](#r4)); door and window symbols in two conventions at 2d ([R5](#r5)); a wall's fill cut by its neighbours' openings at 3c ([R6](#r6)); underlays with mipmaps at 3h ([R7](#r7)); panels at 3l ([R8](#r8)); roof windows at 4d ([R9](#r9)); a sectional door's symbol at step 9's G2 ([R10](#r10)); stairs at 9m ([R11](#r11)); a split level's risers at 9x ([R12](#r12)); free texts drawn and selected at 9q ([R13](#r13)); the drawing's layers named families, at 9za ([R14](#r14)); the desktop's dialogs as sheets on macOS, after a crash ([R15](#r15)); a section's families, at 6d ([R-new-sectionfamilies](#r-new-sectionfamilies)) |
| **Relations** | D-002 (the core knows no UI; the renderer keeps to WebGL2; the `Platform` trait); D-003 (geometry derived, never stored); D-005 (the elements a plan is derived from; joins derived from geometry); `docs/plan/avancement/etape-2.md` (the step) |

## 1. Context

Step 2 shows each storey's plan in the app, as LH3D draws it: walls joined at their corners and merged, openings cut
with their door and window symbols, rooms with their names and areas, dimension lines, objects, the scanned underlay
beneath, north. The same plan will be printed at step 6 (PDF, SVG, DXF) and cut into sections later; the debug SVG
of step 1 already draws a level, without joins.

What the model gives (D-005): wall axes with a centred thickness, openings as a position and an outline along their
wall, rooms as polygons, measurements as two points and an offset, objects as a position, a rotation and a size,
underlays as a picture and its rectangle. Joins are not stored: they come from geometry. Since: a room's floor
raised or lowered within its storey (D-005), whose step a plan shows ([R12](#r12)).

What the drawing must handle:

* walls meeting at a point (L, Y, X), an end on another wall (T), walls of different thicknesses;
* a level's walls drawn as one filled outline with holes (the rooms), concave, cut by openings;
* text that stays readable at every zoom (room names and areas, dimension values);
* underlay pictures of a few megapixels (the user's are about 3300 × 2300 px), on an iPad whose WebGL2 may limit a
  texture's side to 4096 px;
* a project reaching the app: no path in a browser, only the bytes the file picker hands over.

## 2. Options considered

**Where plan geometry is computed:**

* in the app, with egui's shapes;
* **in the core, as plain geometry** (`f64` polygons, lines, arcs, text anchors) that every front end draws: the app
  with egui, the debug SVG now, the print exports at step 6.

**What the core hands over:**

* finished polygons per element, each front end deciding how to draw them;
* **a drawing**: a list of primitives (filled shapes with holes, polylines, arcs, text) tagged with their family and
  their element, plus the triangles of the filled shapes;
* draw calls on a trait the front end implements (a canvas).

**Wall joins:**

* LH3D's corner points (`wallConnect`), read at import;
* **derived**: nodes found from geometry (ends close to each other; an end on another wall), faces intersected around
  each node;
* a full straight skeleton of the walls' axes.

**Polygon booleans (merging walls, cutting openings):**

* `geo` (its boolean operations are built on `i_overlay`), carrying the geospatial types and their dependencies;
* **`i_overlay`** directly: robust union and difference on `f64` contours with holes, an integer core;
* `cavalier_contours` (offsets and booleans of polylines with arcs);
* our own clipper.

**Triangulation of filled shapes** (egui fills convex shapes only):

* `earcutr`, a port of earcut: fast, not robust on touching holes;
* `spade`, a constrained Delaunay library, which needs the constraints prepared;
* **`i_triangle`**, from the same authors as `i_overlay`, which takes its output as is (holes, touching contours).

**Room label anchors:** the centre of the bounding box (the debug SVG); the centroid; **the pole of inaccessibility**
(the inner point farthest from the outline), which stays inside L-shaped and U-shaped rooms.

**Drawing in the app:**

* **egui's painter**: meshes of triangles, lines, text, in the plan view's rectangle;
* our `wgpu` pipeline in a paint callback, as the 3D view.

**Underlay pictures:** decoded by `image` (PNG and JPEG only); `png` alone; egui's image loaders (`egui_extras`).

**Opening a file:**

* `rfd` on every platform (native dialogs; on the web, a file input);
* our own file input through `web-sys` on the web, `rfd` on the desktop;
* drag and drop only.

## 3. Decision

* **Plan geometry is derived in `h3d-core`**, in a `plan` module, from a level and the convention of its symbols
  ([R5](#r5)), nothing else: no egui, no `wgpu`.
  It is recomputed when the level changes and cached by the front end; nothing of it is stored (D-003).
* **The core hands over a drawing**: `plan::Drawing`, a list of primitives in plan coordinates (metres, `y` up):
  * `Fill`: a shape (an outline and its holes) and its triangles;
  * `Line`: a polyline, solid or dashed, with a width in metres or in output points (hairlines);
  * `Arc`: a centre, a radius, a start angle from `+x` and a sweep, counter-clockwise when positive (door swings);
  * `Text`: a point, a string of one or more lines, a height in metres or in output points, a rotation, and how it
    sits on its point (centred, or its bottom on it) ([R2](#r2)); a free text's in metres, so that it keeps its size
    beside what it names at every zoom and print scale; labels' in points. The height is a line's, the font's em: a
    free text's capitals stand as high as the model's size, its lines `size / 0.7` high (`plan::CAP_HEIGHT`); a line
    under 4 output points (`plan::LEAST_TEXT`) is neither drawn nor hit ([R13](#r13));
  * `Image`: a picture of the bundle under its rectangle, rotated, with its opacity (underlays) ([R2](#r2)).

  An **output point** is 1/72 inch on the medium that shows the drawing: a point on paper at print, a point of the
  UI on screen. It is not a pixel: the core knows no screen (D-002).

  Each primitive carries its **family** ([R14](#r14), a layer until then) (underlays, rooms,
  slab openings, stairs ([R11](#r11)), walls, openings, objects, roofs with their panels' and windows' solid outlines ([R8](#r8), [R9](#r9)), dimensions, free texts
  ([R13](#r13)), identifiers, bottom first; `Family::ALL`), a section's three after them (what lies beyond the
  cut, the walls cut, the slabs cut; `Family::SECTION`, D-new-drawings,
  [R-new-sectionfamilies](#r-new-sectionfamilies)) and the
  `Id` of its element, for the families shown and for selection. Colours are chosen by the front end from the family;
  widths and text heights belong to the drawing. The debug SVG is redrawn from it (2c); the print exports of step 6
  start from it.
* **Wall joins are derived** (D-005), in `plan::joins`, by the rules LH3D applies, as measured on the user's project
  ([R1](#r1)):
  * a **node** gathers wall ends closer than half the thicker wall, so an end drawn to the other wall's face, or
    anywhere inside it, joins; two free ends also join when their axes cross within a thickness of both (an L whose
    walls overshoot each other); the nearest ends join first, and a node never takes both ends of one wall;
  * at a node, walls are sorted by angle and each pair of neighbours' facing sides are intersected, giving the corner
    points (L, Y, X); a node of three walls or more also gives each wall the node's centre, so the footprints tile;
  * a wall running through a node (the node within its thickness, away from its ends) takes part as two rays that
    are not cut: the ends there are trimmed at its face (a **T**);
  * walls nearly in line (within about 3°, a sine of 0.05) meet where their faces cross if that lies along both
    walls (a long, thin mitre); otherwise they share a corner on the inner of the two faces, the thicker end
    narrowing to the thinner wall;
  * other sides meeting farther from the node than twice the thicker wall's thickness (a very acute angle) are cut
    square;
  * a side whose two corners have passed each other (mitres from both ends of a short wall reaching across, on the
    same face) is cut square at both ends, so every footprint is a simple polygon; LH3D leaves such sides crossed,
    and its corners are untangled the same way before they are compared with ours;
  * each wall gets its **footprint**, a polygon; LH3D's corners (`wallConnect`) are read by the importer for
    diagnosis only (`h3d_lh3d::joins`, reported by `home3d import`), never kept in the model.
* **Booleans with `i_overlay`, triangles with `i_triangle`** (both MIT or Apache-2.0, pure Rust, wasm32 clean; a
    spike merged four walls, cut a door and triangulated the result, with errors below 10 nm). Openings are cut from
  the footprints: each wall's by its own openings, a little beyond its faces, and by its neighbours', between their
  walls' faces ([R6](#r6)); a level's footprints are merged into shapes with holes; each shape is triangulated in the core.
* **Door and window symbols are drawn by the core**, on the openings' family, tied to their opening, in the
  convention the front end chooses (`plan::Symbols`) ([R5](#r5)):
  * **French** (the default): each leaf drawn open at right angles from its hinges, on the side it opens to, and
    the quarter circle it sweeps, thin for a window; a window's glazing as a double line in the middle of the wall,
    its frame closing the wall's faces; sliding leaves as two panels in the wall; a bare opening's jambs;
  * **LH3D's look**: the opening framed across the wall; a door's leaves as thin panels and their arcs, or sliding
    panels; a window's glazing as one line, a mullion between its leaves, no swing, as LH3D draws them;
  * in both, a **sectional door** (D-005) as its leaf closed on the wall's face it runs up to, and, dashed, the
    outline of where it lies open under the ceiling, as wide as the opening and as deep into the room as the door is
    high, drawn and hidden with the door but no way to select it (an item's `selects`: neither a tap nor a rectangle
    finds the door by it) ([R10](#r10)).

  Each element's short identifier (`Id::short`, the end of its UUID) is drawn on a family of its own, hidden by
  default in the app, for the user to point at an element.
* **A stair is drawn by the core** on the stairs' family ([R11](#r11)): what it covers filled
  (its flights, its landing, a U's well), each flight's and landing's outline, a line at each riser between, and its
  way up through the middle of its flights and across its landing, from a dot at its foot to an arrow at its top;
  whole, as seen from above, with no cut line where a plan's cutting height would cross it (step 6's sections and
  prints decide that height). What it covers is the void it opens in the floor it reaches (D-008); the plan of the
  storey above does not draw that void yet.
* **Room labels at the pole of inaccessibility**, our own short implementation (grid refinement), with the room's
  name and area, and its floor offset after the area where it has one ([R12](#r12)).
* **A split level's risers** ([R12](#r12)) on the rooms' family, each a line of 2 points along the edge of a room's
  floor or of a doorway, on its face towards the lower floor (D-005, `h3d_core::floors::risers`), tied to its room: heavier than the room's outline it runs along, selecting the
  room. No arrow up nor height written on it: the offsets in the labels say which side is higher.
* **Dimension marks** are built in the core: extension lines, the dimension line at its offset, ticks, the value as
  text centred above the line, rotated with it and kept upright.
* **The app draws with egui's painter**: triangles as an `egui::Mesh`, lines and arcs as paths, text as galleys,
  transformed from plan to screen each frame; sizes in output points stay constant while zooming. Underlays
  are `Image` items, painted as textures. The north arrow is the front end's, from the project's north (D-005):
  the drawing is a level's, and north belongs to the project.
* **Underlays are decoded by `image`**, with only its PNG and JPEG decoders, in the app, and downscaled at load to
  egui's `max_texture_side` when larger; their mipmaps are made on the CPU by successive halving (each pixel the
  mean of those under it, premultiplied by alpha as egui blends, in the picture's sRGB-encoded values as egui's
  plain `Rgba8Unorm` texture filters them), uploaded with the picture into a texture of our own and registered with
  egui's renderer with a sampler that filters across them, egui painting the underlay as before ([R7](#r7)).
* **Files reach the app through the `Platform` trait** (D-002): `pick_file`, with `rfd` on the desktop and on the
  web, and dropped files (egui's `dropped_files`) deliver a file's name and bytes, or why it could not be read, into
  an inbox the app reads at each frame ([R3](#r3)): the browser answers later; on macOS the desktop's dialog is a
  sheet on the app's window, which keeps it from input, its answer awaited on a thread of its own; elsewhere the
  desktop's dialog is modal and holds the frame while it is open ([R15](#r15)). A `.lhzd` is
  imported in the app, on bytes (D-005), and its report is shown.
* **Selection** is a query on the drawing (`Drawing::hit`): the topmost item tied to an element whose fill holds
  the tapped point, or whose fill or line passes within a tolerance of it (metres, from a few points at the current
  scale), on a family shown ([R4](#r4)); a text sized in metres (a free text) within the box its letters take,
  estimated, the core knowing no font: a letter 0.6 of a line's height wide, a wide glyph (CJK) an em, a combining
  mark nothing; at the scale the front end shows it (`Drawing::hit_at`), a text too small to be drawn is not hit; a
  label in points is not hit, the element it names being under it ([R13](#r13)).
* **Free texts** are drawn on their family, over the dimensions, centred on their point, turned as the model says and
  kept upright as a dimension's value is ([R13](#r13)).

## 4. Why

* **In the core rather than in the app.** The plan must also be printed (step 6), drawn as SVG and tested without a
  screen; egui would tie it to one front end and keep it out of reach of the exports.
* **A drawing of primitives rather than polygons per element or a canvas trait.** Symbols, dimension marks and labels
  are layout decisions that must look the same on screen and on paper: per-element polygons would push them into
  every front end. A canvas trait would make the drawing invisible to tests; a list of primitives can be inspected
  and compared.
* **Widths and text heights in the drawing, in output points.** A hairline and a label are layout decisions, the
  same on screen and on paper; a size in points keeps them readable at every zoom and at every print scale, and
  says nothing of a screen.
* **Derived joins rather than LH3D's corners or a straight skeleton.** LH3D's corners go stale at the first edit
  (D-005); its rules, once measured, can be derived instead: 96.8 % of the corners it computed on the user's project
  fall within 1 cm of ours ([R1](#r1)). A straight skeleton solves a harder problem (whole regions) than a node at a
  time and gives the same corners on walls.
* **`i_overlay` rather than `geo`, `cavalier_contours` or our own.** `geo` adds geospatial types and dependencies to
  reach the same engine; `cavalier_contours` is built for offsets of polylines with arcs, which walls do not need yet;
  booleans on touching and collinear edges, which joined walls produce everywhere, are where a home-made clipper
  fails.
* **`i_triangle` rather than `earcutr` or `spade`.** The merged walls have holes that touch the outline where a
  door is cut; earcut is not robust there, and `spade` would need the constraints repaired first. `i_triangle`
  shares `i_overlay`'s integer core and reads its output directly.
* **The pole of inaccessibility rather than a box centre or a centroid.** Both fall outside an L-shaped room or on
  its walls; the pole stays inside, as far from the walls as the room allows.
* **A free text's box estimated rather than measured** ([R13](#r13)): measuring needs a
  font, which the core does not know (D-002); a tap a letter off still selects within the tolerance, and the Elements
  list reaches any text.
* **egui's painter rather than our `wgpu` pipeline.** A storey is a few thousand triangles and a few hundred lines and
  labels: the painter draws that, with text, hit areas and clipping for free. Our pipeline is kept for 3D.
* **`image` with two decoders rather than `png` alone or `egui_extras`.** LH3D's underlays are PNG, but a scan may be
  JPEG; `egui_extras` hides the decoded size, which we need to downscale for the iPad.
* **A riser as a heavier line rather than a step's symbol** ([R12](#r12)): one riser between two floors is a
  line on a paper plan; an arrow or a hatch belongs to the stairs' symbols (lot 9m), and step 6's printed plans may
  settle a convention for both.
* **`rfd` behind the `Platform` trait rather than our own file input.** It gives native dialogs and the web's file
  input with one API; the trait keeps the switch to our own input local if Safari refuses it.
* **Families rather than layers for the drawing's** ([R14](#r14)). The user's choice: *layer*
  is the word every CAD tool gives to what the user names and puts elements on, the project's layers (D-005); the
  drawing's are fixed kinds of primitive, a family each.

## 5. What would change our mind

* A storey drawn below 60 frames per second on the iPad (2g): draw fills and lines with our `wgpu` pipeline, or cache
  the tessellated meshes in screen space between zooms.
* Joins differing from LH3D's on more than 5 % of the corners of the user's project (2b): read the rules LH3D applies
  (wall types, priorities), or keep its corners as an imported shape until the first edit.
* Safari on the iPad refusing a file input opened from an egui click (no user activation): our own file input in the
  page, shown over the canvas.
* Print needing curves through the whole chain (arched openings, curved walls): `Arc` in fills, or
  `cavalier_contours`.
* Free texts missed or taken by a tap beside them, the estimate of their box too far from the letters drawn: the
  front end's measure handed to the hit test.
* `i_overlay` or `i_triangle` failing on the user's project (slivers, lost holes): repair the input (snap to 0.1 mm)
  before reconsidering the crates.

## Revisions

<a id="r0"></a>
### R0 — 2026-12-07

Initial decision, lot 2a, after a spike on `i_overlay` 9.2 and `i_triangle` 0.52 (union, difference, triangulation,
wasm32 build).

<a id="r1"></a>
### R1 — 2026-12-07

Lot 2b. Ends within 1 mm of each other, and ends on another wall's axis, found only three quarters of the joins LH3D
made on the user's project: LH3D joins ends a few centimetres apart, ends inside the other wall, and L corners whose
walls overshoot. Nodes now gather ends closer than half the thicker wall, and free ends whose axes cross within a
thickness; walls nearly in line meet in a long mitre or narrow to the thinner wall; a side whose corners cross is
cut square (found by a property test). The outliers left (6 corners of 190) are walls in line of different
thicknesses at a node of three, and duplicated walls on top of each other.

<a id="r2"></a>
### R2 — 2026-12-07

Lot 2c. The drawing gained what its first version left to the front end: underlays, as `Image` items on a layer of
their own beneath the others, so that the debug SVG and the print draw them as the app does; and how a text sits on
its point, so that a dimension's value stands on its line. Sizes in output points were defined (1/72 inch on the
medium, never a pixel).

<a id="r3"></a>
### R3 — 2026-12-07

Lot 2e. `pick_file` was to return a file asynchronously; a browser answers after the frame that asked, and a file
may fail to read (evicted from iCloud, not allowed). Files, and the reasons they could not be read, now arrive in an
inbox the app reads at each frame, whatever the platform.

<a id="r4"></a>
### R4 — 2026-12-07

Lot 2f. Selection takes the topmost item under the tap, fill or line alike, rather than fills before lines: a
dimension line drawn over a room is then selected where it is drawn. After the lot, on the user's report: items tied
to no element (the walls' merged outline) are skipped, and a fill is found within the tolerance of its outline too,
so that a wall thinner on screen than a finger is selected next to it.

<a id="r5"></a>
### R5 — 2026-12-07

Lot 2d. Door and window symbols follow French architectural drawing by default, as the user chose; LH3D's look is
an option, for comparing with LH3D by eye. Identifiers got a layer, so that the user can name the element a remark
is about. The convention is a parameter of the drawing, not a layer: both draw the
same openings, and the print of step 6 will take the same choice.

<a id="r6"></a>
### R6 — 2026-12-07

Lot 3c (D-008, R4). A wall's fill was cut by its own openings only, while the merged outline was cut by every
opening: they differed where an opening reaches into a neighbour (a long mitre in front of it, a joined corner). A
wall's fill is now cut by its neighbours' openings too, between their walls' faces, as its solid is in 3D.

<a id="r7"></a>
### R7 — 2026-12-08

Lot 3h, the reserve from 2g: egui's renderer makes no mipmaps, and an underlay of 3300 px shown in 700 shimmered
while the plan moved. Its mipmaps are now made on the CPU by successive halving, which needs no compute shader
(WebGL2 has none), and uploaded level by level into a `wgpu` texture registered with egui
(`register_native_texture_with_sampler_options`, its sampler linear between levels). Rather than a paint callback
drawing underlays apart, as the step plan first had it: egui keeps painting them under the plan's other items, in
its order, with its tint for their opacity; only the texture is ours. Without a GPU of ours (the UI tests), egui's
own texture, without mipmaps. The levels are premultiplied by alpha, as egui's pipeline blends (`One, OneMinusSrcAlpha`) and as its own
textures are, and averaged in the picture's sRGB-encoded values, as egui's filtering mixes them; a texture sampled
as sRGB (3k's, in our renderer, if it takes an `*Srgb` format) would want its levels averaged in linear light.
Cost: a third more texture memory, and the chain on the frame that decodes the picture: 30 ms for a picture of
3308 × 2338 px natively (release), measured apart from decoding in the diagnostics. After review: the first
version uploaded straight alpha, which egui would have drawn too bright at a picture's clear pixels.

<a id="r8"></a>
### R8 — 2026-12-08

Lot 3l: a level's panels (D-005, R7) are drawn in plan by their outer face's outline seen from above, on the roofs'
layer (solar panels lie on roofs), selectable as their element.

<a id="r9"></a>
### R9 — 2026-12-08

Lot 4d, a reserve from 3j: a roof's windows (D-005, R5) are drawn in plan as the panels are, by their outline seen
from above, solid, on the roofs' layer, selectable as their element. Drawn over their roof, they take a tap near
an edge they share with it, as the topmost item does: on the user's project, a window nearly filling its roof leaves
the roof's outline to a tap only once zoomed in; the element list reaches the roof too.

<a id="r10"></a>
### R10 — 2026-12-09

Lot G2: a sectional door (D-005) neither swings nor slides, and a swing's arc would say it does. It is drawn, in both
conventions, as its leaf closed on the face it runs up to and, dashed, where it lies open under the ceiling: the
overhead door's usual mark in a plan, which also shows the depth of garage it takes. The dashed line is the one roofs
and slab openings already use for what lies above the cut. The outline selects nothing: a tap metres into the
garage would otherwise select the door, and a rectangle round the door would have to hold where it lies open.

<a id="r11"></a>
### R11 — 2026-12-09

Lot 9m: stairs (D-005, schema 7) drawn in plan on their layer (9h's `Layer::Stairs`), their layout (flights,
landing, a U's well) derived in `plan` once and shared with the solids and the void they open (D-008). Drawn whole,
without the convention's cut line and dashed upper steps: a plan view has no cutting height yet; the print plans of
step 6 may add one. The fill makes a tap anywhere on the stair select it, as a room's does.

<a id="r12"></a>
### R12 — 2026-12-10

Lot 9x, split levels: a riser, where floors of two heights meet off the walls (D-005), is drawn on the rooms' layer
as a line twice a hairline's width along the edge of a room's floor or of a doorway, tied to its room; a room's label gives its floor offset
after its area, so that the label keeps its two lines and its identifier's place below it.

<a id="r13"></a>
### R13 — 2026-12-09

Lot 9q: free texts (D-005, `Text`) drawn on their layer as a `Text` primitive whose height is in metres, centred,
kept upright; `Drawing::hit` takes a text sized in metres by the box its letters take, estimated from their count, so
that a tap on a free text selects it; labels in points stay out of the hit test. The layers' list completed with
stairs, free texts and identifiers. After its review: the model's size the capitals' height, a line 1/0.7 of it;
wide glyphs and combining marks in the estimate; a text too small to be drawn not hit.

<a id="r14"></a>
### R14 — 2026-12-10

Lot 9za: the drawing's layers (`plan::Layer`, an item's `layer`) are named families (`plan::Family`, an item's
`family`), the user having given the word *layer* to the layers of the project's own that they name and put elements
on (D-005); what a family holds and how it is drawn are unchanged.

<a id="r15"></a>
### R15 — 2026-12-10

After a crash on macOS. The desktop's dialogs (`rfd::FileDialog`, to open, to pick a picture, to save) ran modally
from the frame: their nested event loop dispatched an event to winit while it was still handling the frame's, and
winit aborts the process then ("tried to handle event while another event is currently being handled"), here as the
user resized the save dialog. On macOS they are now `rfd::AsyncFileDialog`, a sheet on the app's window that returns
at once and keeps the window from input until it closes; a thread of their own awaits the answer, reads or writes the
file there, and delivers into the inbox, which the app already read at each frame for the browser. Elsewhere they
stay modal: an asynchronous dialog there is a window of its own that leaves the app usable, and a save answered
after an edit, or after another project opened, would mark the edit saved or give that project the place chosen.
rfd falls back to a modal dialog on macOS when the app has no window to hang a sheet on, which the app always has.

<a id="r-new-sectionfamilies"></a>
### R-new-sectionfamilies — 2026-12-10

Lot 6d: a section (D-new-drawings) is a drawing of the same primitives, in the cut plane's frame; its items are of
three more families, what lies beyond the cut (`Beyond`), the walls cut (`Cut`) and the slabs, roofs and stairs cut
(`CutSlab`), which the print style fills white, black and grey. `Family::ALL` stays the families a plan draws, which
the View menu lists; `Family::SECTION` holds the section's.
