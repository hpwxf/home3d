# D-009 — Editing the model: edits as values applied by the core, undone by snapshots of the levels they change

| | |
|---|---|
| **Identifier** | D-009 |
| **Date** | 2026-12-10 (last revision, [R-new-layeredits](#r-new-layeredits)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Changes** | lot 4a; a drag's gesture and a wall put, at 4b ([R1](#r1)); what snapping leaves out, values typed, at 4e ([R2](#r2)); the cleanup's rules, at 4f ([R3](#r3)); drawing walls, at 4g ([R4](#r4)); doors and windows, at 4h ([R5](#r5)); rooms, floors and slab openings, at 4i ([R6](#r6)); the hidden mark, at 4o ([R7](#r7)); splitting walls and rooms, merging rooms, at 4p ([R8](#r8)); Split and Merge with… on the selection, at 4r ([R9](#r9)); rooms merged across a wall, at 4t ([R10](#r10)); furniture, at 4j ([R11](#r11)); walls merged, at 4x and 4y ([R12](#r12)); walls aligned with the storey below, outside a step ([R13](#r13)); the site's objects selected and moved from a storey's plan, at step 5 ([R14](#r14)); the snap's targets named, a direction forced, an opening fitted to its free stretch, at 9b ([R16](#r16)); where a region leaks, walls standing on a turned wall, at 9d ([R15](#r15)); walls squared as they align, at 9c ([R17](#r17)); the selection a set, several removed as one edit, at 9g ([R18](#r18)); Select tapped again for several, at the user's check ([R19](#r19)); rooms, slab openings and floor slabs following the walls that bound them, at 9s ([R20](#r20)); the gaps marked in the plan, the Slab tool saying it follows the storey below, at 9r ([R21](#r21)); storeys added, removed and set, every storey snapshotted for them, at 9i ([R22](#r22)); underlays imported and placed by two points, given to another level, at 9j ([R23](#r23)); walls drawn by a face, squared, their target shown, an undo keeping their chain, at 9n ([R24](#r24)); a surface's material set, the face a tap means, at 9k ([R25](#r25)); openings fitted by the tools, tapped in their gap, dragged onto another wall, at 9o ([R26](#r26)); a storey's floor slab selected, a category of the Elements list deleted at once, the walls see-through in the edit mode, at 9u ([R27](#r27)); a room's floor offset, at 9x ([R28](#r28)); the Roof tool, a roof's sides set, windows placed on a slope, at 9l ([R29](#r29)); free measurements, free texts and a room's name, at 9q ([R30](#r30)); elements copied to another level, a storey's walls from the outer walls below, at 9p ([R31](#r31)); stairs moved and set once placed, a measurement's ends moved, a material from a colour, a slab's thickness set, at the user's check of 2b ([R32](#r32)); an object tilted, a solar panel laid on a slope, at 9t ([R33](#r33)); windows on a slope placed by the Window tool, the Roof tool no longer placing them, at the user's check of 9t ([R34](#r34)); Select narrowed to a kind, hidden marks set on several at once, at 9y ([R35](#r35)); an underlay's picture replaced in place, at 9z ([R36](#r36)); layers added, renamed, removed, elements put on one, an edit's additions on the layer chosen, at 9za ([R-new-layeredits](#r-new-layeredits)) |
| **Relations** | D-002 (the core knows no UI; native and web through `Platform`); D-003 (geometry derived, never stored); D-005 (the model edited: rooms as polygons, imported shapes dropped once edited, measurements' bindings); D-007 (joins derived from the walls' ends, selection in plan); D-008 (solids derived per level); `docs/plan/avancement/etape-4.md` (the step) |

## 1. Context

Step 4 lets the user correct and edit their house, on the desktop and on the iPad: walls drawn, moved and deleted,
doors and windows placed, rooms, floors and slab openings redrawn where the import gave them loosely, furniture
moved; every edit undone and redone; the result saved.

What exists:

* the model (D-005): levels of parametric elements; an opening names its wall and sits at a distance along it;
  rooms, slab openings and a storey's floor slab are polygons, the floor slab held by the storey, beside its level;
  `Project::validate` lists what breaks the invariants, but checks neither floor slabs nor objects' sizes, and
  refuses only walls of no length where joins ignore walls under a millimetre;
* everything drawn is derived (D-003): the plan's drawing (D-007) and the solids (D-008), per level. Joins are not
  stored: walls join where their ends lie within half the thicker wall of each other, or where an end lies on
  another wall (a T), so moving one end of a corner alone breaks the corner;
* the app changes a door's or window's leaves in place (lot 2d), and derives everything again when a counter of
  changes for the whole project moves: the plan, the solids, and the textures (decoded, resized, with their
  mipmaps), about 150 ms on the iPad for the user's project (lot 3i), for a flipped hinge. Nothing records an edit;
  nothing undoes one.

What editing must handle:

* undo and redo of every edit, on an iPad that has no keys;
* a drag, which moves an element through many positions before the finger lifts;
* references between elements: an opening and its wall, walls joined by their ends, a measurement's ends and the
  elements they are bound to;
* the user's project (lot 4a, natively, release build, progress file): its largest level 27 KB of model JSON (27
  walls, 12 openings), cloned in 3 µs; its plan drawn in 0.6 ms and its solids built in 1.9 ms;
* the user's answers (2026-12-08): rooms stay as drawn when a wall moves (until step 9's plan had them follow,
  [R20](#r20)); editing is a mode of its own; the cleanup of imported
  walls runs on demand;
* the user's project reproduced by hand in the app (2026-12-09, [R16](#r16)): the snap took a storey below's outer
  corner or its axis without saying which, leaving walls 5 to 10 cm askew; a window tapped beside a door was refused,
  its default width wider than the stretch left between them; Fill from the walls failed on a closed room without
  showing where it leaked, and the Floor tool (now Slab) followed the storey below without saying so
  ([R21](#r21)).
* doors higher than a low wall placed at their usual size without a word, an opening selected by its leaf only and
  a slab opening over it taking the tap first (step 9's reproduction, [R26](#r26));
* walls drawn by hand over a storey below, a few centimetres askew, one end snapped to a corner below and the other
  to an axis: Align with the storey below left them askew, out of its reach at one end (step 9's reproduction,
  [R17](#r17)).
* a project begun from scratch: storeys added, removed, renamed, raised or lowered, made taller or shorter, which
  the reproduction could not do ([R22](#r22)). Such an edit changes which storeys there are, their
  order and their elevations: no level's snapshot holds that.
* a project begun from its plans (step 9's reproduction, [R23](#r23)): each level's scanned plan
  imported as an underlay (D-005: a picture, its centre, size, turn and opacity), at a scale nobody knows, turned as
  the scanner left it; the plans of several levels brought to one scale and one place, a storey's over the one below,
  on the iPad, by touch. The model held underlays, the app could neither import nor place one.
* drawing walls in that reproduction ([R24](#r24)): a wall drawn by its axis only, where a plan or an
  underlay gives its face; no right angle to ask for; the snap's target not shown before the tap; an undo ending the
  chain of walls; once, a length typed then Enter drawing nothing, without a message.
* a split level (D-005): a room's floor raised or lowered within its storey, typed in its panel
  ([R28](#r28)).
* the same reproduction: no measurement (dimension line), room name or free text could be made
  ([R30](#r30)).

## 2. Options considered

**What an edit is:**

* the app changing the model in place, as lot 2d's leaf corrections do;
* **a value in the core** (`h3d_core::edit`), saying what changes in the model's terms, applied by one function
  that also applies its consequences.

**How an edit names a level:**

* by its place in the list of levels, as the app's level selector does;
* **by `Site` or its storey's identifier**, which stays right when storeys are added, removed or reordered.

**How an edit is undone:**

* inverse edits: applying an edit returns the edit that undoes it; the least memory, but an inverse to write, and to
  get right, for every kind of edit (a wall removed with its openings must come back with them, in their order);
* a snapshot of the whole project before and after each edit: exact by construction, a whole project per step;
* **a snapshot of the levels an edit changes**, before and after: exact by construction, a level per step; **and of
  every storey for an edit of the storeys themselves** ([R22](#r22)), whose list no level holds.

**What an edit of the storeys snapshots** ([R22](#r22)):

* the whole project: the simplest, but an undo puts back what changes outside the history (the project's name, kept
  in a browser under a new one; a material imported);
* **every storey**: the list it changes, the site, the name, north and the materials left as they are.

**What follows a storey's floor or top that moves** ([R22](#r22)):

* the storey alone: the storeys above overlap it, or a gap opens under them;
* **the storeys above, by as much as its top moves**; the storey below, when its top met this storey's floor or would
  pass it, ends at it, its height following. A storey added above another moves the storeys above by its height; one
  added under the lowest moves nothing; one added inside the storey below ends that one at its floor; a storey removed
  over another brings those above down so that the next takes its floor, the lowest removed moving nothing.

**How far back:**

* every edit since the project opened;
* **the last 200 edits**, the memory bounded.

**When an edit is refused:**

* when the project has any issue afterwards: an imported project with one flaw could not be edited at all;
* **when the edit adds an issue** the project did not have.

**A drag:**

* an edit per frame, each recorded;
* **one edit, previewed**: applied from the state before the drag at each frame, recorded once when the drag ends,
  dropped if it is cancelled.

**What follows a wall's end that moves:**

* that end alone: the walls joined to it come apart;
* **what is joined to it**: the other walls' ends at the same node move with it, and the ends standing on the wall
  (its T's) move as the point of the wall they stand on does.

**Where a wall's openings go when the wall changes:**

* they keep their distance from the wall's start;
* **they keep their distance from the end that does not move**, and move with the wall when both ends move by the
  same amount;
* they keep their place in plan, projected onto the new axis.

**A wall shortened past one of its openings:**

* the opening slid back within the wall, or removed;
* **the edit refused**: a drag shows its last position that held.

**Rooms against the walls that bound them** (the user's choice):

* rooms follow the walls, recomputed from their faces (LH3D's way);
* rooms stay as drawn; a tap inside walls makes a room again (the choice until [R20](#r20));
* **an outline's edges lying on a wall's face or axis follow that wall** ([R20](#r20)); the rest of
  the outline as drawn.

**A free measurement's offset** ([R30](#r30)):

* a fixed offset, the line put at the second tap: two taps, but the line where the tool says, moved after;
* **a third tap through which the line goes**, or the offset typed: the line where the user wants it at once, a
  finger having no hover to show it.

**Measurements bound to elements:**

* a bound end follows its element (D-005 kept the bindings for that);
* **a measurement keeps its points**, its bindings going stale when a bound element moves, and unbound when it is
  removed.

**How the app follows an edit:**

* everything derived again, as now;
* **the levels the edit changed derived again**: their plan, and their solids; the textures only when a project
  opens.

**Where editing happens** (the user's choice for the mode):

* anywhere, always: a drag on an element moves it;
* **an edit mode in the plan**, holding the tools; outside it the plan is viewed as now.

**Where the selection lives:**

* in the model, saved with it and undone with it;
* **in the app**, a matter of what the user looks at.

**Several selected, without a keyboard** ([R18](#r18)): the iPad has no shift.

* a long press adding to the selection: egui tells it from a drag that starts slowly badly, and nothing shows it;
* a drag from empty space drawing a rectangle in the Select tool: one finger would no longer pan there, as it does
  everywhere else;
* a toggle beside Select, Several: taps add, a drag draws a rectangle, as shift does on a keyboard; a button more,
  which the user did not like ([R19](#r19));
* **Select tapped again, chosen already: Select several**, its name saying so, tapped again back to one: the same,
  with no button more ([R19](#r19)).
* **Select narrowed to a kind by the row of kinds the tools to add share, rather than a menu of its own**
  ([R35](#r35)). The user's request: on a crowded storey, a door is hard to tap past its wall, a
  measurement past a room; one tap on the kind, already in view, narrows the next taps and rectangles, and Select
  alone stays as wide as ever.

**Placing an underlay** ([R23](#r23)):

* its centre, size and turn typed: the scale of a scan is unknown, and found by trial;
* handles dragged on the plan (move, scale, turn), as a picture editor has them: by eye, a finger's width off;
* **by two of its points**: tapped on its picture, then the distance between them typed (its scale, its first point
  staying), or each matched to a point of the plan tapped after it (a wall's corner, a point of the storey below's
  underlay): scale, turn and place at once, as two pins put a sheet in place; its turn, its width and its opacity
  typed besides.

**How a storey's floor slab is selected** ([R27](#r27)): the slab is the storey's, beside its level, with
no identifier.

* an identifier of its own, in the schema;
* a selection key beside the identifiers, which every place holding the selection learns;
* **its storey's identifier**, which names no element of any level.

**Snapping:**

* in the app, against what is painted, in pixels;
* **in the core** (`h3d_core::snap`), against the model's geometry, within a reach in metres that the app converts
  once from screen points.

**What a point snaps to:**

* the nearest target of any kind;
* **targets by class, in priority**: points first, then lines, then steps of direction and length.

**A grid:**

* a grid to snap to, as LH3D offers;
* **no grid**: the house's own geometry.

**What the snap says it took** ([R16](#r16)):

* the element, and the point or line, the front end left to guess which;
* **the kind too**: a wall's end or a corner, an axis or a face, where an opening's side goes.

**A wall meant square** ([R16](#r16)):

* the steps of 15° alone, which a point or a line within reach beats;
* **a direction forced by the front end** (square to the wall drawn before or to the plan's axes, or along an angle
  typed), before every target; the targets met along it.

**An opening wider than the stretch it is tapped in** ([R16](#r16)):

* refused, or moved to a stretch wide enough however far (`within_free_span`), as since 4h;
* **shrunk to the stretch tapped**, free of walls and of the wall's other openings, unless narrower than a width the
  front end asks at least; then moved to the nearest stretch that wide.

**Which line of a wall its points give** ([R24](#r24)):

* its axis alone, as before: a wall meant flush with a face of a plan or the storey below drawn half its thickness off;
* **its left face, its axis or its right face**, the user's choice in the Wall tool, kept while a chain goes on.

**A wall drawn by a face, joined to the one before:**

* each wall beside its own points alone: at a corner, the axes' ends lie apart by more than the joins' tolerance and
  the walls do not join;
* **the wall before ending where the two axes meet**, put again in the same edit as the new wall
  (`Edit::PutSeveral`), the faces then meeting at the point tapped.

**An undo while walls are being drawn:**

* ending the chain, as any edit not the tool's own;
* **taking back the chain's last wall, the chain going on from that wall's start**, when that wall is the last change.

**A right angle without a keyboard:**

* shift alone, which the iPad has not;
* **shift, or Right angle in the tool's rows** for a finger, as Several is for the selection.

**An opening's usual size on a wall lower than it** ([R26](#r26)):

* placed at that size all the same, its head above the wall, as LH3D allows;
* refused;
* **its head brought down to the wall's top**, a window's sill lowered only so far as to keep half its height.

**Where a tap selects an opening** ([R26](#r26)):

* on what its symbol draws (its leaf, its arc), under anything drawn over it, as since 4h: an empty opening, which draws
  nothing in its gap, hardly at all;
* **anywhere in its gap**, across its wall's thickness, before whatever the plan draws there.

**An opening dragged off its wall** ([R26](#r26)):

* kept on its wall, sliding along it: moved elsewhere only by deleting it and placing another, losing its leaves and
  its mesh;
* **put onto the wall under the pointer**, its middle there, fitted to that wall's free stretches without being
  narrowed, in the same drag.

**Walls out of plumb between storeys** (the user's choice, 2026-12-09, [R13](#r13)):

* the storey below's walls drawn faintly in the edit mode, and snapped to, each wall corrected by hand;
* a command aligning the walls nearly over those below at once;
* **both**: the command for what lies within a few centimetres, the snapping for the rest.

**Walls nearly square, aligned with the storey below** ([R17](#r17)):

* left as drawn, the user correcting each by hand;
* squared to their neighbours at their joints: local, but a room's walls squared to each other may stay askew to
  the house;
* each wall onto the first direction of a frame within 2° of it: a storey turned 1.5–2° off the storey below splits,
  some walls onto the frame below, others onto their own, less square than drawn;
* **the storey's walls clustered by direction, each cluster squared whole**: onto a direction of the storey below
  when its mean lies within 2° of one, else onto its own mean when two of its walls meet at a joint, else left as
  drawn; a wall over a wall below parallel to it.

**How the squaring settles:**

* in rounds, squared then lined up until a round moves nothing: a run's line through its middles creeps as ends
  slide along walls at an angle, and on rooms 10 cm off square some storeys walk on at each press or go round a
  cycle of presses;
* **one pass decided from the storey as it is**: each wall's direction, each run's line, the joints seated once,
  then lined up once; a second press finds every wall on its direction and every run on its line. Checked so, and
  when the check fails, the storey only lined up, said.

**What breaks a tie** (two lines in line at a joint, a run's line, a joint's point):

* the walls' order in the level: the result hangs on it;
* their lengths, the longer first: the alignment changes them, and the next press decides otherwise;
* **their identifiers**: fixed, whatever the order.

**About what a wall squared turns:**

* about its end at a joint with a wall lined up: that corner stays, but the far end moves the whole skew, and a
  wall between two such joints has no single end to keep;
* **about its middle**: each end moves half the skew; its joints seated as a wall lined up seats them.

**What a wall lines up on, over a wall of another thickness** (the user's choice):

* the axes: the difference of thickness shared between both faces;
* the nearer face: the least move, but a façade may step in or out;
* **the outer face, the axis for walls inside**: façades plumb, the difference going inside.

**The cleanup of imported walls** (the user's choice):

* at each import, in the importer;
* **an edit on demand**, in the core, undone at will.

## 3. Decision

* **An edit is a value** (`h3d_core::edit::Edit`) in the model's terms: put an element (added, or replacing the one
  with its identifier), or several of one level at once ([R24](#r24)), remove an element, move a wall's end, move an element, set a storey's floor slab, clean up
  the walls, align a storey's walls with the storey below's ([R13](#r13)), add, remove or set a storey (its name,
  elevation and height, [R22](#r22)), give an underlay to another level
  ([R23](#r23)). An edit names the levels
  it changes, each by `Site` or its storey's identifier: one level for all but the cleanup, which runs on every
  level. One function applies it with its consequences; the app builds edits from the user's gestures and never
  changes the model otherwise.
* **What the edits act on:** walls, openings, rooms, slab openings, objects, roofs, measurements and underlays
  (`Element`, the last three put whole, [R18](#r18)), storeys' floor slabs, and any
  element's hidden mark ([R7](#r7)), several elements' at once, of one level or more, as one edit
  (`Edit::SetHiddenSeveral`, [R35](#r35)): the Elements list's level and category headings. The project's layers
  (D-new-layers, [R-new-layeredits](#r-new-layeredits)): one added (`Edit::AddLayer`), renamed (`Edit::RenameLayer`, a
  name left empty refused), removed (`Edit::RemoveLayer`, its elements to the first, the last refused); elements of any
  levels put on one (`Edit::SetLayer`); and any edit wrapped in `Edit::OnLayer`, what it adds put on the layer chosen,
  one entry in the history. An element's layer goes with it as its mark does: removed with it, moved with an underlay
  given to another level, kept by a copy, a Duplicate and a cut's new half. A wall is cut in two, a room cut along a line or merged with a room it touches
  ([R8](#r8)); two rooms whose floors lie at different heights are not merged (`FloorsDiffer`): one floor would
  move unasked ([R28](#r28)). A removal also takes measurements, underlays, panels and whole roofs, and the
  marks of what it takes; several elements, of one level or more, are removed as one edit
  (`Edit::RemoveSeveral`), what one takes with it (a wall's openings, a roof's windows) passed over, one given
  twice counted once, an element not there refusing them all; a roof window among them without its roof stays, the
  edit's name saying so, and alone is refused ([R18](#r18)); an imported roof window alone is
  refused while its roof keeps LH3D's faces, since it would change the roof's imported shape (D-005); once they
  are dropped, and a window placed on a slope always, it goes alone ([R29](#r29)). A roof is put whole (`Edit::Put`), its sides and its windows on a slope with it; a
  roof without LH3D's faces that the generator does not build (D-008) is refused, `EditError::RoofNotBuilt` naming
  the generator's reason as its source, so that a roof never vanishes for an edit ([R29](#r29)).
* **A surface's material** ([R25](#r25)): `Edit::SetMaterial` sets the material of one
  surface of one element (`MaterialSlot`: a wall's left or right face, its left face's also its openings' reveals; a
  wall's top; a room's floor; the storey's floor slab's top, underside or edge; a roof side's top, underside or edge),
  a material of the project's table or none (the front end's palette), refused for a material the table lacks, an
  element, a side or a slab that is not there; its level snapshotted, it is undone alone, the element's other surfaces
  and its shape as they were. A material added to the table (a picture imported as a new material's texture, stored
  in the bundle's `textures/`) is not an edit: the table only grows by it, an undo of the surface it was set on leaves
  it there unused, saved with the project; a picture the project holds already, byte for byte, gives its material
  again, and one longer than 1024 pixels is kept made that long. So is a plain colour, picked in the window (the
  surface's own colour offered first) and made a material without a texture, the table's material of that colour
  given again ([R32](#r32)). The picker (Edit > Materials…, a window, D-010)
  lists the selection's surfaces (a generated roof's those its sides draw: a gable its edge alone, a side whose slope
  lies in an earlier side's plane its edge alone, said so) and the floor slab's of the storey the selection stands
  on, or of the storey shown; it sets one of them: the one tapped last on the selection's last element, in 3D the
  part the ray met, which names its surface (D-008), in the plan a wall's face on the tap's side of its axis, the
  roof's side whose generated top holds the tap, a room's floor; else the first listed; each chosen in the window
  too. A surface chosen that the window no longer lists (another level shown, another selection) is dropped.
* **Elements copied to another level** ([R31](#r31)), as one edit (`Edit::CopyToLevel`): each
  copy at the same place in plan and the same height above its level's floor (D-005), under a fresh identifier the
  edit carries (the first, those after it in order), so that the edit says what it gives. A wall's openings go with it,
  re-pointed to its copy, and a roof's windows with it; an opening or a roof window without its host is passed over,
  a copy of nothing refused, and so is a copy into its own level. A measurement's end bound to an element copied is
  bound to its copy, to another unbound, its point kept. A wall's end at the top of its storey, within a
  centimetre, goes to the top of the storey copied into, a storey's top the underside of the floor slab above (the
  next storey's elevation less that slab's thickness, above its own elevation), the top storey's its height: an
  imported storey's height, LH3D stacking the slab above over it; the sample's, its storey's height reaching the next
  floor's top; a top within a centimetre of the storey's height is that height exactly, LH3D's elevations being
  rounded; other ends (a parapet, a gable's
  rise) keep their height, and so does every end copied to or from the site; an opening then reaching above its
  wall is copied as it is, as when a wall's height is typed lower (the model does not check an opening's height
  against its wall's). Nothing is joined to the walls already there (Clean up walls
  does it on demand). The copies are shown, a hidden mark staying with the original. `Edit::WallsFromBelow` copies
  the outer walls of the storey below onto a storey (those Align with the storey below tells, one face out and the
  other in), without their openings, those already drawn there (a wall there in line with it within 2°, within half
  the thicker wall of it, overlapping it along it) passed over, the edit's name and the status bar saying how many,
  refused when none is left. The Edit menu copies the selection's elements on the level shown to the storey above, below, or any level
  from a list, and the storey's walls from the one below; the level copied into is then shown, its copies selected.
* **What an edit keeps:**
  * a room's floor offset is the room put with its new offset (`Edit::Put`), typed in its panel ("Floor offset (m)",
    a drag one edit): nothing standing in it is edited, its objects, doors, windows and the slab under it following
    the floor as they are derived (D-005, D-008); a room lowered through its storey's slab, or raised to the storey's height (where the next storey begins), or a slab made thinner than a room lowered in it, is refused by
    `validate`; the field holds a typed value within that height ([R28](#r28));
  * a wall's end that moves carries what is joined to it: the other walls' ends at the same node (by the rule of
    D-007: within half the thicker wall) move by the same amount, and the other walls' ends standing on the wall
    (a T) move as the point of its axis they stand at does, each end's move weighted by that point's place along the
    axis; a wall moved whole carries them all alike. The walls carried are not carried further;
  * a wall's openings keep their distance from its end that does not move, and move with it when it moves whole; a
    wall removed takes its openings with it; an opening moves along its wall only (onto another wall by a put), and
    no further than its wall's ends; dragged, it snaps and stays within the wall's free stretches ([R5](#r5)); dragged
    over another wall, once the pointer has been over its own or the drag started in its gap (a door's leaf at a
    corner lies over the wall beside it), it is put on it, its middle under the pointer, in the stretch free of walls
    and openings that holds it or the nearest one wide enough, never narrowed, then snapped there as along its own,
    its head brought down to that wall's top as the tools place it, which the status bar says when the drag ends;
    over its own wall or over none, it slides along its own; one drag, one edit (a move and a put of one opening are
    one gesture, named a move) ([R26](#r26)); its
    width typed keeps its middle, its height its sill, its sill its height, and its mesh follows; a door or window
    duplicated keeps its mesh and its leaves, placed beside it where there is room;
  * a wall put in place of itself (its thickness, its heights) keeps its openings' distances from its start and
    carries nothing joined to it; a length typed moves an end, as a drag does ([R1](#r1));
  * rooms, slab openings and the floor slab follow the walls that bound them ([R20](#r20),
    `edit/follow.rs`), whatever the edit that moved the walls (a wall's end or a wall moved, a wall put with another
    thickness, a storey or a wall aligned, walls merged, the cleanup): an edge of their outline whose two ends lay
    within 1 cm of a wall's face or axis, the edge overlapping the wall along it by 1 cm at least, lies on that face
    or axis after it, moved and turned with it. A face reaches half the wall's thickness past an end joined to
    another wall, where it meets the other's face at a corner, and stops square at a free end: a room touching a
    free end at its corner only does not follow it. An edge along several walls in line is cut where one wall's
    axis gives way to the next's, when their lines are no longer one; of walls over the same stretch, the one along
    the most of the edge holds it, then the first by identifier. A wall merged into another takes its edges onto
    the other's lines; an edge on a wall removed stays. A corner of the outline is found again where the lines of
    its two edges cross; at under 1° they are parallel, and the corner is put on both, a step between them when
    they lie apart. Edges on no wall keep their lines, their ends sliding along them, but by no more than ten times
    as far as the wall moved there: an edge on no wall meeting a wall's line at under about 6° is turned onto it
    instead, rather than its corner slide far along it. An outline that would cross itself or turn over stays as
    drawn rather than refuse the edit, and the edit's name says so ("move a wall; 1 room left as drawn"). Rooms
    follow their storey's walls; the floor slab and its openings follow them too, and the storey below's walls, on
    which they rest, only when those moved themselves (the cleanup): an edge on both a wall below that stayed and
    a wall of the storey that moved goes with the storey's. A storey's walls moved leave the floor slab of the
    storey above as drawn: an edit changes the levels it names;
  * measurements keep their points; their bindings go stale when a bound element moves, and an end bound to a
    removed element is unbound. Dimensions that follow their elements are step 6's. A measurement moved whole
    (`Edit::Move`) comes unbound, its points no longer its elements'; a free text moves by its point
    ([R30](#r30));
* **An edit is refused** when it names a level or an element that is not there, or when it adds an issue to
  `Project::validate`'s: the issues after it, as a multiset of their element and problem, against those before;
  issues the project already had (an import's) do not refuse it. A refused edit leaves the project as it was.
  `validate` grows with the edits (lot 4b): a floor slab's outline and thickness, an object's size, a wall shorter
  than the joins' tolerance, points that are not numbers; two openings of a wall overlapping, an opening below its
  level's floor ([R5](#r5)); a measurement whose ends meet ([R30](#r30)). An opening's head above its wall is no issue: LH3D allows it, and the user's project
  has such doors.
* **A history** (`h3d_core::edit::History`) records, for each edit applied, its name and the levels it changed,
  before and after; a level's snapshot is the site's level, or the storey with its floor slab and its level. An edit
  of the storeys themselves (`Edit::AddStorey`, `RemoveStorey`, `SetStorey`; `Edit::whole`) records every storey
  instead, and names every level as changed ([R22](#r22)). Undo
  puts the levels before back, redo the levels after; a new edit drops what could be redone. It keeps the last 200
  edits: about 11 MB of the user's largest level, by its JSON's size, at most for edits of one level; an edit of the
  storeys keeps the user's four storeys, 70 KB of compact JSON, twice, so 28 MB were the 200 all of them
  ([R22](#r22)); its memory is measured at 4b.
* **A drag is one edit**: the history keeps the state before it; at each frame the edit is applied again from that
  state, and when it is refused the last state that held stays shown; the drag is recorded once when it ends, and
  not at all when every step was refused. An edit of another element, another wall's end or other levels ends the
  drag under way and begins its own ([R1](#r1)).
  Escape, or a second finger landing (two fingers pan), cancels it and puts the state before back; an undo during a
  drag records it first, then takes it back. Only recorded states are saved (lot 4c).
* **The app derives again only the levels an edit changed**: a counter per level, their plan and their solids built
  again; every level after an edit of the storeys ([R22](#r22)), the level shown kept by its
  identifier, a storey shown that is removed giving way to the one below it. The textures are built when a project
  opens, and again when the table gains a textured material ([R25](#r25)); no edit changes
  the table. While a drag
  moves, the plan follows each frame, the 3D view when the drag ends.
* **An edit mode in the plan** (the user's choice). Outside it, one finger pans and a tap selects, as now. In it,
  tools:
  * Select: a tap selects, an opening anywhere in its gap (between its sides, across its wall's thickness) before
    what the plan draws there, a slab opening over it say, and within the tap's reach of its gap after it, an object
    against the wall under a window staying the object's ([R26](#r26)); a
    drag moves what it starts on: a handle of the selection (a wall's end, a polygon's corner, an
    object's turning handle, a measurement's end), else a wall, an opening, an object or a stair under the finger,
    which it selects, a stair's start snapped as the Stair tool's first tap ([R32](#r32)), a window on a roof's
    slope (a generated roof's, or ours on a roof keeping LH3D's faces) along its slope by as much as the pointer,
    taking a drag starting within it over what would only pan (a room's inside, a slab, its roof), never over an
    object, a wall or a stair, refused off its slope ([R34](#r34)); a room's,
    a slab opening's or the floor's inside is no handle, and a drag there pans. Split and Merge with…, under it, act
    on the selection (below, [R9](#r9)). A storey's plan draws the site under it: the site's objects there (trees,
    a car, the garden's structures, which go on the site whatever the storey shown) are tapped, dragged, turned and
    deleted as the storey's own, after them, a drag standing them against the storey's walls, those the plan shows
    ([R14](#r14));
  * Add: Wall, Door, Window, Opening, Room, Slab opening, Slab (the floor slab), each drawing its element; while one is being drawn, a
    one-finger drag aims the next point (a finger has no hover), and pans otherwise ([R4](#r4)). The Wall tool: a
    tap starts a chain, each next tap ends a wall and starts the next, a tap on the last point ends the chain, on the
    first closes it from two walls on; a length typed on the keyboard with the pointer over the plan, or in the side
    panel with an angle, draws the next wall along the aim; any other edit, another level, tool or project, a redo
    or Escape ends the chain, and an undo of its last wall takes it back, the chain going on from that wall's start
    ([R24](#r24)). Its points give the walls' left face, their axis or their right face, the user's
    choice (Alignment: Left, Axis, Right), greyed while a chain goes on: each wall's axis lies half its thickness beside its points' line, and ends
    where it meets the next one's, each beside its points by its own thickness (changed mid-chain, the wall before
    keeps its own), the wall before put again in the same edit (`Edit::PutSeveral`), the first too when the chain
    closes; a corner past a wall's other end is refused, saying why, and so is a corner farther from its point than
    D-007's mitre limit (`MITRE_LIMIT` times the thicker wall), or turning straight back, by a face. Corners are met
    within the chain only: a chain drawn by a face that starts or ends on an existing wall's end has its axis's end
    half a thickness beside it, beyond the joins' tolerance, and does not join it there (the roadmap's reserve). A
    wall that would run inside another along it (nearly parallel, their bodies overlapping across and along by more
    than a centimetre) is refused, saying so: a wall drawn by a face from a point on a thick wall's axis. Shift, or Right angle for a
    finger, forces each point square to the wall before, the first to the plan's axes (`snap::Constraint::Square`).
    Where the next point would land is shown before every tap, the first too: what it snapped to marked in the plan
    (a point's own place, its kind named, "below" for the storey below's) and said in the status bar with its
    coordinates, which the tool's `x` and `y` fields show and take, typed, for a point exactly. A length typed, or a
    field's text, that draws nothing says why: no chain under way, not a number. The tool's rows (thickness, height,
    the line, Right angle, the next length and angle, `x` and `y`) stay the same while it is chosen, within the side
    panel's field column (D-010). The Door, Window and Opening tools: a tap on a wall shown places one at the tool's
    size, its rows in the side panel (width, height, sill, named for the kind: Door width…), at first the size such an
    opening usually has; its middle where tapped, fitted to the wall's stretch free of walls and openings
    (`snap::fitted_to_free_span`, below), none narrower than 40 cm taking one; its head no higher than the wall's top
    over it, a window's sill lowered only to keep half its height; the status bar saying when it was narrowed, moved
    beside what stood where tapped, or lowered ([R26](#r26)); it is built from our kits (D-011)
    ([R5](#r5)). Off any wall, the Window tool places a window on the slope of a generated roof under the tap,
    of the storey shown or one above, the highest there (in the 3D view, the roof of any level the tap met, within 0.5 m),
    centred where tapped, on the sloped side whose face the generated roof shows there (`solid::roof_side_at`), at
    the tool's roof window size (the kit's, 0.78 by 1.18 m, by default), put with its roof on the roof's level and
    selected; on a roof keeping LH3D's faces, in space in the face's plane, as LH3D's own (D-005), removed alone
    ([R34](#r34)). The Roof tool
    ([R29](#r29)), one of two choices in the side panel, each a tap: over
    the walls, a roof along the outer faces of the walls around the tap (the largest outline of the storey's walls
    holding it, as the Slab tool's), provided they close round something: walls that leak are not roofed, the narrowest
    gap named (`regions::gaps`); or over a room, along the outline of the smallest room holding the tap. A roof stands
    on its storey's top: its base at the
    storey's height (D-005); its sides from a shape (gable: over a convex outline the sides along its longest edge
    slope, or those square to it with the ridge turned, the others are gables; over another outline the wings' ends are
    gables, the edges between two convex corners no longer than such a neighbour; hip: all slope; shed: the longest
    edge's side alone; flat: all at 0°), a pitch up to the generator's 75°, an overhang and a thickness
    (`h3d_core::roofing`); on the storey shown, never the site. An outline the generator refuses as neither convex nor
    of right angles is squared (`roofing::squared`) when every edge runs within 2° of square, as 9c squares walls, and
    the status bar says so; else the corner farthest from square is named. What the generator refuses, or a tap off the
    walls, a room or a slope, is said in the status bar;
  * Add also Measure and Text ([R30](#r30)): Measure's first tap gives a free
    measurement's start, its second its end, each snapped as a wall's end is (the second by steps from the first),
    its third the point its line goes through, which puts it, bound to nothing (`Measurement::free`); its offset may
    be typed in the side panel instead of the third tap; another edit, level, tool or project, a tap on the start
    again or Escape drops it. Text's tap places a free text there, centred on the point, not snapped, saying "Text"
    at the tool's letter size, selected for the side panel to change it. With Select, a drag on a text moves it, a
    drag starting on a measurement's dimension line (not an extension line, which runs over what it measures, where
    a drag pans) moves the line by as much as the pointer moves across it, its ends staying; a drag on an end of the
    measurement selected moves that end, snapped as a wall's end is (by steps from the other), and frees it of what
    it was bound to ([R32](#r32));
  * two fingers pan and zoom, in every tool.

  The selection panel edits whatever is selected, in the plan or in 3D, in the edit mode or not: a roof one side at a
  time (Previous side, Next side, the side drawn along its edge in the plan from its first point; another roof
  selected shows its first): sloped or a gable (an imported side of another kind shown as neither), its pitch,
  overhang and thickness, a drag of one a single edit, Same for every side copying them to the others; an imported
  roof losing LH3D's faces at the first, its sides of another kind made gables, said so ([R29](#r29));
  a window on a slope its size, one of ours on a roof keeping LH3D's faces too, put again at its middle in its face's
  plane ([R34](#r34)); values typed
  (lengths in metres, angles in degrees, converted once), applied once when typed (on Enter or when the field is
  left), a drag of a value one edit, a value shown never edited ([R2](#r2)), a door's leaves, a room's name, a free
  text's content, letter size and angle, a measurement's offset ([R30](#r30)), a stair's shape and turn, its
  risers (shared between its flights as the Stair tool shares them), the way it climbs, its width, going and a U's
  well, while the Stair tool, whose own rows set the next stair, is not chosen (its shape and sizes then said), a
  floor slab's thickness, its top
  staying at the storey's floor ([R32](#r32)), Delete
  and Duplicate; so do the keys
  (Delete, Backspace, the usual Duplicate). Undo and Redo are buttons, with the usual shortcuts on a keyboard. The
  cleanup is a button of the project. The 3D view's gestures only select and look, but a tap with
  the Object tool, which places the object chosen where it meets the model, in plan, as a tap in the plan does (a
  solar panel on a roof's slope, [R33](#r33)), and one with the Window tool, a window on the roof it
  met, else in the wall there ([R34](#r34)).
* **The selection is the app's**, not the model's, and a set ([R18](#r18)): its elements in the
  order they were added, the last the one whose fields, handles and tools show. A tap selects one alone; a shift or
  command tap, in the plan, in 3D or in the Elements list, adds one or takes it out; in the edit mode, Select tapped
  again once chosen, named Select several then, does as much for a finger, in the plan, in 3D and in the list (tapped
  again, or another tool chosen, back to one, [R19](#r19)), and with it or shift a drag in the plan
  draws a rectangle adding what it holds whole (`Drawing::held`: every item of the element of a family shown inside
  it), as a tap would take it: the level shown's elements and the site's objects drawn under the storey, not
  underlays, which no tap selects; a tap on nothing clears it. A kind tapped in the edit mode's panel while Select is
  chosen narrows what a tap or a rectangle takes, in the plan and in 3D, to elements of that kind (Door: openings
  with a door; Slab: the storey's floor slab; Roof: roofs and their windows; Measure: measurements), what lies over
  them passed by; tapped again, or Add chosen, Select takes every kind again ([R35](#r35)). Selecting several, one finger draws the rectangle
  wherever it starts and the selection shows no handles, two fingers pan; it goes back to one when the edit mode is left
  or the selection deleted. What was tapped in 3D stays selected when a family hidden in plan hides it, each element its own.
  A storey's floor slab, held by the storey and no element of its level, is selected by its storey's identifier,
  which names no element ([R27](#r27)): from the Elements list, where it comes first, and by a tap in
  3D; Delete removes it, alone or among several, in the same `Edit::RemoveSeveral`, where it is given as its
  storey's identifier on that storey's level. The Elements list by category deletes a category at once, its
  heading's bin asking first as a row's does: the elements of that kind the search finds, as one
  `Edit::RemoveSeveral`; ordered by storey, every level is listed from the top, its heading's eye and its categories'
  hiding or showing at once what they list ([R35](#r35)), a row of another level tapped showing that
  level and selecting it; doors, windows and openings have their headings, apart from their walls (the tree, an
  opening under its wall, stays in the hidden-first order).
  Delete, Backspace, the side panel's Delete and the bin of a row selected with others remove them all as one edit,
  undone at once. With several, the side panel shows their count and kinds, Delete, and Copy id and Hide greyed;
  there are no handles, Split and Merge with… are greyed, Duplicate is one element's, and a drag moves what it
  starts on, alone, selecting it. An edit or an undo that removes selected elements takes them out of the set, the
  rest staying; an undo gives back the elements, not the selection.
* **Snapping in the core** (`h3d_core::snap`), within a reach: points first (walls' ends and footprint corners,
  rooms', slabs' and floors' corners), the nearest within reach; else lines (walls' axes and faces), the nearest;
  else, or along a line found, steps from the point drawn or dragged from (the wall's other end for a dragged end,
  the last point for a chain being drawn): a direction by 15° from the plan's `x` axis, a length by the centimetre.
  An opening snaps along its wall to the ends of its wall's free stretches and its neighbours' sides ([R5](#r5)); an
  object's box to walls' faces.
  The snap names what it took ([R16](#r16)): a wall's end or a corner (of a footprint, a room, a slab opening, a
  floor) with where that point is, an axis or a face, where an opening's side goes. A direction forced by the front end
  (`snap::Constraint`: square to a direction, the wall drawn before's or the plan's axes, or along an angle) comes
  before every target: the point goes on the nearer of its lines through the point drawn from, then, along that line
  and within reach of where it lands, the level's own targets first, onto the foot of a point, else where it crosses
  a line; then the storey below's, in the same order; else to the centimetre; it never leaves that line. Without one, the order above
  holds. An opening is fitted (`snap::fitted_to_free_span`) to the stretch of its wall free of walls and of the wall's
  other openings that holds its middle, else the nearest, of those at least as wide as the front end asks; shrunk to
  that stretch where narrower, as near its middle as the stretch allows.
  The element dragged is no target for itself, nor are the walls it carries ([R2](#r2)): their old places are no
  longer theirs. The snap returns what it snapped to, which the app draws as a
  guide. On a storey with one below, the walls of the storey below are drawn faintly under the level's own while its
  eye in plan is open (the Storeys window, D-010; by default, [R35](#r35)), and in the edit mode are
  targets too ([R13](#r13)): their ends
  and footprint corners after the level's own points, their axes and faces after its own lines, so that a wall
  drawn upstairs joins its own storey's walls, a centimetre or two off those below, before it lines up on them. Its
  hidden elements are greyed, or gone and no targets, as the level's own are. The reach is the tap's tolerance (8
  points with a mouse, 12 under a finger), converted to metres by the plan's scale.
* **An underlay is imported and placed** ([R23](#r23), `h3d_core::underlay`,
  `app/underlays.rs`):
  * Level > Import underlay… asks the platform's file picker (D-002) for a picture, a PNG or a JPEG (D-007's
    decoders); whatever file answers it is the picker's answer, never a project opened (Open…, Import assets… or a file dropped
    ending the request): anything else (a PDF, a HEIC
    photo) is refused with a picture's message. The picture is decoded once at import, turned as its camera's EXIF
    orientation says, and reduced to 4096 px on its longest side, the status bar saying so (then encoded again in its
    format, else stored as picked); one of more than 64 Mpx is refused, too large to decode in a browser's tab. It
    becomes an underlay of the level shown, one edit, its file stored in the bundle's `images/` (D-003) outside the
    history, as a material's picture is: an undo takes the underlay back and leaves the file unused; a file saved or
    exported leaves out any `images/` file no underlay names (`Bundle::write_pruned`, as D-011 prunes meshes), the
    browser's keeping holds it, an undo there naming it again. Named after its file, half see-through, unturned, its
    longer side across four fifths of the plan view and its middle there, so that every point of it is in reach of a
    tap; selected, the status bar naming View > Storeys… and View > Elements as the ways back to it. Replace picture…,
    among its fields (greyed while it is placed), takes a new picture the same way and puts it in the old one's place,
    its middle, width, turn and opacity kept, its height following, one edit ([R36](#r36));
  * the side panel shows the selected underlay's angle, opacity and width (its height following), each typed or
    dragged as an edit, and its level, chosen in a list: `Edit::UnderlayToLevel` takes it to that level as it lies in
    plan, its hidden mark with it, one edit over both levels (to its own level, refused); the plan then shows that
    level, the underlay still selected. No tap selects an underlay in the plan (above): it is selected in the Elements
    list, by its name, or when imported;
  * Scale by two points and Place on two points, in the side panel, need the underlay's level shown; each turns the
    edit mode on with a tool of its own (the Select tool's button, or Escape, stops it), the status bar saying each
    step. A point of the picture is kept as a fraction of its width and height (`PicturePoint`), whatever the
    underlay's place, and must lie on the picture; a point of the plan is snapped as a wall's end is (the level's
    points and lines, the storey below's walls), else taken where tapped: a point of the storey below's underlay.
    Scale: two points of the picture (a further tap on it moving the second, said so), then the distance between
    them typed in the side panel (Enter or Apply the distance): `Underlay::scaled`, the first point staying where it lies, the proportions and the turn kept. Place:
    a point of the picture, where it goes, a second point of the picture, where it goes: `Underlay::matched`, the one
    similarity taking each point of the picture onto its point of the plan, the proportions kept. A point within a
    tap's reach of the one before it of its kind is refused and asked again, and the core refuses two points closer
    than a millimetre (`PlacingError`); Backspace, or Take back a point, takes back the last. The last step places
    the underlay, one edit, and Select comes back with it still selected. The points are drawn as they are tapped:
    the picture's numbered, as it lies, the plan's crossed, each joined to its picture's point;
  * while an underlay is placed, the storey below's underlays are drawn under the storey shown, beside its walls
    (R13), more strongly than its walls (0.7 of their own opacity), unless the storey below's eye in plan is shut or
    View > Plan content leaves out the underlays; on the lowest storey, the site's underlays stand for them, the site's eye
    open or not; outside the placing, each other storey whose eye in plan is open is drawn faded, its underlays
    (with the underlays' family) then its walls ([R35](#r35)).
* **A tap inside walls makes a room** (the Room tool): the region enclosed by the walls' joined footprints, openings
  not counting as gaps, the innermost of nested ones, a block of walls standing inside it (a pillar) not taken out; a
  tap in a region not closed, or in a wall, makes nothing and says so, the core naming where the region leaks
  (`regions::gaps`: crossings that would close it, none needless, narrow ones first, none wider than a metre,
  [R15](#r15)); the plan marks those gaps, each a red bar between the walls' faces, ringed so that a slit shows at any
  scale, its width beside it, and the status bar gives each one's width and middle, until the next fill, another tool,
  level or project, leaving the edit mode, hiding the plan, an undo or a redo, an edit or a drag's step, or the tool's
  choice between filling and drawing corners ([R21](#r21)); the room overlapping the region most (by
  at least half the smaller) is made again, keeping its identifier, its name and its floor's material. The Slab tool
  fills the storey's floor slab along the outer faces of its walls and of those of the storey below, on which it rests
  (the user's imported floors follow the walls below), keeping its thickness and materials, as its hint in the status
  bar says, naming that storey, and a row under its choice in the side panel ("Rests on the walls below too";
  [R21](#r21), D-010); its panel is headed Floor slab tool, its hint says a room gives the floor
  seen, and a fill that sets the slab says so in the status bar, the floor seen in a room being the Room tool's; a
  fill that finds the slab there already (the same corners within a centimetre) says so in colour, as a refusal is; Remove the slab, in its
  panel, removes the storey's slab, one edit, the slab being no element a tap selects; where
  its fill finds no region, the gaps of the storey shown are marked first, closing them alone making the fill succeed,
  else those of both levels' walls together (`regions::gaps_around`), the news saying which lie on the storey below's
  walls (`regions::on_walls`) and naming Draw corners as the way out; the site has none. Either draws corner by corner
  instead, the user's choice in the side panel for each tool, as the Slab opening tool always does: each tap a corner,
  snapped as a wall's end is; a tap on the first corner closes the outline from three corners on, on the last ends it,
  as Escape does; Backspace takes back a corner; an outline whose sides cross is refused and kept, to be corrected.
  The Slab tool drags the floor's corners ([R6](#r6)).
* **The Split and Merge with… tools act on the selection** ([R8](#r8), [R9](#r9)), greyed until it is one they act
  on (a wall or a room of the level shown, not hidden; for Merge with… too since [R12](#r12)). With a wall selected, a tap
  on it (within the tap's reach of its faces) cuts it there, to the centimetre along it, away from its ends: the wall
  keeps its identifier from its start to the cut, a new wall runs on to its end, each with the openings it holds, a
  dimension's end bound to it with the part it lies on, its hidden mark on both; a cut through an opening is refused.
  With a room selected, a tap on its edge begins a cut, taps inside add its points, a tap on its edge again ends it and
  cuts the room: the larger part keeps its identifier and name, the other is a new room with the same floor and hidden
  mark; a cut closing on its start cuts nothing. Backspace takes back a point, Escape ends the cut. Merge with…: a tap
  on another room shown merges it into the selected one: one outline over both, the first's identifier, name and floor
  kept. The rooms must share an edge or face each other across at most the level's thickest wall and 2 cm, edges
  parallel within a degree and facing along that much at least: the strip between the edges that face, where their
  lengths overlap, joins them, a hole no wider than that (where the wall turns between them) is filled, and the floor
  then runs under the wall, which stays, its footprint counted in the room's area ([R10](#r10)); what lies in a strip
  (another room, no wall at all) is not looked at. A wider hole is refused. A seam's corner one room has and the other
  lacks is put in both. With a wall selected ([R12](#r12)), a tap on another wall shown (one running its way first, near
  a joint) merges it in: in line within a degree and a centimetre, measured from either, end to end within a
  centimetre, of one thickness within a millimetre, their tops meeting within a centimetre; one wall from the outer
  end of one to the other's, the first's identifier, thickness and materials kept, the heights at those ends, running
  the first's way unless only the other holds doors or windows drawn by meshes (turned with a wall, a mesh would turn
  round in 3D; both holding some, running opposite ways, is refused); the openings of both where they are in plan,
  turned where their wall changed way; a dimension's end bound to the other unbound, as when a wall is removed.
  Walls out of line, apart, unlike or stepped are merged only once the user confirms: the status bar says why, the
  wall tapped is outlined as the selection is, and Merge with… becomes Force merge, dark on the warning's colour,
  offered only if forcing would merge them: a forced merge runs straight from the far end of one to the far end of
  the other, the first's thickness kept, refused beyond 1 m between their nearest ends, when the second turns more
  than 45° from the first's way going on from their joint (a wall folding back, a piece within the first), or when
  another wall stands at their joint (it would be left apart); a tap elsewhere, another tool, Escape or another
  selection forgets it. Either tool goes back to Select once it has cut or merged, when the selection no longer fits
  it, or on Escape (a cut under way ended first); a refused tap keeps it, saying why.
* **Furniture** ([R11](#r11)): with Select, a drag on an object moves it in plan, its height kept, a side of its box
  within the tap's reach of a wall's face, parallel within a degree and facing it, standing on that face (along each
  of the box's axes, on each side the face it would meet first, so that walls in line of two thicknesses take it into
  neither, then the nearer side; into a corner, on both; outside a wall too: `h3d_core::snap::against_walls`);
  selected, its turning handle stands ahead of it, 0.4 m past its front along its own `y`, a drag of it (not on the
  object itself, which a drag moves however far out the plan is zoomed) turning it about its middle by 15° steps, its
  angle from -180° to 180°, one edit. The selection panel types its angle (degrees), its tilt (degrees, short of 90°
  either way, [R33](#r33)) and its height above the floor (metres); Duplicate puts its copy beside it
  along its width, 10 cm apart, with its mesh, size, angle, tilt and height. An object of an asset placed `slope` (a
  solar panel, D-011) is laid on a roof's top (generated, or LH3D's faces) at the point it is placed, dragged or
  replaced, the roofs the user hid left out, its drag then no wall's to stand against: placed by a tap in the plan, on
  the highest of the roofs of the level shown and of the levels above; by a tap in the 3D view, on the one the tap
  met; dragged or replaced, on its own level's. It belongs to the level whose roof it lies on, which draws and hides
  it with its roof, the status bar saying so when that is not the level shown. On a flat roof its angle and tilt stay
  as set; on a split level the raise of the floor under it is taken off its height, which its level adds back (D-005).
  Another asset put in an object's place leaves it upright, unless placed `slope`, which lays it
  ([R33](#r33)).
* **A storey's walls aligned with the storey below's** ([R13](#r13)), an edit on demand
  (`Edit::AlignWithBelow`, `h3d_core::align`), on the storey shown when a storey lies below it, one entry of the
  history, with the count of walls it moved:
  * a wall lines up on a wall of the storey below parallel to it within 2°, overlapping it along their lengths by
    half the shorter at least, whose reference line lies within 5 cm of its own at both its ends; of several, the
    nearest;
  * the reference line is the outer face when both walls have one, facing the same way (façades plumb, a difference
    of thickness going inside), else the axis. A face is outer when, of the points 5 cm beyond it at a quarter, half
    and three quarters of its length, most lie outside the outline of its storey's walls joined; a face toward a
    courtyard the walls enclose counts as inner;
  * each end of a wall lined up goes straight onto its line; then each joint holding one is seated where two of the
    lines there cross (the most square pair), else where the line crosses the axis of a wall there that has none
    (ending there or running through): a corner stays a corner, a T's stem slides along itself, a wall joined to one
    lined up stretches or shrinks along its own axis;
  * a joint that cannot be seated gives up the lines of every wall there, and the joints are seated again: its walls
    stay as they were rather than come apart. It cannot when it would turn a wall round, or move an end farther than
    twice the joint's own offset onto the lines there (5 cm at least; a neighbour meeting the wall at under 30° would
    slide farther along itself), or than 10 cm when the point is the foot on the one line (a neighbour in line with
    a wall lined up, over another wall below or none, would turn about its far end). A wall that would come to
    overlap another's footprint gives its line up too: of the two, the one moved farther, or when it has no line (a
    wall carried), the walls with one at its joints, which carried it (a lining against a façade's inner face, its
    axis over the axis below);
  * of two walls in line meeting at a joint, over two walls below, the first keeps its line (by identifier,
    [R17](#r17)); the other keeps its far end, its end at the joint seated on the first's line:
    both cannot be lined up;
  * with the storey's command, a wall that lines up on none below is squared ([R17](#r17)),
    turned about its middle onto its frame. The storey's walls joined to each other (a room, a house; not rooms
    apart) are clustered by direction, a direction and its right angles alike, two walls within 2° of each other in
    one cluster and those within 2° of either. A cluster's direction is the storey below's bearing within 2° of its
    mean direction (weighted by the walls' lengths), else, when two of its walls meet at a joint (a room's corner),
    the direction the most of its length lies exactly along (then within 2°, then the first wall by identifier: a
    body drawn on the axes stays, its extension a little off turns to it), else none: a bay's sides, a wall alone at
    its angle stay as drawn, held on their own axes. The bearings
    below: the direction the most length of the walls below lies within 2° of (of equal lengths, the one the most
    length lies exactly along, then the first wall by identifier) takes those walls, and so on with the rest; the
    heaviest that fits a cluster, not the nearest. The pieces of a curve (a wall turning the same way by half a degree
    or more at both its joints with the walls in line before and after it, and the walls in line with such a wall,
    when their run strays from its chord by more than 5 cm, the reach) are left out, with no line, and the curve moved
    whole by the move of the one place it hangs from: its pieces keep their angles; a run straying less is a façade
    drawn unevenly, and squares. A wall turns onto its cluster's direction when within 4° of it, or onto the direction of the wall below it stands over (parallel within 2°,
    overlapping it by half the shorter, its axis within 30 cm of its middle) when that lies within 2° of the
    cluster's: a storey below a little off square keeps its walls' own. With no cluster direction, a wall over a
    wall below turns parallel to it. A wall that, turned so, would come within reach of the wall below lines up on
    it instead; a wall in line, end to end, with a wall lined up below takes that wall's direction when within 2° of
    its own (of several, the first by identifier): a façade going on past a wall below a little off square;
  * walls meeting end to end at a joint, each lined up below or squared onto one direction, the same, share one line:
    the line of the first lined up among them; else the line they lie on already; else the line of the longest among
    them square already (it keeps its place); else through their middles weighted by their lengths. A façade drawn
    in pieces comes out straight. A wall squared alone, or held on its
    axis, one end held by two other lines crossing there, turns or slides about that end rather than its middle;
  * the joints are seated once as above, a wall's neighbours sliding along their own axes; a line is given up as a
    line below is (an end moved too far, an overlap), and at a joint where two lines are in line, a wall held as
    drawn gives its up first (unless another line crosses theirs there, about which it slides), then one squared,
    then one lined up, every pair decided on the lines as they stand; a wall moved by however little at a joint carries
    the others ending there, so that the joint stays one point. The pass runs again once, lining up a wall the
    seating brought within reach and squaring nothing new;
  * every choice hangs on the storey as it is and, for a tie (two lines in line at a joint, a run's line, a joint's
    point), on the walls' identifiers, never on their order in the level nor their lengths: the result does not
    hang on the walls' order, and a second press finds every wall on its direction and every run on its line, and
    moves nothing. The pass is checked so: when a third would still move something, the storey is lined up only and
    squared once more from there, as the next press would, kept when that settles; else kept lined up only when
    lining up again moves nothing (`align::squared_with_below` says so, its `squared` false; `with_below` keeps its
    count); else left as it was. Whichever it keeps, the next press finds it again and moves nothing;
  * only the storey's command squares, not one wall alone; the lowest storey, where the command is refused, is never
    squared;
  * a wall whose ends would move less than a tenth of a millimetre stays as it was, so that aligning twice moves
    nothing;
  * openings keep their place in plan along their wall, as the cleanup keeps them; those of the walls moved slid back
    within a wall shortened past them, the others left as they are;
  * one wall alone (`Edit::AlignWallWithBelow`, `h3d_core::align::wall_with_below`): with a wall selected on a storey
    with one below, the edit mode's panel shows Align with below after Merge with…; the same rules for that wall, but
    within 30 cm rather than 5, the user having chosen it (a thinner wall flush with the inner face of a thicker one
    below is within reach), its joints seated and its neighbours carried as above. The walls in line with it at a
    joint, over the same wall below, line up with it, and theirs in turn: a façade drawn in pieces lines up whole.
    Refused, saying why, when no wall below lies within reach, or when lined up the wall would leave a joint open or
    overlap another wall. Rooms, slab openings and the floor slab follow the walls that bound them (above,
    [R20](#r20)).
* **The cleanup of imported walls is an edit on demand** (`Edit::CleanUpWalls`, `h3d_core::cleanup`), on every
  level, one entry of the history, with a report of what changed ([R3](#r3)), its steps again until none changes
  anything:
  * a wall drawn over another (parallel within 1°, axes within a centimetre, overlapping it by more than both
    walls' thickness and half the shorter) merged into the longer, its openings moved onto it where they lie in
    plan; a door or window with a mesh on a wall running the other way leaves the pair alone (its mesh would turn
    round);
  * a stub removed: a jog shorter than its thickness, without opening, joined at both ends and running along a wall
    at each (within 15°), its neighbours joined across it (the user's choice);
  * the ends of each joint brought to one point: a T's stem slid along its own axis onto the axis of the wall it
    stands on, other joints where their axes cross (pairs the joins take as parallel left out, and crossings farther
    than half the thickest wall there), else their centre; never turning a wall round nor shrinking it to nothing;
  * each run of walls meeting nearly straight (within 2°) put in line at once, its two far ends kept, unless that
    would move a joint farther than its thickest wall;
  * every opening kept where it lies in plan along its wall, or slid back within a wall shortened past it.

  Afterwards each wall's footprint is a plain shape: a simple polygon overlapping none of its neighbours' (one at a
  node of three walls may be concave, by its centre point).

## 4. Why

* **An edit as a value in the core rather than the app changing the model.** Tests replay edits without a UI, the
  consequences live in one place, and the app cannot leave the model half changed; lot 2d's in-place corrections are
  the case that does not scale.
* **Levels named by identifier rather than by place.** A place in the list goes wrong as soon as a storey is added
  before another one; an edit recorded earlier would then change the wrong storey.
* **Snapshots of the levels changed rather than inverse edits.** Undo is exact by construction, with no inverse to
  write and get wrong for each kind of edit, and cheap: the user's largest level is 27 KB of JSON, cloned in 3 µs.
* **Snapshots of levels rather than of the whole project.** Every edit but the cleanup changes one level; a project
  per step would cost several times as much for nothing. **Every storey for an edit of the storeys rather than the
  storeys it moves, or the whole project** ([R22](#r22)): a storey added or removed changes the list
  itself, which a level's snapshot cannot put back; the whole project would also put back its name and materials,
  which change outside the history (a browser keeping it under a new name, a material imported), undoing them
  unasked. Such edits are rare: 140 KB of the user's project's JSON each, before and after.
* **The storeys above following a storey's top rather than staying.** The storeys stack, each floor where the one
  below ends (LH3D's elevations are the running sum of its heights, `docs/lh3d-format.md`): a storey made taller or
  raised left alone would overlap the ones above, or leave a gap under them. The storey below follows when it met this
  one's floor or would reach past it, so that an import's gaps stay as they were and no two storeys overlap. The
  lowest storey removed or added under the rest moves nothing, rather than the others coming down or going up: the
  user may build from the top down, the ground floor at its height first, and a lowest storey removed by mistake is
  undone; LH3D's running sum (`docs/lh3d-format.md`, to be confirmed there) is no reason to move a whole house.
* **The last 200 edits rather than all.** A day's corrections fit, and the memory is bounded on the iPad.
* **Refused when it adds an issue rather than when any remains.** The user's project comes from an import with its
  own flaws; they must not forbid correcting it.
* **One previewed edit per drag rather than one per frame.** One undo takes back one gesture.
* **A wall's end carrying what is joined to it rather than coming apart.** Joins are derived from where ends lie;
  moving one end of a corner alone would open the corner, the opposite of a correction.
* **Openings kept from the end that does not move rather than from the start, or projected.** Dragging a wall's start
  would otherwise slide every opening along it; a projection would leave them behind when a wall moves along itself.
* **An edit refused rather than openings slid or removed.** Nothing changes beyond what the user touched and what
  is joined to it, but a wall's own openings when the wall goes.
* **An outline's edges following the faces they lie on rather than rooms as drawn, or recomputed from the walls.**
  As drawn, a room lagged its wall after every move and every alignment, until a tap made it again (the reserve of
  the alignment's review). Recomputed from the walls' regions, it would lose what was drawn by hand off the walls,
  and a room in a region left open would vanish. Edges on faces keep rooms the data (D-005) and need no stored link
  between a room and its walls, which the import does not give: the link is read, before each edit, from where the
  edge lies. 1 cm rather than less: a fill lays the edge on the face, and most of the user's imported rooms lie
  within micrometres of their walls; rather than more: a room drawn a little off a wall (the sample's living room,
  2.5 cm off its partition) stays as drawn, and a face is never taken for the axis of a wall thicker than 2 cm.
  What it leaves behind: on the user's largest imported storey, 3 room edges lie 1 to 5 cm off a face or axis and
  lag their walls, until a tap makes the room again (9s's review).
* **A floor slab following the storey's own wall that moved rather than the wall below it also lies on.** Outside
  the cleanup the storey below's walls never move with the storey's, so a wall below that stayed holding the edge
  would only ever pin the slab: a façade dragged out would stand off its slab, its room overhanging it. The walls
  below hold an edge when they moved (a cleanup of both storeys), the slab resting on them.
* **The edit kept and named rather than refused when an outline would turn over.** A wall dragged across a room
  is a gesture the user makes on the walls; refusing it for a room would forbid it, while the name, in the
  history, says which outlines were left to correct.
* **Measurements keeping their points rather than following.** Their bindings are LH3D's point indices, whose meaning
  per kind of element is not read; dimensions are drawn anew at step 6, where bindings come back.
* **Levels derived again rather than everything.** An edit changes one level; the textures, the costly part, depend
  on the materials only. The 3D view follows when the drag ends rather than each frame: the largest level's solids
  take 1.9 ms natively, about three times as much on the iPad, before they are packed and uploaded.
* **An edit mode rather than editing always live.** The user's choice: one finger keeps one meaning in each mode,
  and viewing the plan cannot move a wall by mistake. A room's inside is no handle, since rooms fill the house and a
  drag inside it could never pan.
* **The selection in the app rather than the model.** What the user looks at is not the house; undoing a selection
  would be noise.
* **Select tapped again, rather than a long press, a rectangle from empty space or a button of its own**
  ([R18](#r18), [R19](#r19)): selecting one, one finger keeps panning where it
  panned, and Select's name shows what a tap will do; selecting several, it draws, which is why it goes back to one
  with the set deleted or the mode left. The user found a button more for it one too many. The rectangle holds elements
  whole rather than touching them: a room or a wall running past it is not taken by a box drawn round a cupboard.
* **Two points rather than handles or values typed** ([R23](#r23)). A scan's scale is unknown and
  its turn the scanner's: two points whose distance is known (a dimension written on the plan), or two corners the
  plan shares with the walls drawn or with the storey below's plan, give both exactly, where handles give them by
  eye and a finger's width off. A tap per point, the status bar saying which, suits a finger; a drag would hide the
  point under it. The plan's points snap as walls do, so that a picture's corner lands on the wall's corner, not a
  few centimetres off it.
* **A point of the picture kept as a fraction of it rather than where it was tapped in the plan.** It stays the same
  point of the picture whatever happens to the underlay between two taps (an undo, a value typed), and the core
  needs nothing of the front end's views.
* **The storey below's underlays drawn while placing only.** Placing a storey's plan over the plan below is when they
  are needed; drawn always, two plans one over the other would blur the storey's walls being drawn.
* **The picture's file outside the history rather than an edit of the bundle.** The history holds the model's
  levels (above); a file unused costs nothing kept until the save, which leaves it out, and the same picture imported
  again after an undo is stored once more under another name rather than found again.
* **A picture reduced once at import rather than kept whole.** Every opening decodes it (D-007), on the iPad, in a
  browser's memory: a 48 Mpx photo is some 190 MB decoded; 4096 px keeps a scanned plan's lines readable at the
  scales a house is drawn at, and is within what WebGL2 takes as a texture on the iPad.
* **Snapping in the core rather than in the app.** The same rules for the tests, the plan and, later, sections; the
  app gives only a reach.
* **Targets by class rather than the nearest of any kind.** A length step is always within half a centimetre: taken
  as the nearest, it would beat every end and face.
* **15° and the centimetre** rather than finer steps: the angles a house uses (right angles, 45°) and the precision
  of a correction by hand; a typed value gives any other.
* **No grid rather than a grid.** Corrections snap to the house's own geometry; a grid can come later.
* **The gaps marked in the plan rather than named in words alone** ([R21](#r21)). A gap is a few
  centimetres between two walls, or a slit of micrometres: the ring leads the eye there. The message gives its width
  and its middle in the plan's metres, which help little until the app shows the pointer's position (9n): the ring
  is what finds the gap. The marker is feedback of the edit mode, like a wall being drawn, painted by the app over
  the drawing rather than a primitive of the core's drawing (D-007), which a print would carry; it goes with its
  news, and both with anything that may have moved the walls or that leaves the plan they were found in.
* **The storey shown's own gaps before those over both levels** ([R21](#r21)). Over both levels,
  the gap named may lie on the storey below's walls alone, which the user cannot close on the storey shown, while a
  gap of its own goes unnamed; closing its own makes the fill succeed whatever lies below. Where it has none within
  reach, the gaps over both levels are all there is to show, said to lie below, with drawing the floor's corners as
  the other way.
* **The Slab tool saying it follows the storey below rather than following it silently**
  ([R21](#r21)). The outline it fills is not the one its own walls draw where those below stand out;
  said, the user knows why, and draws corners where it is not wanted. In the panel too: the status bar is cut short on
  a narrow screen. The slab named as such, and said when set: the user took the tool, then named Floor, for the floor seen, which
  is a room's, and a fill that set the slab already there looked like nothing done; named Slab in the tools since,
  and a fill that changes nothing said in colour, the plain news having gone unseen.
* **The kind of target named rather than left to guess.** The snap took a storey below's outer corner or its axis
  without saying which, and a wall came out askew; named, the front end can show it before the tap.
* **A forced direction before every target rather than a target beating the step.** A corner or an axis below, a few
  centimetres off, beats a step of 15° and leaves the wall askew; forced, the wall stays square and the targets give
  only its length.
* **The foot of a point rather than the point under a forced direction.** The point itself would turn the wall off
  the direction asked; its foot ends the wall level with it. The target keeps where the point is, so that the front
  end shows the point lined up on, not its foot.
* **Under a forced direction, the level's own targets before the storey below's, whatever their class, rather than
  points before lines.** A foot and a crossing both give only the length, so the reason for points first is gone;
  [R13](#r13)'s holds: a wall drawn upstairs ends on its own storey's axis or face rather than on a corner below a few
  centimetres past it.
* **The unforced order kept rather than the step's direction ranked before points.** A wall meant to join a corner
  off the steps of 15° would miss it; squareness is the user's to ask.
* **A tool's opening lowered to its wall rather than placed above it or refused** ([R26](#r26)).
  A head above the wall stays allowed (LH3D's imports have such doors), but a default the user did not choose should
  not make one silently; refused, a low wall (a garden wall, a knee wall) would take no door at all. The status bar
  says it, as it says a narrowing.
* **An opening taken by its gap rather than its symbol** ([R26](#r26)). The gap is where the user
  sees the opening; its symbol may lie elsewhere (a leaf swung into the room) or nowhere (an empty opening), and a
  slab opening or a room drawn over it hid it.
* **An opening put on another wall by the drag rather than kept on its own** ([R26](#r26)). A door
  moved to the next wall kept its leaves and mesh only through a drag; never narrowed while dragged, since the user
  sees where it fits and a narrowing by the way would stay once the pointer leaves the narrow stretch.
* **An opening shrunk to the stretch tapped rather than refused or moved far.** A window tapped beside a door is
  meant there; refused, it had to be placed elsewhere, resized and slid back. The least width the front end asks
  keeps a sliver from becoming an opening: there it moves to the nearest stretch wide enough.
* **Ends put on their lines, then joints seated, rather than each wall moved carrying its neighbours.** Imported
  joints are loose, their ends apart by a few centimetres: moving wall by wall, each carrying its joint's ends by its
  own move, two walls in line over two walls below pushed their joint along, pass after pass. Lines fixed first and
  joints seated once, as the cleanup seats them, settle in one go.
* **The storey below's targets after the level's own rather than pooled with them.** Upstairs, a wall's own
  neighbours lie a centimetre or two off those below: pooled, a tap nearer a wall below would land there, beyond the
  joins' tolerance, and the wall drawn would not join its own storey's.
* **A wall's line chosen rather than its axis always** ([R24](#r24)). A plan, an underlay or the
  storey below gives a wall's face, the outer one most often; drawn by its axis, every such wall lay half its thickness
  off. Kept while a chain goes on: its walls switching side at a corner would no longer meet there.
* **The wall before put again rather than each wall beside its own points.** Their axes' ends would lie apart by more
  than half a wall at a right angle, and joins are derived from where ends lie (D-007); one edit, so that one undo
  takes back what one tap did.
* **A corner past the mitre limit refused rather than the wall before stretched.** Past D-007's limit the joins cut
  the corner square, so the faces would not meet at the point tapped anyway, and turning nearly back the wall before
  ran metres past it (11.5 m at 179°, the review of 9n).
* **An undo going on with the chain rather than ending it.** Taking back a wall tapped in the wrong place is the
  commonest correction while drawing; ended, the chain had to be started again from its last good point, and keys
  typed for the next wall went nowhere (the length that drew nothing, below). Only the chain's own last wall: an
  undo of anything else, or a redo, still ends it, its last point no longer sure.
* **Shift and a toggle rather than shift alone**, as Several beside Select: the iPad has no shift.
* **The target shown before the first tap too.** The first point is the one the reproduction found askew, on a corner
  or an axis below; the status bar says it in words, the plan marks it, the `x` and `y` fields give its place.
* **A wall inside another along it refused rather than drawn.** It is no wall of its own, and the joins read the
  other's end lying on it as a T, slanting that wall's face (the user's walls, 2026-12-09); the cleanup would merge
  it only if the two were alike.
* **Every length or point that draws nothing says why.** The length typed then Enter that drew nothing came, as far
  as it was reproduced, from no chain being under way (an undo had ended it): the keys went nowhere and Enter said
  nothing.
* **Both tools for walls out of plumb** (the user's choice). Imported walls lie a centimetre or two off those below,
  out of reach of an eye on the plan, which the command aligns at once; walls off by more, or meant apart, are
  corrected by hand against the storey below drawn and snapped to.
* **The outer face rather than the axis or the nearer face** (the user's choice). Upper walls are often thinner than
  those that carry them; their façades plumb, the step goes inside. A thinner wall flush with the inner face of a
  thicker one below is out of reach, left as drawn.
* **30 cm for a wall chosen rather than the storey's 5 cm.** The user picked it: a wall's thickness or so reaches the
  wall below whatever their thicknesses, and is still far less than a room's width; the nearest wall below wins.
  Its neighbours' ends slide along themselves by twice its offset at most, not by twice the reach: a neighbour square
  to it stretches as far as it moves; one at a glancing angle would slide far, and refuses.
* **A façade in pieces lined up whole rather than the piece chosen alone.** Alone, the piece's joint with the next
  would sit on its line, turning the next about its far end: a kink the user never asked for.
* **Align with below in the panel, after Merge with…, shown only with a wall selected** (the user's choice): it acts
  on the selection as Split and Merge with… do, where the hand already is. The panel's band keeps no room for it, so
  that a narrow plan keeps the house clear of the panel: wrapped onto a line of its own, it lies over the plan's top
  while the wall stays selected.
* **Walls fitted to the storey copied into rather than kept or clipped** ([R31](#r31)): a
  storey drawn over the one below wants walls as tall as itself, not as the storey under it, and clipping only
  shortens; a wall reaching its storey's top is the case the user means, any other height deliberate, so kept.
* **The outer walls only, without their openings, for a storey drawn from the one below** ([R31](#r31)):
  a storey over another shares its envelope, rarely its partitions, and its doors and windows differ (the front
  door); the whole storey is a selection away (select, Copy to the storey above).
* **Fresh identifiers carried by the edit rather than drawn as it applies**: an edit is a value the tests replay
  (a redo puts the history's snapshots back), so it says the identifiers it gives.
* **A storey's top from the elevations rather than from its height alone**: LH3D's height stops under the slab above
  while the sample's reaches over it; the next storey's elevation less its slab gives the same top for both.
* **5 cm and 2°** rather than more: more than the offsets an import leaves, far less than a room's width, so that a
  wall lines up on the wall it stands on and never on its neighbour.
* **Squared to the storey's frame rather than to its neighbours** ([R17](#r17)). The storey
  below sets the frame the house is built on, so that a storey drawn over it comes out square to it, not only
  square within itself. A wall over a wall below follows that wall rather than the frame: an imported storey's walls
  may lie a degree off square to each other, and a wall squared to the frame would come out a degree off the wall it
  stands on.
* **A cluster squared whole rather than each wall onto the first frame within 2°.** Wall by wall, a storey turned
  1.5–2° off the one below split: walls within 2° of the frame below went onto it, the others onto their own, and
  rooms came out less square than drawn (half of such grids, walls up to 3.7° apart). Its mean decides for all.
* **A cluster with corners or a bearing below rather than any wall sharing a direction.** Pieces of a curve 90°
  apart, a bay's two sides, share a direction without being meant square; a room's walls meet at its corners.
* **Clusters within walls joined to each other, chained by 2°, rather than across the storey or seeded.** Across
  the storey, seven boxes apart at 1.5° steps chained into one frame and turned by up to 4.5° (the fourth review of
  9c); seeded, walls within 2° of a seed only, a room 15 cm off left its walls 2–4° off out of its frame, and most
  such storeys did not settle. A room's walls are joined; rooms apart are not.
* **The bearing carrying the most length below rather than the longest wall's.** A 14 m garden wall 1.8° off the
  house below took the frame from the house's walls, 36 m along it, and a room upstairs came out less square than
  drawn.
* **A curve told by its bending and its sag rather than squared or left to chance.** Pieces turning 2° or less from
  each other fall within one cluster; squared, the curve came out kinked, or stopped a grid it hung from from
  squaring. A curve turns one way and strays from its chord; a façade a few centimetres off turns one way then the
  other, or, by chance one way, strays less than the reach (taken for a curve, 4–20% of such façades stayed kinked,
  the fifth review of 9c).
* **A façade going on past a wall below takes that wall's direction rather than the frame.** The frame gave the
  piece over nothing another direction, and its line gave way at the joint: a kink a fifth review found where the
  storey below, never squared, lies a degree off.
* **With no bearing below, the direction carrying the most length exactly rather than the mean.** The mean turned a
  body drawn on the axes by half a degree towards its extension; the body is what was drawn with care.
* **The storey below's bearings in their order rather than the nearest.** The nearest would let a short wall below
  pull a storey off the frame the house is built on.
* **About its middle rather than about a corner.** Its ends move half the skew, its joints seated where its line
  crosses its neighbours' lines as for a wall lined up; a wall between two corners has no end to prefer. A wall
  alone with one end held by a corner of two other lines turns about that end, else that corner would turn it again
  at the next press.
* **A wall left as drawn held on its axis rather than free.** Free, a corner seated elsewhere turned it a little,
  and the next press found it within a frame's reach and squared it.
* **One pass decided from the storey as it is rather than rounds until nothing moves** (the third review of 9c).
  Rounds never settled exactly: a run's line through its middles crept as its ends slid along walls at an angle; on
  rooms 10 cm off square a façade walked on by 17 mm at each press, or the presses went round a cycle. Decided once,
  each wall on its direction and each run on its line, a second press decides the same and moves nothing; over a
  thousand grids of twenty rooms with corners up to 20 cm off, over nothing or a grid below, none moved on a second
  press. The check costs a third pass; a storey far off square (corners 17 cm off, one or two in a hundred; 20 cm,
  one in seven) is lined up only or left as it was, said, rather than walk; lined up only, it is squared once more
  from there, as the next press would, so that the next press finds it settled.
* **Identifiers rather than lengths or the walls' order to break a tie.** The order made two orders of the same walls
  end apart by up to 37 cm; lengths changed by a press made the next decide otherwise.
* **2° to square, as to line up, rather than the joins' 2.9°.** A skew a hand leaves between two taps, a few
  centimetres over a few metres, is under it; a wall meant at an angle is far over it; one tolerance for walls
  taken as parallel to those below and to the frame. A wall turns by twice that at most within its cluster, the
  cluster's walls spread round its mean.
* **A room's offset as the room put rather than an edit of its own** ([R28](#r28)): it changes one field of
  one element, as a name or a material does, with nothing to carry; the slab's limit is the model's, in `validate`,
  so that every edit that could break it (the offset, the slab's thickness, a room put) is refused alike.
* **The cleanup on demand rather than at each import.** The user's choice: the import stays what LH3D holds, and the
  cleanup is seen, reported and undone at will, in one undo for the whole project.

* **A third tap for a measurement's offset rather than a fixed one** ([R30](#r30)):
  dimension lines stand off what they measure by as much as the drawing needs; fixed, each would be dragged after.
  A drag on its line sets the same offset again; its ends, snapped where tapped, stay.

## 5. What would change our mind

* Levels far larger than the user's, or the history's memory noticed on the iPad: structural sharing between
  snapshots, or inverse edits.
* A drag that drops under 30 fps on the iPad while the plan follows it: a lighter preview.
* Solids built fast enough on the iPad: the 3D view following a drag each frame.
* Rooms found following walls they only touched (a room drawn against a wall by chance): a link from an edge to
  its wall, stored and shown. The storey above's slab wanted to follow the walls below: the edit naming the storey
  above. Outlines left as drawn too often, or missed in the history's name: the edit refused instead, or the news
  shown in the status bar.
* Refused edits found awkward in use: openings slid within their wall.
* A wall to be pulled away from its join: a way to move one end alone.
* Editing needed in 3D (heights, roofs): tools in the 3D view.
* Walls still drawn askew with a forced direction at hand: the step's direction ranked before the storey below's
  targets.
* Openings shrunk where the user meant another place: moved to a stretch wide enough instead, or the shrinking shown
  first.
* A window wanted over a door, moved beside it by the tool: free stretches that know sills and heads ([R16](#r16)'s
  limit, kept at [R26](#r26)).
* Openings jumping onto a wall they were dragged across by mistake, though the drag is armed only over their own
  wall or gap: the move to another wall behind a modifier, or once the pointer has stayed over it a moment.
* Walls aligned that were meant apart, or walls off by more than 5 cm the user wants aligned: the tolerance as a
  setting, or the walls to align listed and confirmed one by one.
* Walls meant a degree or two off square, in an old house, squared by the command: the squaring as an option of its
  own, or its walls listed and confirmed.
* A ground floor drawn by hand, a storey with none below, which the command never squares: squaring as a command of
  its own, on any storey.
* Storeys far off square falling back to lining up only, seen in use: the squaring's check relaxed, or the walls
  that would not settle listed.
* Several elements to be moved or copied at once: a drag of the set, its handles, Duplicate on several.
* Select several found awkward on the iPad, or turned on by a double tap on Select (egui counts each tap): a long
  press, or a rectangle from empty space.
* Storeys meant to overlap or to leave a gap (a mezzanine, a split level) moved by the stacking: storeys set one by
  one, or floors within a level (the roadmap's "A level is not one floor", open).
* Underlays from a PDF, which the user's plans may be: a PDF renderer in the wasm build (the roadmap's question:
  images at 9j, a PDF a later lot's); a scan warped or skewed, two points then leaving it off elsewhere: a third point, an
  affine or projective placing.
* An underlay to be moved or turned by hand, two points being too many for a small correction: its handles in the
  edit mode, or a tap selecting it in the plan.
* Walls drawn by a face found awkward where their line changes within a chain (an outer wall going on as a
  partition): the line chosen at each wall, the corner then put by the faces that meet.
* A redo wanted to go on with the chain too, or an undo past the chain's first wall.
* Free measurements to be bound to the elements their ends were snapped to, so that they follow them: the snap's
  target kept as a binding (step 6's dimensions).
* Free texts placed off what they name because they do not snap: the Text tool snapped as Measure is.
* Several elements moved at once, a bound measurement among them with its elements: it should then stay bound,
  where `Edit::Move` of a measurement alone unbinds it (no gesture moves a measurement alone yet; a drag sets its
  offset).
* Copies to another level whose heights the user corrects by hand, or the walls of a storey wanted from below
  partitions and all: the heights asked for, or the copy of the storey below offered whole.
* Outer walls missed below a storey whose walls do not close round it (an envelope left open): the outline taken
  from the floor slab, or the walls to copy listed and chosen.
* Storeys of hundreds of walls aligned on the iPad, slow to answer (the decision compares walls pairwise: 480 walls
  in about 0.3 s natively): the clusters and the overlaps tested through a spatial index.

## Revisions

<a id="r0"></a>
### R0 — 2026-12-08

Initial decision, lot 4a, after measuring the user's project (a level's size and clone, its plan and solids) and the
user's answers on rooms, the edit mode and the cleanup. After review: joins carried by a moved end, the snapshot of
a storey with its floor slab, a cleanup over every level in one entry, snapping by class, what a drag shows when
refused, the tools and where the selection panel edits.

<a id="r1"></a>
### R1 — 2026-12-08

Lot 4b, after review. A drag goes on only with edits of the same gesture (one element moved, one wall's end): a
step of another element on the same level would have been applied from the first drag's state before, losing it. A
drag whose every step was refused records nothing. A wall put in place of itself keeps its openings from its start
and carries nothing, which field 3 did not say; lengths typed at 4e go through a wall's end.

<a id="r2"></a>
### R2 — 2026-12-08

Lot 4e, after review. Snapping leaves out the walls an edit carries with the one dragged (the other walls' ends at
its node, those standing on it): their old places held a dragged corner still. A value typed in the selection panel
applies once, on Enter or when the field is left, not at each key, which made a wall a millimetre thick on the way to
0.3 m; a value shown is never edited, where a range would have clamped a wall it does not hold.

<a id="r3"></a>
### R3 — 2026-12-08

Lot 4f: the cleanup's rules, after measuring the user's project and review. As imported, 12 pairs of its walls'
footprints overlapped; ends a hair apart, joints bending by about a degree, and on two storeys a jog thicker than
long in a run of walls nearly in line caused them. The user chose to remove such jogs. A crossing of axes nearly
parallel is no corner, nor one far from its joint; a T's stem slides along itself; a run of walls is put in line at
once and the steps run again until they settle, so that a second cleanup finds nothing; merging asks a real overlap,
so that a wall overshooting its neighbour in line is joined, not swallowed; an opening a shortened wall no longer
holds slides back within it rather than refusing the whole cleanup. Afterwards no footprint overlaps another;
convexity is not asked, a node of three walls giving a concave footprint by right.

<a id="r4"></a>
### R4 — 2026-12-08

Lot 4g, after review. Drawing walls: on the iPad, with no hover, a one-finger drag aims the next wall while a chain
is under way (a drawing tool's drag aims; without a chain it pans, as in Select on nothing); the next wall's length
is typed on the keyboard over the plan, the pointer left where it aims, or in the side panel with an angle, the
pointer having left the plan; any change not the tool's own ends the chain, whose last point is no longer sure.

<a id="r5"></a>
### R5 — 2026-12-08

Lot 4h. Doors, windows and empty openings: placed on a wall by a tap, at default sizes, within the wall's free
stretches (between its joined neighbours' faces, and on either side of a wall standing on it), where they cut into no
other wall; a slide snapped to those stretches' ends and the neighbours' sides, kept within them, stopped at the
wall's ends by the core rather than refused; width, height and sill typed, each keeping what the user did not type,
the mesh following (D-005, R10); duplicated beside themselves, by a button or ⌘D. With these tools, nothing
being drawn, a drag pans. `validate` refuses two openings of a wall overlapping and an opening below its floor. A
check of heads against their wall was tried and left out: the user's project, as LH3D holds it, has seven doors and
windows rising above their wall.

<a id="r6"></a>
### R6 — 2026-12-08

Lot 4i. Rooms, slab openings and floor slabs: the Room tool fills from the walls or draws corners, the user's
choice in the side panel; the Floor tool does the same along the walls' outer faces, the storey's and those of the
storey below, and drags the floor's corners; the Slab opening tool draws corners. The regions come from the union of
the walls' footprints (`plan::regions`), its points brought back to the footprints' exact corners. A room tapped is
the one overlapping its region most; an outline whose sides cross is kept, Backspace taking back a corner.

<a id="r7"></a>
### R7 — 2026-12-08

Lot 4o. Hiding an element, or showing it again, is an edit (`Edit::SetHidden`), recorded and undone as any: the mark
lives in the level's snapshot (D-005, R11). An edit that removes an element removes its mark.

<a id="r8"></a>
### R8 — 2026-12-08

Lot 4p, at the user's request: a wall cut in two where tapped, a room cut along a line drawn edge to edge (from a wall
that stops short, say), two rooms merged; three edits (`SplitWall`, `SplitRoom`, `MergeRooms`), the Split tool and
Merge with…, the user's choice of gestures.

<a id="r9"></a>
### R9 — 2026-12-08

Lot 4r, at the user's request: Split and Merge with… are tools under Select, greyed until a wall or a room (Split) or
a room (Merge with…) is selected, then acting on it alone; back to Select once done. A tap no longer chooses between a
wall and the room beyond it, the selection saying which; Merge with… leaves the room's panel for the tools.

<a id="r10"></a>
### R10 — 2026-12-08

Lot 4t, at the user's request: Merge with… joins rooms facing each other across a wall, or drawn a little apart or
askew, the strip between them filled (the floor under the wall, the wall kept); before, rooms had to share an edge,
and two rooms a wall kept apart never merged (a reserve of 4p's review).

<a id="r11"></a>
### R11 — 2026-12-09

Lot 4j: furniture moved standing against a wall's face, turned by a handle by 15°, its angle and height typed, its
copy beside it.

<a id="r12"></a>
### R12 — 2026-12-09

Lots 4x and 4y, at the user's requests: Merge with… on a wall, the inverse of Split's cut (`Edit::MergeWalls`); walls
out of line, apart or unlike merged once confirmed by Force merge, within 1 m and 45°.

<a id="r13"></a>
### R13 — 2026-12-09

Outside a step, at the user's request: walls of a storey not plumb over those of the storey below. The storey below's
walls drawn faintly in the edit mode and snapped to; `Edit::AlignWithBelow` lining the storey's walls up on those
below within 5 cm and 2°, on the outer face when both walls have one facing the same way, else on the axis;
`Edit::AlignWallWithBelow`, from the edit mode's panel, lining the wall selected up within 30 cm.

<a id="r14"></a>
### R14 — 2026-12-09

Step 5, at the user's report: the catalogue's trees, car and garden structures go on the site whatever the storey
shown, and the 3D view selected them, but a storey's plan, which draws the site under it, did not. Its taps and drags
now reach the site's objects drawn there, after the storey's own elements (a drag on one no drag moves, a room's
inside, reaches the object under it); their handles, their turning and Delete follow; dragged, they stand against the
storey's walls, those the plan shows; the selection goes when the site is no longer drawn under the storey.

<a id="r15"></a>
### R15 — 2026-12-09

Lot 9d. Fill from the walls failed on a closed room in the user's reproduction, without saying where. A cause was
found on synthetic rooms like the report's, awaiting confirmation on the user's walls: a wall standing on another's
face (a T) is trimmed there and only touches it; turned off the plan's axes, the union rounded the two apart and the
room leaked through the hairline. The footprints are now grown by two micrometres before the union, and every point
of the union put back on the footprints' own corners and faces: a crossing of two footprints where their sides
cross, when within a millimetre and on both, else onto one side; hairline spikes the growth keeps are dropped. A
room's outline lies on its walls' faces at any angle and stays simple. Where a region does leak, `regions::gaps`
names crossings that would close it, a minimal set (none needless), narrow ones first, none wider than a metre, for
the plan to show (9r).

<a id="r16"></a>
### R16 — 2026-12-09

Lot 9b, after the user's project was reproduced by hand: the snap names what it took (a wall's end or a corner, an
axis or a face, an opening's side), for the front end to show; a direction forced by the front end (square to a
direction, or along an angle) comes before every target, the targets then giving only the length along it, the
level's own before the storey below's; an opening is fitted to the stretch free of walls and openings it is tapped in, shrunk where narrower, else moved to the
nearest stretch wide enough. The front end takes them up at 9n and 9o.

<a id="r17"></a>
### R17 — 2026-12-09

Lot 9c, from step 9's reproduction, where walls drawn by hand over the storey below stayed a few centimetres askew:
`Edit::AlignWithBelow` (`h3d_core::align::with_below`, and `squared_with_below`, which says whether it squared) also
squares the walls that line up on none below. The walls joined to each other are clustered by direction; a cluster
goes onto the bearing below within 2° of its mean (the one carrying the most length below first), else onto its mean
when two of its walls meet at a corner, else stays as drawn; a curve drawn in pieces stays, moved whole; a wall over
a wall below keeps parallel to it. Walls in line end to end share one line; the joints are seated once, the storey
lined up once more; ties go by identifier. A second press moves nothing, checked: when it would, the storey is lined
up only (and squared once more from there) or left as it was, and `squared` says so. One wall alone
(`wall_with_below`) is not squared, nor the lowest storey. Four fresh reviews shaped it: rounds, a bearing per wall,
clusters across the storey or seeded, the longest wall's bearing below and ties by order or length were tried and
dropped (field 4).

<a id="r18"></a>
### R18 — 2026-12-09

Lot 9g, from step 9's reproduction, where clearing a level took one tap and one Delete per element: the selection a
set, in the order its elements were added, the last the one the panels show (field 3); a shift or command tap, Several
beside Select for a finger (field 2), a rectangle in the plan holding elements whole, several rows of the Elements
list; `Edit::RemoveSeveral` removing them as one edit, over one level or more; `Element` covering roofs, measurements
and underlays. Moving several at once is left to a later lot (field 5). After its review: a roof window without its
roof stays rather than refusing the set; Several also in 3D, off once the set is deleted or the mode left, no
handles while on; the rectangle takes what a tap takes (the site's objects under the storey, no underlay).

<a id="r19"></a>
### R19 — 2026-12-09

At the user's check of 9g in a web build ("I don't much like the Several button; a second click on Select, already
chosen, could do the job"): the Several toggle removed; Select tapped again, chosen already, selects several, its
name Select several and still chosen, tapped again back to one; another tool chosen, one. What selecting several does
is unchanged (fields 2, 3, 4).

<a id="r20"></a>
### R20 — 2026-12-09

Lot 9s, the reserve from the alignment's review (rooms and floor slabs stayed as drawn when a wall lined up, lagging
it): rooms, slab openings and the floor slab now follow the walls that bound them, in every edit's consequences
(`edit/follow.rs`). An edge of an outline lying on a wall's face or axis before the edit (both ends within 1 cm, the
edge overlapping the wall) lies on it after, moved and turned with it; an edge along walls in line no longer in line
is cut where one gives way to the next; corners are found again where the edges' lines cross, a step where they lie
parallel and apart; an outline that would cross itself stays as drawn, the edit's name saying so. A face reaches
past a wall's end only where another wall joins it; a wall merged takes its edges onto the wall it went into. The
floor slab and its openings follow the storey below's walls only when those moved. Undone with the walls, in the
one edit.

<a id="r21"></a>
### R21 — 2026-12-09

Lot 9r, from the user's reproduction: a fill from the walls that finds no region marks the gaps `regions::gaps`
names in the plan (a red bar between the walls' faces, ringed, its width beside it) and gives each one's width and
middle in the status bar, the news going with the marker: at the next fill, another tool, level or project, leaving
the edit mode, hiding the plan, an undo or a redo, an edit or a drag's step, or the tool's choice changed. The Floor
tool's fill names the storey shown's own gaps first, else those of its walls and the storey below's together
(`regions::gaps_around`), said to lie below where they do (`regions::on_walls`), Draw corners named as the way out.
The Floor tool says that its fill follows the storey below's walls, on which the slab rests, in its hint (naming
that storey) and in a row under its choice (D-010); its panel is headed Floor slab tool, and a fill that sets the
slab says so, the floor seen in a room being the Room tool's (the user's check: the Floor tool on the sample's first
floor seemed to do nothing, the floor seen being a room's). After the user's second check (the news unseen, the
slab not removable): the tool is named Slab; a fill that finds the slab there already makes no edit and says so as a
refusal is, in colour, naming the Room tool; Remove the slab, in its panel, removes it, one edit.

<a id="r22"></a>
### R22 — 2026-12-09

Lot 9i, from step 9's reproduction, where storeys could be neither added, removed, renamed nor set: `Edit::AddStorey`,
`Edit::RemoveStorey` and `Edit::SetStorey`, edits of the storeys themselves (`Edit::whole`), the history snapshotting
every storey for them, since a storey added or removed changes the list no level's snapshot holds, and not the whole
project, whose name and materials change outside the history (fields 2, 3 and 4, after its review); the storeys above
following a storey's top, the storey below its floor when the two met or would overlap; the last storey kept, a floor
set at or under the storey below's refused. Stairs reaching a storey removed reach the next one up, derived
(D-005); the next storey keeps its floor slab.

<a id="r23"></a>
### R23 — 2026-12-09

Lot 9j, from step 9's reproduction, where underlays were neither imported nor placed: Level > Import underlay…, a
picture made an underlay of the level shown, its file in the bundle's `images/`; its angle, opacity, width and level in
the side panel (`Edit::UnderlayToLevel`, one edit over two levels); placed by two points of its picture and the
distance between them, or by two of its points matched to two points of the plan (`h3d_core::underlay`), tap by tap,
the status bar saying each step, two points that are one refused; the storey below's underlays drawn while placing,
the site's under the lowest storey; the picture turned as its EXIF says and reduced to 4096 px once at import, a
file saved or exported leaving out the pictures no underlay names (fields 1 to 5, after its review). Images only, PNG
and JPEG: a PDF is left to a later lot.

<a id="r24"></a>
### R24 — 2026-12-09

Lot 9n, from step 9's reproduction: the Wall tool's points give the walls' left face, their axis or their right
face, the user's choice kept while a chain goes on; a wall's axis lies half its thickness beside its points, ending
where the next one's meets it, the wall before put again in the same edit (`Edit::PutSeveral`, puts of one level as
one edit). Shift, or Right angle for a finger, squares each point to the wall before, the first to the plan's axes,
through 9b's forced direction. Where the next point would land is shown before every tap, its target named in the plan
and said in the status bar, with its coordinates, which `x` and `y` fields show and take. An undo of the chain's last
wall goes on from that wall's start. The length typed that once drew nothing, without a message, was found, as far as
reproduced: an undo had ended the chain, and keys typed with no chain went nowhere; they now say so, as a field's text
that is not a number does. After its review: each wall's line beside its points by its own thickness, a corner past
the mitre limit refused, digits typed before a chain dropped when it starts, an undo during a drag ending the chain,
numbers not finite refused; corners met within the chain only, the joins with existing walls a reserve. After the
user's check in a web build: the choice named Alignment, Left, Axis, Right on one line; shift said in the status bar
before the first tap; a wall running inside another along it refused (the user's walls of two thicknesses: one drawn
by its right face from where a 0.2 m wall stood on a 0.61 m one, its axis 0.1 m into the thick wall, ran inside it,
and the thick wall's end, read as standing on it, came out with a slanted face).

<a id="r25"></a>
### R25 — 2026-12-09

Lot 9k, from step 9's reproduction, where no material could be set on a wall's face, a slab, a room's floor, a roof or
a wall's top: `Edit::SetMaterial` sets one surface's (`MaterialSlot`), undone alone; a picture imported as a new
material's texture adds it to the table outside the history, the table only growing (a material unused is harmless,
and the history snapshots levels, not the table, until a lot makes it snapshot the whole project). Which face a tap
means: in 3D the face the ray met, each solid's part naming its surface (D-008); in the plan, where a wall is one band,
the face on the tap's side of its axis, the side of a roof whose generated slope holds the tap. The picker is a
window (Edit > Materials…), the side panel's field column being the tools' and the selection's (D-010): it lists the
selection's surfaces, the storey's floor slab's, and the project's materials, a tap on one setting it; it sets only a
surface it lists, so that nothing changes out of sight. After review: a roof lists only the faces its sides draw; a
picture imported twice is one material; a large picture is kept smaller. A wall's ends, a panel's
and an imported roof's faces are not offered (a stair's treads, risers and sides are, since 9m landed beside it): an imported roof keeps LH3D's materials until it is
edited (lot 9l), its sides' then showing.

<a id="r26"></a>
### R26 — 2026-12-09

Lot 9o, from step 9's reproduction (an opening tapped beside another refused, a door higher than a low wall placed
without a word, an opening selected by its leaf only and a slab opening over it taking the tap): the Door, Window and
Opening tools take up [R16](#r16)'s fitting, a stretch narrower than 40 cm taking none, and say when they narrowed or
moved the opening; their size is set by their rows in the side panel, the same rows while the tool is chosen (D-010);
the opening's head comes down to the wall's top, a window's sill only so far as to keep half its height; a tap or a
drag in an opening's gap takes it before what the plan draws there; a drag over another wall puts the opening on it,
fitted and snapped there without being narrowed, its head brought down to that wall's top, once the pointer has been
over its own wall or the drag started in its gap, and back along its own wall over none; a move and a put of one
opening are one gesture of the history, named a move. After its review: the drag armed so (a door's leaf at a corner
carried it onto the wall beside), back to its own wall over none, the gap beyond the wall's faces after what the plan
draws there, the head fitted on a drag as by the tools, the gesture limited to openings.
Free stretches still ignore sills and heads: a window tapped over a door goes beside it.

<a id="r27"></a>
### R27 — 2026-12-09

Lot 9u, from step 9's reproduction, where the storey's floor slab was neither listed nor selectable, the Elements
list deleted a category one row at a time, and the walls hid the underlay under them in the edit mode. A storey's
floor slab is selected by its storey's identifier (field 3), rather than by an identifier of its own, which the
schema would have to carry, or a selection key beside the identifiers, which every place that holds the selection
would have to learn: a storey's identifier names no element of any level, the slab is the storey's alone, and its
3D parts carry it (D-008, [R15](D-008-3d-geometry-and-rendering.md#r15)). The side panel describes
it (its thickness, its area), Hide greyed: the hidden mark is a level's, for its elements. It is deleted by
`Edit::RemoveSeveral`, alone or with others, given as its storey's identifier on its storey's level (the snapshot of
a storey holds its slab), named "remove a floor slab" alone; an empty removal changes nothing and is not applied. The
Elements list by category gives each kind a heading, its count and its bin, doors, windows and openings apart from
their walls; the heading counts and the bin deletes the elements of its kind the search finds (not a wall listed for
an opening found), what they hold going with them, as one edit; a heading of one reads "Door (1)" as its bin "Delete
the 1 door". No heading in the hidden-first order, which keeps the tree, nor for the floor slab, one per storey. The walls' fill drawn see-through in the
edit mode, their outline kept, is the app's painting (D-010, [R11](D-010-menus.md#r11)).

<a id="r28"></a>
### R28 — 2026-12-10

Lot 9x, split levels: a room's floor offset is typed in its panel, the room put with it, one edit; what stands in
the room is not edited, its derivations following the floor (D-005). A room lowered through its storey's slab, or raised to the storey's height (where the next storey begins), is an issue of `validate`, which refuses the edit that would make
it; two rooms of different floors are not merged.

<a id="r29"></a>
### R29 — 2026-12-09

Lot 9l, from step 9's reproduction, where no roof could be drawn: the Roof tool. Its choices are a radio in the side
panel rather than tools of their own (over the walls, over a room, a window on a slope), so that the edit mode's panel
grows by one button; touch first, each a tap, no outline drawn corner by corner (a room drawn so gives one). A roof
over the walls takes their outer faces (`regions::around`, the Floor tool's), on the storey's top; over a room, its
outline. A side's kind, pitch, overhang and thickness are set in the side panel, one side at a time, as an edit of the
whole roof; the first such edit of an imported roof drops LH3D's faces (D-005, R14), its imported windows staying where
LH3D put them. A put roof the generator refuses is refused with its reason (the reserve of 9a's review: an edit of an
imported roof that would make it vanish). Windows placed on a slope are the tool's and go alone; LH3D's go only with
their roof while it keeps LH3D's faces. After its review: a gable roof over an L or a T gabled at its wings' ends,
its ridge turned at will over a rectangle; walls that leak not roofed, the gap named; an outline a hair off square
squared (within 2°), else its worst corner named; LH3D's sides of other kinds made gables by the first edit; LH3D's
roof windows removed alone once the faces are dropped (converting them to windows on a slope would take LH3D's
glazed bays and solar panels for skylights); a side's value dragged one edit.

<a id="r30"></a>
### R30 — 2026-12-09

Lot 9q, from step 9's reproduction, where no measurement, room name or free text could be made: the Measure tool
(two taps for a free measurement's ends, snapped as a wall's, a third for its line, or its offset typed), the Text
tool (a tap places a free text, the side panel changes what it says, its letter size and angle), a room's name
typed in its fields; `Edit::Move` moving a free text and a measurement whole, unbinding it; with Select, a text
dragged, a measurement's line dragged to its offset (fields 2 to 5). Bound measurements, that follow their elements,
stay step 6's. After its review: a measurement's line dragged by as much as the pointer, taken on the line alone; a
measurement whose ends meet refused; a text's content trimmed.

<a id="r31"></a>
### R31 — 2026-12-10

Lot 9p, from step 9's reproduction, where no wall could be copied to another level: `Edit::CopyToLevel` copies
elements of one level to another as one edit, their identifiers fresh from one the edit carries, a wall's openings
and a roof's windows with them, measurements re-bound to the copies or unbound; a wall's end at the top of its
storey (the underside of the slab above, from the elevations) goes to the top of the storey copied into, others
kept; nothing joined to the walls already there. `Edit::WallsFromBelow` copies the storey below's outer walls (by
`align::outer_side`), without their openings, those overlapping a wall drawn there in line passed over and counted.
After its review: the top taken from the elevations (from the height less the slab above, no imported wall was
ever carried), walls overlapping in line passed over (not only those of the same ends). The Edit menu: Copy to the storey above, below, or a level from a list; Copy the
walls of the storey below (fields 3, 4, 5).

<a id="r32"></a>
### R32 — 2026-12-10

The user's check of the lots of step 9's second landing (9k, 9o, 9m, 9u, 9x, 9l, 9q, 9p): a stair placed could be
neither moved nor changed, the Stair tool's rows, shown beside the stair it had just placed, setting only the next
one; a measurement's ends stayed where they were made; a surface could take a picture but not a colour; the floor
slab's thickness was said, not set; and Escape left a stair's start tapped. The principle the user stated: with
Select, the side panel's fields set what is selected. So a stair is now dragged whole with Select (`Edit::Move`
moves one) and set in the selection panel; a measurement selected shows its ends as handles; the Materials window
makes a plain material of a colour picked; a slab selected has its thickness as a field; and Escape drops a stair's
start, the tool staying chosen.

<a id="r33"></a>
### R33 — 2026-12-10

Lot 9t: an object's tilt (D-005, R20) is typed in the selection panel, one edit, a drag one edit, as its
angle is; a solar panel (D-011, R4) placed by the Object tool over a roof's slope is laid on it, and laid
again on the slope a drag takes it over (`Edit::Put` of the object laid, one edit with the drag); off any slope it
moves as any object, its height and tilt kept. After the lot's review: the roofs read are the object's level's (a
site's object dragged in a storey's plan reads the site's), the highest top at the point; a flat roof, which has no
way down, keeps the angle and tilt the user set (a panel on a frame); a split level's raise under the panel is taken
off its height, the core adding it back to every object; Replace with… leaves the new object upright, or lays it if
its asset is placed `slope`. At the user's check: the levels above the object's are read too (a roof on the top
storey or an imported attic, a panel placed with the storey below shown), the panel then belonging to the roof's
level, so that it is drawn and hidden with its roof; a roof keeping LH3D's faces gives its highest face over the
point, but over one of its windows; a tap in the 3D view with the Object tool places on the roof it met, where a tap
selected the roof.

<a id="r34"></a>
### R34 — 2026-12-10

At the user's check of 9t, who asked for it at their check of 9l: a window on a slope is a window, placed by the
Window tool rather than by a choice of the Roof tool. A tap with the Window tool on a wall places a window in it as
before; off any wall, on the slope of a generated roof under the tap, as a solar panel is laid (R33): the
highest roof over the point among the storey shown's and the levels' above, the window going to the roof's level; in
the 3D view, with the Window tool, the roof the tap met (within 0.5 m of its top), else the wall there. The roof
window's size is the Window tool's (two rows, greyed for the Door and Opening tools). The Roof tool keeps two
choices, over the walls and over a room. At the user's next check, on the sample's imported roof, which refused it:
a roof keeping LH3D's faces takes the window in space (D-005, R21), and the 3D view reads the roofs of
every level, a lower storey's roof shown under the storey shown (the Object tool's too). Selected, such a window has
the same fields as a window on a generated roof's slope, its width and its length up the slope, refused, said, where
it would leave its slope. A drag with Select moves it along its slope, as a solar panel is,
starting within it over what a drag would only pan.

<a id="r35"></a>
### R35 — 2026-12-10

Lot 9y, the user's request: Select narrowed to a kind, chosen in the row of kinds the edit mode's panel shares with
Add (D-010), in the plan and in 3D, a tap or a rectangle taking only that kind (`Drawing::hit_by`, an element's test
beside the layer's); and in the Elements list, ordered by storey, a level's or a category's heading hiding or showing
its elements at once, as one edit, `Edit::SetHiddenSeveral` (each with its level, as `Edit::RemoveSeveral`; an
element its level does not hold refuses the whole edit). The storey below, and any other storey, drawn faintly in the
plan while its eye in plan is open (D-010), outside the edit mode too, its underlays with its walls; snapped to in the
edit mode while it is drawn. Leaving the edit mode widens Select back to every kind.

<a id="r36"></a>
### R36 — 2026-12-10

Lot 9z: Replace picture…, among an underlay's fields, asks the platform's picker for a picture taken as at import
(decoded, turned, reduced, stored in `images/` outside the history) and puts the underlay again with it, one edit: its
identifier, name, middle, width, turn and opacity kept, its height following the new picture's proportions, so that a
plan scanned again lies where the old one did once its scale is the same.

<a id="r-new-layeredits"></a>
### R-new-layeredits — 2026-12-10

Lot 9za (D-new-layers): `Edit::AddLayer`, `Edit::RenameLayer`, `Edit::RemoveLayer` (the last refused, its elements
to the first) snapshot the layers, and for a removal every level; `Edit::SetLayer` the levels of the elements it
names; `Edit::OnLayer { layer, edit }` applies its edit, then puts on `layer` what it added that is on no layer yet,
one entry in the history, the app wrapping its edits in it while a layer other than the first is chosen.
