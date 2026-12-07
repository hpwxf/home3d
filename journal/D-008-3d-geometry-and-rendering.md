# D-008 — 3D geometry and rendering: meshes derived in the core, drawn by our own `wgpu` pipeline

| | |
|---|---|
| **Identifier** | D-008 |
| **Date** | 2026-12-07 (last revision, [R3](#r3)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Changes** | lot 3a; the code from 3b; the user's answers on storeys and the walk, the site showing every level, one sample where four are refused, the grid under the ground, at 3b ([R1](#r1)); where a cut reaches the floor, the top or a square end, at 3c ([R2](#r2)); roofs on both sides, rooms' floors, at 3d ([R3](#r3)) |
| **Relations** | D-002 (the core knows no UI; our `wgpu` renderer in an egui paint callback, within WebGL2); D-003 (geometry derived, never stored; glTF meshes in the bundle); D-004 (our assets exported as `.glb` by Blender); D-005 (the elements the meshes are derived from; imported roof faces); D-007 (wall footprints from joins, `i_overlay` and `i_triangle`, selection in plan); `docs/plan/etape-3-3d-view.md` (the step) |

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

## 2. Options considered

**Where 3D geometry is computed:**

* in the app, building `wgpu` buffers straight from the model;
* **in the core, as plain meshes** (`f64` positions, normals, triangles) that every consumer takes: the app's
  renderer, picking, the sections of step 6, the export to Blender for renders (D-002).

**How walls are built, with their openings cut:**

* a general 3D boolean (constructive solid geometry: a BSP library such as `csgrs`, or a B-rep kernel such as
  `truck`), each wall a prism less the openings' prisms;
* **face by face**: a wall's footprint (D-007) extruded between the floor and its top; each face along the wall
  laid flat in the wall's plane, less the openings' outlines (2D booleans, `i_overlay`), triangulated (`i_triangle`);
  each opening's outline extruded across the wall as its reveals; the footprint itself as the top (tilted onto the
  sloping top) and the bottom;
* a level's walls merged first (the plan's merged outline) and extruded as one solid.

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
  it is: a wall's face, a reveal, a wall's top, a slab, a room's floor, a roof, a mesh's part) and its colour when its source gives
  one (a mesh's glTF material; the model's materials once D-005 holds them, at 3f), and a mesh: positions in metres in the project's frame (absolute `x`, `y`, and `z` up from the project's zero,
  the level's elevation applied), a normal per vertex, triangles counter-clockwise seen from outside. Hard edges
  keep their own vertices (each face of a wall its own normals).
* **Walls are built face by face**:
  * the joined footprint (D-007) gives the faces around the wall: each footprint edge, extruded from the floor to
    the top, a vertical face; the top follows the wall's slope from `height_start` to `height_end` along its axis;
  * each opening's outline is first clipped to the stretch of the axis that both faces along it cover (between the
    later of the two start corners and the earlier of the two end corners, measured along the axis): an opening
    overrunning its wall stops there, the same on both faces;
  * each of the two faces along the axis is laid flat in its own vertical plane, less the clipped outlines, a point
    of an outline placed on the face where the face is at the same distance along the axis (a face narrowed to a
    thinner wall is not parallel to the axis), and triangulated;
  * each clipped outline is extruded across the wall, from one face to the other, as the opening's reveals (jambs,
    sill, head), so faces and reveals meet edge to edge; where it lies on the floor, on the top or on a square end
    of the wall, the bottom, the top or that end is cut across the wall instead, and a door's threshold is open
    ([R2](#r2));
    * overlapping openings are merged first, an island of wall they enclose kept; a cut's coordinates are put back
    on those they come from (an end of the stretch, the floor, the top, a sill, a head), the booleans moving them by
    nanometres and LH3D writing some sills a few hundredths of a micrometre off the floor; a cut thinner than that
    snap cuts nothing; a face's booleans run sheared so that its top is level, a cut on the floor reaching below it,
    so that no cut edge lies along a face's edge ([R2](#r2));
  * a wall whose two sides share no stretch of the axis (an irregular footprint, step 2) cuts none of its openings:
    a reserve for the cleanup of imported walls (step 4) ([R2](#r2));
  * the footprint, triangulated, is the bottom and, tilted onto the top's slope, the top.

  Each wall is a closed mesh on its own, so its volume can be measured and tested; walls touching at a join meet
  face to face, without seams in the view. A wall without a footprint (shorter than the joins' tolerance, D-007) has
  no solid, nor have its openings.
* **Slabs** are a storey's floor outline less the slab openings of that storey's level (D-005's "the floor above or
  below" settled as the storey's own floor, checked against LH3D at 3b), extruded down by the slab's thickness from the
  storey's elevation; **roofs** are their imported faces (D-005), each planar polygon triangulated in its own plane
  and drawn on both sides, LH3D's faces not all turning the same way, until our roof generator exists; a **room's
  floor** is its polygon less its level's slab openings, 5 mm over its storey's slab, facing up, as a floor covering
  would lie, so the depth buffer tells them apart at the distances the orbit fits a house to; a ceiling is the
  underside of the slab above, or of the roof, shown when the storey above is: the walk camera will need it (3g)
  ([R3](#r3)).
* **Meshes are read with the `gltf` crate**, without default features (only `utils`, for the accessors), in the core:
  objects' meshes from the bundle and from our library, door and window meshes once the importer converts them. A
  spike read the user's project's 11 meshes (22 261 triangles); the crate adds 219 KiB to the wasm (6413 → 6632 KiB,
  +3.4 %), 65 KiB with `gzip -9` (2484 → 2549 KiB, +2.6 %). glTF's `y` up is turned back to `z` up at
  reading, as `h3d_lh3d::glb` turned it on writing.
* **The renderer draws the scene into targets of its own**, in the paint callback's `prepare`: a colour target
  and a depth target, both multisampled four times where the GPU takes it for both formats (one sample otherwise,
  edges then aliasing) ([R1](#r1)), sized to the view in pixels as egui sizes the viewport it paints into, resolved, then composited into egui's
  pass in `paint` as one textured triangle covering the view. It keeps to WebGL2: vertex and fragment shaders only,
  uniform buffers, no storage buffers.
* **Lit with a colour per vertex**: a vertex holds a position and a normal (`f32`, converted once from the core's
  `f64`) and a colour (RGBA, 8 bits per channel, sRGB-encoded); a level's parts are packed into one vertex buffer and
  one index buffer, drawn in one call; lighting is a fixed sun (Lambert) plus a sky and ground ambient, in linear colour. The palette by surface,
  where the model gives no colour, is the front end's, as the plan's colours by layer (D-007). Textures wait for a
  need (step 3's materials are colours).
* **The selection shows** as a second draw of the selected element's parts, tinted, over the level's; the level's
  buffers are not rewritten.
* **Picking is a ray in the core** (`solid` module): from the camera through the tapped point, against the shown
  levels' triangles, after each part's bounding box; the nearest hit's element is selected, the same selection as
  the plan's (D-007).
* **Two cameras**: the orbit (step 0), fitted to the project when it opens; and a **walk** at eye height (1.6 m)
  above the chosen storey's floor, looking round by a drag, moving on the floor (keys on the desktop; on the iPad,
  two fingers, the user's choice ([R1](#r1))), through walls (no collision).
* **The storey chosen and those below it show**, the site always; showing all storeys is an option of the view; the
  site chosen shows every level, the house whole seen from it. The user's choice ([R1](#r1)).
* **The ground grid** is drawn a centimetre under the project's zero, so that a floor at zero hides it rather than
  flickers with it ([R1](#r1)).

## 4. Why

* **In the core rather than in the app.** Sections and elevations (step 6) cut the same solids, and renders through
  Blender (D-002) export them; tests measure volumes and closure without a GPU. In the app, they would be tied to
  `wgpu` and out of reach of tests.
* **Face by face rather than a general 3D boolean.** A wall is a prism and an opening a prism across it: laying the
  faces flat reduces the cut to the 2D booleans the plan already trusts (D-007), exact and robust on touching edges.
  A BSP library splits polygons in floating point and leaves slivers and T-junctions; a B-rep kernel is a large
  dependency for prisms.
* **Each wall on its own rather than a level's walls merged.** A wall's solid stays tied to its element for picking
  and for its material; merged walls would lose which face belongs to which wall. The joins already make the
  footprints tile, so nothing shows between walls.
* **`gltf` rather than our own reader.** Our Blender exports already use what our writer does not: several meshes,
  each under a node with its own translation (`assets/door.glb`); Blender's exporter may also write hierarchies,
  interleaved or normalised accessors and 8-bit indices as assets grow. The crate reads them all for 65 KiB
  compressed; our own would grow to the same features and carry their bugs.
* **Targets of our own rather than egui's pass.** eframe's web painter draws with one sample, so edges of walls
  alias in egui's pass; WebGL2 allows multisampling on render targets, and the composite is one triangle. Owning the
  depth target also frees the app from asking eframe for one.
* **A colour per vertex rather than a uniform per draw or textures.** A storey of a few dozen parts drawn in one call
  costs nothing on the iPad's GPU; a draw per material multiplies calls, and textures need LH3D's texture files
  converted and mipmapped, which colours do not.
* **Targets of our own rather than a separate surface or canvas.** A canvas beside egui's would need its own
  context, its own layout kept in step with egui's panels, and on the web a second WebGL2 context; the paint
  callback already places the view in egui's layout.
* **A ray in the core rather than an identifier pass.** A read-back from the GPU is asynchronous in a browser and a
  frame late; a ray against a storey's triangles, culled by each part's box, is estimated well under a frame (measured
  at 3g), and tests call it without a GPU.
* **A walk at eye height rather than a free camera.** Walking through rooms at eye height is what LH3D's walk mode
  offers; a free camera is easy to lose on a tablet. Collision is left out: walking through a wall is a feature when looking for a
  room.
* **The storey chosen and those below rather than all.** From outside, the upper storeys hide the one chosen; hidden,
  the chosen storey's rooms show from above. The user chose it over the upper storeys faded, or all always ([R1](#r1)).

## 5. What would change our mind

* The iPad's WebGL2 refusing a multisampled target (`TextureFormatFeatureFlags::MULTISAMPLE_X4` absent): draw with one
  sample and smooth edges in the composite.
* A storey below 30 frames per second on the iPad (3i): simplify furniture meshes beyond a triangle count, or draw
  objects apart from the level's buffer, culled when out of view.
* Walls whose faces show slivers or gaps at joins on the user's project (3b, 3c): build a level's walls from the
  merged outline, cut wall by wall.
* Textures wanted at 3f: a texture per material, sampled in the fragment shader, with mipmaps made as 3h makes them.
* Sections (step 6) needing solids the face-by-face build cannot give (a cut through a wall's joins): a mesh boolean
  in the core.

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
