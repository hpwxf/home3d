# D-005 — The domain model: levels of parametric elements, joins derived, imported shapes kept until we generate them

| | |
|---|---|
| **Identifier** | D-005 |
| **Date** | 2026-12-18 (last revision, [R-new-segments](#r-new-segments)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Changes** | lot 1a; the model's code at 1b; a material's texture at 3k ([R6](#r6)); panels at 3l ([R7](#r7)); panels left as imported by step 4, at 4a ([R8](#r8)); new elements' identifiers, at 4g ([R9](#r9)); a resized opening's mesh, at 4h ([R10](#r10)); hidden elements, at 4o ([R11](#r11)); an element's own texture scale and turn, at 4k ([R12](#r12)); the hanging a mesh shows, library meshes scaled, at 5a ([R13](#r13)); roofs generated, their imported faces kept until edited, at 9a ([R14](#r14)); stairs, free texts, a roof side's materials and panels, a sectional leaf, a room's floor offset and what heights are measured from, at 9h ([R15](#r15)); the face a sectional leaf runs up to, at G2 ([R16](#r16)); a stair's risers kept climbable, at 9m ([R17](#r17)); a split level's floors (rooms' zones, doorways) and what stands on them, at 9x ([R18](#r18)); where a roof made in home3d stands, the slope's frame and a split edge, at 9l ([R19](#r19)); an object's tilt, schema 8, at 9t ([R20](#r20)); a window of ours on a roof keeping LH3D's faces, at the user's check of 9t ([R21](#r21)); the project's layers, each element on one, schema 9, at 9za ([R22](#r22)); a roof made on a storey's floor where none of its walls stands under it, at 10a ([R23](#r23)); a wall's apex, schema 10, at 10b ([R24](#r24)); what a wall closing a gable keeps, at 10d ([R25](#r25)); a window with no leaf, fixed glazing, schema 11, outside a step ([R26](#r26)); a wall rising to a roof, schema 12, at 11b ([R-new-bound](#r-new-bound)); LH3D's roofs generated, its hole, at 11c ([R-new-generated](#r-new-generated)); a roof side's segments, LH3D's hole a kind of its own, schema 13, at 11g ([R-new-segments](#r-new-segments)) |
| **Relations** | D-002 (the core knows no UI and builds for wasm32); D-003 (the bundle that stores the model; geometry derived); `docs/lh3d-format.md` (what the importer reads); D-011 (our assets, how a project names and carries them) |

## 1. Context

Step 1 imports the user's house from Live Home 3D (LH3D) and keeps it in our own model. The user's priorities are the
structure (storeys, walls, openings, rooms and their areas, roofs), the measurements, the underlays (scanned plans
under the plan view) and one reference object, a car that sizes the garage. Later steps add plans and sections,
technical networks and located notes, which will hang on the same elements.

What LH3D stores (`docs/lh3d-format.md`), read on the user's project:

* a site level (fences and low walls, the site underlay, the compass, objects) and a building whose storeys nest
  their content, with positions relative to the storey;
* walls as a start point, a direction, a length, a thickness centred on the axis, and three height control points
  (a wall's top may slope); each wall lists its openings by GUID, and the corner points of its joins with its
  neighbours, computed by LH3D;
* openings as a contour in the wall's plane (width and height, possibly not rectangular) holding a door or window;
* rooms as floor polygons (`RoomSlab`), whose area is the one LH3D displays; ceilings as separate polygons;
* roofs as a contour with, per side, a kind (sloped, gable…), a pitch (as a cotangent), a thickness and an overhang,
  plus the faces LH3D computed from them;
* measurements as two points, each possibly bound to an element.

Since: a roof drawn in home3d has no faces from LH3D; its outline and sides must give them
([R14](#r14)). A house modelled in home3d alone (step 9) needs what the import never brought: stairs, free texts on
the plan, a roof's own materials, a sectional garage door, solar panels laid out on a slope rather than placed one by
one, and a storey whose floor lies at several heights, rooms a riser above or below the rest (a split level, asked
by the user), with what stands in them following their floor ([R15](#r15)). Applying it asks how far a room's
floor reaches (imported rooms stop short of the walls' faces), what floor a doorway is, which floor lies beside a
wall's face outdoors, which room an object stands in where rooms overlap or where it hangs on a wall, and what two
rooms of different floors become merged ([R18](#r18)). Partial floors within a level joined by
stairs, even of one step, are wanted later, to be designed with the user: the model must not close the door on them.

## 2. Options considered

**How the model is organised:**

* a flat list of elements, each with its storey as an attribute;
* **levels**, a site level and the storeys, each holding its elements, positions relative to the level's elevation;
* an entity-component store (as an ECS).

**Wall joins:**

* stored: each wall references its neighbours at each end (as LH3D does), corners recomputed from them;
* derived: neighbours found from geometry (coincident end points, an end on another wall's axis), nothing stored;
* LH3D's corner points kept as data.

**Rooms** (decided with the user on 2026-12-07):

* a drawn polygon, as LH3D;
* a region derived from the walls around it;
* both: the polygon is the data; a later editing tool recomputes it from the walls.

**Roofs**, whose generation from parameters (a straight skeleton with gables and pitches) is a project of its own:

* parameters only, generated at once;
* parameters, plus the faces LH3D computed, kept as an imported shape until our generator exists;
* faces only.

**Stairs** ([R15](#r15)):

* their void in the slab above stored, as a slab opening drawn by hand, or derived from the stair;
* a stair between two storeys, or between two floors, each a storey's or one within a level;
* the shape by parameters (straight, L or U, its flights' risers, a width and a going), or a free path of steps.

**A floor at several heights within a storey** ([R15](#r15)):

* a room's floor offset from its storey's floor;
* several floors per level, each an outline and a height, rooms and stairs naming theirs;
* a storey per floor height.

And what an object's, an opening's or a stair's height is measured from: the level's floor, or the floor of the room
it stands in.

**A free text's size** ([R15](#r15)): metres on the plan, or output points, as the drawing's own labels (D-007).

**A sectional door** ([R15](#r15)): a flag beside `sliding`, or a kind of leaf.

**Panels and windows laid on a roof** ([R15](#r15)): placed in space one by one, as LH3D's are imported; or kept in
a side's slope (a grid of panels, a window's corner and size) and derived from it. Since: for panels, objects of the catalogue laid
on the slope by a tilt, one by one ([R20](#r20)).

**Measurement points bound to an element:**

* the position only;
* the binding only, position recomputed;
* both: the binding and the last position.

**Identifiers:** integers allocated per project; 128-bit identifiers written as UUIDs, the importer keeping LH3D's
GUIDs.

**Numbers:** `f32`, as the renderer; `f64` in the model.

## 3. Decision

* **A project holds levels**: a `site` level (elevation 0) and the `storeys`, ordered upwards. A storey has an
  elevation (its floor's top, absolute), a height, and optionally a floor slab (outline and thickness, LH3D's
  `BuildingSlab`). Every element belongs to one level; its positions are in plan coordinates (absolute `x`, `y`) and
  heights relative to the level's elevation.
* **Units and frame**: metres, `f64`, `x` east-ish as the file has it, `y` north-ish, `z` up; angles in radians.
  North is a project property (the compass), not a rotation of the data. Lengths and angles are newtypes
  (`Length`, `Angle`); points are `glam::DVec2` / `DVec3`.
* **Identifiers**: `Id`, 128 bits, written as a UUID; the importer keeps LH3D's GUIDs, so re-importing finds the same
  elements. An element the user draws takes one past the greatest identifier the project holds (`Project::fresh_id`),
  unique within the project ([R9](#r9)).
* **Hidden elements** ([R11](#r11)): a level holds the identifiers of the elements the user marked
  hidden, saved with the project; a hidden wall hides its openings, a hidden roof its windows, which carry no mark of
  their own meanwhile. The core builds no solid for them (`solid::level`): drawn in no 3D view, tapped in none; in
  the plan greyed or not at all, as a setting says. Hiding leaves the rest as it was: a hidden door's hole stays in
  its wall, a hidden slab opening still opens the slab, panels stay on a hidden roof. The mark goes with its element
  when it is removed; a hidden element stays selected, to be shown again.
* **Layers** ([R22](#r22), D-013): the project holds its layers, named, in their order, at
  least one (Main); each level maps an element to its layer (`Level::layer_of`), an element absent from it on the
  first; the entry goes with its element when it is removed, moves with an underlay given to another level, and a
  copy or a cut's new half takes its source's. Schema 9.
* **Panels** ([R7](#r7)): a level holds flat panels (LH3D's `WallPanel`s: solar panels on a roof's slope), each
  its outer face (a polygon in space, in the level's frame, counter-clockwise seen from outside), its thickness, set
  back from that face, and its materials: its face's, and the rest's (its back and its edges). Imported as they are
  placed, as roof windows are ([R8](#r8)). Panels laid out on a roof are a roof side's layout, below ([R15](#r15)).
* **Materials** ([R4](#r4)): the project holds a table of materials, each an identifier (LH3D's datablock GUID, so
  a re-import finds the same), a name, a colour (linear RGBA, its alpha the opacity, below 1 for glass), and possibly
  a texture ([R6](#r6)): a picture of the bundle (`textures/…`), its tint, the size one copy covers on a derived
  surface, a transform of the coordinates (LH3D's texture scale), and whether its clear pixels cut out. An element
  names the materials of its surfaces: a wall its left and right faces, its top and its ends; a room its floor; a
  floor slab its top, its edge and its underside; each imported roof face its own. A mesh's parts carry their colours
  in their `.glb`, each glTF material named by the model material's identifier, which the core reads back for its
  texture. A material named and not in the table draws in the front end's palette. A roof side names the materials
  of the generated roof's faces over it: its top, its underside and its edge; a stair those of its treads and
  landings, its risers, and the rest ([R15](#r15)).
* **Elements of a level**:
  * `Wall`: start and end points of its axis, thickness centred on the axis, top height at start and end (linear; a
    middle control point off that line is reported by the importer); and an optional **apex**, a distance along the
    axis from its start and a height, where the top turns: straight up or down to it, then to the end, as a gable's
    wall rises to its ridge ([R24](#r24)). An apex past the wall's ends is none. It keeps its place in
    plan as a wall's ends move (from the end that stays), goes with the part it lies in when the wall is cut, and a
    merge refuses it (forced, it goes). A wall Close the gables put or raised keeps it (`Wall::closes`,
    [R25](#r25)): the roof whose gable it closes and, raised, its top as it was and the wall it was
    cut from, so that turning the roof's ridge, or removing the roof, gives the walls back exactly; a cut shares it
    between the parts, the second a wall of its own when they are given back; a top the user sets, a copy and a merge
    drop it; a wall closing another roof's gable is left to that roof. Schema 10. A wall may rise to a roof
    (`Wall::roof`, [R-new-bound](#r-new-bound)): one of its level, or of the level above; where that roof's underside
    lies over the wall, its top is derived from it, following it however it turns (D-008), and its top as stored
    holds elsewhere. A cut keeps it on both parts, a merge on the wall it keeps; a copy rises to the copy of its roof
    when copied with it, else to none. A roof on neither level (removed, or a storey put between them) leaves the wall at
    its stored top, the binding kept, so that an undo or the roof back raises it again. Schema 12;
  * `Opening`: its wall, its position along the wall (distance from the wall's start to the opening's left edge), its
    outline in the wall's plane (rectangle in the common case), a sill height, and its filling: door, window or none,
    with an optional asset (without one, a door or window is built from our kit of its kind,
    [R13](#r13)), whose mesh lies in the opening's frame (`x` along the wall from the opening's position,
    `y` towards the wall's left face, `z` up from the level's floor) so that it moves with the opening
    ([R3](#r3)), and follows it when resized: the outline it was made for kept, the mesh stretched from it onto the
    outline the opening has ([R10](#r10)); its **leaves** (how many, side by side, one to three; a window's none,
    fixed glazing, whose sliding and hanging are not read, [R26](#r26); swinging or sliding) and how
    they hang: the end of the opening a single leaf's hinges are at (towards the wall's start or its end) and the wall's face they open
    towards (left or right, looking from the wall's start to its end) ([R2](#r2)); and the hanging its imported mesh
    shows, when known, so that the mesh is mirrored to the hanging set ([R13](#r13)); and its **kind of leaf**: rigid
    leaves, which swing or slide, or one sectional leaf (a garage door), for which the count, the sliding and the
    hanging are not read ([R15](#r15)), but for the face it opens to, read as the one it runs up
    to and lies under the ceiling on, the room's ([R16](#r16));
  * `Room`: a name, a floor polygon, and its **floor offset**: how far its floor lies above its storey's floor
    (below, negative, never through its slab), zero but in a split level ([R15](#r15), [R18](#r18)); its area derived. Its floor lies over the storey's
    floor slab; it has no slab of its own;
  * `SlabOpening`: a polygon cut in its storey's floor, drawn by hand or imported (LH3D's stair voids) ([R3](#r3));
    a `Stair`'s own void is derived, not one of these (D-003);
  * `Roof`: an outline, a base height, and per side of the outline a kind (`Slope` with its pitch, `Gable`, `Hole`,
    or `Other` keeping LH3D's code), an overhang and a thickness, from which its faces are generated (D-008; a flat
    roof every side `Slope` at a pitch of 0, no kind of its own; LH3D's hole a `Hole`, a gable's shape left open,
    [R-new-generated](#r-new-generated), [R-new-segments](#r-new-segments)); over that first **segment**, a side
    holds those stacked from the eaves up (`RoofSide::above`, LH3D's segments: a gambrel's or a mansard's two slopes, a
    jerkinhead's gable under a slope, a Dutch gable's slope under a vertical side), each its kind (a slope; a slope at
    90°, `RoofSideKind::UPRIGHT`, a vertical side of the roof's own; a hole; never a gable, closed by walls standing on
    the floor), its thickness, and the height of the segment under it, where it starts; the overhang is the side's,
    the first segment's ([R-new-segments](#r-new-segments)); and, for an imported roof the generator does not build as LH3D
    drew it, the faces LH3D computed, as an **imported shape** drawn instead until the roof is edited (a roof it
    builds alike is imported generated, its gables walls bound to it, [R-new-generated](#r-new-generated)), with its roof windows (their outline in space and their
    filling's mesh, in the level's frame), which stay in space once it is, then removed alone ([R5](#r5), [R14](#r14),
    [R19](#r19)); a window of ours put on such a roof is one of them, its asset the roof window kit, its outline in the face's plane,
    removed alone ([R21](#r21)); per side also its materials and,
    optionally, a **panel layout**: a grid of panels on its slope (a panel's size, columns and rows, the gap between
    them, the grid's corner from the side's edge, measured on the slope from the roof's top face over the edge's
    first point, how far they stand off the roof, their tilt up from the slope, their thickness and materials), from
    which the panels would be derived: left in the schema, unused since solar panels are objects of the catalogue
    ([R20](#r20)); and the **windows placed on its slope** (a corner and a size in the
    slope's frame, a mesh or our kit's), their outline derived, removed alone, unlike the imported ones
    ([R15](#r15), [R19](#r19)). The **slope's frame** of a side
    (`h3d_core::roofing::frame`) has its origin on the roof's top face over the side's edge's first point as stored,
    at the roof's base; `x` along that edge from its first point to its second, whichever way the outline turns; `y`
    up the slope, square to the edge, inwards; `z` out of the roof: right-handed over a counter-clockwise outline, a
    mirror over a clockwise one. A roof made in home3d **stands on its storey's top**: its base at the storey's
    height above its floor (the storey's elevation plus its height, absolute), whatever its walls' heights; but **on its
    storey's floor** (its base zero) where none of the storey's walls stands under it: made over the walls of the
    storey below by a storey without walls, or drawn over an outline under which no wall of the storey stands, as
    LH3D's roofs on a storey of their own ([R23](#r23)). Its base is then the user's to set, as
    LH3D's Elevation. A side's
    layout and windows are stored by the side's index: an edge split in two (`roofing::split_side`) keeps the side's
    kind, overhang, thickness and materials on both halves, each window going to the half holding its middle, the
    layout to the half holding its grid's first corner, each measured again from its half's first point
    ([R19](#r19));
  * `Stair`: straight, L or U (which way it turns; a U's well between its flights), its flights from the foot up,
    each its count of risers, a landing between two, its width and going, where it starts (the middle of its first
    riser's foot) and the way it climbs; standing on its level, reaching the floor of the next storey up (from the
    site, the lowest storey's; from the top storey, which has none above, its own height above its floor; from the
    site of a project with no storey, or whose lowest floor lies at the ground or under it, nothing: no rise, until
    a stair is given a rise of its own, and no stair placed there by the tool ([R17](#r17)). Its risers share
    its rise; its void in the slab above is derived, never stored (D-003) ([R15](#r15)). Each riser
    must climb between 13 and 22 cm: outside, the stair is an issue of the model, worded for the user, so that an
    edit making it so (its risers changed, a storey raised or removed under it) is refused rather than leaving it
    silently steeper ([R17](#r17));
  * `Text`: a free text on the plan: what it says, its centre, the height of its letters (metres on the plan) and
    its turn ([R15](#r15));
  * `Measurement`: two end points, an offset of the dimension line, and for each end an optional binding (element and
    point index) besides the last position;
  * `Underlay`: an image in the bundle, its rectangle in plan coordinates, its rotation and opacity;
  * `Object`: a name, an asset (a mesh in the bundle or in our library), position (its box's bottom centre),
    rotation about `z`, and the size of its bounding box, onto which a library mesh is scaled ([R13](#r13));
    and a tilt about its own `x`, turned about its box's bottom centre, its back (`+y`) rising for a positive
    angle, zero (left out of the file) upright, as a solar panel laid on a roof's slope takes the slope's pitch
    ([R20](#r20)).
* **Heights are measured from the floor an element stands on** ([R15](#r15), [R18](#r18)): an
  object's height and a stair's foot from the floor at the point it stands on; a door's (an opening walked through,
  its sill under 5 cm) sill and head from its doorway's floor; another opening's (a window) from the lower of the
  floors on its wall's two sides; a stair's top reaches the floor it arrives on, found likewise on the next storey.
  While every room's offset is zero, that is the level's floor, as before; elements follow a room's floor when it
  moves without being edited. The floors of a split level (`h3d_core::floors::Floors`):
  * a room's floor covers its **zone**: its outline, with the strips out to the faces of the walls its edges run
    along (within 10 cm), inside the region the walls enclose around it: what an imported room leaves short of the
    faces is its floor, never the rest of a larger enclosure nor of one it shares; its outline alone where no region
    encloses it;
  * a **doorway**, the wall's thickness under a door, lies at the higher of the floors on its two sides (each the
    zone past its face, else the storey's floor), so that the step lies at its face towards the lower side;
  * the floor at a point is the highest of the zones and doorways holding it, the higher covering the lower where
    they overlap; in none, the storey's bare floor;
  * an object stands on the floor at its position, else on the highest its box reaches grown by 10 cm (a socket
    against a face or in its wall's thickness), else on the storey's floor;
  * a window's two sides are read past its wall's faces: a floor there, else the storey's bare floor where its floor
    slab lies, else none (outdoors); with none on either side, the storey's floor;
  * a wall goes down to the lowest floor on its two sides where it lies under the storey's (D-008);
  * a room is never lowered through its storey's floor slab, nor raised to the storey's height (where the next storey begins) (`validate`); two rooms of different floors are not merged (D-009).
* **Derived, never stored**: wall joins and footprints, rooms' areas, walls' lengths, a stair's risers' height and
  its void in the slab above, panels laid out on a roof side and windows placed on it, all meshes and drawings.
  Joins come from geometry: ends close to each other or lying in another wall, by the rules of D-007 ([R1](#r1)).
* **One exception, named**: an imported shape (a roof's faces) is stored, as LH3D computed it, for the roofs our
  generator does not build as LH3D did (D-008). It is marked as imported, read-only, drawn instead of the generated
  faces while it is kept, and dropped the first time its element is edited
  ([R14](#r14)).
* **Rooms are polygons** (the user's choice): the polygon is the data; recomputing it from the walls is an editing
  tool (step 4).
* **Crates**: the model, its derived geometry and the bundle format (D-003) in `h3d-core`; the LH3D reader and the
  conversion in a new `h3d-lh3d`, which works on bytes (no file system) so the browser can import too, with the
  command-line converter as its binary. Both build for wasm32.

* **An element's own texture transform** ([R12](#r12)): where an element dresses a slot of a
  surface the core derives (a wall's face, a slab's, a room's floor, a roof's, a panel's) with its own scale, shift or
  turn of the material's texture (LH3D's `materialTransforms`), the importer makes a variant of the material: the
  element's own tile size (metres) in place of the material's, the picture turned on the surface (in metres, a copy
  keeping its tile's shape) and shifted, in copies, before the material's own transform; none where the slot gives the
  material's own tile, unturned and unshifted, as LH3D writes it unless the element differs; its identifier derived from
  the material's and the transform's numbers, the same at every import; made only for the slots the conversion reads, so
  that every variant is named. The model is unchanged. A mesh's parts (furniture, doors, windows) keep the material as
  it is. The turn and the shift are about the project's origin, a surface's texture coordinates being metres from it.

## 4. Why

* **Levels rather than a flat list or an ECS.** Storeys are how a house is drawn, edited and printed (a plan per
  storey); relative heights keep a storey movable. An ECS would scatter what a wall is across stores for no gain at
  this size.
* **Derived joins rather than stored references or LH3D's corners.** Editing moves walls: stored neighbours or corners
  would have to be kept in step by every tool, and go stale. Geometry knows the neighbours; LH3D's corners serve to
  check our joins on import, in the report.
* **Polygon rooms with a later recompute tool.** The import is exact (LH3D's areas), open-plan rooms stay possible,
  and the walls can still drive the rooms when the user asks.
* **Imported roof faces rather than parameters alone or faces alone.** Our generator covers convex outlines and
  outlines of right angles (D-008); LH3D's roofs are not always those, and the user's must still show as LH3D drew
  them until edited ([R14](#r14)). Faces alone would lose the parameters needed to
  edit them.
* **The binding and the position for measurements.** The position draws the dimension without solving anything; the
  binding lets an edit move it later.
* **A stair's void derived rather than stored** ([R15](#r15)): a void drawn by hand goes stale when the stair moves,
  as stored joins would (above); a slab opening drawn by hand stays for what is not a stair's.
* **A stair's shape by parameters rather than a free path** ([R15](#r15)): straight, L and U are the stairs of a
  house, and their parameters are what a user types (risers, width, going); a free path is a later kind of shape,
  a variant beside these.
* **A room's floor offset rather than several floors per level, for now** ([R15](#r15)): one riser between rooms
  (the split level the user asked for) needs no more, and keeps a storey one level; a storey per floor height would
  split a storey the user draws as one. The general model, floors within a level joined by stairs, waits for its
  design with the user, and stays open (field 5).
* **Heights from the floor stood on rather than the level's** ([R15](#r15)): a room raised takes what stands in it
  without an edit of each object, door and stair; measured from the level's floor, every one of them would be moved
  by each change of the offset, and go wrong when one is missed.
* **A floor out to the walls' faces rather than the room's outline** ([R18](#r18)): imported rooms stop a
  few centimetres short of the faces; a floor ending at the outline left a trench along every wall of a raised room
  and a ledge in a lowered one, and an object against a face in no room. Only the strips between an edge and the
  wall it runs along: the whole enclosure, tried first, raised a small room's whole enclosure with it, and fell back
  to the outline, trench and all, where two rooms share one.
* **A door from its doorway, the higher floor, rather than the lower of its sides** ([R18](#r18)), revising
  R15's rule for doors: the doorway is a floor of its own, walked on; at the lower side's height, a door into
  a lowered room stood a riser short over the floor stepped on in the doorway, its leaf sunk into the threshold. At
  the higher, every door's head stands as high over its threshold, and one riser lies at the doorway's face, where
  the step is, whatever the wall's thickness; reading 10 cm past a room's edge, as at first, crossed a thin partition
  and put it on the wrong face. A window keeps the lower side's floor: no one steps through it, and in an outer
  wall it follows its room.
* **The highest floor where floors overlap, the slab marking indoors for a window** ([R18](#r18)): the higher
  floor is the one seen and walked on, so what stands there stands on it. Outdoors has no floor: a window in a
  raised room's outer wall follows the room, where reading outdoors as the storey's floor would leave it a riser too
  low; a side in no room but over the slab is a hall not drawn as a room, at the storey's floor. A doorway reads no
  slab: the plan, which has none, draws the same risers as the 3D view. A wall-mounted object reads its box rather
  than a flag it does not have.
* **Rooms of two floors refused rather than merged at one** ([R18](#r18)): merged, one floor would move unasked,
  and what stands on it with it; the user sets them level first, one edit, then merges.
* **A free text in metres rather than output points** ([R15](#r15)): a text is an element placed among the walls, like
  a measurement; in metres it keeps its size beside what it labels at every zoom and print scale, as a note written
  on a paper plan. The drawing's own labels (rooms' names, dimension values) stay in output points (D-007).
* **A kind of leaf rather than a flag beside `sliding`** ([R15](#r15)): a sectional leaf neither swings nor slides, and
  other kinds (a roller door, an up-and-over door) would each need a flag that excludes the others. `sliding` stays,
  read for rigid leaves: bundles keep it as written.
* **Solar panels placed one by one, as objects, rather than a layout per roof side** ([R15](#r15),
  [R20](#r20)): at the user's check, a panel is an object of the catalogue, standing wherever it is put
  (a roof's slope, a flat roof, a carport, the ground), a field of them by copies; laid on a slope, it takes the
  slope's pitch by its tilt, as placed (a later change of the roof's pitch leaves it, laid again by a drag). The side's
  layout stays in the schema, unused. LH3D's panels stay as imported. A window placed on a slope is kept in the
  slope's frame, the roof's faces being derived, beside an imported roof's windows, kept in space.
* **UUIDs, kept from LH3D.** No allocator to share between importer and editor, and a second import of the same file
  maps onto the same elements. A new element takes one past the greatest identifier of its project rather than a
  random one ([R9](#r9)): no randomness to bring into the core on both targets, and the project is
  where an identifier must be unique.
* **`f64` in the model.** Areas and sums of lengths across a site of tens of metres keep millimetre precision; the
  renderer converts to `f32` at its edge.
* **The importer on bytes, in its own crate.** The web build imports a `.lhzd` too (D-002: native extras are never
  required), and `h3d-core` does not carry XML and LH3D specifics.

## 5. What would change our mind

* Elements that belong to several levels (a stair past the next storey, a double-height space): a level range on
  the element.
* Partial floors within a level (split levels of several steps, mezzanines, landings) joined by stairs, once
  designed with the user (roadmap): floors become elements of a level, each an outline, a height and its slab,
  a room's floor offset read as the floor it lies on; a stair's foot and top named by a floor or a height rather
  than implied (its foot the floor it stands on, its top the next storey's), absent meaning what this schema
  means, so that its bundles keep reading the same ([R15](#r15)).
* Derived joins that miss cases LH3D handled (walls meeting at a point that is not an end): store explicit joins for
  those.
* Roof generation proving out of reach: keep imported faces as the editable truth, with simple manual tools.
* Imports where LH3D's GUIDs collide or change between saves: our own identifiers with a mapping table.

## Revisions

<a id="r0"></a>
### R0 — 2026-12-07

Initial decision, lot 1a, after reading the user's project; rooms as polygons decided with the user.

<a id="r1"></a>
### R1 — 2026-12-07

Lot 2b: the rules that find joins (ends within 1 mm, an end on another wall's axis) missed a quarter of LH3D's joins
on the user's project; they now live in D-007, which measures them against LH3D.

<a id="r2"></a>
### R2 — 2026-12-07

Lot 2d: a door is drawn with its swing, which needs its leaves, its hinge side and the side it opens to. LH3D draws
a door or window with a 2D symbol of its library (`shared_door_1.svg`, `shared_door_2_eq.svg`,
`shared_sliding_door.svg`, `shared_win_2.svg`…) placed in the filling's frame: its name gives the leaves and whether
they slide, and the side its rectangle lies on gives the side a door opens to; its hinges are at the opening's own
`-x` end, at its `+x` end when the opening's contour starts at its far end (a mirrored opening). A window's symbol
shows no swing, so windows take a default.
The user corrects any opening in the app; the corrections are kept once a project can be saved (step 4). The new
fields are optional in the bundle: an older bundle reads with one swinging leaf and the default, and the schema
version stays 1.

<a id="r3"></a>
### R3 — 2026-12-07

Lot 3e: doors and windows get their meshes, as objects do. LH3D places a filling's mesh as a piece of furniture, by
its own place in the storey; the importer bakes it into the opening's frame instead, so that the mesh follows the
opening when it is moved (step 4). A mesh shows LH3D's hanging: flipping a leaf in the app (R2) leaves it as it is,
until our own door and window assets (step 5). A slab opening cuts its own storey's floor, as D-008 settled at 3b;
the user's project shows some under rooms of the same storey, left to be corrected by hand (step 4).

<a id="r4"></a>
### R4 — 2026-12-07

Lot 3f: the 3D view is coloured after LH3D's materials. LH3D keeps them as HLMS datablocks named by GUID, which its
elements name per surface; the model keeps a table of them (name, colour, opacity) and the elements' references, so
that a re-import or an edit keeps them, and textures can join them (3k). An imported roof face becomes a polygon and
its material. The bundle's schema goes to 2: reading an older bundle is not a goal (the user's answer, 2026-12-07).

<a id="r5"></a>
### R5 — 2026-12-08

Lot 3j: roof windows, LH3D's openings in a roof (windows, solar panels, glazed bays on the user's project), were
skipped by the importer. They belong to the imported roof: each keeps its outline, a polygon in space, and its
filling's mesh baked in the level's frame, as the roof's faces are kept; the 3D view cuts the roof's faces under
each and draws its mesh. Our roof generator (later) will make them parametric.

<a id="r6"></a>
### R6 — 2026-12-08

Lot 3k: a material may have a texture (`MaterialTexture`): a picture of the bundle (`textures/…`, copied from the
LH3D file's `Materials/textures/`), the tint it is multiplied by (LH3D's diffuse value), and the size one copy of it
covers on a surface, metres (LH3D's `li3d_tilesize`; a square metre when the file gives none). The material's
`colour` stays its overall colour, the tint times the picture's mean, for what draws it untextured (the plan, a
view without its textures). The schema was then left at 2; R7 takes it to 3. After
review: LH3D's `user_values` (a transform of the coordinates, its texture scale about the picture's middle) and its
`alpha_test` (cut-outs: cars, leaves) are kept too, the first having drawn LH3D's wall tiles five times too large.

<a id="r7"></a>
### R7 — 2026-12-08

Lot 3l, the user's remark: the solar panels on the user's roof were missing. LH3D draws them as `WallPanel`s, flat
panels of an outline and a thickness with a whole rotation, among a roof's products; the importer skipped them. The
model keeps a level's panels as their outer face in space, a thickness and two materials, the shape LH3D gives
them, carried into the level's frame as roof windows are (R5). After review: the schema goes to 3, for this lot's
panels and 3k's textures, which a reader of schema 2 would drop without a word (the field defaulting to none);
bundles of schema 2 are refused with a request to import their LH3D project again, reading older bundles not being
a goal. LH3D's per-element `materialTransforms` (a slot's own scale and turn: the solar panels' cells turned 90°)
are not read yet (roadmap).

<a id="r8"></a>
### R8 — 2026-12-08

Lot 4a. Step 4 edits walls, openings, rooms, slab openings, floor slabs and objects (D-009); a panel is
only removed whole. Parametric panels, said to come with step 4, are left to the roadmap: field 3 corrected.

<a id="r9"></a>
### R9 — 2026-12-08

Lot 4g: the user draws walls, whose identifiers no import gives. A new element takes one past the greatest identifier
of the project, still 128 bits written as a UUID. Random UUIDs would need a source of randomness in the core on both
targets (a dependency, and the browser's own in wasm); uniqueness within the project is what the model asks, and
identity across imports concerns imported elements only, which keep LH3D's. The integer identifiers set aside at 1a
were another type, allocated for every element; this one serves new elements only, from the identifiers there are.

<a id="r10"></a>
### R10 — 2026-12-08

Lot 4h: the user types a door's or window's width, height and sill. Its mesh, made for the outline it had, follows
(the user's choice, over dropping the mesh or refusing the sizes of an opening that has one): the filling keeps the
outline its mesh was made for (`Filling::fitted`, the bounds in the opening's frame, set at the first resize), and
the 3D view stretches the mesh from it onto the outline the opening has, along the wall and up, its thickness
unchanged. The position stays where it was, the mesh being placed from it; the outline moves instead. The schema
goes to 4; schema 3 bundles read with no outline kept.

<a id="r11"></a>
### R11 — 2026-12-08

Lot 4o, at the user's request: elements marked hidden, to simplify editing and, later, for views of their own. The
mark is saved with the project (the user's answer), as a set of identifiers on each level (`Level::hidden`): taken in
the snapshots that undo edits, so that hiding is an edit undone as any (`Edit::SetHidden`), and ready to become named
sets for views. The schema goes to 5; older bundles read with nothing hidden. In the plan, a setting (the user's
answer) draws hidden elements greyed and still selectable, or not at all.

<a id="r12"></a>
### R12 — 2026-12-09

Lot 4k, a reserve of 3l's review: LH3D's per-element `materialTransforms` read, as variants of the materials rather
than a transform kept by each slot: the core and the front end already lay a material's texture by its tile and
transform, and a slot of the model stays one identifier. Its scale is the element's own tile size, metres, in place of
the material's: first read as a share of the tile, which made the user's main roof's tiles 2.56 times too large (the
user saw it); 201 of the 219 textured slots the importer reads on the user's project give the material's own tile
size. The turn in degrees, counter-clockwise, the shift in copies of the picture; meshes left out.

<a id="r13"></a>
### R13 — 2026-12-09

Lot 5a, for step 5's library (D-011). A door's or window's filling keeps the hanging its imported mesh
shows (the hinges' end and the face it opens to, as the importer read them), absent where the import could not read
it, or set by the user, who says that the mesh shows the hanging set: the mesh is mirrored in the opening's frame when
the leaf the user sets differs from it, rather than the flip leaving the mesh as it was (R3). A door or window with no
asset is built from our kit of its kind, implied rather than named. A library mesh is scaled onto its object's box, per
axis; LH3D's, baked at their size, are not. The schema goes to 6 at the lot that writes the hanging; older bundles
read with no hanging known, which mirrors nothing. The line on `Object` loses a scale field the model never had.

<a id="r14"></a>
### R14 — 2026-12-09

Lot 9a: roofs are generated from their outline and sides (D-008), for convex outlines and outlines of right angles.
A roof keeps LH3D's faces until it is edited and draws them meanwhile: the generator would not always build the
user's roofs as LH3D did. A flat roof is every side `Slope` at a pitch of 0, with no kind of its own. The model is
unchanged; field 3 no longer waits for a generator. A side's own material is left to a later lot: a generated roof
takes the front end's colour for roofs until then.

<a id="r15"></a>
### R15 — 2026-12-09

Lot 9h, the schema of step 9 reserved at once so that its parallel lines do not each change it (schema 7, D-003).
New: `Stair` (straight, L or U, its flights' risers, width and going, its start and direction, its materials),
standing on its level and reaching the next storey's floor, its void in the slab above derived (D-003); `Text`, a
free text whose size is in metres on the plan; a roof side's materials (top, underside, edge), its panel layout,
from which panels are derived, and the windows placed on its slope, beside an imported roof's (for 9l, which the
step plan's row of 9h did not name); a filling's kind of leaf, rigid or sectional; a room's floor offset from its
storey's floor. The rule that heights are measured from the floor an element stands on (the room's; for an opening,
the lower of its two sides') is decided here and changes nothing while offsets are zero; split levels apply it
(9x), stairs (9m), the panels (9t), the roof's windows (9l) and materials (9k). Partial floors within a level are
left to a design with the user; field 5 says how a floor offset and a stair's implied foot and top would generalise
to them without breaking this schema's bundles. After review: what a stair reaches from the top storey and from the
site, a panel layout's origin and tilt, and windows on a slope going only with their roof, as the imported ones.

<a id="r16"></a>
### R16 — 2026-12-09

Lot G2, which builds the sectional leaf (D-011): the face a sectional leaf opens to is read, as the face it runs up
to and lies open under the ceiling on, the room's; its count, its sliding and its hinges are still not read. A garage
door's outside is then told from its inside by the same flip as a door's, in the plan's symbol and in 3D, with no
new field. Field 3 said the whole hanging was not read.

<a id="r17"></a>
### R17 — 2026-12-09

Lot 9m, from lot 9i's review: removing a storey makes a stair below reach the next one up, its risers silently
higher. A stair's riser, its rise shared by its risers, must lie between 13 and 22 cm (`LOWEST_RISER`,
`HIGHEST_RISER`), the range of building rules' comfortable steps widened at both ends for attics and cellars;
outside it, `validate` names the stair, in the same words whatever the height, so that an edit already leaving one
so is not refused for it (D-009) while one making it so is; the app names the stair by its kind, name and level
where it shows the refusal. A stair with no rise is not checked: from the site of a project with no storey, and,
after review, from a site whose ground lies at the lowest floor's height or above it (the sample, most imports),
where a rise of nothing would refuse every stair with advice that cannot be followed.

<a id="r18"></a>
### R18 — 2026-12-10

Lot 9x, split levels built: the rule on heights (R15) read by the derivations, `h3d_core::floors`. What
its row and 9h's review left open, decided: a room's floor covers its zone, out to the faces of the walls enclosing
it, its outline alone in an open plan; a doorway is a floor of its own at the higher of its two sides, and a door is
measured from it, revising R15's "the lower of the floors on its two sides" for doors (a window keeps it):
at the lower, a door into a lowered room stood a riser short over its threshold; the floor at a point is the highest
holding it; an object not on a floor by its position stands on the highest its box reaches grown by 10 cm (a socket
on a wall), else on the storey's floor; a window's sides are read past its wall's faces, outdoors (off the slab, on
no floor) having none, so that a window in a raised room's outer wall follows the room; a room lowered through its
storey's slab, or raised to the storey's height (where the next storey begins; not less a headroom: imported storeys
may be shorter than any, LH3D modelling a split level as storeys a few risers apart), is an issue of `validate`, which
refuses the edit; two rooms of different floors are not merged. A stair's foot reads the same floor a few
centimetres inside its start, its rise less that floor (`floors::stair_foot`, at the landing of 9m beside this lot). LH3D's floors hold no height of their own on the user's project
(`docs/lh3d-format.md`): the importer keeps every offset at zero. After review (the user's case probed at several
partition thicknesses): the zone and the doorway replace a first reading 10 cm past a room's outline, which put a
riser on the wrong face of a thin partition, left a trench along a raised room's walls and a door sunk a riser deep.
At the second review: the zone narrowed to the strips along the walls an edge runs along (a room alone in a larger
enclosure took all of it; rooms sharing one kept their trenches), and a wall going down to a lowered room's floor.

<a id="r19"></a>
### R19 — 2026-12-09

Lot 9l, the roof tool: where a roof made in home3d stands (on its storey's top, at the storey's height, rather than
on its walls' tops, which may differ from wall to wall and change under it), the slope's frame taken from a side's
stored edge rather than from the counter-clockwise order the generator puts the outline in (a clockwise outline's
frame a mirror, its `z` still out of the roof), and what a split edge does with a side's windows and layout (9h's
review). Windows placed on a slope go alone; LH3D's go only with their roof while it keeps LH3D's faces, alone once
they are dropped (after review).

<a id="r20"></a>
### R20 — 2026-12-10

Lot 9t, at the user's check of step 9's second landing: solar panels are objects of the catalogue, laid on a roof's
slope or standing anywhere else, rather than a layout of a roof's side (9h's `PanelLayout`, left in the schema,
unused, a reserve). An object lying on a slope needs a tilt: `Object::tilt`, about its own `x` through its box's
bottom centre (`Object::tilted`), so that laid on a slope its bottom lies in the slope's plane at the point it was
placed, whatever its depth; the plan draws its box seen from above (`Object::across`). Left out of the file when zero,
so that an upright object writes as before; schema 8, since an older reader would drop it, standing a panel upright
at its slope's height.

<a id="r21"></a>
### R21 — 2026-12-10

At the user's check of 9t, on the sample's roof, imported: the Window tool places a window on a roof keeping LH3D's
faces as LH3D's own windows are, a `RoofWindow` in space, its outline in the plane of the face under the tap
(`roofing::imported_window_at`), its asset the roof window kit (`roofing::is_ours`), which no import gives; so it
never was part of the imported shape, and is removed alone, the roof keeping its faces. Changing a side of the roof
drops the faces as before, and the window stays in space with LH3D's.

<a id="r22"></a>
### R22 — 2026-12-10

Lot 9za (D-013): the project holds its layers (`Project::layers`, at least one, Main given to a project
made or read without any), each level a map from an element to its layer (`Level::layer_of`), the first layer
for an element absent from it; its entry goes with the element when it is removed. Schema 9, a bundle of each
schema before still read.

<a id="r23"></a>
### R23 — 2026-12-10

Lot 10a: a roof made in home3d stands on its storey's floor where none of the storey's walls stands under it (over
the walls of the storey below, the storey having none; or drawn over an outline clear of its walls), on its top
otherwise; its base set afterwards as LH3D's Elevation. LH3D's main roof stands on a storey of its own, without
walls, which the reproduction of 9v could not make.

<a id="r24"></a>
### R24 — 2026-12-10

Lot 10b: a wall's top may turn once, at an apex (`Wall::apex`: its distance along the axis, its height), so that a
gable closed by walls is one wall per gable, a door or a window going anywhere in it, under the ridge included (the
user's choice: the gable a wall, not LH3D's slab of the roof's own). Walls attached to their roof, their tops derived
from it, are step 11's. Schema 10, a bundle of each schema before still read.

<a id="r25"></a>
### R25 — 2026-12-10

Lot 10d, after its review: a wall Close the gables put or raised keeps what it closes and what it was (`Wall::closes`),
so that a roof's ridge turned brings back exactly the walls the closing changed and touches no other; guessing them
from where they stand removed the user's own walls when the closing had raised their ends. Schema 10, not landed yet,
holds it.

<a id="r26"></a>
### R26 — 2026-12-15

Outside a step, at the user's request: a window may have no leaf (`Filling::leaves` 0), fixed glazing; a door keeps
one to three. Its sliding and hanging are kept but not read: the plan draws its glazing alone (D-007's symbols, each
leaf of none), the 3D view its frame and one glazed sash across it, no handle, no rail (D-011's kit), the side panel
greys its flips and Sliding. Schema 11: an older reader would draw such a window hinged, with a handle, and refuse it
as an issue.

<a id="r-new-bound"></a>
### R-new-bound — 2026-12-15

Lot 11b: a wall may rise to a roof (`Wall::roof`), its top derived from the roof's underside where that lies over
it, so that a pitch, an overhang, a thickness or a base changed moves the walls under the roof too; 10b's walls,
stored, stayed where they were, and Close the gables again only raised them. The top as stored holds where the roof
does not reach (a wall running out past the eaves). Rather than a kind of wall of its own (LH3D's loft walls): the
user's choice, any wall rising to its roof. Schema 12: an older reader would draw such a wall at its stored top.

<a id="r-new-generated"></a>
### R-new-generated — 2026-12-16

Lot 11c: an imported roof is generated from its outline and sides when what the generator builds is LH3D's: each
top face LH3D gave lies on its side's slope, within a centimetre, and each side's top covers no more in plan than
LH3D's faces of it, within a strip a centimetre wide round them (its eaves no farther out). Its faces are then dropped, and it is imported as a
roof of ours, editable without changing its look; its gables are closed by walls bound to it (D-009), LH3D's window in a
gable becoming an opening of that wall, a window on a slope a window placed on it, its corner and size in the
slope's frame, drawn from our kit (LH3D's mesh for it is not kept: a slope window naming a mesh draws its hole and
lining alone). A roof unlike LH3D's faces keeps them, as before, the import report saying why. LH3D's hole (kind 2)
stays `Other` with its code, drawn as a gable's shape left open, no wall put on it, kept a hole by an edit (LH3D's
other kinds made gables), until a side's segments give it a kind of its own (11g). A roof's sides are paired with the outline's edges by where they start and which way they
run, not by `roofIndex`, which the user's project does not always give in the outline's order. The model and the
schema are unchanged.

<a id="r-new-segments"></a>
### R-new-segments — 2026-12-18

Lot 11g: a roof's side holds a stack of segments, as LH3D's (`roofAttributes`): the first is the side's kind and
thickness as before, those over it `RoofSide::above`, each a kind, a thickness and the height of the segment under it.
A gable is only a first segment, closed by walls standing on the floor; over another, a vertical side is the roof's
own, a slope at 90° (the user's wish of 2026-12-15), as the importer reads LH3D's gable segment there, and as the
first edit of an imported roof makes a segment there of another of LH3D's kinds; never a first segment, which is a
gable. A segment rises more than a nanometre over the one under it. LH3D's hole is
`RoofSideKind::Hole` (11c kept it as `Other` with its code); a bundle of schema 12 holding that code is read as a hole.
LH3D's overhang per segment is not kept: the side's is its first segment's. Its panels and its windows on a slope lie
on its first segment. Schema 13: an older reader would drop the segments and refuse the hole.

