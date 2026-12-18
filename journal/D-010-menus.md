# D-010 — The app's layout: a menu bar over the views, a side panel for the project's state and the selection, the settings in a window

| | |
|---|---|
| **Identifier** | D-010 |
| **Date** | 2026-12-18 (last revision, [R-new-demos](#r-new-demos)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Changes** | lot 4n; the edit mode's panel and a status bar, at 4r, 4u and 4w ([R1](#r1)); the news in the status bar, at 4s ([R2](#r2)); the views chosen, at 4v ([R3](#r3)); the projects kept managed, outside a step ([R4](#r4)); the storey below, outside a step ([R5](#r5)); the side panel's fields in fixed places, the panel folding, the edit mode's tools past a narrow or short plan, at 9f ([R6](#r6)); what the Slab tool's fill follows said under its choice, at 9r ([R7](#r7)); File > New, the Storeys window, the plan's framing kept per level, at 9i ([R8](#r8)); Import underlay… in the Level menu, an underlay's fields in the side panel, at 9j ([R9](#r9)); the Materials window, at 9k ([R10](#r10)); the element list's window resized, the walls see-through in the edit mode as a setting, at 9u ([R11](#r11)); the Storeys window under View, each level's and layer's eyes, Add and Select on the edit mode's first row, at 9y ([R12](#r12)); each level's underlays in the Storeys window, at 9z ([R13](#r13)); View's Layers named Plan content, at 9za ([R14](#r14)); the project's layers in the Storeys window, an element's layer in the side panel, at 9za ([R15](#r15)); the element list a tree that folds, at the user's check of 9za ([R16](#r16)); File > Export drawing…, at 6f ([R17](#r17)); home3d's name a link to its repository, outside a step ([R18](#r18)); Save as… in a browser, outside a step ([R19](#r19)); the projects of our own in a Demos submenu, at 11g's roof demo ([R-new-demos](#r-new-demos)) |
| **Relations** | D-002 (egui, one crate for native and web, the iPad by touch); D-009 (the edit mode's panel at the plan view's top-left, its tools, their settings in the side panel); `docs/plan/avancement/etape-4.md` (the step) |

## 1. Context

Until lot 4n the side panel held everything: the project's actions (open, the sample, save, export, the projects the
browser keeps, the cleanup), undo and redo, the levels, the import's report, the tool's settings, the selection, the
element list, the plan's families (layers then), the views' controls, the diagnostics and the settings. Each lot added to it. The user found
it held too much, and asked for a menu bar and for the settings, more of them to come, in a window of their own. The
app is used by touch on the iPad as much as with a mouse.

At 4r ([R1](#r1)) the user read the edit mode's toggle as one tool among the others, and asked for a panel that
unfolds, and for a status bar saying what to do with the tool chosen; at 4u, having seen the tools in a column beside
the plan, for a panel floating over the drawing and opening sideways. At 4s ([R2](#r2)) the user asked that the bar
also say what the last action did, the cleanup's report for one. At 4v ([R3](#r3)) the user asked to choose the 3D
view alone, the plan alone, or both with a divider to drag, by three icons on the menu bar.

At 9f ([R6](#r6)) the user found the side panel's fields moving under the finger: its header one
line or three as the project was saved, an opening's lines more or fewer with its count of leaves, so that a value
typed landed in the wrong field; Sliding ran past the panel's edge. The reviews of 4u and 4w had left the edit mode's
tools running past a plan narrower than about 140 points or shorter than about 180, as the iPad's narrowest split
view gives it beside the side panel.

## 2. Options considered

* **Where the actions go**:
  * the side panel, in collapsible sections, as before: everything in one place, but a long scroll that grows;
  * a menu bar over the views, by kind of action (File, Edit, View) and the level shown: two taps where there was
    one, the side panel left to what changes with each tap in the plan;
  * a toolbar of icons: one tap, but icons for every action, and no room for the projects kept or the plan's families.
* **Where the settings go**:
  * a section of the side panel;
  * a window of their own, modal: out of the way, and room for those to come.
* **Undo and redo**:
  * in the Edit menu, as desktop applications have them;
  * buttons on the menu bar: the iPad has no keyboard, and undo is the most frequent action after an edit.
* **The level shown**:
  * a list in the side panel, one tap away, as before;
  * a menu named after it on the bar: two taps, the side panel kept short.
* **The element list, the diagnostics, the import's report**:
  * sections of the side panel;
  * windows of their own, opened from the menus, over the views' top right.
* **The edit mode's toggle and tools** ([R1](#r1)):
  * a toggle among the tools, on one bar over the plan, as before: it read as one tool more;
  * a panel whose header turns the mode on and unfolds the tools below it, over the plan: twelve rows hide the plan's
    west side;
  * the same panel, its tools unfolded in a column of their own beside the plan, which fits again in what is left:
    the plan loses that width, and moves each time the mode is turned on or off (4r);
  * the panel floating over the plan, its tools unfolding sideways, their groups side by side, four rows high: the
    space under the header wasted (4u);
  * the same, **its tools in two rows beside the header**, Select's then Add's, more lines only where the plan is
    narrow, the house fitted clear of it: a strip of the plan's top, the plan never moving.
* **Saying what to do** ([R1](#r1)): nothing, the tools' names alone; a word beside a control (Merge with… had one);
  **a status bar** along the window's bottom, one line for whatever tool and gesture.
* **Where the news goes** ([R2](#r2)), a report or a refusal: the side panel, under the project's state, as before,
  wrapped whole but out of view once the selection's fields grow; **the status bar**, before what to do, in view
  always but one line.
* **The bar's height** ([R2](#r2)): growing with the news, which then reads whole but shrinks the views each time a
  message comes and goes; **one line of a fixed height**, the news cut short where long and read whole on a tap.
* **Which views** ([R3](#r3)): both, half and half, as before; **a choice of the 3D view, the plan or both**, both
  sharing the room by a divider; chosen in the View menu (two taps), or **by three icons on the menu bar** (one).
* **The side panel's fields** ([R6](#r6)):
  * each widget after those before it, as egui lays them out: the header wrapping and the element's lines coming and
    going move every field under them;
  * **in fixed places**: a header of a fixed height, its lines cut short; the element's fields and actions first,
    each kind's rows the same whatever the element, a control that does not apply greyed where it is; what the
    element says of itself last, as many lines as it has.
* **A plan too narrow or too short for the edit mode's tools** ([R6](#r6)):
  * the tools running past it, off the window or under the status bar, as before;
  * the tools scrolled within the plan: out of sight, and a scroll in a strip of 80 points;
  * icons rather than names: narrower, but a set of icons to draw, and the names the tests find gone;
  * **the panel going over what lies beside the plan**, the side panel or the 3D view, within the window;
  * **and a side panel that folds**, leaving its room to the views.
* **A tap that closes a menu**, by touch the only way to close one:
  * it also acts where it lands, as egui lets it: selects, starts a wall, places a door;
  * it closes the menu alone, the views ignoring a press that began while a menu was open.

## 3. Decision

* **A menu bar** over the views (`app/menus.rs`):
  * **File**: New (the site and one storey, after the question before changes are lost,
    [R8](#r8)), Open…, Demos (the sample house, the roof demo, [R-new-demos](#r-new-demos)), In this browser (Autosave, the projects kept with the date each was
    saved, each opened, and Manage…, a window removing several or renaming one, [R4](#r4)),
    Save and Save as… where projects are files, else Save (kept in the browser), Save as… (a copy kept there under
    a name typed, the project open going on as the copy, [R19](#r19)) and Export…, Export drawing… (a
    window, D-014, [R17](#r17)), Import report… after an LH3D import, Settings…;
  * **Edit**: Delete the selection, Duplicate the selection (a door, a window, an opening, an object), Clean up walls,
    Align with the storey below (greyed on the site and the lowest storey, [R5](#r5)), Materials…
    ([R10](#r10));
  * **View**: Reset views, Orbit or Walk, **Storeys…** ([R12](#r12)), **Plan content** (a submenu that stays open
    for several: the drawing's families, Layers until [R14](#r14)), Elements…, Diagnostics…;
  * **Level: <name>**: the site or a storey, the one shown named in the menu's title; then **Import underlay…**, a
    picture made an underlay of the level shown ([R9](#r9), D-009);
  * **Undo** and **Redo** as buttons on the bar; home3d's name, a link to its repository opened in a new tab
    ([R18](#r18)), its version, the platform and the renderer's backend on its
    right.
* **The side panel** keeps the project's name and state (saved in the browser and when, changes not saved, Save again
  after a failure), the tool's settings and the selection; the news of the last action is the status bar's
  ([R2](#r2)). Its fields stay in their places ([R6](#r6), `app/side.rs`): with a project, its
  header is three lines of a fixed height whatever they say (the name, the state, when it was saved or Save again),
  each cut short where long and read whole on a tap (in a popup under it, a finger having no hover) or on hover, and
  stays in view over the rest, which scrolls; a tool's rows are the same while it is chosen (the Wall tool's Next
  length and Next angle greyed until a chain starts, named apart from a selected wall's Length and an object's Angle;
  under the Slab tool's choice, one row saying what it follows, then Remove the slab, greyed with no slab or on
  the site, [R7](#r7)); the selection's
  kind and id, then its actions on a row the same for every kind (Delete, Copy id, then Hide or Show), then its
  fields, then a door's or window's leaves (the flips, greyed where they do not apply; the count; Sliding, on a row of
  its own), and what the element says of itself last. Its fields and actions lie within a field column, the side
  panel's first 172 points, rows of several choices going on to the next line rather than past it. The panel **folds**
  to its triangle (**Side panel**, a disclosure triangle at its top-left), at the user's tap, leaving its room to the
  views, and unfolds by the same triangle.
* **The Storeys window** ([R8](#r8), [R12](#r12)), opened from View: the storey shown renamed, its
  elevation and height typed or dragged, a storey added above or under it (named `Storey N`, a name no storey has; the
  status bar saying it has no floor slab yet), or it removed (the last one kept); a name left empty refused; then
  every level from the top, the site last, a tap on its name showing it, each with **two eyes**, one for the plan and
  one for the 3D view, their columns named **2D** and **3D** over them; the level shown is in both, its eyes on and
  greyed; under each level, its underlays, each with its eye, its hidden mark, and its name (else its identifier),
  tapped to show its level and select it ([R13](#r13)), and Import underlay… for the level
  shown. Until an eye is tapped the eyes follow the level shown: in plan, the site and the storey below; in 3D, the site and the storeys up to the one shown, every
  level when the site is shown. A tap on an eye makes the choice the user's, kept as levels change, until **Follow
  the level shown** brings the default back, as does another project opened. Walking, every level is drawn, as
  before. The fields and buttons come first, so that a storey more or less moves none of them.
* **The project's layers** ([R15](#r15), D-013) are under the levels in the
  Storeys window, each with its eyes in 2D and in 3D, its name tapped choosing it for what is added next; the layer
  chosen renamed there, a layer added (**Add a layer**) or removed (**Remove this layer**, greyed for the last one).
  The side panel's selection has a **Layer** row, the same for every kind, after its actions. The Elements window
  orders a level's elements **By layer** too.
* **An eye** is every switch of what is shown in the Storeys and Elements windows: drawn by hand, open or shut,
  a tap turning it, named for accessibility (`Storey 1 in plan`, `Shown: walls of Ground floor`, `Shown: Wall 1a2b`),
  its state read as a checkbox's ([R12](#r12)). The drawing's families keep their boxes in View > Plan content.
* **Windows**: the settings in a modal window, closed by Close, Escape or a tap outside; the storeys, the element list, the diagnostics, the import's report and the materials' picker
  ([R10](#r10)) in windows of their own, over the views' top right, moved, resized and closed at
  will, the element list's rows filling its window ([R11](#r11)).
* **The element list is a tree** ([R16](#r16)): a level's heading (by storey), a layer's (by layer), a
  category's and a host's row (a wall's openings, a roof's windows) each fold what is under them by a triangle,
  named `Fold <name>` for accessibility, what they hold indented under a line; every node open until folded, and
  opened again when the selection comes under it. A hidden element's row says so by its eye and its name greyed, no
  word more.
* **A menu open takes the input**: a press that begins while one is open closes it and does nothing in the views;
  the keys, while a menu or the settings window is open, are theirs (Escape closing them ends no gesture, Backspace
  deletes no selection, the walk does not step).
* **The edit mode's panel**, floating over the plan view's top-left ([R1](#r1)): its header, **Edit mode**, its
  triangle pointing the way the tools open, turns the mode on and unfolds the tools to its right, or off and folds
  them; the panel takes the taps between its tools. The tools in two rows beside the header
  ([R12](#r12)): **Add** and **Select**, then Split and Merge with…, then Align with below, an action on
  the wall selected on a storey with one below, shown only then ([R5](#r5)); under them the kinds, Wall, Door, Window,
  Opening, Room, Slab opening, Slab, Object, Stair, Roof, Measure, Text. After Add, a kind tapped is the tool that
  adds it; after Select, a kind tapped narrows what Select takes to that kind (D-009), tapped again widening it back.
  Each row going on to more lines, a name never cut, where the plan is narrow, and the header over them in a plan narrower than about 390
  points. Where the plan is narrower than the tools on their narrowest lines (about 140 points) or shorter than the
  panel unfolded, the panel goes over what lies beside it, the side panel past its field column or the 3D view, within
  the window ([R6](#r6)); its header where it is whether the tools are folded or not; taller than
  that room, its tools scroll, by a finger's drag, the wheel or the scroll bar (egui's scrolling by a drag is for
  touch: a mouse's drag scrolls nothing). The plan, when fitted, keeps the house clear of a band along its top as high
  as the panel unfolded at that width, folded or not, Align with below left out: it never moves for the panel. The
  Edit menu keeps the name Edit.
* **The views** ([R3](#r3)), chosen by three icons on the menu bar after Undo and Redo, drawn by hand (a cube, a
  floor plan, both halves), named for accessibility and on hover: the 3D view alone, the plan alone, or both, the 3D
  view first (left, or above in a window higher than wide), a divider between them dragged to share the room, each
  keeping 15 % at least, and 200 points where the room allows (the edit mode's tools on their narrowest lines); a
  tap on the divider, or a press that closes a menu, moves nothing (`app/views.rs`). The plan hidden, its edit mode's
  panel goes with it, and a gesture under way in it ends (its keys are read there alone); the status bar then speaks
  of the 3D view. The choice holds for the session. A plan too short to leave a third of its height under the
  panel's band is fitted whole, under the panel or not. The plan's framing is kept per level
  ([R8](#r8)): a level shown again comes back as the user left it, or fitted again if it was
  never moved; a level shown for the first time is fitted to what it draws, its underlays when it draws nothing else,
  and a level that draws nothing leaves the plan where it was. Reset views fits the level the same way, a level that
  draws nothing fitted to the nearest storey under it that draws something, else to the site, never sent to the origin.
* **A status bar** along the window's bottom, under the side panel too ([R1](#r1)), one line of a fixed height: first
  the news of the last action ([R2](#r2)): a report (the cleanup's, a save's) and why an edit or an opening was refused,
  in the error's colour, until the next edit, another project, or (a refusal) another tool; at most three fifths of
  the bar, cut short beyond, shown whole in a window when tapped; then what a tap or a drag does with the tool chosen,
  and how a gesture under way goes on, cut short where the window is narrow (`app/status.rs`).

## 4. Why

* **A menu bar rather than the side panel.** The side panel grew with each lot; what is used once in a while (open,
  export, the plan's families, the diagnostics) now waits in a menu, and what changes with each tap (the selection, the
  tool's settings) stays in view.
* **A menu bar rather than a toolbar of icons.** Menus name their actions, hold lists (the projects kept, the levels,
  the plan's families) and need no icons drawn.
* **A modal window for the settings rather than a section.** The user's choice: settings are set once, and more are
  coming (the hidden elements' look in plan, 4o).
* **Undo and Redo on the bar rather than in the Edit menu.** On the iPad there is no ⌘Z: one tap, not two, for the
  most frequent action.
* **The level in a menu rather than a list in the side panel.** The list grew with the storeys; the menu's title
  says the level shown, and the side panel stays short.
* **The levels shown in the Storeys window rather than in the View menu or the settings** ([R5](#r5),
  [R12](#r12)). They are turned on and off as the work goes and hold for the session; the settings hold
  what is set once for every project. The user asked for one place for the levels, where Every storey in 3D, the
  storey below's switch and the site's were three entries of two menus. The drawing's families stay in View > Plan
  content, at the user's request: a submenu a tap away, apart from the levels.
* **Two eyes a level rather than one** ([R12](#r12)). The user's choice: the plan wants one level and a
  faint guide under it, the 3D view the house; one eye would show the same levels in both.
* **Eyes following the level shown until one is tapped rather than a fixed set** ([R12](#r12)). Before
  any tap the views look as they did (the storeys up to the one shown in 3D, the storey below faint in plan); once the
  user chooses, a change of level does not undo the choice, which work under ground (a level shown, the ones above
  it hidden) needs.
* **Add and Select as the first row's choices, the kinds under them, rather than Add's tools on a row of their own**
  ([R12](#r12)). The user's request: one row of kinds serves both, adding one or selecting only those.
* **Align with the storey below in Edit, beside Clean up walls, rather than in the Level menu.** It is an edit, undone
  as one, of what a level holds; the Level menu chooses the level shown.
* **Storeys… in View rather than in Edit or Level** ([R8](#r8), [R12](#r12)). Its window lists the
  levels, shows the one tapped and what each view draws of them; its edits are of the storeys themselves, not of
  what they hold. A window rather than a submenu: a name and two lengths are typed there, a storey added or removed,
  several in a row.
* **The plan's framing kept per level rather than fitted at each change of level** ([R8](#r8)).
  An empty storey, fitted, sent the plan to the origin, far from where the user was about to draw; a level shown again
  where it was left saves a pan back.
* **Windows rather than side-panel sections for the elements, diagnostics and report.** They are looked at now and
  then, at length; a window holds them without pushing the selection out of view.
* **Icons on the bar rather than the View menu** ([R3](#r3)). The user's choice: one tap, as Undo and Redo, for what
  changes as often as the task (drawing in plan, looking in 3D); a divider rather than fixed halves, the room going to
  the view at work.
* **A tap closing a menu alone rather than acting too.** On the iPad a tap elsewhere is the only way to close a
  menu: acting as well, it selected, started a wall or placed a door the user never meant.
* **"Edit mode" rather than "Edit" for the plan's toggle.** Two controls named alike would be one too many for the
  user and for the tests, which find widgets by label.
* **A panel that unfolds rather than a toggle among the tools** ([R1](#r1)). The user read the toggle as one more
  tool; a header that unfolds what it holds says the mode holds the tools. Select and Add as groups say what the
  user found implicit: a tool other than Select adds.
* **A panel floating and opening sideways rather than a column beside the plan** ([R1](#r1)). The user's choice, at 4u,
  having tried the column: the plan keeps its width and does not move when the mode is turned on; opening sideways,
  the panel is a strip of the plan's top rather than its west side, and the plan pans from under it.
* **Two rows beside the header rather than groups side by side** ([R1](#r1)). The user's request at 4u: four rows left
  the space under the header empty; two rows make the panel as low as the tools allow, and lines are cut by measure
  rather than by egui's wrapping layout, which stretches to the view's height and would take its taps.
* **The house fitted clear of the panel rather than under it** ([R1](#r1)). Fitted, a house fills the plan up to its
  top, where the panel floats: its north side would be under the tools. A band kept whether the panel is folded or
  not, so that the plan never moves when the mode is turned on.
* **A status bar rather than words beside controls** ([R1](#r1)). One place to look, whatever the tool, which the
  side panel's length or a window over it cannot push out of view; one line, cut short where the window is narrow.
  A choice whose effect the plan does not show is also said under it ([R7](#r7)): the Slab
  tool's fill follows the storey below's walls as well as its own, which the user had not guessed, and the bar's
  hint saying so is cut short first on a narrow screen. One row of a fixed height, there while the tool is chosen,
  whatever it says, so that the rows under it stay put; Remove the slab under it, greyed rather than gone with no slab.
* **The news in the status bar rather than the side panel** ([R2](#r2)). The user's request: the line the eye goes to
  for what to do next says what the last action did, or why it did nothing; the side panel's top was out of view once
  the selection's fields grew.
* **A fixed height rather than a bar that grows** ([R2](#r2)). The views keep their size, the plan its fit, whatever
  the bar says; a long message, cut short, reads whole on a tap, which a finger can do where a hover cannot.
* **Fields in fixed places rather than laid out one after another** ([R6](#r6)). A field that
  moves between the moment the eye finds it and the tap takes a value meant for another; on the iPad there is no
  hover to see it coming. A greyed control says what does not apply where the user looks for it; what an element
  says of itself, which varies, comes after what the user acts on.
* **The edit mode's panel past the plan rather than scrolled in it** ([R6](#r6)). Every tool stays
  one tap away; over the side panel it stays right of its field column, so that it hides no field, and folding the
  side panel gives the plan the room back. A side panel that folds is the remedy this entry named for the narrowest
  split view.

## 5. What would change our mind

* The divider (10 points) or the view icons (26 by 18) too fine for a finger on the iPad: wider ones.
* The iPad's narrowest split view (a third of the screen, the side panel leaving the plan some 80 points): the edit
  mode's panel, right of the side panel's field column, leaves the plan little room to tap, stacked under the 3D view
  hardly any; the side panel folding by itself in a narrow window, if folding it by hand proves a chore.
* Switching menus by touch proving slow: egui closes an open menu on a tap elsewhere without opening the one tapped,
  so two taps go from one menu to another.
* The level shown needing to change often enough that two taps are too many: a selector of its own would come back.
* Windows piling up on the iPad's screen: they would become panels or tabs.
* Storeys set often enough beside the plan that a window is in the way: their fields in the side panel with the level
  shown.
* The eyes' default (the storey below faint in plan, also outside the edit mode since [R12](#r12))
  getting in the way of reading a plan: the storey below faint only in the edit mode, as before.
* The tools over a narrow plan hiding too much of it: icons rather than names.

## Revisions

<a id="r0"></a>
### R0 — 2026-12-08

Lot 4n: a menu bar (File, Edit, View, Level, Undo and Redo) over the views; the side panel kept for the project's
state, the tool's settings and the selection; the settings in a modal window; the element list, the diagnostics and
the import's report in windows.

<a id="r1"></a>
### R1 — 2026-12-09

Lots 4r, 4u and 4w, at the user's requests: the edit mode a panel whose header unfolds its tools, in two groups
(Select, Split and Merge with…; Add), floating over the plan and opening sideways in two rows, the house fitted clear
of it (at 4r, a column beside the plan, the plan fitted again beside it; at 4u, the groups side by side, four rows
high: the user preferred the panel floating, then compact); a status bar along the window's bottom saying what to do
with the tool chosen.

<a id="r2"></a>
### R2 — 2026-12-08

Lot 4s, at the user's request: the news of the last action, a report or a refusal, in the status bar, before what to
do, rather than in the side panel; the bar one line of a fixed height.

<a id="r3"></a>
### R3 — 2026-12-09

Lot 4v, at the user's request: the 3D view alone, the plan alone, or both with a divider to drag, chosen by three icons
on the menu bar.

<a id="r4"></a>
### R4 — 2026-12-09

Outside a step, at the user's request (D-002, [R5](D-002-platform-and-rendering-stack.md#r5)):
File > In this browser holds the Autosave checkbox, each project kept with its saved date, and Manage…, a window
listing them to remove several, asked first, or rename one; Remove… leaves the menu for it. In a browser, File has
Save beside Export….

<a id="r5"></a>
### R5 — 2026-12-09

Outside a step, at the user's request: Edit's Align with the storey below (journal/D-009, R13), Layers'
switch for the storey below drawn faintly in the edit mode, and the edit mode's Align with below after Merge with…,
shown with a wall selected upstairs.

<a id="r6"></a>
### R6 — 2026-12-09

Lot 9f, at the user's report: the side panel's header of a fixed height, its lines cut short and read whole on a tap;
the selection's actions on a row of their own under its kind and id, its fields before what the element says of
itself, a door's or window's flips greyed rather than hidden, Sliding on a row of its own; the fields and actions
within a field column; the Wall tool's Next length and Next angle greyed until a chain starts; the side panel folding
to its triangle. The edit mode's panel going over what lies beside a plan too narrow or too short for its tools,
right of the side panel's field column, within the window, its tools scrolled where the window is shorter still
(reserves of 4u's and 4w's reviews).

<a id="r7"></a>
### R7 — 2026-12-09

Lot 9r, from the user's reproduction, where the Floor tool followed the storey below without saying so: under the
Floor slab tool's choice in the side panel, one row says what the slab rests on ("Rests on the walls below too",
"Rests on these walls", "Drawn corner by corner"), short enough for the field column, its hint in the status bar
naming the storey below. The row is there whenever the tool
is chosen, one line cut short and read whole on a tap or hover, so that the rows under it keep their places
(R6). Under it, Remove the slab, there whenever the tool is chosen, greyed with no slab to remove; the tool named
Slab among the tools (the user took Floor for the floor seen, a room's).

<a id="r8"></a>
### R8 — 2026-12-09

Lot 9i, from step 9's reproduction, where there was no new project and storeys could not be made or set, and an empty
storey sent the plan to the origin: File > New, after the question before changes are lost; Storeys… in the Level
menu, a window adding, removing and setting storeys, its list under its fields and buttons (after its review, as
9f's side panel); the plan's framing kept per level, a level drawing nothing leaving it where it was, Reset views
fitting a level's underlays when it draws nothing else, else the storey under it.

<a id="r9"></a>
### R9 — 2026-12-09

Lot 9j: Import underlay… in the Level menu, after Storeys…, since an underlay is the level's; the selected underlay's
angle, opacity, width and level in the side panel, its placing by two points (Scale by two points, Place on two
points) under them, and while placing, the distance typed and a point taken back in the tool's settings (D-009,
R23).

<a id="r10"></a>
### R10 — 2026-12-09

Lot 9k: the materials' picker (D-009) is a window, **Materials**, opened from Edit > Materials…, over the views' top
right as the element list: the side panel's field column is the tool's and the selection's, and a project's
materials (the user's holds about a hundred) want a list that scrolls. It lists the selection's surfaces (a roof's
by side, chosen in a box), the floor slab's, the project's materials with a swatch of their colour, the palette's
colour, and New from a picture….

<a id="r11"></a>
### R11 — 2026-12-09

Lot 9u, from step 9's reproduction ("the Elements window cannot be resized"; "walls hide the underlay under them in
the edit mode"): the element list's window is resized by its edges and corners, its list filling it, no longer
360 points high at most nor 440 wide. A setting, **Walls see-through in the edit mode**, on by default and kept with
the others across sessions: the plan then draws the walls' fill translucent in the edit mode, their outline as ever,
so that the underlay under them shows while walls are drawn or corrected over it; outside the edit mode, the plan
looks as it did.

<a id="r12"></a>
### R12 — 2026-12-10

Lot 9y, the user's request after testing 9j and the Slab tool: the levels handled from one place. The Storeys window
moves from the Level menu to View > Storeys…; it lists every level, the site too, each with an eye for the plan and
one for the 3D view (two, the user's choice over one), under columns named 2D and 3D (at the user's check),
following the level shown until one is tapped, Follow the level shown or another project opened bringing the default
back. View's Every storey in 3D goes, with Layers' switches of the storey below and of the site under the storeys:
the eyes say as much; Layers keeps the plan's layers, at the user's check. The storey below shows faint in plan outside the edit mode too, while its eye is open. Every switch of what is
shown is an eye. In the edit mode's panel, Add and Select are the first row's choices, the kinds under them serving
both (D-009).

<a id="r13"></a>
### R13 — 2026-12-10

Lot 9z, the user's *calques* (the glossary's word for an underlay), asked with 9y: under each level of the Storeys
window, its underlays, each with its eye (its hidden mark, as an element's in the Elements list) and its name, a tap
showing its level and selecting it, its fields then in the side panel; Import underlay… there too, for the level
shown, beside the Level menu's.

<a id="r14"></a>
### R14 — 2026-12-10

Lot 9za: View > Layers, the drawing's families shown or hidden (D-007), is named **Plan content**, the word
*layers* going to the project's own layers (D-005), handled in the Storeys window.

<a id="r15"></a>
### R15 — 2026-12-10

Lot 9za (D-013): under the levels in the Storeys window, the project's layers, each with an eye in plan (2D)
and in 3D, its name tapped making it the layer chosen, what is added going on it; the layer chosen renamed, a layer
added or removed there. The side panel's selection gains a Layer row, the same for every kind, its layer chosen in a
list. The Elements window orders a level's elements By layer too.

<a id="r16"></a>
### R16 — 2026-12-10

At the user's check of 9za ("a view that shows the tree more, as a menu tree"; "no need to write (hidden)"): the
element list's levels, layers, categories and hosts fold by a triangle each, what they hold indented under a line;
a hidden element's row loses its "(hidden)" and "(hidden with its host)", its eye saying it, its name greyed.

<a id="r17"></a>
### R17 — 2026-12-10

Lot 6f: File > Export drawing…, a window over the views' top left (clear of the plan's middle, where a section line
is tapped): the view (the level shown's plan, a section line placed this session, an elevation by a point of the
compass or square to the wall selected), the scale, the paper and its orientation, the site's elements for a section
or an elevation, the format (PDF where the platform writes one), its Export button before the sheet's preview, painted
as printed, or why the view does not fit. Its section lines are drawn in the plan while it is open (D-014).

<a id="r18"></a>
### R18 — 2026-12-11

Outside a step, with the first release published on GitHub Pages: home3d's name on the menu bar becomes a link to its
repository (the workspace's `repository` in the root `Cargo.toml`), opened in a new tab, since the same tab would
leave the app and its unsaved changes in a browser. eframe's `links` feature opens it in the desktop's browser.

<a id="r19"></a>
### R19 — 2026-12-15

Outside a step, at the user's request: in a browser, File has Save as… between Save and Export…. It asks a name, a
name taken or empty refused as a renaming's, and keeps the project there as a new one under it; the project open goes
on as the copy, the one it was copied from staying as last kept. Greyed while the store has not answered about the
project's name, whose answer could otherwise name the copy.

<a id="r-new-demos"></a>
### R-new-demos — 2026-12-18

After lot 11g, the roof demo: the projects of our own the app holds are in File > Demos (the sample house, the roofs),
by the user's choice, rather than an entry each in File, which would grow with every demo.

