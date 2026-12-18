# D-008 — 3D geometry and rendering: meshes derived in the core, drawn by our own `wgpu` pipeline

| | |
|---|---|
| **Identifier** | D-008 |
| **Date** | 2026-12-18 (last revision, [R-new-roofsmeeting](#r-new-roofsmeeting)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Changes** | lot 3a; the code from 3b; the user's answers on storeys and the walk, the site showing every level, one sample where four are refused, the grid under the ground, at 3b ([R1](#r1)); where a cut reaches the floor, the top or a square end, at 3c ([R2](#r2)); roofs on both sides, rooms' floors, at 3d ([R3](#r3)); walls in bands cut by every opening, at 3c's close ([R4](#r4)); objects, doors and windows placed, a box for a missing mesh, at 3e ([R5](#r5)); colours from the model's materials, glass blended last, at 3f ([R6](#r6)); roof windows, at 3j ([R7](#r7)); picking, the selection and the walk as built, at 3g ([R8](#r8)); textures, at 3k ([R9](#r9)); panels at 3l ([R10](#r10)); an opening wholly past its wall cutting nothing, at 4p ([R11](#r11)); roofs generated from their outline and sides, at 9a ([R12](#r12)); a generated roof's sides in their materials, a part naming its surface, at 9k ([R13](#r13)); stairs built, the void they open in the slab above derived, at 9m ([R14](#r14)); a storey's floor slab picked, at 9u ([R15](#r15)); split levels, at 9x ([R16](#r16)); windows on a slope cutting a generated roof, sharp corners refused, at 9l ([R17](#r17)); a slab cut by the walls it rests on, at the user's check of 2b ([R18](#r18)); a roof window of ours on an imported roof built from the kit, at the user's check of 9t ([R19](#r19)); any set of levels shown by their eyes, at 9y ([R20](#r20)); roofs over any simple outline by a weighted straight skeleton, at 11a ([R-new-skeleton](#r-new-skeleton)); walls rising to their roof built under its underside, at 11b ([R-new-walltop](#r-new-walltop)); a side's segments as bands of the skeleton, a vertical side's slab, at 11g ([R-new-bands](#r-new-bands)); roofs meeting roofs joined, at 11i ([R-new-roofsmeeting](#r-new-roofsmeeting)) |
| **Relations** | D-002 (the core knows no UI; our `wgpu` renderer in an egui paint callback, within WebGL2); D-003 (geometry derived, never stored; glTF meshes in the bundle); D-004 (our assets exported as `.glb` by Blender); D-005 (the elements the meshes are derived from; imported roof faces); D-007 (wall footprints from joins, `i_overlay` and `i_triangle`, selection in plan); `docs/plan/avancement/etape-3.md` (the step) |

## 1. Context

Step 3 shows the house in 3D, on the desktop and on the iPad, as LH3D does: walls joined at their corners with
their openings cut, floor slabs with their voids, roofs, doors, windows and furniture with their meshes, seen from
outside and from inside, storey by storey; an element tapped in 3D is the one the plan selects. The same solids
will be cut by planes for sections and elevations at step 6.

What exists:

* the model (D-005): walls as an axis, a centred thickness and a sloping top; openings as an outline in their wall's
  plane; storeys' floor slabs and slab openings as polygons; roofs with the faces LH3D computed, kept as an
  imported shape; objects placing a mesh of the bundle (`meshes/<id>.glb`) or of our library (`assets/<name>.glb`);
* each wall's footprint after its joins, and the polygon booleans and triangulation of the plan (D-007);
* the 3D view: an orbit camera and our pipeline drawing a ground grid in a paint callback, into egui's render pass
  and its depth buffer (D-002).

What the 3D view must handle:

* a storey of a few dozen walls and openings, and furniture meshes of a few thousand triangles each (the user's
  project: 11 meshes of 22 261 triangles in all, as the importer converts them);
* the iPad's Safari, in WebGL2 over plain HTTP during development (no compute, no storage buffers, multisampling
  only on render targets; eframe's web painter draws with one sample);
* selection shared with the plan, and a walk at eye height through the rooms.

Since: a project modelled in home3d alone has roofs no import gave faces to; they must be built from their outline
and sides (D-005) ([R12](#r12)); and stairs, which reach the floor above and open it ([R14](#r14)).

What a level's solids need of the levels around it ([R14](#r14)): a stair climbs to the next storey's floor
(D-005), so its height is the storeys', and the void it opens lies in the slab of the level above.

## 2. Options considered

**Where 3D geometry is computed:**

* in the app, building `wgpu` buffers straight from the model;
* **in the core, as plain meshes** (`f64` positions, normals, triangles) that every consumer takes: the app's
  renderer, picking, the sections of step 6, the export to Blender for renders (D-002).

**How walls are built, with their openings cut:**

* a general 3D boolean (constructive solid geometry: a BSP library such as `csgrs`, or a B-rep kernel such as
  `truck`), each wall a prism less the openings' prisms;
* face by face: a wall's footprint (D-007) extruded between the floor and its top; each face along the wall
  laid flat in the wall's plane, less the openings' outlines (2D booleans, `i_overlay`), triangulated (`i_triangle`);
  each opening's outline extruded across the wall as its reveals; the footprint itself as the top (tilted onto the
  sloping top) and the bottom; each wall cut by its own openings only;
* **in horizontal bands** ([R4](#r4)): each wall's footprint less the plan's cuts of every opening crossing it,
  band by band between the heights where that changes, each band a prism;
* a level's walls merged first (the plan's merged outline) and extruded as one solid.

**How a roof is built from its outline and sides** ([R12](#r12)):

* a weighted straight skeleton of any simple outline, as LH3D and the literature build roofs: events of edges
  collapsing and splitting, ill-defined where two pitches meet in line, a project of its own: written in the core
  ([R-new-skeleton](#r-new-skeleton)), or taken from a crate (the one under MIT or Apache-2.0 on crates.io,
  `geo-straight-skeleton`, has no weights, so neither gables nor pitches differing; the others are GPL);
* **planes and envelopes on the outlines houses mostly have**: over a convex outline the lowest of the sides' planes
  (exactly the skeleton's roof); over an outline of right angles the highest of its largest rectangles' roofs (the
  skeleton's roof when the sloped sides share their pitch); any other outline left to its imported faces.

**How meshes are read** (`.glb` from the importer and from Blender):

* **the `gltf` crate** (MIT or Apache-2.0), without its default features: the document, accessors, node transforms
  and materials, from bytes;
* our own reader on `serde_json`, enough for the importer's files (one mesh, plain accessors) and those Blender
  writes.

**Rendering in the 3D view:**

* into egui's render pass and depth buffer, as step 0 does: one sample, so edges alias, and no control of the
  targets;
* **into targets of our own**, multisampled, prepared in the callback's `prepare` and composited into egui's pass in
  `paint`;
* a separate surface or canvas beside egui's.

**Colour per surface:**

* a uniform per draw (one draw per material);
* **a colour per vertex**, a level drawn in one call;
* textures, sampled per fragment.

**Picking:**

* an identifier rendered to an offscreen target and read back (a GPU round trip, asynchronous on the web);
* **a ray in the core** against the meshes' triangles, nearest hit first.

**The walk camera:**

* a free flying camera;
* **a walk at eye height** above the storey's floor, turning and moving on the floor, without collision.

**Which storeys show:**

* every storey always;
* **the storey chosen and those below it**, as LH3D does, the site always; all storeys as an option.

## 3. Decision

* **3D geometry is derived in `h3d-core`**, in a `solid` module beside `plan`, from a level and its storey's
  elevation; nothing of it is stored (D-003). It is computed when a level changes and cached by the front end.
* **The core hands over meshes**: per level, a list of parts, each with the `Id` of its element, a **surface** (what
  it is: a wall's face, a reveal, a wall's top, a slab, a room's floor, a roof, a mesh's part, a panel) and its colour when its source gives
  one (a mesh's glTF material; the model's materials once D-005 holds them, at 3f), and a mesh: positions in metres in the project's frame (absolute `x`, `y`, and `z` up from the project's zero,
  the level's elevation applied), a normal per vertex, triangles counter-clockwise seen from outside. Hard edges
  keep their own vertices (each face of a wall its own normals).
* **Walls are built in horizontal bands, cut by every opening that crosses them** ([R4](#r4)):
  * each wall's joined footprint (D-007) is extruded from the floor to its top, which follows the wall's slope from
    `height_start` to `height_end` along its axis; under the roof a wall rises to (D-005), each piece of its
    footprint under a face of the roof's underside takes that face's plane as its top, across its thickness too, its
    pieces side by side ([R-new-walltop](#r-new-walltop)); along its axis, its top is the underside's (the higher where
    it steps), for the openings fitted under it;
    * every opening of the level lying along its wall (overlapping it, or within the slack of its ends; one wholly
    past them is in no wall and cuts none, in plan as in 3D, [R11](#r11)) cuts every wall its cut
    crosses, its own or a neighbour's, between its sill and head: its own wall by the plan's rectangle, a little beyond both faces (D-007), a neighbour only between the
    own wall's faces, so that a long mitre in front of the opening goes and a wall standing against a face keeps its
    end; walls far from a cut are skipped by its box before any boolean;
  * an opening whose outline is no rectangle (an arch) is cut as its box, and the spandrels the box takes beyond
    its outline are put back, as prisms across the wall between its faces;
  * the wall is split at the heights where its plan changes (the floor, the sills and heads of the cuts crossing it,
    its top); in each band its plan is the footprint less the cuts spanning the band, and, under a sloping top, less
    what lies above the top; each piece is a closed prism, its sides taking the surface of the footprint's edge
    they lie on (a face, an end) or a reveal's where they lie on a cut, its lid the top or a level face;
  * heights closer than a micrometre are one (LH3D writes some sills a few hundredths of a micrometre off the
    floor); the booleans' points are put back on the footprint's, the cuts' and where their edges cross, computed
    exactly, so bands computed apart meet;
    * bands meet face to face: the faces between them lie inside the wall, but where an opening is above or below
    (a head, a sill); from outside they hide behind the wall's faces, which meet the bands' sides in T-junctions
    (to watch on the iPad, 3i).

  Each wall is a closed mesh on its own, so its volume can be measured and tested; walls touching at a join meet
  face to face, without seams in the view. A wall without a footprint (shorter than the joins' tolerance, D-007) has
  no solid.
* **Slabs** are a storey's floor outline less the slab openings of that storey's level (D-005's "the floor above or
  below" settled as the storey's own floor, checked against LH3D at 3b), extruded down by the slab's thickness from the
  storey's elevation, its top following a split level's floors (D-005), its underside staying: in pieces, each
  doorway's at its floor, then each wall's footprint at its foot where it lies under the storey's floor, then each
  room's zone (out to its walls' faces) at its floor offset from the highest down, the rest at the storey's floor, each extruded from the slab's underside to its top, their faces between them back
  to back ([R16](#r16)); less the footprints of the walls of the level below that rise to its top at both ends, which go
  through it, the walls the user hid left out, so that none of its faces lies in the plane of a wall's face or top,
  which the depth buffer cannot order; a wall stopping under it or within it, or sloping into it at one end, cuts
  nothing, the slab whole over it ([R18](#r18)); **roofs** are their imported faces (D-005) while they keep them, each planar polygon
  triangulated in its own plane, less the roof windows lying in it (nearly parallel, within 25 cm: LH3D lays a window
  halfway through its roof's thickness) ([R7](#r7)), and drawn on both sides, LH3D's faces not all turning the same
  way; otherwise **generated** from their outline and sides ([R12](#r12)):
  * each sloped side a plane rising inwards from its edge at its pitch, a gable side none (its neighbours' planes run
    on over it), the outline first pushed out by each side's overhang to the eaves;
  * over any simple outline, the **weighted straight skeleton** of those planes (`solid/skeleton.rs`,
    [R-new-skeleton](#r-new-skeleton)): a wavefront whose edges move square to themselves, each sloped side's at the
    run its pitch gives per metre of height, a gable's never (the vertices slide along it), every event (an edge
    shrinking to nothing, a vertex running into an edge across, two vertices meeting) found afresh over the whole
    wavefront after each one; the roof's height at a point is the time the wavefront passes it; two edges moving
    together run along their bisector, worked out without dividing by the sine between them. It starts from the
    outline, where every sloped plane crosses the base, the gables at their eaves: inwards, it gives the roof over the
    outline, the lowest of the planes over a convex one; outwards, every edge moving on together until each is past
    its eaves, the roof over the overhangs, the lower plane at a hip, the higher at a valley, an edge its neighbours
    close over before the eaves gone under them; each side's regions joined and cut by the eaves (the outline pushed
    out by each side's overhang), the booleans' points put back on the exact ones within 10 µm (their grid over the
    sine of an edge grazing the eaves). A side's **segments** (D-005) make bands ([R-new-bands](#r-new-bands)): at
    the height each starts, its edge's line in the wavefront takes the segment's speed from where it stands, a line of
    its own sweeping a face in a plane of its own, through where it took over; a hole's or a vertical side's line stays
    put while its band lasts, the neighbours' planes running on over it, and the top ends there (an edge from its
    underside up, on either side, where the faces do not run on), a vertical side then a slab of its own on that line,
    its thickness inwards, from the band's start up to the underside over the line, in the side's materials. The
    **underside** is the top's faces, each under its side's plane lowered by
    its thickness square to its slope: never above the top, stepped (upright, in the lower side's edge material) along
    a ridge, hip or valley between sides of different depths; a wall closing a gable rises to the higher of the two
    where it steps, into the thicker side's slab (through its top, by a centimetre or so, where the gable runs askew
    under a steep thick side: walls derived from their roof, 11b, take it). A flat roof is every sloped side at 0°, one face at the
    base, the underside at the deepest side's thickness below;
  * not generated: a pitch neither 0 nor from 0.5° to 75° (below 0.5°, a flat roof's slope, a plane runs over a
    hundred metres per metre of height and the wavefront's points as fast, their rounding past what the closure holds;
    past 75°, the eaves are cut plumb, the thickness taken square to the slope: the edge grows as the slope's secant);
    a side at 0° beside one pitched; a segment over a side's first flat, a gable, pitched past 75° but not upright, or
    starting no higher than the one under it, and any on a flat roof (`Segment`); two sides in line (to a micrometre a
    metre) of different pitches, or a gable in
    line with a slope (`InLine`: the planes part there, and a vertical face would have to join them; two roofs with a
    wall between do it); a gable within about 6° of in line with a slope (the sine under a tenth: `NearGable`, its rake
    meeting the slope's eaves past ten overhangs); these refused by the user's choice (2026-12-15), to be reworked
    later rather than an algorithm covering them silently; two sides nearly in line, or parallel and meeting as the roof
    rises, of different pitches, their vertex running off thousands of times faster than they move (`Open`: no
    skeleton holds there); a roof whose solid would not close (a gable along a side the outline turns
    in from); a part between gables alone (it would rise for ever); overhangs that turn an edge round by intersecting
    the pushed lines, the gables' alone included, or run out past a corner more than ten times the larger of its two
    overhangs (a corner sharper than about 11°: its eaves would be a spike hundreds of metres long, [R17](#r17)); faces
    that do not tile the eaves once; a side of no thickness; windows on a slope lying off their side's face or over
    each other. No tolerance is added for walls a hair off straight beyond the micrometre a metre in line above:
    such an outline gives faces however small. The refusal names its reason, which the edit
    putting such a roof gives (D-009);
  * each sloped side's face is the region its edge swept, inwards and outwards, as one, within the eaves; the
    underside the same under the plane lowered, an edge round the eaves closing them: one closed solid, in parts of
    `Surface::Roof`, one per side's top, underside and edge, each in the side's material, the palette's where it names
    none ([R13](#r13)): a face lies over the first side whose plane it lies in, an edge over
    its side's eaves; each window on a slope ([R17](#r17)) cuts its side's top face by
    its outline seen from above and the underside by that outline carried square to the slope through the side's
    thickness; the hole's lining joins them, square to the slope, in the roof's colour, a part of the window's; the
    window itself is our roof window kit (D-011) carried onto the slope's frame (D-005), turned back where the frame
    is a mirror;
  * two generated roofs whose solids cross, of any levels, at their heights above the ground, are joined
    ([R-new-roofsmeeting](#r-new-roofsmeeting)): each drops the part of its top, and of its underside under it, that
    lies under the other's top, a vertical edge closing it along the cut, so that the two tops meet at their valley, the
    windows on its slopes there not drawn, a slope two roofs share drawn by one; roofs that do not cross (apart, or one
    wholly above the other's top or below its underside), roofs keeping LH3D's faces, and a join that would not close
    are left whole;

  a **stair** ([R14](#r14)) is each flight a closed solid, the sawtooth of its treads and risers seen from
  its side over a waist 15 cm thick square to its slope, laid across its width, its first riser on the floor (the
  next flight's on the landing's underside), its last riser none of its own: the edge of the landing or of the slab
  it climbs onto is that riser, a face of the flight there lying in that edge's plane, facing the same way; a landing
  a slab 15 cm thick, or a riser if more, its top the first flight's; its risers
  sharing the rise from its floor to the floor it reaches (D-005), its treads and landings, its risers and the rest
  each a part (`Surface::Stair`, `Surface::Riser`, `Surface::Stair`) in its material; its **void**, what it covers
  in plan (D-007), goes through the floor slab and the rooms' floors of the level above, as a slab opening does,
  derived in a function of its own beside the slab's, never stored (D-003); a level's solids are thus derived
  knowing the level below and the storeys' heights (`solid::level_at`), a level alone (`solid::level`) building no
  stair; the front end derives a level again when the one below changes;
  a **panel** (D-005, R7) is a closed slab of its outer face set back by its thickness, the face
  in its own material, the back and edges in the other ([R10](#r10)); a **room's
  floor** is its polygon less its level's slab openings and the voids of the stairs below, 5 mm over its storey's slab, facing up, as a floor covering
  would lie, so the depth buffer tells them apart at the distances the orbit fits a house to, at its floor offset; a
  **riser** of a split level (D-005), from the lower floor to the higher, on a zone's or a doorway's edge (in a
  doorway, its face towards the lower floor), stands 5 mm before the slab's step, as a
  floor over the slab's top, facing the lower floor, a part of its room (`Surface::Riser`); the doors, windows and
  objects of a split level are derived from the level with their heights measured from the storey's floor (each
  opening's outline and each object raised by the floor it stands on, an opening's mesh moving with its outline),
  so that walls, cuts and meshes know one floor; a wall beside a lowered room goes down to its floor (the lowest floor
  read just past its faces), the slab under it at its foot so that no edge of the slab shows along it, and a
  doorway's wall is open under it down to its foot, the doorway's slab filling it, so that no face of the wall lies on
  the doorway's floor ([R16](#r16)); a ceiling is the
  underside of the slab above, or of the roof, shown when the storey above is, as the walk shows it ([R3](#r3),
  [R8](#r8)).
* **Meshes are read with the `gltf` crate**, without default features (only `utils`, for the accessors), in the core:
  objects' meshes from the bundle and from our library, door and window meshes, which the importer converts into
  their opening's frame (D-005, R3), and roof windows' meshes, which it converts into the level's frame (D-005, R5);
  a roof window in space of ours (on an imported roof, its asset the kit) is built from the roof window kit in the frame
  of its outline's first corners ([R19](#r19)).
  An object is placed by its position, its rotation about `z` and the level's elevation; a door or window by its
  opening's frame; a roof window by the level's elevation alone ([R7](#r7)); an object whose mesh is missing or
  unreadable is drawn as its box; our library's meshes are read from step 5 ([R5](#r5)). A spike read the user's project's 11 meshes (22 261 triangles); the crate adds 219 KiB to the wasm (6413 → 6632 KiB,
  +3.4 %), 65 KiB with `gzip -9` (2484 → 2549 KiB, +2.6 %). glTF's `y` up is turned back to `z` up at
  reading, as `h3d_lh3d::glb` turned it on writing.
* **The renderer draws the scene into targets of its own**, in the paint callback's `prepare`: a colour target
  and a depth target, both multisampled four times where the GPU takes it for both formats (one sample otherwise,
  edges then aliasing) ([R1](#r1)), sized to the view in pixels as egui sizes the viewport it paints into, resolved, then composited into egui's
  pass in `paint` as one textured triangle covering the view. It keeps to WebGL2: vertex and fragment shaders only,
  uniform buffers, no storage buffers.
* **Lit with a colour per vertex**: a vertex holds a position and a normal (`f32`, converted once from the core's
  `f64`) and a colour (RGBA, 8 bits per channel, sRGB-encoded); a level's parts are packed into one vertex buffer and
  two index buffers, its opaque triangles and its see-through ones, drawn in a call each; lighting is a fixed sun
  (Lambert) plus a sky and ground ambient, in linear colour. A part's colour is its material's (the model's, D-005
  R4, or a mesh's own, see-through only when its `.glb` says it blends); see-through parts (glass) are drawn after
  every opaque one, blended, both their sides shown, the depth tested but not written ([R6](#r6)). The palette by
  surface, where the model gives no colour, is the front end's, as the plan's colours by family (D-007).
* **Textured where the material has a texture** ([R9](#r9)): a mesh's vertex also holds texture coordinates and the
  layer of the project's texture array it samples (none for an untextured part); its colour is then the texture's
  tint. The core gives every derived face its coordinates in metres, in the face's own frame (along a wall and up
  it, across a slab's plane, along and across a roof's face), which the front end divides by the material's tile
  size; a mesh keeps its own (glTF's `TEXCOORD_0`, from LH3D's Ogre meshes). The front end packs every texture of the
  project into one 2D texture array of 256 × 256 layers (`Rgba8UnormSrgb`, as WebGL2 allows; larger pictures
  downscaled, smaller ones upscaled), with mipmaps made on the CPU as 3h makes them but averaged in linear light,
  sampled with repeat; a level stays one draw. The array is built again when a textured material is added
  ([R13](#r13)).
* **The selection shows** as a second draw of the selected element's parts, tinted the plan's orange and blended,
  over the scene, the depth test passing on equal so that it lies on its own triangles; the level's buffers are not
  rewritten ([R8](#r8)).
* **A part names the surface of its element whose material dresses it** (`Part::slot`, [R13](#r13)):
  a wall's face (its reveals the left face's), its top; a room's floor; the floor slab's top, underside or edge; a
  generated roof side's top, underside or edge; none for a mesh's parts, a panel's, a wall's ends and an imported
  roof's faces. `Solids::hit_part` gives the part a ray meets, for the materials' picker (D-009); `solid::roof_sides`
  says which faces a generated roof draws over each side, `solid::roof_side_at` which side's top holds a point of
  the plan.
* **Picking is a ray in the core** (`Solids::hit`, `Mesh::hit`): from the camera through the tapped point, against
  the shown levels' triangles as the view draws them (an opaque part's front faces, a see-through part's both); the
  nearest hit's element is selected, the same selection as the plan's
  (D-007); a storey's floor slab, no element of its level, carries its storey's identifier, which selects it
  (`solid::level_at`, D-009; [R15](#r15)); a part of no element stops the ray and selects nothing
  ([R8](#r8)).
* **Two cameras**: the orbit (step 0), fitted to the project when it opens; and a **walk** at eye height (1.6 m)
  above the chosen storey's floor, looking round by a drag, moving on the floor (keys on the desktop; on the iPad,
  two fingers, the user's choice ([R1](#r1))), through walls (no collision); walking shows every storey, the one
  above as the ceiling ([R8](#r8)).
* **The storey chosen and those below it show**, and the site, until the user chooses otherwise; the site chosen
  shows every level, the house whole seen from it. The user's choice ([R1](#r1)). Each level has its eye in 3D, in the
  Storeys window (D-010): a tap makes the levels drawn the user's choice, any set of them, the level chosen always among
  them ([R20](#r20)).
* **The ground grid** is drawn a centimetre under the project's zero, so that a floor at zero hides it rather than
  flickers with it ([R1](#r1)).

## 4. Why

* **In the core rather than in the app.** Sections and elevations (step 6) cut the same solids, and renders through
  Blender (D-002) export them; tests measure volumes and closure without a GPU. In the app, they would be tied to
  `wgpu` and out of reach of tests.
* **Horizontal bands rather than a general 3D boolean or faces laid flat** ([R4](#r4)). A wall is a prism and an
  opening a box across it: between two heights where nothing changes, the wall is the footprint less the plan's
  cuts, the 2D booleans the plan already trusts (D-007). A BSP library splits polygons in floating point and leaves
  slivers; a B-rep kernel is a large dependency for prisms. Faces laid flat cut a wall by its own
  openings only: on the user's project, two walls nearly in line meet in a long mitre (D-007), which puts the
  neighbour's material in front of a French window's own wall, so that window could not be cut; bands cut every
  wall a cut crosses, as the plan's merged outline is cut. Their price is faces between bands, inside the wall, and
  T-junctions where a band's side meets a wider one's.
* **Each wall on its own rather than a level's walls merged.** A wall's solid stays tied to its element for picking
  and for its material; merged walls would lose which face belongs to which wall. The joins already make the
  footprints tile, so nothing shows between walls.
* **A weighted straight skeleton rather than planes and envelopes** ([R-new-skeleton](#r-new-skeleton), [R12](#r12)).
  The envelopes took convex outlines and those of right angles only, refusing the user's walls a hair off straight
  (10e) and an L at 95°, and squaring such outlines needed a tolerance the user refused (arbitrary tolerances rot the
  code). The skeleton takes any simple outline; gables are edges of no speed, along which the vertices slide; only
  sides in line of different pitches stay undefined, and are refused. Its fragile events are found afresh after each
  one rather than kept in a queue an event could leave stale (a roof has a few dozen edges: two milliseconds for
  forty, natively), and the solid is still checked closed.
* **Two passes from where every line is at once, cut by fixed eaves, rather than a wavefront from the eaves or edges
  stopping each at its own.** From the eaves, a slope whose eave is higher starts late and can be eaten by its
  neighbour before it starts, its plane never reaching where it is the lowest; edges stopping each at its eaves (11a's
  first try) hand a valley's corner to the lower plane, the solid then open. Every edge moving on together past the
  eaves keeps one skeleton, which the eaves, the same for the top and the underside, then cut.
* **The underside derived from the top rather than a skeleton of its own.** The lowered planes' own skeleton starts
  from lines apart where sides differ in depth (a thick side at a low pitch metres in), which turns short edges round
  and, where its events differ from the top's, rose above the top (11a's second review). Each top face lowered by its
  side's depth never does; it steps where two depths meet, an upright band hidden under the roof.
* **Our own skeleton rather than a crate.** The one crate under MIT or Apache-2.0 has no weights; the others are GPL.
* **`gltf` rather than our own reader.** Our Blender exports already use what our writer does not: several meshes,
  each under a node with its own translation (`assets/door.glb`); Blender's exporter may also write hierarchies,
  interleaved or normalised accessors and 8-bit indices as assets grow. The crate reads them all for 65 KiB
  compressed; our own would grow to the same features and carry their bugs.
* **Targets of our own rather than egui's pass.** eframe's web painter draws with one sample, so edges of walls
  alias in egui's pass; WebGL2 allows multisampling on render targets, and the composite is one triangle. Owning the
  depth target also frees the app from asking eframe for one.
* **A colour per vertex and one texture array rather than a draw per material.** A storey of a few dozen parts drawn
  in one call costs nothing on the iPad's GPU; a draw per material multiplies calls. Textures came at 3k, as the user
  chose ([R9](#r9)): every picture in one array of equal layers keeps the single draw.
* **Targets of our own rather than a separate surface or canvas.** A canvas beside egui's would need its own
  context, its own layout kept in step with egui's panels, and on the web a second WebGL2 context; the paint
  callback already places the view in egui's layout.
* **A ray in the core rather than an identifier pass.** A read-back from the GPU is asynchronous in a browser and a
  frame late; a ray against every level's triangles takes 0.15 ms on the user's project (45 469 triangles, native,
  no culling needed), and tests call it without a GPU.
* **A split level's slab in pieces of one height rather than one solid with steps** ([R16](#r16)): each piece is
  the slab's own extrusion at another top, its faces between pieces culled back to back; the steps' faces need no
  booleans in height. The riser before the step, as the floor over the top, keeps the depth buffer from mixing them.
  **The level re-measured from the storey's floor rather than a lift passed to each derivation**: walls, cuts,
  arches and meshes read an opening's outline from many places; raised once, none of them changes, and a level
  with no offset is not copied. **A wall down to the lowest floor rather than the slab's edge showing**: at the
  storey's floor, a lowered room's walls stood on a band of the slab's edge a riser high; the higher side's part of
  the wall lies inside the slab, hidden.
* **A walk at eye height rather than a free camera.** Walking through rooms at eye height is what LH3D's walk mode
  offers; a free camera is easy to lose on a tablet. Collision is left out: walking through a wall is a feature when looking for a
  room.
* **The storey chosen and those below rather than all.** From outside, the upper storeys hide the one chosen; hidden,
  the chosen storey's rooms show from above. The user chose it over the upper storeys faded, or all always ([R1](#r1)).
* **A stair's flights over a waist, its void its whole footprint** ([R14](#r14)). A block down to the floor
  is heavy and wrong for a flight over a landing; treads on stringers need open risers and nosings the model does not
  hold. The void over the whole stair is simple and never too small; the headroom over its lower steps can shorten
  it later.

## 5. What would change our mind

* A roof the skeleton refuses or gets wrong that LH3D builds (by eye at 11f, and the user's roofs compared with
  LH3D's faces at 11c): its events to be decided otherwise, or a crate with weights.
* The time to generate a roof in the browser, measured at 11f, showing in a frame: a queue of events.
* Sides that do not join, refused for now (`InLine`, `NearGable`, the user's choice of 2026-12-15, a transitional
  state): a roof the user wants built so, the segments of 11g (a vertical side of the roof's own), or a vertical step
  drawn by the roof between two pitches in line, would replace a refusal by a roof.

* The iPad's WebGL2 refusing a multisampled target (`TextureFormatFeatureFlags::MULTISAMPLE_X4` absent): draw with one
  sample and smooth edges in the composite.
* A storey below 30 frames per second on the iPad (3i): simplify furniture meshes beyond a triangle count, or draw
  objects apart from the level's buffer, culled when out of view.
* Walls whose faces show slivers or gaps at joins on the user's project (3b, 3c): build a level's walls from the
  merged outline, cut wall by wall.
* Sections (step 6) needing solids the bands cannot give: a mesh boolean in the core.
* Cracks along the bands' T-junctions on the iPad (3i): weld each face's band sides into one face.
* A project of more than 250 pictures (WebGL2's 256 layers, a few for padding), or textures blurred at 256 px in the
  walk: an array per size, or several arrays and a draw each. wgpu's GL backend choosing a texture's kind by its
  shape (a single layer a plain texture, 6n square layers a cube map array) changing: the padding may go.

## Revisions

<a id="r0"></a>
### R0 — 2026-12-07

Initial decision, lot 3a, after a spike on `gltf` 1.4.1 (its default features off): the user's project's meshes read
from the importer's `.glb`, and the wasm built with and without it.

<a id="r1"></a>
### R1 — 2026-12-07

Lot 3b. The user chose the storeys shown (the one chosen and those below, as the default had it, rather than the
upper ones faded or all always) and the walk's controls on the iPad (two fingers, rather than an on-screen stick or a
tap to go). With the site chosen, "the storeys below it" left the house out of the 3D view: the site chosen now shows
every level. A GPU refusing four samples for either target gets one, edges aliasing, rather than no 3D view. The
targets are sized as egui sizes the viewport, so the composite copies pixel for pixel. The ground grid, at the
project's zero, flickered with a ground floor slab's top: it is drawn a centimetre under it. eframe no longer
creates a depth buffer, the view drawing into its own targets.

<a id="r2"></a>
### R2 — 2026-12-07

Lot 3c. A reveal on the floor, on the top or on a square end would double a face of the wall: a cut lying there
opens that face across the wall instead (a door's threshold, a window reaching over the top, an opening stopped at a
free end). The user's project showed doors whose sills LH3D writes at a few hundredths of a micrometre above the
floor, and openings whose heads pass the wall's top: a cut's coordinates are put back on the floor, the top and the
stretch's ends first, then on the values the openings give. Its review found an island of wall ringed by openings
lost from both faces (now kept), cuts collapsed by the snap opening a face with nothing to close it (now dropped),
and, once tested, slivers along a sloping top where a cut's edge lies on it (the face's booleans now run sheared
level, a cut on the floor reaching below it). On the user's project, one opening of twelve lies on a wall whose
sides share no stretch of the axis: it is not cut, until step 4 cleans such walls up.

<a id="r3"></a>
### R3 — 2026-12-07

Lot 3d. The user's project's roof faces are planar (within 1e-13 m) but do not all turn the same way, and describe
each roof's whole solid (slopes above and below, edges): they are drawn on both sides rather than oriented. Rooms get
a floor of their own, for their colour (3f) and for picking, 5 mm over the slab, which a floor at the slab's very top
would flicker with, and less the slab openings the slab has (its review found floors closing the voids again).
Ceilings are the underside of the slab above or of the roof, which the default view hides with the storey above
(D-008's choice of storeys): the walk camera (3g) will show the slab above the storey it walks in.

<a id="r4"></a>
### R4 — 2026-12-07

Lot 3c, reworked before it closed. The user found a French window uncut, the one opening of twelve the face-by-face
build left: its wall continues a thinner one nearly in line, their long mitre (D-007) giving the neighbour most of
the wall's right side, so the two faces shared no stretch of the axis. Cutting a wall by its own openings cannot
reach the neighbour's material in front of it. Walls are now built in horizontal bands, each the footprint less the
plan's cut of every opening crossing it, as the plan's merged outline is cut; the stretch, the faces laid flat and
the reserve for step 4 go. A half-plane under a sloping top is added only where the line crosses the footprint:
one far off had stretched the booleans' grid to a third of a millimetre. Its review found an arch cut as its box
(its spandrels now put back), a neighbour notched a centimetre deep by the cut's margin (a neighbour is now cut
between the opening's own wall's faces), and a cost that grew with walls times openings (a box test first).

<a id="r5"></a>
### R5 — 2026-12-07

Lot 3e. Meshes are placed as the model says: an object by its position, rotation and level, a door or window in
its opening's frame (D-005, R3), so that both will follow an edit; a part takes its glTF material's base colour. An
object without a mesh it can read is drawn as its box, as the plan draws it. The windows that slide are not told
from their meshes: LH3D's give no sign of it read so far, and the user marks them by hand (D-005, R2).

<a id="r6"></a>
### R6 — 2026-12-08

Lot 3f. Parts take their colours from the model's materials (D-005, R4), a wall's top its own surface; glass,
seen through, goes into a second list of triangles per level, drawn after the opaque ones with alpha blending, no
depth written and no face culled, so that it hides nothing and shows from both sides. Glass is not sorted by
distance: panes rarely overlap in a house, and the blending of two panes in the wrong order shows little; a closed
glass mesh blends its front and its back (an opacity of 0.3 shows as about 0.5); the blending works on sRGB-encoded
values, a small error beside blending in linear ones. The user asked for textures too (2026-12-07): they come at
3k, which the "what would change our mind" of textures wanted at 3f now is.

<a id="r7"></a>
### R7 — 2026-12-08

Lot 3j. A roof window cuts every face of its roof nearly parallel to it (normals within about 18°) and lying
within 25 cm of it, its outline laid in the face's plane: LH3D lays a window halfway through its roof's thickness
(7.5 to 10 cm from either face on the user's roofs), so a slope's top and underside are cut, or a gable's outside
and inside for an upright window in a gable; the eaves' underside, 33 cm under a glazed bay pitched 15°, is not.
Its mesh is drawn in the level's frame. The roof's thickness has no reveal round the window: its frame's mesh
covers it. After review: the reach was half a metre, which cut that eaves' underside.

<a id="r8"></a>
### R8 — 2026-12-08

Lot 3g. Picking as built: every triangle of the shown levels without the parts' boxes, which a ray taking 0.15 ms
on the user's project does not need; as the view draws them: an opaque part's front faces only, its back faces
being culled (from inside a wall, where a walk may stand, the room beyond is seen and tapped), a see-through part's
both; a part of no element stops the ray and selects nothing, as a tap on a slab sees the slab. The selection is
drawn again over the scene, tinted and blended, its depth test passing on equal (the blended pipeline's, glass
included), the vertex position `@invariant` so that both pipelines give the same depth. Walking shows every storey: the one above is the ceiling, those
further up out of sight.

<a id="r9"></a>
### R9 — 2026-12-08

Lot 3k, the user's choice of textures (R6). One texture array rather than a texture and a draw per material: a
level stays one draw, and the user's project holds 24 textures, mostly 256 × 256 px, which one size of layer fits
(about 8 MB with mipmaps). Texture coordinates in metres from the core, divided by the tile size in the front end:
the tile is the material's, which the core's faces need not know, and the same face takes another material without
its mesh made again. After review: every face's coordinates are its point's projection on its plane from the
project's origin (`plane_uv`), so that a face's texture runs on across its bands, openings and spandrels, with `v`
down the plane as a picture's rows run, the picture's top towards a wall's top or a roof's ridge; a texture's
transform (LH3D's scale) is applied after the tile size; a cut-out texture's clear pixels are discarded; a mesh
without coordinates draws in its colour; at most 250 pictures. wgpu's GL backend (WebGL2) chooses a texture's kind by its shape: a square texture of one
layer is a plain 2D texture, one of 6n layers a cube map array, neither sampled as an array; the array is padded
with white layers to avoid both (the user's 24 pictures drew everything textured black on WebGL2, seen by the user
in Chrome at the LAN address, where Chrome gives WebGL2 rather than WebGPU).

<a id="r10"></a>
### R10 — 2026-12-08

Lot 3l: a panel (D-005, R7) is a closed slab: its outer face, the same polygon set back by its thickness, and its
edges, the face in its face's material, the rest in the other; its texture coordinates its faces' plane
projections, as every derived face's (R9).

<a id="r11"></a>
### R11 — 2026-12-08

Lot 4p. A property test drew an opening wholly before its wall's start, its box reaching a few micrometres into the
neighbour's outer face: the bands' booleans left the walls' solids open. Such an opening is in no wall (`validate`
says it does not fit), so it now cuts none, in plan as in 3D alike (`Opening::lies_along`). The booleans' fragility
under a cut's edge a few micrometres from a footprint's edge remains (a reserve in the roadmap); a wall cut by the
Split tool takes its cut onto an opening's side within a millimetre, which keeps the tool clear of it.

<a id="r12"></a>
### R12 — 2026-12-09

Lot 9a: a project modelled in home3d alone has roofs with no imported faces. A roof with none is generated from its
outline and sides; one with LH3D's faces still draws them (D-005). A general weighted straight skeleton was set
aside: gables (sides of no speed) and pitches meeting in line leave it ill-defined, and its events are a project of
their own. Convex outlines take any sides (the lowest of the planes is the skeleton's roof there); outlines of right
angles take the highest of their largest rectangles' roofs, which closes only when the sloped sides' eaves stand
level, hence one pitch, overhang and thickness for them. The underside lies under planes lowered square to each
slope; the solid is checked closed before it is drawn. After review: a refusal names its reason (`Refused`), for the
roof tool to show rather than let a roof vanish; pitches are capped at 75°, the eaves being cut plumb; a side needs a
thickness. Roof windows do not cut a generated roof yet (9l places them).

<a id="r13"></a>
### R13 — 2026-12-09

Lot 9k: a generated roof (R12) was one part with no material; D-005 gives each side materials for its top, underside
and edge. The generator now keeps, for each face of the top and the underside, the first side whose plane it lies in
(sides in line share one plane, and the first's materials), and for each piece of the edge round the eaves its
side; the solid is one part per side's surface, together the same closed mesh. Each part names the surface of its
element whose material dresses it (`Part::slot`), so that a tap in 3D names a face, which neither the element nor
`Surface` said (a slab's three surfaces are one `Surface`, a roof's sides too). The texture array, built once when a
project opens (R9), is built again, every level packed again, when the project's table holds a textured material it
does not: a picture imported as a material (D-009).

<a id="r14"></a>
### R14 — 2026-12-09

Lot 9m: stairs (D-005's, schema 7) built in 3D, and the void each opens in the slab of the floor it reaches derived
from it (D-003). A flight is a waist stair, its steps over a slab square to its slope, rather than a solid block
down to the floor (heavy, and wrong for a second flight over its landing) or treads on stringers (open risers and a
nosing are not stored, D-005); the void is the stair's whole footprint, headroom over its lower steps not reckoned,
which a later lot may shorten. The rise needs the storeys, so a level's solids are derived with the level below and
the project's storeys (`level_at`); `level` alone, kept for the tests and callers that place one level, builds no
stair. The stair's parts are made in one function, for the fields every part gains (lot 9k's material slot). After
review: a flight's last riser is the landing's or the slab's edge, not a face of its own in the same plane (they
fought in the depth buffer), a landing a riser deep at least so that its edge is the whole riser; a slab thinner
than a riser leaves a slit under the top riser, which no slab of the user's has. The front end derives the level
above a level again only when that level's stairs changed.

<a id="r15"></a>
### R15 — 2026-12-09

Lot 9u, from step 9's reproduction, where a storey's floor slab could not be selected: a tap on it in 3D stopped and
selected nothing. Its parts now carry its storey's identifier (`solid::level_at`, which `solid::project` and the
app's scene use since 9m), the slab's selection key (D-009, [R27](D-009-editing.md#r27)); `solid::level`,
given a floor slab without a storey, still builds it of no element.

<a id="r16"></a>
### R16 — 2026-12-10

Lot 9x, split levels (D-005): the floor slab's top follows the rooms raised or lowered over it, out to their walls'
faces, and the doorways at their floors, in pieces of one height extruded from its underside, which stays; a room's floor at its offset; a riser where floors of two heights
meet off the walls, before the slab's step; a wall beside a lowered room down to its floor, the slab under it at
its foot, a doorway's wall open down to it; doors, windows and objects derived from the level with each height
raised by the floor it stands on, so that walls cut, arches and meshes follow unchanged. A stair's foot (9m) reads
the same floor, its rise less it (`floors::stair_foot`).

<a id="r17"></a>
### R17 — 2026-12-09

Lot 9l, which places windows on a slope: each cuts its generated roof, top and underside, a lining square to the slope
closing the solid again, and is drawn from the roof window kit; a window off its side's face (a gable, past a hip or
the ridge, under the overhang's underside) or over another refuses the roof (`Refused::Window`), so that the edit
placing it is refused rather than a hole left in the wrong face. After a review of 9a found its convex proptest
failing on an outline with a corner of a few hundredths of a degree (its eaves 550 m out, a micrometre-wide sliver of
the outline left uncovered by the booleans' rounding at that extent), an eaves' corner more than ten overhangs from its
outline's corner is refused as `Overhangs`, as a turned edge is.

<a id="r18"></a>
### R18 — 2026-12-10

The user's check of step 9's second landing: a storey's slab laid by the Slab tool under the outer faces of the
walls below (9r) flickered along their tops, seen from outside. The walls rose to the storey's floor, the slab's top,
so that the slab's edge lay in the plane of the walls' outer faces over its thickness, and its top in the plane of
their tops: two surfaces in one plane, which the depth buffer orders by rounding. The slab is now cut by the
footprints of the walls below that rise to its top, the storey's floor, at both ends, within a millimetre
(`solid::slab::bearing`): the walls show their faces and their tops up to the storey's floor, the slab its edge
against their inner faces, out of sight. A wall stopping under the slab or within it, or sloping into it at one end,
cuts nothing: cut whole, it would leave a slot over its top, or a hole over its low end; the slab stays whole over it,
its edge in the plane of the wall's outer face over the height they share there (a reserve, not met by the Slab
tool's walls, which rise to the storey's floor), as is a slot over a cut wall where a split level's room is raised over
it past an upper wall thinner or offset. The rooms' floors over the slab are not cut: 5 mm over it (R3), they
lie over the walls' tops too. The 3D view builds a level again when the walls or the hidden marks of the level below
changed, as it did for its stairs.

<a id="r19"></a>
### R19 — 2026-12-10

At the user's check of 9t: a window the Window tool places on a roof keeping LH3D's faces (D-005, R21) is a
`RoofWindow` in space, its asset the roof window kit, assembled at its size rather than read as a mesh. It cuts the
faces as LH3D's do (within 25 cm of their plane), and is built from the roof window kit
(`meshes::spatial_roof_window`) in the frame of its outline: from its first corner, along its first edge, up its
last, out of the roof, at the size its edges give.

<a id="r20"></a>
### R20 — 2026-12-10

Lot 9y: Every storey in 3D gives way to an eye in 3D for each level, in the Storeys window (D-010): until one is
tapped, the 3D view shows what it did (the site and the storeys up to the one chosen, every level from the site);
once tapped, the levels drawn are the user's choice, the site's eye too, the level chosen always drawn. Walking still
draws every level.

<a id="r-new-skeleton"></a>
### R-new-skeleton — 2026-12-15

Lot 11a: roofs over any simple outline by a weighted straight skeleton of our own (`solid/skeleton.rs`), replacing
R12's planes and envelopes: convex outlines and those of right angles only, and the outline squared within 2° by the
Roof tool, a tolerance the user refused at 10e. Gables are edges of no speed; two passes from where every plane's line
is at once (inwards; outwards, every edge moving on past its eaves), cut by the eaves the top and the underside share,
keep the convex outlines' roofs the lowest of the planes and give a valley's corner to the higher. After two reviews:
the slopes start from the outline itself (rounding had split a side's two halves); the underside is the top's faces
lowered, stepped between depths (its own skeleton rose above the top); the booleans' points put back within 10 µm; a
pitch under 0.5° but not flat refused; a side at 0° beside a pitched one refused. After the third and the fourth: a
gable nearly in line with a slope, and sides in line of different pitches, refused by name (`NearGable`, `InLine`),
the user's choice over a slope covering them; the steps found by the edge holding them; a wall under a step rising to
the higher underside; two edges moving together along their bisector, exactly. The squaring (`roofing::squared`) goes: an outline is roofed as drawn.

<a id="r-new-walltop"></a>
### R-new-walltop — 2026-12-15

Lot 11b: a wall rising to its roof (D-005) is built under the roof's underside: its footprint cut by the underside's
faces, each piece a prism up to that face's plane, square to the slope across the wall as along it; the rest up to
its stored top. Rather than a top along the axis carried across the wall, which leaves a gap on one face and pokes
into the slab on the other under a slope running across it.

<a id="r-new-bands"></a>
### R-new-bands — 2026-12-18

Lot 11g: a side's segments (D-005) are bands of one skeleton rather than a skeleton per band: an edge changes speed at
the height its next segment starts, from where its line stands, the new line sweeping a face of its own in its own
plane; the wavefront is never cut and restarted, so the bands meet at their heights exactly, a gambrel's or a mansard's
bend a line both faces share. A hole's or a vertical side's line does not move while its band lasts; there alone the
top may end inside the eaves (the faces either side at different heights), drawn as an edge on each, and the
underside's steps leave it: elsewhere a roof that would step is refused as before. A vertical side of the roof's own is
a slab on that line, apart from the closed solid, from the band's start up to the underside over it. A segment out of
range, a gable over another, a flat one, or any on a flat roof is refused (`Segment`); a vertical side as a side's
first is refused (`Side`). Sides in line, or nearly, are compared band by band: refused by name (`InLine`,
`NearGable`) where the bands in force at some height differ as the first bands would be; changes at the same height
are made together, so that sides in line changing together stay one line.

<a id="r-new-roofsmeeting"></a>
### R-new-roofsmeeting — 2026-12-18

Lot 11i: roofs meeting roofs. LH3D leaves two roofs crossing whole, each reaching inside the other (seen on an imported
project); ours are joined, as real roofs are: a wing's roof running into the main slope stops at their valley, a porch
roof under higher eaves is cut by them. Each generated roof is a solid between its underside and its top over the same
region in plan, its edges plumb. For two roofs of the project (of any levels, at their heights above the ground, those
the user hid left out) whose solids cross (somewhere one's top passes between the other's underside and top), each drops
the region in plan where its top lies under the other's: its top's and underside's faces cut there, and a vertical edge,
in the edge material of the side it ends, closing the solid along the cut. The region is found face by face, the faces
taken whole (a window's hole goes with the slope around it), the difference of two planes being linear: a face's part
over another's where the other lies higher. Two faces within a nanometre of one plane would draw one surface twice,
flickering (the user's check: two hipped roofs, their sides on one line at one pitch): the roof of the greater
identifier yields, taking the other as higher where it lies within that nanometre, the other only past it, so that one
of them draws the slope, however many share it. A vertical side's slab rises only under the underside left; an end of a
hole is cut where the region takes it; a window on a slope whose middle lies in the region is not drawn, its hole gone
with it. The overlay rounds its points to a grid finer than a micrometre: the region is widened by ten micrometres, so
that its pieces overlap and reach past the eaves, the faces kept are cut by what is left of the eaves, a region thinner
than a micrometre is none, a face's corners within a micrometre of the line through their neighbours are dropped, and a
step between two undersides of less is none. A join that would leave the solid open where it was not (a window's hole
is, its lining drawn apart) is not made, the two roofs left crossing (one case in the 2,739 of the templates' test).
Roofs that do not cross are untouched, and so are roofs keeping LH3D's faces, which LH3D did not join (the user's
choice: editing one generates it, and joins it). The core knows no view: a roof on a layer hidden in 3D, or on a level
whose eye is off, still cuts, and takes a slope it shares. The queries on one roof (its top at a point, its underside
under walls rising to it) read it alone; the segment the edit mode shows, drawn again tinted over the roof's solid,
reads it joined, its very triangles: two triangulations of one plane flicker (the user's check). The plan draws roofs as
before: a roof plan, the tops seen from above with their valleys, is a lot of its own (11k), the user's choice.
