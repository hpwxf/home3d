# D-009 — Editing the model: edits as values applied by the core, undone by snapshots of the levels they change

| | |
|---|---|
| **Identifier** | D-009 |
| **Date** | 2026-12-18 (last revision, [R-new-templates](#r-new-templates)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Changes** | lot 4a ([R0](#r0)); step 4's lots 4b to 4y ([R1](#r1) to [R12](#r12)); walls aligned with the storey below, outside a step ([R13](#r13)); the site's objects in a storey's plan, at step 5 ([R14](#r14)); step 9's lots 9b to 9za and the user's checks ([R15](#r15) to [R37](#r37)); the text in force restructured, the edit mode's details moved to `docs/ui.md` ([R38](#r38)); a roof's gables closed by walls, at 10b ([R39](#r39)); measurements' ends following the walls they are bound to, at 6g ([R40](#r40)); walls closing gables bound to their roof, a wall risen to its roof, at 11b and 11c ([R-new-bind](#r-new-bind)); a roof's outline shaped by handles, its gables closed again where their edges change, at 11d and 11e ([R-new-outline](#r-new-outline)); a wall closing a gable left whole where a cut would go through an opening, at 11g ([R-new-whole](#r-new-whole)); templates, and the quarter turn generalising Turn the ridge, at 11h ([R-new-templates](#r-new-templates)) |
| **Relations** | D-002 (the core knows no UI; native and web through `Platform`); D-003 (geometry derived, never stored); D-005 (the model edited: rooms as polygons, imported shapes dropped once edited, measurements' bindings); D-007 (joins derived from the walls' ends, selection in plan); D-008 (solids derived per level); D-010 (where the tools and commands sit); D-013 (layers); `docs/ui.md` (the edit mode's tools as built); `docs/plan/avancement/etape-4.md`, `etape-9.md` (the steps) |

## 1. Context

Step 4 lets the user correct and edit their house, on the desktop and on the iPad: walls drawn, moved and deleted,
doors and windows placed, rooms, floors and slab openings redrawn where the import gave them loosely, furniture
moved; every edit undone and redone; the result saved. Step 9 extends it to a house modelled from scratch.

What existed: the model (D-005), levels of parametric elements, an opening at a distance along its wall, rooms, slab
openings and a storey's floor slab as polygons, `Project::validate` listing what breaks the invariants; everything
drawn derived per level (D-003, D-007, D-008), joins included: walls join where their ends lie within half the
thicker wall, or where an end lies on another wall (a T), so moving one end of a corner alone breaks it; the app
deriving everything again, textures included, at any change (about 150 ms on the iPad, lot 3i); no edit recorded.

What editing must handle:

* undo and redo of every edit, on an iPad that has no keys; a drag, through many positions before the finger lifts;
* references between elements: an opening and its wall, walls joined by their ends, rooms and slabs bounded by walls,
  a measurement's ends and the elements they are bound to;
* the user's project (lot 4a, natively, release build): its largest level 27 KB of model JSON, cloned in 3 µs; its
  plan drawn in 0.6 ms and its solids built in 1.9 ms;
* the user's answers (2026-12-08): editing is a mode of its own; the cleanup of imported walls runs on demand; a
  storey's walls not plumb over the storey below corrected both by a command and by hand ([R13](#r13));
* step 9's reproduction of the user's project by hand, then a project begun from scratch, which found what could not
  be done or went wrong: the snap taking a corner or an axis below without saying which, walls left 5 to 10 cm askew
  ([R16](#r16), [R17](#r17)); a fill failing on a closed room without showing where it leaked ([R15](#r15),
  [R21](#r21)); one tap and one Delete per element ([R18](#r18)); rooms lagging the walls that moved
  ([R20](#r20)); storeys neither added nor set ([R22](#r22)); scanned plans neither imported nor placed
  ([R23](#r23)); walls drawn by their axis only, with no right angle and the snap's target unseen ([R24](#r24));
  no material set ([R25](#r25)); an opening refused beside another, placed above a low wall without a word, selected
  by its leaf only ([R26](#r26)); the floor slab not selectable ([R27](#r27)); no split level ([R28](#r28)), roof
  ([R29](#r29)), measurement or free text ([R30](#r30)), nor copy to another level ([R31](#r31)); layers (D-013,
  [R37](#r37)).

## 2. Options considered

Each axis lists its options, the one chosen in bold.

* **What an edit is**: the app changing the model in place, as lot 2d's leaf corrections did; **a value in the core**
  (`h3d_core::edit`), in the model's terms, applied by one function with its consequences.
* **How an edit names a level**: by its place in the list; **by `Site` or its storey's identifier**.
* **How an edit is undone**: inverse edits (an inverse to write and get right per kind); a snapshot of the whole
  project; **a snapshot of the levels it changes, before and after**, and **of every storey for an edit of the
  storeys** ([R22](#r22)), whose list no level holds.
* **What follows a storey's floor or top that moves** ([R22](#r22)): the storey alone (overlaps, gaps); **the storeys
  above, by as much**, the storey below ending at its floor where the two met or would overlap.
* **How far back**: every edit since opening; **the last 200 edits**.
* **When an edit is refused**: when any issue remains; **when it adds an issue**.
* **A drag**: an edit per frame; **one edit, previewed** from the state before it.
* **What follows a wall's end that moves**: that end alone; **what is joined to it**.
* **Where a wall's openings go when it changes**: kept from its start; **kept from the end that does not move**;
  projected onto the new axis. A wall shortened past an opening: the opening slid or removed; **the edit refused**.
* **Rooms against the walls that bound them**: recomputed from the walls (LH3D's way); kept as drawn (until
  [R20](#r20)); **an outline's edges lying on a wall's face or axis following that wall** ([R20](#r20)).
* **Measurements bound to elements**: **a bound end following its element** (a wall, [R40](#r40)); its
  points kept, the binding stale (until R40).
* **How the app follows an edit**: everything derived again; **the levels changed derived again**.
* **Where editing happens** (the user's choice): anywhere, always; **an edit mode in the plan**.
* **Where the selection lives**: in the model, saved and undone; **in the app**; one element, or **a set**
  ([R18](#r18)), several chosen without a keyboard by a long press, a rectangle from empty space, a toggle beside
  Select, or **Select tapped again** ([R19](#r19)); narrowed to a kind by a menu of its own, or **by the row of kinds
  Add uses** ([R35](#r35)).
* **How a storey's floor slab is selected** ([R27](#r27)): an identifier of its own in the schema; a selection key
  beside the identifiers; **its storey's identifier**.
* **Snapping**: in the app, in pixels; **in the core** (`h3d_core::snap`), in metres. Targets: the nearest of any
  kind; **by class: points, then lines, then steps**. A grid; **no grid**. The snap saying the element only; **the
  kind of target too** ([R16](#r16)). A wall meant square: steps of 15° alone; **a direction forced before every
  target** ([R16](#r16)).
* **An opening wider than the stretch it is tapped in** ([R16](#r16)): refused, or moved however far; **shrunk to the
  stretch**, unless narrower than a least width. On a wall lower than its usual size ([R26](#r26)): placed above it;
  refused; **its head brought down to the wall's top**.
* **Which line of a wall its points give** ([R24](#r24)): its axis alone; **its left face, its axis or its right
  face**, the wall before put again so that the faces meet at the point tapped.
* **Placing an underlay** ([R23](#r23)): its centre, size and turn typed; handles dragged; **two of its points**,
  matched to the plan or a distance apart.
* **Walls out of plumb between storeys** ([R13](#r13), the user's choice): the storey below drawn and snapped to; a
  command aligning them; **both**. On a wall of another thickness: the axes; the nearer face; **the outer face, the
  axis for walls inside**.
* **Walls nearly square** ([R17](#r17)): left as drawn; squared to their neighbours; each onto the first frame within
  2°; **clustered by direction, each cluster squared whole**. Settled in rounds until nothing moves, or **in one pass
  decided from the storey as it is**; ties by the walls' order, their lengths, or **their identifiers**; a wall turned
  about an end or **about its middle**.
* **The cleanup of imported walls** (the user's choice): at each import, in the importer; **an edit on demand**.

## 3. Decision

* **An edit is a value** (`h3d_core::edit::Edit`) in the model's terms; one function applies it with its
  consequences; the app builds edits from the user's gestures and never changes the model otherwise. An edit names the
  levels it changes, each by `Site` or its storey's identifier. The edits: an element put (added, or replacing the one
  with its identifier; several of one level at once, `PutSeveral`, [R24](#r24)), removed (several, of one level or
  more, as one edit, `RemoveSeveral`, [R18](#r18): one element missing refuses them all, one given twice counts once)
  or moved; a wall's end moved; a wall cut, a room cut, rooms or
  walls merged ([R8](#r8), [R10](#r10), [R12](#r12)); a storey's floor slab set; the cleanup; a storey or one wall
  aligned with the storey below ([R13](#r13)); a storey added, removed or set ([R22](#r22)); an underlay given to
  another level ([R23](#r23)); a surface's material ([R25](#r25)); elements copied to another level, a storey's walls
  from the one below ([R31](#r31)); hidden marks ([R7](#r7), [R35](#r35)); the layers ([R37](#r37)). They act on
  every element (`Element`, [R18](#r18)), storeys' floor slabs, the storeys and the layers; a floor slab, held by its
  storey, is selected and removed by its storey's identifier, which names no element ([R27](#r27)).
* **An edit is refused** when it names a level or an element that is not there, or when it adds an issue to
  `Project::validate`'s (the issues after it, as a multiset of element and problem, against those before), leaving
  the project as it was; an import's issues do not refuse it. `validate` grows with the edits (an opening overlapping
  another or below its floor, [R5](#r5); a room's floor through its slab or up to the next storey, [R28](#r28); a
  measurement whose ends meet, [R30](#r30)); an opening's head above its wall is no issue, LH3D allowing it. A roof
  the generator does not build (D-008) is refused with its reason, so that no roof vanishes for an edit
  ([R29](#r29)).
* **A history** (`h3d_core::edit::History`) records each edit's name and the levels it changed, before and after; a
  level's snapshot is the site's level, or a storey with its floor slab and its level. An edit of the storeys
  (`Edit::whole`) records every storey ([R22](#r22)); an edit of the layers records them, and a layer removed every
  level ([R37](#r37)). Undo puts the levels before back, redo those after; a new edit drops what could be redone; the
  last 200 edits are kept. Outside the history: the project's name, the materials' table, which only grows (a picture
  or a colour made a material, [R25](#r25), [R32](#r32)), and an underlay's picture in the bundle's `images/`
  ([R23](#r23)); a file saved or exported leaves out the pictures no element names.
* **A drag is one edit**: at each frame the edit is applied again from the state before it, the last state that held
  shown when a step is refused; recorded once when it ends, not at all when every step was refused; an edit of another
  element ends it and begins its own ([R1](#r1)); an undo during a drag records the drag first, then takes it back;
  cancelled, it puts the state before back. Only recorded states are saved.
* **What an edit carries**:
  * a wall's end that moves carries the other walls' ends at its node (within half the thicker wall, D-007) and the
    ends standing on the wall (its T's), each as the point of the axis it stands at moves; a wall moved whole carries
    them alike; the walls carried are not carried further;
  * a wall's openings keep their distance from its end that does not move, move with it when it moves whole, go with
    it when it is removed; a wall shortened past one is refused; a wall put in place of itself (its thickness, its
    heights) keeps them from its start and carries nothing ([R1](#r1)); an opening moves along its wall, onto another
    by a put, which a drag makes ([R26](#r26));
  * rooms, slab openings and the floor slab follow the walls that bound them, whatever the edit that moved the walls
    ([R20](#r20), `edit/follow.rs`): an edge of an outline whose ends lay within 1 cm of a wall's face or axis before
    the edit lies on it after; edges on no wall keep their lines; an outline that would cross itself or turn over stays
    as drawn, the edit's name saying so. The floor slab follows the storey below's walls only when those moved (the
    cleanup); a storey's walls moved leave the slab of the storey above as drawn: an edit changes the levels it names;
  * a measurement's end bound to a wall follows it when an edit moves the wall, anchored to the end of its axis
    nearer it and kept where it stood from that end, metres along and across (on its face, on that face whatever
    its thickness now), a wall turned end for end anchoring it to the same end and side, its height as it was;
    nothing follows a cut, a merge or the cleanup, which move no wall as a gesture; whatever LH3D's index of the
    wall's point says ([R40](#r40)); an end bound to another kind of element, or free, keeps its
    point; a binding is unbound when its element is removed or the measurement moved whole ([R30](#r30));
  * an element removed takes its hidden mark and its layer, a wall its openings, a roof its windows (and the walls
    closing its gables are given back as they were, [R39](#r39)); a roof window among several removed
    without its roof stays ([R18](#r18));
  * a room's floor offset is the room put (`Edit::Put`): what stands in it follows the floor as it is derived (D-005);
    two rooms of different floors are not merged ([R28](#r28));
  * a storey's top or floor that moves moves the storeys above by as much; the storey below ends at its floor when the
    two met or would overlap; the lowest storey removed, or one added under the rest, moves nothing; the last storey is
    kept ([R22](#r22)).
* **Copies to another level** ([R31](#r31)): `Edit::CopyToLevel`, one edit, at the same place in plan and height above
  the floor, under fresh identifiers the edit carries, a wall's openings and a roof's windows with them; a wall's end
  at its storey's top (from the elevations) goes to the top of the storey copied into, other heights kept; nothing is
  joined. The copies are shown, their layer kept, the hidden mark left with the original; a measurement's end bound to
  an element copied is bound to its copy; a copy into its own level, or of nothing, is refused. `Edit::WallsFromBelow`
  copies the storey below's outer walls, without openings, those drawn passed over.
* **A surface's material** ([R25](#r25)): `Edit::SetMaterial` sets one surface of one element (`MaterialSlot`), undone
  alone, refused for a material the table lacks; a tap names the surface, in 3D the part the ray met (D-008), in the
  plan the wall's face on the tap's side of its axis.
* **Roofs are edited whole** ([R29](#r29)): a roof is put with its sides and its windows on a slope; the first edit of
  an imported roof drops LH3D's faces (D-005). Windows on a slope are placed by the Window tool and removed alone; an
  imported roof window goes only with its roof while that keeps LH3D's faces ([R34](#r34)). `Edit::CloseGables`
  closes a generated roof's gables with walls rising to its underside ([R39](#r39)): those standing
  along a gable (within their thickness of its edge, either side) raised, never lowered, cut where its top would turn
  a second time but not through an opening (left whole there, its stored top through the highest turn,
  [R-new-whole](#r-new-whole)), those reaching its underside
  already bound, those passing its top left as they are (the roof leans against them), a wall raised running past a
  gable's end by more than its thickness cut there, the part past it keeping its top, free for another roof's gable,
  merged back when the gable opens unless another roof took it meanwhile, others put where none stands, cut where a wall's footprint takes their band, and, on a storey above the ground (`Project::rank_at`), only over its floor slab when it has one (a gable past it left open, refused when all are, `GablesOffFloor`; the ground storey's and those under it stand on the ground, as the user's entrance lean-to's); each bound to the roof
  ([R-new-bind](#r-new-bind)), its top derived from it since, a roof edited later carrying them up or down; their
  stored top kept as it was set where the roof does not reach; `Edit::TurnQuarter` turns a roof of four sides a quarter
  (its ridge, for a gable roof; any template's, [R-new-templates](#r-new-templates)), the walls closing its
  gables following: those raised brought back down, those put removed, the new gables closed. A template (flat, shed,
  gable, hip, gambrel, mansard, jerkinhead, Dutch gable, saltbox: a rule giving each side's segments from its edge) is
  chosen in the Roof tool for the roofs it makes and applied to a roof selected, a roof put: each side's overhang,
  thickness and materials kept, its ridge's way too, its windows where it still slopes and they still fit, its panels
  where it still slopes, the others removed and said ([R-new-templates](#r-new-templates)). A roof's outline is
  shaped by its corners ([R-new-outline](#r-new-outline)), each edit a roof put: a corner moved, a side split at a point
  (both halves keeping its settings), a corner removed (its two sides joined, the first's settings kept); the windows
  on a slope keep their middle's share of their edge, or its place along the edge joined; the outline stays as made,
  never following the walls. A roof put whose gables' edges change, its gables closed, takes the closing again in the
  same edit for the gables gone or new; the walls of a gable whose edge stays are left, and those the closing raised
  standing under the roof by a gable still.
* **The hidden mark is an edit** (`Edit::SetHidden`, [R7](#r7)), in the level's snapshot, set on several levels'
  elements at once (`Edit::SetHiddenSeveral`, [R35](#r35)). **Layers** (D-013, [R37](#r37)): added, renamed, removed
  (the last refused), elements put on one (`SetLayer`); `Edit::OnLayer` puts what an edit adds on the layer chosen,
  one entry; an element's layer goes with it where it moves (a cut's new half, a Duplicate, a copy).
* **Underlays** ([R23](#r23), [R36](#r36)): a picture imported is decoded, turned and reduced to 4096 px once, made
  an underlay of the level shown, one edit, its file outside the history; placed by two of its points, a distance
  apart (`Underlay::scaled`) or matched to the plan (`Underlay::matched`), a point of the picture kept as a fraction
  of it (`PicturePoint`); given to another level (`Edit::UnderlayToLevel`); its picture replaced in place.
* **The app derives again only the levels an edit changed** (a counter per level): their plan and solids; every level
  after an edit of the storeys ([R22](#r22)). Textures are built when a project opens and when the table gains a
  textured material ([R25](#r25)). During a drag the plan follows each frame, the 3D view when it ends.
* **Snapping is the core's** (`h3d_core::snap`), within a reach the app converts once from screen points: points
  first, then lines, then steps from the point drawn from (15°, the centimetre); no grid. It names what it took, a
  wall's end or a corner, an axis or a face ([R16](#r16)). A direction the front end forces (`snap::Constraint`) comes
  before every target, the targets then giving only the length along it ([R16](#r16)). The storey below's walls are
  targets after the level's own ([R13](#r13)). The element dragged and the walls it carries are no targets
  ([R2](#r2)). An opening is fitted to the stretch of its wall free of walls and openings (`snap::fitted_to_free_span`),
  shrunk to it where narrower ([R16](#r16)); an object's box stands against walls' faces (`snap::against_walls`,
  [R11](#r11)).
* **The selection is the app's**, and a set ([R18](#r18)): its elements in the order added, the last the one whose
  fields, handles and tools show. Select tapped again selects several, for a finger ([R19](#r19)); Select narrows to
  a kind tapped in the row of kinds ([R35](#r35)); a rectangle takes the elements it holds whole. An edit or an undo
  that removes selected elements takes them out of the set; an undo gives back the elements, not the selection.
* **An edit mode in the plan** (the user's choice) holds the tools, which D-010 lays out. Outside it, one finger pans
  and a tap selects; in it, one finger does what the tool chosen does, two fingers pan and zoom, and a room's inside is
  no handle. The tools are one family, their gestures, rows, targets and messages in `docs/ui.md`: Select; Wall
  ([R4](#r4), [R24](#r24)); Door, Window, Opening ([R5](#r5), [R26](#r26)); Room, Slab opening, Slab ([R6](#r6),
  [R21](#r21)); Object ([R11](#r11), [R33](#r33)); Stair ([R32](#r32)); Roof ([R29](#r29)); Measure, Text
  ([R30](#r30)); Split and Merge with…, on the selection ([R8](#r8) to [R12](#r12)); Align with below
  ([R13](#r13)); an underlay's placing ([R23](#r23)). The selection panel edits whatever is selected, in plan or 3D,
  a value typed applied once ([R2](#r2)). The 3D view only selects and looks, but for the Object and Window tools'
  taps ([R33](#r33), [R34](#r34)). A storey's plan selects the site's objects it draws ([R14](#r14)).
* **The cleanup of imported walls is an edit on demand** (`Edit::CleanUpWalls`, `h3d_core::cleanup`) over every
  level, one entry with its report ([R3](#r3)): duplicates merged, stubs removed, each joint's ends brought to one
  point, runs nearly straight put in line, openings kept in plan, until nothing changes; no footprint then overlaps
  a neighbour's.
* **A storey's walls aligned with the storey below's** (`Edit::AlignWithBelow`, `h3d_core::align`), on demand, one
  entry ([R13](#r13), [R17](#r17)): a wall lines up on a wall below parallel within 2° whose reference line lies
  within 5 cm, the outer face when both have one facing the same way, else the axis; ends go onto their lines, then
  joints are seated once, a joint that cannot be seated giving its lines up. The walls lining up on none are squared:
  walls joined to each other clustered by direction, each cluster turned whole onto the storey below's bearing within
  2° of its mean, else its own when two of its walls meet at a corner, else left as drawn. One pass decided from the
  storey as it is, ties by identifier, checked that a second press moves nothing, else lined up only or left as it
  was, said (`align::squared_with_below`). One wall alone (`Edit::AlignWallWithBelow`) lines up within 30 cm, never
  squared.

## 4. Why

* **An edit as a value in the core rather than the app changing the model**: tests replay edits without a UI, the
  consequences live in one place, and the app cannot leave the model half changed.
* **Levels named by identifier rather than by place**: a place goes wrong once a storey is added before another.
* **Snapshots of the levels changed rather than inverse edits or the whole project**: undo is exact by construction,
  with no inverse to write per kind, and cheap (27 KB, cloned in 3 µs). **Every storey for an edit of the storeys**
  ([R22](#r22)): the list itself changes, which no level holds; the whole project would also undo its name and
  materials, which change outside the history. **The last 200 edits**: a day's corrections, memory bounded on the iPad.
* **The storeys above following a storey's top** ([R22](#r22)): storeys stack, each floor where the one below ends;
  the lowest moves nothing, since the user may build from the top down.
* **Refused when it adds an issue rather than when any remains**: an import's flaws must not forbid correcting it.
* **One previewed edit per drag**: one undo takes back one gesture.
* **A wall's end carrying what is joined to it; openings kept from the end that does not move, the edit refused
  rather than openings slid**: joins are derived from where ends lie, and moving one end of a corner would open it;
  dragging a wall's start would slide every opening; nothing changes beyond what the user touched.
* **Edges on faces following their walls rather than rooms as drawn, or recomputed** ([R20](#r20)): as drawn, a room
  lagged its wall after every move; recomputed, it would lose what was drawn off the walls. The link is read from
  where the edge lies, needing none stored, which the import does not give; 1 cm keeps a room drawn a little off a
  wall as drawn. An outline that would turn over is kept and named: a wall dragged across a room is a gesture on walls.
* **A bound end following its wall rather than keeping its point**: a dimension measures the wall, the drawings print
  it (D-014); where it stood says which point of the wall it is, so LH3D's index, of which the user's
  project shows two values, need not be read.
* **Levels derived again rather than everything**: an edit changes one level; textures depend on the materials only;
  the 3D view follows when a drag ends, solids taking about three times 1.9 ms on the iPad.
* **An edit mode** (the user's choice): one finger keeps one meaning per mode; viewing cannot move a wall by mistake.
* **The selection in the app**: undoing what the user looks at would be noise. **Select tapped again** ([R18](#r18),
  [R19](#r19)): one finger keeps panning where it panned, and the user found one more button one too many; **the row of
  kinds** to narrow it ([R35](#r35)): already in view. **A floor slab by its storey's identifier** ([R27](#r27)): no
  schema change, no key every holder of the selection must learn.
* **Snapping in the core, by class, without a grid**: the same rules for tests, the plan and sections; a length step,
  always within half a centimetre, would beat every end and face; 15° and the centimetre are a house's angles and a
  hand's precision. **The kind named and a forced direction first** ([R16](#r16)): unnamed, a corner or an axis below
  a few centimetres off left walls askew. The level's own targets before the storey below's, so that a wall drawn
  upstairs joins its own storey's.
* **The tools' defaults fitted rather than refused** ([R16](#r16), [R26](#r26)): an opening tapped beside another is
  meant there; a default height must not put a head above a low wall silently, yet a low wall must take a door. An
  opening is taken by its gap, where the user sees it, and moved to another wall by a drag, keeping its leaves.
* **A wall's line chosen, the wall before put again** ([R24](#r24)): a plan or the storey below gives a wall's face;
  drawn by its axis such a wall lay half its thickness off. An undo keeping the chain: taking back a wall tapped wrong
  is the commonest correction while drawing.
* **Two points to place an underlay** ([R23](#r23)): a scan's scale is unknown and its turn the scanner's; two points
  give both exactly, where handles give them by eye. The picture reduced once: a 48 Mpx photo is some 190 MB decoded
  in a browser on the iPad. **Materials and pictures outside the history** ([R25](#r25)): the history holds levels;
  what is unused costs nothing, and a save prunes the files.
* **Copies** ([R31](#r31)): fresh identifiers carried, since an edit is a value the tests replay; walls fitted to the
  storey copied into, which wants walls as tall as itself; outer walls only from below, a storey sharing its envelope,
  rarely its partitions.
* **The gaps of a leak marked in the plan** ([R21](#r21)): a slit of micrometres no message finds; the storey shown's
  own first, since only those can be closed there.
* **Both a command and snapping for walls out of plumb** ([R13](#r13)): imported walls lie a centimetre or two off,
  out of an eye's reach; walls off by more are corrected by hand. The outer face: façades plumb, the step inside. 5 cm
  and 2°: more than an import's offsets, far less than a room; 30 cm for one wall the user chose.
* **Squared to the storey below's frame, a cluster whole, in one pass** ([R17](#r17)): the storey below sets the
  house's frame; wall by wall, a storey turned 1.5 to 2° off split between frames; rounds never settled, a façade
  walking on at each press; identifiers break ties, which a press does not change. The trials are in
  `docs/plan/avancement/etape-9.md` (9c).
* **The cleanup on demand** (the user's choice): the import stays what LH3D holds; the cleanup is seen and undone.
* **A room's floor offset as the room put** ([R28](#r28)): one field, nothing to carry; the slab's limit in
  `validate` refuses every edit that could break it alike.

## 5. What would change our mind

* Levels far larger than the user's, or the history's memory noticed on the iPad: structural sharing between
  snapshots, or inverse edits.
* A drag under 30 fps on the iPad while the plan follows it: a lighter preview. Solids fast enough there: the 3D view
  following a drag each frame.
* Rooms following walls they only touched: a stored link from an edge to its wall. Outlines left as drawn too often:
  the edit refused instead.
* Refused edits found awkward: openings slid within their wall. A wall to be pulled from its join: one end moved alone.
* Editing needed in 3D (heights, roofs): tools in the 3D view.
* Walls still askew with a forced direction at hand: the step's direction before the storey below's targets.
* Openings shrunk where another place was meant, or jumping onto a wall dragged across by mistake: a move instead, the
  shrinking shown first, or the move behind a modifier. A window wanted over a door: free stretches that know sills
  and heads.
* Walls aligned that were meant apart, walls meant off square squared, or storeys falling back to lining up only:
  the tolerances as settings, the walls listed and confirmed, squaring a command of its own on any storey. Storeys of
  hundreds of walls slow to align (480 walls in about 0.3 s natively): a spatial index.
* Several elements to be moved or copied at once: a drag of the set, Duplicate on several. Select several found
  awkward on the iPad: a long press or a rectangle from empty space.
* Storeys meant to overlap or leave a gap (a mezzanine): storeys set one by one, or floors within a level.
* Underlays from a PDF, or a scan warped: a PDF renderer in the wasm build; a third point, an affine placing. A small
  correction of an underlay: its handles, or a tap selecting it.
* Walls whose line changes within a chain: the line chosen per wall. A redo wanted to go on with the chain.
* Free measurements to follow what their ends snapped to: the snap's target kept as a binding (step 6). Free texts
  placed off what they name: the Text tool snapped.
* Copies whose heights the user corrects by hand, or a storey wanted from below partitions and all: heights asked,
  the whole storey offered. Outer walls missed below an envelope left open: the outline taken from the floor slab.

## Revisions

<a id="r0"></a>
### R0 — 2026-12-08

Initial decision, lot 4a: edits as values in the core, undo by snapshots of the levels changed, a drag one edit, joins
carried by a moved end, snapping by class in the core, an edit mode in the plan, the cleanup on demand.

<a id="r1"></a>
### R1 — 2026-12-08

Lot 4b: a drag goes on only with edits of the same gesture, and records nothing when every step was refused; a wall
put in place of itself keeps its openings from its start and carries nothing.

<a id="r2"></a>
### R2 — 2026-12-08

Lot 4e: snapping leaves out the walls an edit carries; a value typed applies once, on Enter or when the field is
left, and a value shown is never edited.

<a id="r3"></a>
### R3 — 2026-12-08

Lot 4f: the cleanup's rules, after measuring the user's project: duplicates merged, stubs removed (the user's choice),
joints brought to one point, runs put in line, repeated until settled; no footprint overlaps another afterwards.

<a id="r4"></a>
### R4 — 2026-12-08

Lot 4g: walls drawn in a chain; on the iPad a one-finger drag aims the next wall while a chain is under way; any edit
not the tool's own ends the chain. Details in `docs/ui.md`.

<a id="r5"></a>
### R5 — 2026-12-08

Lot 4h: doors, windows and openings placed on a wall within its free stretches, slid snapped within them; `validate`
refuses overlapping openings and an opening below its floor, not a head above its wall (LH3D's projects have some).

<a id="r6"></a>
### R6 — 2026-12-08

Lot 4i: rooms, slab openings and floor slabs filled from the walls' regions (`plan::regions`) or drawn by corners.
Details in `docs/ui.md`.

<a id="r7"></a>
### R7 — 2026-12-08

Lot 4o: hiding an element is an edit (`Edit::SetHidden`), its mark in the level's snapshot, removed with the element.

<a id="r8"></a>
### R8 — 2026-12-08

Lot 4p: a wall cut, a room cut along a line, two rooms merged (`SplitWall`, `SplitRoom`, `MergeRooms`).

<a id="r9"></a>
### R9 — 2026-12-08

Lot 4r: Split and Merge with… are tools acting on the selection, greyed until it fits. Details in `docs/ui.md`.

<a id="r10"></a>
### R10 — 2026-12-08

Lot 4t: rooms facing each other across a wall merged, the strip between them filled, the wall kept.

<a id="r11"></a>
### R11 — 2026-12-09

Lot 4j: furniture moved standing against a wall's face (`snap::against_walls`), turned by a handle. Details in
`docs/ui.md`.

<a id="r12"></a>
### R12 — 2026-12-09

Lots 4x and 4y: walls merged (`Edit::MergeWalls`), the inverse of a cut; walls out of line merged once confirmed.

<a id="r13"></a>
### R13 — 2026-12-09

Outside a step: the storey below's walls drawn faintly and snapped to after the level's own; `Edit::AlignWithBelow`
lining a storey's walls up on those below (5 cm, 2°, the outer face else the axis); `Edit::AlignWallWithBelow` one
wall within 30 cm.

<a id="r14"></a>
### R14 — 2026-12-09

Step 5: the site's objects drawn under a storey are selected, moved, turned and deleted from that storey's plan,
after the storey's own elements.

<a id="r15"></a>
### R15 — 2026-12-09

Lot 9d: footprints grown by two micrometres before their union, so that a wall standing on a turned wall closes its
room; `regions::gaps` names where a region leaks, for the plan to show.

<a id="r16"></a>
### R16 — 2026-12-09

Lot 9b: the snap names the kind of target it took; a direction forced by the front end comes before every target, the
level's own targets before the storey below's; an opening is fitted to the free stretch tapped, shrunk where narrower.

<a id="r17"></a>
### R17 — 2026-12-09

Lot 9c: `Edit::AlignWithBelow` also squares the walls lining up on none, clustered by direction onto the storey below's
frame, decided in one pass, ties by identifier, a second press moving nothing (`align::squared_with_below`).

<a id="r18"></a>
### R18 — 2026-12-09

Lot 9g: the selection a set; `Edit::RemoveSeveral` removing several, of one level or more, as one edit; `Element`
covering roofs, measurements and underlays.

<a id="r19"></a>
### R19 — 2026-12-09

The user's check of 9g: the Several toggle replaced by Select tapped again (Select several). Details in `docs/ui.md`.

<a id="r20"></a>
### R20 — 2026-12-09

Lot 9s: rooms, slab openings and the floor slab follow the walls whose faces or axes their edges lie on, in every
edit's consequences (`edit/follow.rs`); an outline that would cross itself stays as drawn, named.

<a id="r21"></a>
### R21 — 2026-12-09

Lot 9r: the gaps of a fill that finds no region marked in the plan, the storey shown's own first; the Slab tool
(named Floor until then) saying it rests on the storey below's walls. Details in `docs/ui.md`.

<a id="r22"></a>
### R22 — 2026-12-09

Lot 9i: storeys added, removed and set (`Edit::AddStorey`, `RemoveStorey`, `SetStorey`, `Edit::whole`), the history
snapshotting every storey for them; the storeys above following a storey's top.

<a id="r23"></a>
### R23 — 2026-12-09

Lot 9j: underlays imported (a picture reduced once, its file in `images/` outside the history), placed by two points
(`h3d_core::underlay`), given to another level (`Edit::UnderlayToLevel`).

<a id="r24"></a>
### R24 — 2026-12-09

Lot 9n: walls drawn by a face or the axis, the wall before put again in the same edit (`Edit::PutSeveral`); squared
on demand through R16's forced direction; an undo of the chain's last wall keeping the chain. Details in `docs/ui.md`.

<a id="r25"></a>
### R25 — 2026-12-09

Lot 9k: `Edit::SetMaterial` sets one surface's material, undone alone; a picture made a material grows the table
outside the history; a tap names the surface.

<a id="r26"></a>
### R26 — 2026-12-09

Lot 9o: the opening tools take up R16's fitting and bring a head down to a low wall's top; an opening is taken by its
gap, and put onto another wall by a drag, one edit. Details in `docs/ui.md`.

<a id="r27"></a>
### R27 — 2026-12-09

Lot 9u: a storey's floor slab selected and removed by its storey's identifier; a category of the Elements list
deleted at once.

<a id="r28"></a>
### R28 — 2026-12-10

Lot 9x: a room's floor offset is the room put; `validate` refuses a floor through its slab or up to the next storey;
rooms of different floors are not merged.

<a id="r29"></a>
### R29 — 2026-12-09

Lot 9l: the Roof tool; a roof edited whole, an imported one dropping LH3D's faces at its first edit; a roof the
generator refuses is refused with its reason.

<a id="r30"></a>
### R30 — 2026-12-09

Lot 9q: free measurements and free texts placed, a room's name typed; `Edit::Move` moves a text or a measurement
whole, unbinding it. Details in `docs/ui.md`.

<a id="r31"></a>
### R31 — 2026-12-10

Lot 9p: `Edit::CopyToLevel` with fresh identifiers carried by the edit, walls fitted to the storey's top;
`Edit::WallsFromBelow` copying the outer walls below.

<a id="r32"></a>
### R32 — 2026-12-10

The user's check of step 9's second landing: with Select, the side panel's fields set what is selected; a stair moved
whole (`Edit::Move`) and set, a measurement's ends as handles, a material from a colour, a slab's thickness.

<a id="r33"></a>
### R33 — 2026-12-10

Lot 9t: an object's tilt typed; a solar panel laid on a roof's slope where placed or dragged, belonging to the roof's
level.

<a id="r34"></a>
### R34 — 2026-12-10

The user's check of 9t: windows on a slope placed by the Window tool, the Roof tool no longer placing them; on a roof
keeping LH3D's faces, in the face's plane.

<a id="r35"></a>
### R35 — 2026-12-10

Lot 9y: Select narrowed to a kind; `Edit::SetHiddenSeveral` hiding or showing several, of one level or more, at once.

<a id="r36"></a>
### R36 — 2026-12-10

Lot 9z: an underlay's picture replaced in place, one edit, its place, width, turn and opacity kept.

<a id="r37"></a>
### R37 — 2026-12-10

Lot 9za (D-013): the layers' edits, their history snapshots, and `Edit::OnLayer` putting what an edit adds on the
layer chosen.

<a id="r38"></a>
### R38 — 2026-12-10

Outside a step: the text in force restructured, no decision changed. Fields 1 to 5 state the decisions and their
reasons; the edit mode's tools, gestures, rows, snapping targets and messages moved to `docs/ui.md`; the revisions
shortened to what changed structurally, their detail kept in the version history, the tests and the progress files.
Found stale and corrected: Clean up walls is in the Edit menu (D-010), not a button of the project; Several beside
Select was removed at R19.

<a id="r39"></a>
### R39 — 2026-12-10

Lot 10b: `Edit::CloseGables` closes a generated roof's gables with walls rising to its underside, a wall's top turning
at an apex under the ridge (D-005), so that a door or a window goes in a gable as in any wall. The walls are stored:
derived walls attached to their roof are step 11's. Lot 10d, the user's check: `Edit::TurnRidge` turns a roof's
ridge with those walls following, in one edit, the walls found by what they keep of the closing (D-005): those put
removed with their openings, those raised given their top back and their parts merged again, the new gables closed;
the same walls given back when the roof is removed (the user's check).

<a id="r40"></a>
### R40 — 2026-12-10

Lot 6g: a measurement's end bound to a wall follows it when an edit moves the wall, anchored to the end of its axis
nearer it, kept metres along and across from it (on the wall's face, whatever its thickness), a wall turned end for
end keeping it at the same end and side; nothing follows a cut, a merge or the cleanup (`edit/follow.rs`). Ends bound
to other kinds of element keep their points. LH3D's `measurementPointIndex` for a wall, observed on the user's
project (two ends: 1 at its start on its left face, 3 at its end on its right face), presumably names a corner of
its footprint (`docs/lh3d-format.md`); not read, where the end stands saying it. After the lot's review, which found
a first version, keeping an end's share of the wall's length, moving a corner when the other end moved, and the
ends of walls cut or merged.

<a id="r-new-bind"></a>
### R-new-bind — 2026-12-16

Lot 11b: Close the gables binds the walls it raises or puts to the roof (D-005), so that a pitch changed afterwards
carries them up or down; 10b's stored walls stayed above a roof lowered, the edit again raising them only. Turning
the ridge or removing the roof gives back what the closing changed, the binding with it. `Edit::RiseToRoof` binds a
wall to a roof over it, or lets it go: the side panel's Up to the roof, on a wall selected.

Lot 11c, closing the gables of the user's roofs on import: LH3D's gable edges lie on a wall's axis, inside its
footprint, or a few centimetres out of it, the wall a little turned. A wall stands along a gable when both its ends
lie within its thickness of the edge, either side, rather than inside the band the edge leaves inward; one reaching
the underside already is bound rather than left alone, unless it passes the roof's top somewhere, a wall the roof
leans against, which binding would cut down to the underside (after review); a wall running past a gable's end by
more than its thickness, where it rises under the gable, is cut there, only the part under the gable raised, the
part past it keeping its top and merged back when the gable opens again; that part is free for another roof's gable,
a wall another roof's closing raised or bound being that roof's, one it only cut off not; taken, it keeps the link to
the wall it was cut from but stays a wall of its own once both gables open (the user's check: two lean-tos side by
side, their long walls raised to the higher gable all along); and a wall put is cut where another's footprint takes its
band, rather than where another's axis crosses the edge, so that none overlaps a corner beside it.

<a id="r-new-outline"></a>
### R-new-outline — 2026-12-17

Lots 11d and 11e. Lot 11d: a roof's outline is shaped in the plan rather than redrawn (`roofing::corner_moved`, `split_side`,
`corner_removed`), each change a roof put, which the generator builds or refuses, said, as any roof edit; no edit of
its own, since a roof is edited whole ([R29](#r29)). A corner moved keeps every side's settings, the windows on the two
sides meeting there each keeping its middle's share of its edge, so that a slope stretched keeps them spread as they
were, rather than at their distance from the edge's first point, which would leave the last past a shortened edge. A
side split keeps its settings on both halves, its windows on the half holding their middle, unmoved. A corner removed
joins its two sides, the first's settings kept (the user's choice at the step's design), the windows of both projected
onto the edge joined, so that removing a corner just added gives the roof back. The walls bound to the roof follow it
by themselves (R-new-bind). Lot 11e: where walls close its gables, a roof put whose gables' edges changed (a side
made a gable or a slope, a corner moved, added or removed at a gable) takes the closing again in the same edit, as
turning the ridge does: the walls given back, the roof put, its gables closed, new walls numbered after the project's
(`Project::fresh_id`, so that the edit stays a value). Only the walls along a gable gone are given back, with the
parts cut of the same walls; those of a gable whose edge stays are left, a door in one kept, as are all of them when
no edge changes (a pitch, an overhang), since giving them back would remove the walls the closing put and their
openings (the reserve of 11c's user's check and of 11d's review; after 11e's review, which found every gable given
back for one changed). The walls left keep the extent they were put with: a fresh closing would trim them elsewhere
where the underside meets the floor at another pitch or elevation (a reserve). What is left to close being another
roof's gable, the edit goes through. A wall the closing raised (the storey's own) that still stands under the roof, its
nearest side a gable, is left too, its gable's edge gone or not, rising to the roof; one no longer under the roof, or
by a gable made a slope, is given back, so that a roof whose gables are all slopes is no longer closed: the user's check of 11e pulled a gable's middle out past
the walls, and the closing gave the wall back and put walls along the new edges, off the floor slab, standing on
nothing; none is put there since, at any closing, but on the ground storey and under it, where the ground bears them
(the user's project closes a lean-to's gable beside the house so). In the plan, a roof is taken by a
tap inside its outline where nothing else is, a room there keeping it, and anywhere inside by Select narrowed to roofs
(step 9's reserve): rooms fill a storey under its roof, and taking the roof over them would leave them to the Elements
window. A tap near a side's edge on a roof selected, or on its face in the 3D view, shows that side. The outline is stored, not
following the walls: LH3D's auto roof is not made (to be asked again at the user's check of the step).

<a id="r-new-whole"></a>
### R-new-whole — 2026-12-18

Lot 11g: a wall raised to close a gable is cut where its top would turn a second time (a wall takes one apex, 10b),
but no longer where that cut would go through one of its openings: a gambrel's underside turns at its bends and at the
ridge, over the window a gable holds there, and Close the gables was refused (`CutThroughOpening`), an imported
gambrel keeping LH3D's faces. The wall is left whole there, bound to the roof (11b), its solid following the underside
all the same; its stored top, which holds where the roof does not reach, runs through the highest turn.

<a id="r-new-templates"></a>
### R-new-templates — 2026-12-18

Lot 11h: the Roof tool's shapes become templates, each a rule giving a side's segments from its edge: flat, shed,
gable and hip as before; a gambrel (a gable roof's slopes each a steep band, halfway from the pitch to vertical, a
metre high, then the pitch), a mansard (a hip roof's alike), a jerkinhead (a gable roof's gables each a gable two
thirds up to the ridge over a rectangle, then a slope at the pitch), a Dutch gable (a hip roof whose ends slope at the
pitch half way up, then stand upright, the roof's own) and a saltbox (a gable roof whose slope opposite the longest
edge's is steeper, halfway to vertical: its ridge off centre). A steeper pitch stops at the generator's steepest, 75°;
a template at a pitch of 0 is the flat roof. Over an outline whose wings differ in width (an L, a T), their ridges
stand at one height unless the user unchecks **Ridges at one height** (the user's check of 11h, on an L whose narrow
wing's ridge ran into the wide one's slope): two sides face across a wing when each is the other's nearest running
back along it, their distance at the middle of what they share the wing's width, the wing no shorter than it is wide
(a bay is none); the highest ridge at the pitch, as the template shapes it (the widest wing's, or a saltbox's with its
steeper back), gives the height, and each other wing's pitch, one for its two sides, is raised until its ridge
reaches it, never past 75°; a side of no wing takes the pitch of the wing it faces (a jog), else its neighbours' (a
hip's end). Where the generator does not close the roof so (a cross of arms of different widths, whose ridges would
meet at one point), the roof is made at the pitch and that is said. Chosen in a list, they make the roofs the tool makes;
**Apply to the roof** puts the roof selected, of any level, again with its outline, base and each side's overhang,
thickness and materials, its sides' kinds and segments the template's at the tool's pitch, its ridge's way kept (of a
template's two ways over a convex outline, the one sloping more of the sides the roof slopes), as LH3D's Change Roof
Type does but keeping what can be kept: the windows of a side that still slopes where the generator still builds them,
its panels, those removed and their number said. Turn the ridge becomes **Turn a quarter** (`Edit::TurnQuarter`,
`roofing::quarter_turned`), on any roof of four sides: each side takes all the side before it held, segments included,
a window keeping its shares along its edge and up its slope where its slope and the opposite one are simple (no
segments over them), its place otherwise; greyed where the roof would turn into itself. A
gallery of pictures is left for later: the list's names are the glossary's.

