# The UI as built

How the app behaves for the user, area by area: the gestures, what each tool of the edit mode does, the fields of the
side panel, what snapping takes and how it shows it, and what the status bar says where it matters. The decisions
behind it are in the journal, cited where a behaviour follows one: the layout of the menus, panels and windows in
D-010, editing in D-009, layers in D-013, the plan's drawing in D-007, the 3D view in D-008, the asset library in
D-011. The UI tests (`crates/h3d-app/tests/app/`) and the progress files (`docs/plan/avancement/`) hold the finer
cases. One file for the whole UI, to be split by area when it grows.

Lengths are typed in metres and angles in degrees, converted once at the border (D-005). The terms are those of
`docs/GLOSSARY.md`.

## Language

The app speaks the language set in File > Settings… (D-017): **Automatic**, the default, follows
the browser's preferred languages (the system's natively) among the packs, and names the one it resolves to; or a
language chosen, each listed by its own name (English, Français). A change applies at once, without a restart, and is
kept with the other settings. A language that has no pack reads in English, as does any message a pack lacks.
Numbers are written with the language's decimal separator (« 3,50 m » in French), in the fields, the messages, the
plan and the drawings; a number is typed with a point or a comma, whatever the language (the colour picker's own
fields apart, egui's, which take a point). A storey without a name is
called by its rank from the ground storey (R+0, R+1, R-1; L+1 in English), as is a new storey. The
parts of the app not yet translated read in English (step 12's plan says which).

## Views and gestures

* **A project opens on its site** (a file, the sample, the roof demo, a project kept in the browser), the 3D view showing every level
  from it, the plan fitted to its lowest storey that draws something when the site draws nothing; a new project
  (File > New) opens on its storey, where its walls go.
* **Outside the edit mode**, in the plan, one finger (or the mouse) pans and a tap selects; two fingers pan and zoom
  everywhere. The 3D view's gestures look and select only (D-008), but for a tap with the Object tool or the Window
  tool (below).
* **The edit mode** is a panel floating over the plan (D-010), its header turning it on and off. In it, one finger
  does what the tool chosen does. While a tool is drawing something (a chain of walls, a room's corners, a
  measurement), a one-finger drag aims the next point, a finger having no hover; otherwise a drag on nothing pans
  (D-009, R4). Two fingers pan and zoom in every tool.
* **A drag is one edit** (D-009): the plan follows it each frame, the 3D view when it ends. A step that would be
  refused leaves the last state that held shown; a drag whose every step was refused records nothing. Escape, or a
  second finger landing, cancels it and puts the state before it back. An undo during a drag records it first, then
  takes it back. An edit of another element ends the drag under way.
* **Keys**: Delete or Backspace removes the selection; ⌘D (Ctrl+D) duplicates it; Escape ends what is under way (a
  chain, a cut, an outline, a measurement, a stair's start, a placing); shift held squares a wall being drawn; a
  shift or command tap adds to the selection or takes out of it; the usual shortcuts undo and redo, which are also
  buttons on the menu bar (D-010). While a menu or the settings window is open, the keys are theirs (D-010).
* **Values typed** in the side panel apply once, on Enter or when the field is left, never at each key; a drag on a
  value's field is one edit; the field never edits the value it shows, so that nothing is clamped unasked (D-009,
  R2). A refused value is said in the status bar. On the iPad, a field's first tap brings up the keyboard
  (`app/typing.rs`).
* **The roof plan** (View > Roof plan, D-014): the plan's pane shows the tops of every level's roofs from above instead
  of the level's plan, titled so: each roof's eaves, gables, ridges, hips and the holes of its windows, the valleys
  where two roofs meet, in full lines; what one roof hides of another dashed (the part another took, or a roof under
  another's eaves). It is for reading: the edit mode closes and the selection is forgotten as it shows, the edit mode's
  panel is not drawn, a tap selects nothing, a drag pans; the 3D view still selects, and the side panel edits what it
  selects. The plan is fitted to it, kept as the level shown changes, and fitted to the level's plan again when it is
  unticked, or when an underlay's placing begins (Scale, Match), which needs the level's plan. It follows every edit;
  the roofs their level hides are left out.
* **The reach** of a tap, and of snapping, is 8 points with a mouse and 12 under a finger, converted to metres by the
  plan's scale.

## The selection

The selection is the app's, never saved nor undone, and a set (D-009, R18): its elements in the order they were
added, the last the one whose fields, handles and tools show.

* A tap selects one element alone; a tap on nothing clears the selection. A shift or command tap, in the plan, in 3D
  or in the Elements window, adds an element or takes it out. In the plan, a roof is taken by its dashed outline, or
  inside it where nothing else is (a room there keeps the tap; Select narrowed to roofs takes it anywhere inside, lot
  11e).
* **Select several** (D-009, R19): in the edit mode, Select tapped again once chosen is named Select several and does
  what shift does, for a finger: taps add or take out, in the plan, in 3D and in the Elements window. Tapped again, or
  another tool chosen, it is back to one. While it is on, one finger draws a selection rectangle wherever it starts,
  two fingers pan, and the selection shows no handles. It goes back to one when the edit mode is left or the
  selection deleted.
* **The selection rectangle**, drawn with Select several or with shift, adds what it holds whole (`Drawing::held`:
  every item of the element, of a family shown, inside it), as a tap would take it: the level shown's elements and
  the site's objects drawn under a storey, never underlays.
* **Select narrowed to a kind** (D-009, R35): with Select chosen, a kind tapped in the edit mode's row of kinds narrows
  what a tap or a rectangle takes, in the plan and in 3D, to that kind (Door: openings with a door; Window: windows,
  those on a roof's slope too; Slab: the storey's floor slab; Roof: roofs and their windows; Measure: measurements),
  what lies over them passed by. Tapped again, or the edit mode left, Select takes every kind again. The kind stays
  as Add and Select take turns: Select chosen after a kind's tool narrows to that kind, and Add chosen with Select
  narrowed is that kind's tool.
* **What a tap takes in the plan**: an opening anywhere in its gap (between its sides, across its wall's thickness)
  before whatever the plan draws there (a slab opening over it, say), and within the tap's reach of its gap after it;
  an object against the wall under a window stays the object's (D-009, R26). A storey's plan draws the site under it:
  the site's objects drawn there (trees, a car, the garden's structures) are tapped, dragged, turned and deleted as the
  storey's own, after them (D-009, R14); the selection goes when the site is no longer drawn under the storey. No tap
  selects an underlay in the plan: it is selected in the Elements window, by its name in the Storeys window, or when
  imported.
* **In 3D** a tap selects the element the ray meets, and names the surface met (D-008), which the Materials window
  reads. What was tapped in 3D stays selected when a family hidden in the plan hides it there.
* **A storey's floor slab** is selected by its storey's identifier (D-009, R27): from the Elements window, where it
  comes first, by a tap in 3D, or with Select narrowed to Slab. The side panel describes it (its thickness, its area),
  Hide greyed.
* **With several selected**, the side panel shows their count and kinds and Delete, Copy id and Hide greyed; there
  are no handles; Split and Merge with… are greyed; Duplicate is one element's; a drag moves what it starts on, alone,
  selecting it.
* **Deleting**: Delete, Backspace, the side panel's Delete, or the bin of a row selected with others removes them all
  as one edit, undone at once. A wall's openings and a roof's windows go with them; a roof window among them without
  its roof stays, the edit's name saying so, and alone is refused while its roof keeps LH3D's faces. An edit or an undo
  that removes selected elements takes them out of the selection; an undo gives back the elements, not the selection.

### The Elements window

The level's elements as a tree (D-010). By category, each kind has a heading with its count and a bin, doors, windows
and openings apart from their walls: the bin, asking first as a row's does, deletes the elements of that kind the
search finds, as one edit ("Delete the 1 door"). Ordered by storey, every level is listed from the top; a level's or
a category's eye hides or shows what it lists at once, one edit (`Edit::SetHiddenSeveral`, D-009, R35); a row of
another level tapped shows that level and selects the element. The hidden-first order keeps the tree and has no
headings; the floor slab has no heading, one per storey.

## Snapping

What a point snaps to is the core's (`h3d_core::snap`, D-009); the app gives the reach and shows the result.

* **Order**: points first (walls' ends and footprint corners; rooms', slab openings' and floor slabs' corners), the
  nearest within reach; else lines (walls' axes and faces), the nearest; else, or along a line found, steps from the
  point drawn or dragged from (the wall's other end for a dragged end, the last point of a chain): a direction by 15°
  from the plan's `x` axis, a length by the centimetre.
* **The storey below** (D-009, R13): on a storey with one below, the storey below's walls are drawn faintly under the
  level's own while its eye in plan is open (the Storeys window, D-010; open by default), and are targets in the edit
  mode while drawn: their ends and corners after the level's own points, their axes and faces after its own lines.
  Its hidden elements are greyed, or gone and no targets, as the level's own are.
* **A direction forced** (D-009, R16), by shift or Right angle in the Wall tool: the point goes on the nearer of the
  lines square to the wall before (the first point: to the plan's axes) through the point drawn from; along that line
  and within reach of where it lands, the level's own targets (the foot of a point, else where it crosses a line),
  then the storey below's; else to the centimetre. It never leaves that line.
* **Left out**: the element dragged and the walls it carries are no targets, their old places no longer theirs.
* **Shown**: where the next point would land is marked in the plan before every tap, the first too: the point's own
  place, its kind named (a wall's end, a corner, an axis, a face; "below" for the storey below's), and said in the
  status bar with its coordinates.
* **Openings** snap along their wall to the ends of its free stretches and to their neighbours' sides; an object's
  box to walls' faces (below).

## The edit mode's tools

The panel's two rows (D-010): Add and Select, then Split, Merge with… and, with a wall selected on a storey with one
below, Align with below; under them the kinds, Wall, Door, Window, Opening, Room, Slab opening, Slab, Object, Stair,
Roof, Measure, Text. After Add, a kind tapped is the tool that adds it; after Select, it narrows Select (above); the
kind chosen stays from one to the other. Each tool's rows in the side panel stay the same while it is chosen, within
its field column (D-010). Any edit not the tool's own, another level, tool or project ends what the tool has under
way.

### Select

A tap selects (above). A drag moves what it starts on:

* a handle of the selection: a wall's end (carrying what is joined to it, D-009), a polygon's corner, an object's
  turning handle, a measurement's end; a roof's corner, snapped as the Wall tool's points, or a side's middle (a round
  handle), which adds a corner there and drags it, both halves keeping the side's settings (lot 11d, D-009,
  R-new-outline): the windows on a slope keep their share of its edge; an outline the generator refuses is not shown,
  the roof staying as last built, said when the drag ends. The corner dragged, or tapped, is the one chosen;
* else a wall (moved whole), an opening, an object, a free text or a stair under the finger, which it selects; a
  stair's start snaps as the Stair tool's first tap (D-009, R32);
* a window on a roof's slope (a generated roof's, or one of ours on a roof keeping LH3D's faces) moves along its slope
  by as much as the pointer, a drag starting within it taking it over what would only pan (a room's inside, a slab,
  its roof), never over an object, a wall or a stair; refused off its slope (D-009, R34);
* a measurement's dimension line (not an extension line, which runs over what it measures, where a drag pans) moves
  by as much as the pointer moves across it, its ends staying; an end of the measurement selected moves snapped as a
  wall's end is (by steps from the other), freed of what it was bound to (D-009, R30, R32);
* a room's, a slab opening's or the floor slab's inside is no handle: a drag there pans, rooms filling the house.

**An opening dragged** slides along its wall, snapped to its free stretches' ends and its neighbours' sides, kept
within them. Dragged over another wall, once the pointer has been over its own wall or the drag started in its gap (a
door's leaf at a corner lies over the wall beside it), it is put on that wall, its middle under the pointer, in the
free stretch that holds it or the nearest wide enough, never narrowed, then snapped there, its head brought down to
that wall's top as the tools do, which the status bar says when the drag ends. Over its own wall or none, it slides
along its own. One drag is one edit, named a move (D-009, R26).

**An object dragged** moves in plan, its height kept. A side of its box within the tap's reach of a wall's face,
parallel within a degree and facing it, stands on that face (`snap::against_walls`): along each of the box's axes, on
each side, the face it would meet first, then the nearer side; into a corner, on both; outside a wall too. Its
turning handle stands 0.4 m past its front along its own `y`; a drag of it turns the object about its middle by 15°
steps, its angle from -180° to 180°, one edit. A drag on the object itself always moves it, however far out the plan
is zoomed (D-009, R11). An object laid on a slope (a solar panel) is laid again on the slope it is dragged over, its
drag then no wall's to stand against (D-009, R33); off any slope it moves as any object.

### Wall

Walls drawn tap by tap in a chain (D-009, R4, R24; `app/editing/wall.rs`):

* a tap starts a chain; each next tap ends a wall and starts the next; a tap on the last point ends the chain, one on
  the first closes it, from two walls on;
* **Alignment: Left, Axis, Right**: the points give the walls' left face, their axis or their right face; greyed
  while a chain goes on. Each wall's axis lies half its own thickness beside its points' line and ends where it meets
  the next one's; the wall before is put again in the same edit (`Edit::PutSeveral`), the first too when the chain
  closes. A corner past a wall's other end, farther from its point than D-007's mitre limit (`MITRE_LIMIT` times the
  thicker wall), or turning straight back, is refused, saying why. Corners are met within the chain only: a chain
  drawn by a face that starts or ends on an existing wall's end does not join it there;
* a wall that would run inside another along it (nearly parallel, their bodies overlapping across and along by more
  than a centimetre) is refused, saying so;
* **Right angle**, or shift, squares each point to the wall before, the first to the plan's axes (above); shift is
  said in the status bar before the first tap;
* **Next length (m)** and **Next angle (°)**, greyed until a chain starts, draw the next wall; a length typed on the
  keyboard with the pointer over the plan draws it along the aim. The **`x` and `y`** fields show where the next point
  would land and take a point typed. A length or a field's text that draws nothing says why: no chain under way, not
  a number; digits typed before a chain starts are dropped when it starts;
* the rows: thickness, height, Alignment, Right angle, Next length, Next angle, `x`, `y`;
* any other edit, another level, tool or project, a redo or Escape ends the chain; an undo of the chain's last wall
  takes it back, the chain going on from that wall's start; an undo of anything else ends it.

### Door, Window, Opening

* A tap on a wall shown places one at the tool's size (D-009, R5, R26): its rows in the side panel (width, height,
  sill, named for the kind: Door width…), at first the size such an opening usually has. Its middle is where tapped,
  fitted to the wall's stretch free of walls and openings (`snap::fitted_to_free_span`): shrunk to it where narrower,
  moved to the nearest stretch at least 40 cm wide when the one tapped is narrower; its head no higher than the wall's
  top over it, a window's sill lowered only so far as to keep half its height. The status bar says when it was
  narrowed, moved beside what stood where tapped, or lowered. Free stretches ignore sills and heads: a window tapped
  over a door goes beside it.
* Doors and windows are built from our kits (D-011), selected once placed; with these tools, nothing being drawn, a
  drag pans.
* **Roof windows** (D-009, R34): off any wall, the Window tool places a window on the slope of a generated roof under
  the tap, of the storey shown or one above, the highest there, centred where tapped, on the side whose face the roof
  shows there (`solid::roof_side_at`), at the tool's roof window size (two rows, greyed for the Door and Opening tools;
  the kit's 0.78 by 1.18 m by default), put with its roof on the roof's level and selected. On a roof keeping LH3D's
  faces, it goes in space in the face's plane, as LH3D's own (D-005). In the 3D view, the Window tool places on the
  roof the tap met (within 0.5 m of its top), else in the wall there.

### Room, Slab opening, Slab

The region tools (D-009, R6, R15, R21; `app/regions.rs`), each with its choice in the side panel, **Fill from the
walls** or **Draw corners**; the Slab opening tool always draws corners.

* **Fill from the walls**, Room: a tap inside walls makes a room of the region their joined footprints enclose,
  openings not counting as gaps, the innermost of nested regions, a pillar standing inside not taken out. The room
  overlapping the region most (by at least half the smaller) is made again, keeping its identifier, its name and its
  floor's material.
* **Fill from the walls**, Slab: the storey's floor slab along the outer faces of its walls and of those of the storey
  below, on which it rests, keeping its thickness and materials. Its panel is headed Floor slab tool; a row under its
  choice says "Rests on the walls below too" (on the lowest storey, "Rests on these walls"), and its hint in the status
  bar names the storey below and says that a room gives the floor seen. A fill that sets the slab says so; one that
  finds the slab there already (the same corners within a centimetre) makes no edit and says so in colour, as a
  refusal is, naming the Room tool. **Remove the slab**, greyed with no slab or on the site, removes it, one edit. The
  site has no floor slab.
* **Where a fill leaks** (D-009, R21): a tap in a region not closed, or in a wall, makes nothing and says so. The plan
  marks the gaps the core names (`regions::gaps`: crossings that would close the region, none needless, narrow ones
  first, none wider than a metre), each a red bar between the walls' faces, ringed so that a slit shows at any scale,
  its width beside it; the status bar gives each one's width and middle. The Slab tool marks the storey shown's own
  gaps first, closing which alone makes the fill succeed, else those of both levels' walls together
  (`regions::gaps_around`), saying which lie on the storey below's walls and naming Draw corners as the way out. The
  marks and their news go at the next fill, another tool, level or project, leaving the edit mode, hiding the plan,
  an undo or a redo, an edit or a drag's step, or the tool's choice changed.
* **Draw corners**: each tap a corner, snapped as a wall's end is; a tap on the first corner closes the outline from
  three corners on, one on the last ends it, as Escape does; Backspace takes back a corner; an outline whose sides
  cross is refused and kept, to be corrected.
* With the Slab tool, a drag moves the floor slab's corners.

### Object

The Object tool opens the catalogue's window (D-011, `app/catalogue.rs`): a Search field, our assets by category, each
with its picture and label. An asset chosen, a tap in the plan places it as its metadata says, one edit, then
selected:

* on the floor at the tap; on the site's level whatever the storey shown (trees, a car, the garden's structures);
  under the ceiling (its storey's height less its box's; refused on the site); or on the face of the wall tapped, at
  its height, its back against the face;
* placed `slope` (a solar panel, D-009, R33), laid on a roof's top under the tap (a generated roof's, or LH3D's faces,
  the roofs the user hid left out): the highest of the roofs of the level shown and of the levels above. It belongs to
  the level whose roof it lies on, which draws and hides it with its roof, the status bar saying so when that is not
  the level shown. On a flat roof its angle and tilt stay as set; on a split level the raise of the floor under it is
  taken off its height, which its level adds back (D-005);
* a tap in the 3D view places where the ray meets the model, as a tap in the plan does there; a solar panel on the
  roof the tap met.

An asset not embedded is copied into the bundle when placed, outside the edit. Replace with…, in an object's panel,
opens the catalogue for it: the asset chosen takes its place and turn, upright unless placed `slope`, which lays it.

### Stair

`app/stairs.rs`: a tap where the stair starts, a second the way it climbs, both snapped, the second by steps; the
outline of the stair to be is painted as the pointer aims; one edit, then selected, a refusal said in the status bar.
Its rows, always shown while the tool is chosen, greyed where they do not apply: Straight, L or U; Turns Left or
Right; Risers (by default as many as keep each at most 18 cm, a count typed kept for the level it was typed on); its
width, going and a U's well; each riser's height on the level shown. On a level with no floor above to climb to, the
tool says so and places nothing. Escape drops a stair's start, the tool staying chosen (D-009, R32).

### Roof

**File > Demos > Roofs** opens (Demos holding the sample house too) a house of our own (`h3d_core::demo`) showing what a roof does: a cross of two
storeys, the ground floor's arms longer; the first floor's roof a gambrel on every arm's sides, its ends a gable and a
jerkinhead closed by walls, a Dutch gable with a window on its hip, a bellcast eaves; each ground-floor arm past the
first floor roofed against its wall, that side open: a gambrel ending in a gable, a lean-to, a mansard, a hip with
bellcast sides and a window on its front (lot 11g).

The Roof tool (D-009, R29; `app/roofs.rs`) has five choices in the side panel, on the storey shown, never the site:

* **Over the walls**: a tap; a roof along the outer faces of the walls around it (the largest outline of the storey's
  walls holding it, as the Slab tool's), provided they close round something: walls that leak are not roofed, the
  narrowest gap named. On a storey without walls, the storey below's walls, the roof on the storey's floor (lot 10a);
* **Over a room**: a tap; along the outline of the smallest room holding it, standing as a roof drawn does (below);
* **Over regions** (lot 10e): taps choosing the regions the walls enclose (a tap on one chosen lets it go), shown
  outlined, then **Done** (Backspace lets the last go, Escape drops them; a drag pans meanwhile): one roof over them
  together (`plan::regions::over_regions`), each side kept straight: at the face of the wall along it where a region
  left out lies beyond any stretch of it (a garage's roof at the house's wall), else out to the outer face of the
  thickest wall along it (the walls between them taken in), so that a convex region stays convex (a garage's roof at the
  house's wall); on a storey without walls, the storey below's regions, the roof on its floor;
* **A rectangle** (lot 10a): two taps, opposite corners, the rectangle along the plan's axes; the first snapped as the
  Wall tool's points, the second on what is there only (not by steps from the first, which would turn the diagonal);
* **By its corners** (lot 10a): a tap per corner, snapped as the Wall tool's points; a tap on the first corner, or
  **Done** (greyed but from three corners on, or a region chosen, in its place whatever the choice, D-010), closes it,
  one on the last ends it keeping nothing; Backspace takes back a corner, Escape drops it; an outline crossing itself is
  refused, kept to be corrected. While it is drawn, a drag aims the next corner.

Its rows set the roof to make: a **Template**, from a list (lot 11h, D-009, R-new-templates; gable: over a convex
outline the sides along its longest edge slope, the others are gables, the ridge turned afterwards on the roof
selected; over another outline the wings' ends are gables; hip: all slope; shed: the longest edge's side alone; flat:
all at 0°; gambrel: a gable roof's slopes each a steep band, halfway from the pitch to vertical, a metre high, then the
pitch; mansard: a hip roof's alike; jerkinhead: a gable roof's gables two thirds up to the ridge over a rectangle,
then a small hip at the pitch; Dutch gable: a hip roof whose ends slope half way up, then stand upright; saltbox: a
gable roof whose back slope is steeper, its ridge off centre; a steeper pitch stops at 75°, and any template at 0° is
the flat roof), then **Ridges at one height** (checked: over an L or a T whose wings differ in width, a narrower
wing's slopes are made steeper until its ridge meets the highest at the pitch, the widest wing's, which keeps it, never
past 75°, a hip's end at its wing's pitch, a bay shorter than it is wide left at the pitch; where the roof would not
close so, a cross of arms of different widths, it is made at the pitch, said; unchecked, every wing at the pitch, a
narrower one's ridge lower, running into the wider one's slope), with **Apply to the roof** under it (greyed without one roof selected, of any level): the roof selected
made again from the template at the pitch below, one edit, its outline, base, ridge's way and each side's overhang,
thickness and materials kept, its windows where its side still slopes and the roof still builds with them, its panels
where its side still slopes, those removed said with the openings its gables' walls gave back; a pitch from 0.5° up to the generator's 75° (under 0.5°
but not 0, or a side at 0° beside a pitched one, is refused, said), an overhang and a thickness. The roof stands on its storey's top (D-005), but on its floor where none of the storey's walls stands under
it (an end, the middle or the axis of one within or across the outline; D-005, R23). Any simple outline is roofed as
drawn (D-008), walls a hair off square or straight included; two sides in line of different pitches, or a gable within about 6°
of in line with a slope, are refused, said (make them one pitch, the gable a slope, or two roofs). What the generator refuses, or a tap off the walls or a
room, is said in the status bar.

### Measure and Text

* **Measure** (D-009, R30): the first tap gives a free measurement's start, the second its end, each snapped as a
  wall's end is (the second by steps from the first), the third the point its dimension line goes through, which puts
  it, bound to nothing; its offset may be typed in the side panel instead of the third tap. Another edit, level, tool
  or project, a tap on the start again or Escape drops it. A measurement whose ends meet is refused.
* **Text**: a tap places a free text centred there, not snapped, saying "Text" at the tool's letter size, selected for
  the side panel to change it.

### Split and Merge with…

Both act on the selection (D-009, R8, R9, R10, R12; `app/splits.rs`), greyed until it is a wall or a room of the level
shown, not hidden. Either goes back to Select once it has cut or merged, when the selection no longer fits it, or on
Escape (a cut under way ended first); a refused tap keeps it, saying why.

* **Split a wall**: a tap on it (within the tap's reach of its faces) cuts it there, to the centimetre, away from its
  ends: the wall keeps its identifier from its start to the cut, a new wall runs on to its end, each with the openings
  it holds, a dimension's end bound to it with the part it lies on, its hidden mark and layer on both. A cut through an
  opening is refused.
* **Split a room**: a tap on its edge begins a cut, taps inside add its points, a tap on its edge again ends it: the
  larger part keeps its identifier and name, the other is a new room with the same floor and hidden mark. A cut closing
  on its start cuts nothing. Backspace takes back a point.
* **Merge rooms**: a tap on another room shown merges it into the selected one: one outline over both, the first's
  identifier, name and floor kept. The rooms share an edge or face each other across at most the level's thickest wall
  and 2 cm, edges parallel within a degree and facing along that much at least: the strip between them joins them, a
  hole no wider than that is filled, and the floor runs under the wall, which stays. A wider hole is refused; so are
  two rooms whose floors lie at different heights (D-009, R28).
* **Merge walls**: a tap on another wall shown merges it in when in line within a degree and a centimetre, end to end
  within a centimetre, of one thickness within a millimetre, their tops meeting within a centimetre: one wall from
  the outer end of one to the other's, the first's identifier, thickness and materials kept, running the first's way
  unless only the other holds doors or windows drawn by meshes (both holding some, running opposite ways, is
  refused); the openings of both where they are in plan. Walls out of line, apart, unlike or stepped are merged only
  once confirmed: the status bar says why, the wall tapped is outlined, and Merge with… becomes **Force merge**, offered
  only if forcing would merge them: straight from the far end of one to the far end of the other, refused beyond 1 m
  between their nearest ends, when the second turns more than 45° from the first's way, or when another wall stands at
  their joint. A tap elsewhere, another tool, Escape or another selection forgets it.

### Align with below

Shown after Merge with… only with a wall selected on a storey with one below (D-010): lines that wall up on the wall
of the storey below under it, within 30 cm, with the walls in line with it at a joint over the same wall below
(`Edit::AlignWallWithBelow`, D-009, R13). Refused, saying why, when no wall below lies within reach, or when the wall
would leave a joint open or overlap another wall. It never squares.

### Placing an underlay

Scale by two points and Place on two points, among a selected underlay's fields, need its level shown; each turns the
edit mode on with a tool of its own, the status bar saying each step (D-009, R23; `app/underlays.rs`). The Select
tool's button, or Escape, stops it.

* A point of the picture must lie on it; a point of the plan snaps as a wall's end does (the level's points and
  lines, the storey below's walls), else is taken where tapped (a point of the storey below's underlay).
* **Scale by two points**: two points of the picture (a further tap moving the second, said so), then the distance
  between them typed (Enter, or Apply the distance): the first point stays, the proportions and the turn kept.
* **Place on two points**: a point of the picture, where it goes, a second point of the picture, where it goes: the
  one similarity taking each onto its point of the plan.
* A point within a tap's reach of the one before it of its kind is refused and asked again; Backspace, or Take back a
  point, takes back the last. The last step places the underlay, one edit, and Select comes back with it selected.
  The points are drawn as tapped: the picture's numbered, the plan's crossed, each joined to its picture's point.
* While placing, the storey below's underlays are drawn under the storey shown, beside its walls, at 0.7 of their own
  opacity, unless the storey below's eye in plan is shut or View > Plan content leaves out the underlays; on the lowest
  storey, the site's underlays stand for them.

## The side panel's fields

The selection panel edits whatever is selected, in the plan or in 3D, in the edit mode or not (D-010 for its layout:
kind and identifier, Delete, Copy id, Hide or Show, Layer, then the fields). By kind:

* **Wall**: thickness, heights, length (moves its end, as a drag does; D-009, R1); a gable's wall its apex's height
  last (D-005, R24); **Up to the roof** (lot 11b, D-009, R-new-bind): ticked, its top is the underside of the roof
  over it (of its level, or of the level above), following it, its heights holding where the roof does not reach;
  greyed where no generated roof lies over its whole axis. A door or a window is fitted under that top.
* **Door, window, opening**: width (keeping its middle), height (keeping its sill), sill (keeping its height), its
  mesh following; a door's or window's leaves (Flip hinges, Flip side; Leaves: 1, 2, 3 on one row, a window's 0 before
  them, fixed glazing, its flips and Sliding greyed; Sliding, and a door's Sectional); Duplicate places a copy beside it
  where there is room, keeping its mesh and leaves.
* **Window on a slope**: its width and its length up the slope, put again at its middle in its face's plane; refused,
  said, where it would leave its slope (D-009, R34).
* **Room**: its name; **Floor offset (m)**, a split level's raise or lowering, a drag one edit, within its storey's
  height (D-009, R28).
* **Floor slab**: its thickness, its top staying at the storey's floor (D-009, R32); Remove the slab is the Slab
  tool's.
* **Roof** (D-009, R29): its **Elevation (m)**, its base above its level's floor (lot 10a); the corner chosen (Corner
  2 of 5, filled in the plan) and **Remove the corner**, greyed with none chosen or three left, joining the two sides
  meeting there, the first's settings kept, its windows where they were (lot 11d); **Pitch of every slope** (°), the
  first sloped side's shown, one typed given to every sloped side, greyed without one (lot 11e); one side at a time
  (its first sloped side when selected in the plan; in the 3D view, the side tapped; lot 11e), chosen by a tap near its
  edge in the plan, which takes it before a wall along the edge unless Select is narrowed to another kind, or on its
  face in the 3D view (a generated roof's: one keeping LH3D's faces has no side there), the roof staying selected, or by
  Previous
  side and Next side (the side drawn along its edge in the plan from its first point; another roof selected shows its
  first); its segments, from the eaves up (lot 11g): **Lower segment** and **Higher segment**, greyed at either end,
  and which is shown (Segment 1 of 2, from the eaves), the first when another side is shown, the one added at once,
  in the 3D view the one tapped (a vertical one by its face; a side in line with the one whose face is tapped, its
  own; the one shown kept for a tap on an edge); the segment shown drawn in yellow over the roof's selection in both
  views, while the edit mode is on: in 3D its top (a vertical one's face out), in the plan its top filled, a vertical
  one along its line; a flat roof's one face for any side; nothing on a roof keeping LH3D's faces, nor for a gable or
  an open side, which have no top (asked by the user after 11g's demo); the segment's kind:
  Sloped side, Gable side (a side's first segment only: a gable stands on the floor, closed by walls), Vertical side (a
  side of the roof's own, a slope at 90°, over another segment only) or Open side (left open, no wall closing it; LH3D's hole), an imported
  segment of another kind shown as none of them; **Add a segment above** and **Add a segment below** (sloped at the
  tool's pitch, a metre high; above the top one, that one a metre high and the new one the top), **Remove the
  segment**, greyed for a side's only one; the segment's pitch, the side's overhang, the segment's thickness and its
  height (greyed for the top one, which rises as far as the roof does), a drag one edit. Same for every side copies
  the first segment's pitch, the overhang and the thickness to the others. A side made a gable or a slope, or a
  gable's edge moved by the outline's handles, on a roof whose gables walls close, takes the closing again in the same
  edit: the walls along a gable no longer there given back (the doors and windows in the walls the closing put going
  with them, said), the new gable closed; the walls of a gable whose edge stays are left where they stand, their doors
  kept, their top following the roof (lot 11e, D-009, R-new-outline); so is a wall of the storey the closing raised
  that still stands under the roof by a gable: a gable pulled out past it keeps it rising to the roof, nothing put
  past the floor slab (the user's check of 11e); one left outside the roof, or by a gable made a slope, is given back. Once no gable is left closed, the roof is no
  longer closed: a side made a gable afterwards waits for Close the gables. The first such edit of an imported roof
  drops LH3D's faces, its sides of another kind made gables, said so. **Turn a quarter** (greyed but on a roof built
  here of four sides that would not turn into itself, lot 10d's Turn the ridge, any template's since 11h; an imported
  roof's windows staying in space
  once edited): each side takes what the one before it held (its kind, pitch, segments, overhang, thickness, materials
  and windows), as if the roof turned a quarter on its outline, a window keeping its place on its slope as a share of
  the edge's length and of the slope's reach up to the ridge there where its slope and the opposite one are simple
  slopes (no segments over them), else its place, said if it no longer fits; the walls closing its gables follow in the same edit
  (those Close the gables raised come back down, those it put go, the new gables are closed), said. Deleted, a roof
  gives back the walls closing its gables as they were. **Close the gables with walls** (greyed but on a generated roof
  with a gable, D-010; lot 10b, D-009, R39): along each gable, the walls there rise to the roof's underside,
  never lowered, others are put where none stands (the side's thickness, from the floor, stopping a centimetre above it
  near the eaves), on a storey above the ground only over its floor slab when it has one: a gable past it stays open
  there, as an overhang, said, and on gables all past it the closing is refused, said (the walls of the ground storey
  and of those under it stand on the ground); a wall's top turning at an apex under the
  ridge; they take doors and windows as any wall. Each rises
  to the roof since (lot 11b, D-009, R-new-bind): its top the roof's underside, following a pitch, an overhang, a
  thickness or a base changed, up or down. Said in the status bar; on gables closed already, said so.
* **Object**: Angle (°), Tilt (°, short of 90° either way, D-009, R33), height above the floor (m); Duplicate puts its
  copy beside it along its width, 10 cm apart, with its mesh, size, angle, tilt and height; Replace with….
* **Stair** (D-009, R32): its shape and turn, its risers (shared between its flights as the Stair tool shares them),
  Way up (°), width, going and a U's well, while the Stair tool is not chosen; with it chosen, its shape and sizes
  said.
* **Measurement**: its offset (D-009, R30); its ends are handles.
* **Free text**: its content (trimmed), Text size (m) and Angle (°).
* **Underlay** (D-009, R23, R36): Angle, opacity and width (its height following); its level, chosen in a list, which
  takes it there as it lies in plan, its hidden mark with it, one edit over both levels, the plan then showing that
  level with the underlay still selected; Scale by two points and Place on two points (above); **Replace picture…**
  (greyed while it is placed), a new picture taken as at import put in the old one's place, its middle, width, turn and
  opacity kept, its height following, one edit.

## The Edit menu's commands

The Edit menu (D-010) also holds commands that act on the project or the level shown, each one edit:

* **Clean up walls** (D-009, R3): every level's imported walls put right (`h3d_core::cleanup`), its report in the
  status bar.
* **Align with the storey below** (D-009, R13, R17): the storey shown's walls lined up on those below within 5 cm and
  2°, the outer face else the axis, and those that line up on none squared to the storey's frame
  (`h3d_core::align`); greyed on the site and the lowest storey. The status bar gives the count of walls moved, and
  says so when the storey was only lined up, or left as it was, its squaring not settling.
* **Copy to the storey above**, **Copy to the storey below**, **Copy to the level** (a list): the selection's
  elements on the level shown copied there, at the same place in plan and height above the floor (D-009, R31).
  **Copy the walls of the storey below**: its outer walls, without their doors and windows, those drawn here already
  passed over, the status bar saying how many. The level copied into is then shown, its copies selected.
* **Materials…** (D-009, R25, R32): a window listing the selection's surfaces (a generated roof's those its sides
  draw: a gable its edge alone, a side whose slope lies in an earlier side's plane its edge alone, said so) and the
  floor slab's of the storey the selection stands on, or of the storey shown, then the project's materials, a tap on
  one setting it on the surface chosen. The surface chosen is the one tapped last on the selection's last element: in
  3D the part the ray met, in the plan a wall's face on the tap's side of its axis, the roof's side whose generated top
  holds the tap, a room's floor; else the first listed; chosen in the window otherwise. A surface no longer listed is
  dropped. **New from a picture…** imports a picture as a new material (a picture the project holds already gives its
  material again; one longer than 1024 pixels is kept that long); **New from this colour** makes a plain material of
  the colour picked, the surface's own offered first, the table's material of that colour given again. A wall's ends,
  a panel's and an imported roof's faces are not offered.

## Underlays

Level > Import underlay… (D-010) asks the platform's file picker (D-002) for a PNG or a JPEG (D-009, R23). Whatever
file answers is the picker's answer, never a project opened; anything else (a PDF, a HEIC photo) is refused with a
picture's message. The picture is decoded once, turned as its EXIF orientation says, and reduced to 4096 px on its
longest side, said so; one of more than 64 Mpx is refused. It becomes an underlay of the level shown, one edit, its
file stored in the bundle's `images/` outside the history: named after its file, half see-through, unturned, its
longer side across four fifths of the plan view with its middle there, selected, the status bar naming View >
Storeys… and View > Elements as the ways back to it. Outside the placing, each other storey whose eye in plan is open
is drawn faded, its underlays then its walls (D-010).

## Storeys and layers

The Storeys window (D-010) renames the storey shown, types its elevation and height, adds a storey above or under it,
or removes it, each an edit of the storeys (D-009, R22): the storeys above follow its top; the storey below ends at
its floor when the two met or would overlap; the last storey is kept; a floor set at or under the storey below's is
refused. A storey shown that is removed gives way to the one below it. A new storey is named by its rank from the
ground storey, the one nearest elevation 0 (R+1, R-1 in French; L+1 in English), numbered where a level is called so
already (« R+2 (2) »); a storey without a name is called so too (D-017). The project's layers are listed there too
(D-013): one chosen puts what is added next on it, as one edit with the addition (`Edit::OnLayer`, D-009, R37).

## Exporting a drawing

File > Export drawing… (D-014, D-010) opens a window over the views' top left. It makes a sheet of the
project at a scale on a paper, previews it as printed, and writes it where the user chooses (natively) or as a
download (in a browser, into Files on the iPad). Nothing of it is kept in the project.

* **View**: Plan (the level shown); Roof plan (every level's roofs from above, as View > Roof plan shows them; north
  as a plan's); a section line placed this session (Section A, B…); North, South, East or West
  elevation (the façade facing that point by the project's compass, square to the plan's nearest axis, titled by the
  point it truly faces); Elevation square to the wall (the wall selected alone, seen from its right: an outer wall's
  outside).
* **Place a section line**: the next two taps in the plan are its points (Cancel, or closing the window, ends it); it
  looks to the left of the first to the second, the first on the paper's left. It cuts across its whole width. While
  the window is open the plan draws each line in red with its name and arrows to the side it looks at. The lines last
  the session, and are forgotten when another project opens.
* **Scale** 1:20 to 1:200, **paper** A4 to A1, **Landscape** or not; **With the site** for a section or an
  elevation (its fences, trees and cars, which may stand far from the house).
* **Format**: SVG; PDF where the platform writes one (the desktop). In a browser, the SVG prints to a PDF from
  Safari.
* **Export the drawing…** above the preview; a view too large for its paper at its scale says so in place of both.
  The file is named after the project and the sheet's view (`Sample house - Plan Ground floor.svg`). The status bar
  says "Exported" and the file's name; the project's own Save is not affected.
