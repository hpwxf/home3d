# D-010 — The app's layout: a menu bar over the views, a side panel for the project's state and the selection, the settings in a window

| | |
|---|---|
| **Identifier** | D-010 |
| **Date** | 2026-12-09 (last revision, [R-new-storey-below](#r-new-storey-below)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Changes** | lot 4n; the edit mode's panel and a status bar, at 4r, 4u and 4w ([R1](#r1)); the news in the status bar, at 4s ([R2](#r2)); the views chosen, at 4v ([R3](#r3)); the projects kept managed, outside a step ([R4](#r4)); the storey below, outside a step ([R-new-storey-below](#r-new-storey-below)) |
| **Relations** | D-002 (egui, one crate for native and web, the iPad by touch); D-009 (the edit mode's panel at the plan view's top-left, its tools, their settings in the side panel); `docs/plan/avancement/etape-4.md` (the step) |

## 1. Context

Until lot 4n the side panel held everything: the project's actions (open, the sample, save, export, the projects the
browser keeps, the cleanup), undo and redo, the levels, the import's report, the tool's settings, the selection, the
element list, the layers, the views' controls, the diagnostics and the settings. Each lot added to it. The user found
it held too much, and asked for a menu bar and for the settings, more of them to come, in a window of their own. The
app is used by touch on the iPad as much as with a mouse.

At 4r ([R1](#r1)) the user read the edit mode's toggle as one tool among the others, and asked for a panel that
unfolds, and for a status bar saying what to do with the tool chosen; at 4u, having seen the tools in a column beside
the plan, for a panel floating over the drawing and opening sideways. At 4s ([R2](#r2)) the user asked that the bar
also say what the last action did, the cleanup's report for one. At 4v ([R3](#r3)) the user asked to choose the 3D
view alone, the plan alone, or both with a divider to drag, by three icons on the menu bar.

## 2. Options considered

* **Where the actions go**:
  * the side panel, in collapsible sections, as before: everything in one place, but a long scroll that grows;
  * a menu bar over the views, by kind of action (File, Edit, View) and the level shown: two taps where there was
    one, the side panel left to what changes with each tap in the plan;
  * a toolbar of icons: one tap, but icons for every action, and no room for the projects kept or the layers.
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
* **A tap that closes a menu**, by touch the only way to close one:
  * it also acts where it lands, as egui lets it: selects, starts a wall, places a door;
  * it closes the menu alone, the views ignoring a press that began while a menu was open.

## 3. Decision

* **A menu bar** over the views (`app/menus.rs`):
  * **File**: Open…, Open the sample house, In this browser (Autosave, the projects kept with the date each was
    saved, each opened, and Manage…, a window removing several or renaming one, [R4](#r4)),
    Save and Save as… where projects are files, else Save (kept in the browser) and Export…, Import report… after an
    LH3D import, Settings…;
  * **Edit**: Delete the selection, Duplicate the selection (a door, a window, an opening, an object), Clean up walls,
    Align with the storey below (greyed on the site and the lowest storey, [R-new-storey-below](#r-new-storey-below));
  * **View**: Reset views, Orbit or Walk, Every storey in 3D, Layers (a submenu that stays open for several: the plan's
    layers, the site under the storeys, the storey below in the edit mode), Elements…,
    Diagnostics…;
  * **Level: <name>**: the site or a storey, the one shown named in the menu's title;
  * **Undo** and **Redo** as buttons on the bar; home3d's version, the platform and the renderer's backend on its
    right.
* **The side panel** keeps the project's name and state (saved in the browser and when, changes not saved, Save again
  after a failure), the tool's settings and the selection; the news of the last action is the status bar's
  ([R2](#r2)).
* **Windows**: the settings in a modal window, closed by Close, Escape or a tap outside; the element list, the
  diagnostics and the import's report in windows of their own, over the views' top right, moved and closed at will.
* **A menu open takes the input**: a press that begins while one is open closes it and does nothing in the views;
  the keys, while a menu or the settings window is open, are theirs (Escape closing them ends no gesture, Backspace
  deletes no selection, the walk does not step).
* **The edit mode's panel**, floating over the plan view's top-left ([R1](#r1)): its header, **Edit mode**, its triangle
  pointing the way the tools open, turns the mode on and unfolds the tools to its right, or off and folds them; the
  panel takes the taps between its tools. The tools in two rows beside the header: **Select**, Split and Merge with…,
  then Align with below, an action on the wall selected on a storey with one below, shown only then
  ([R-new-storey-below](#r-new-storey-below)); under them **Add**, Wall, Door, Window, Opening, Room, Slab opening,
  Floor; each row going on to more lines, a name never cut, where the plan is narrow, and the header over them in a
  plan narrower than about 390 points. The plan, when fitted, keeps the house clear of a band along its top as high as
  the panel unfolded at that width, folded or not, Align with below left out: it never moves for the panel. The Edit
  menu keeps the name Edit.
* **The views** ([R3](#r3)), chosen by three icons on the menu bar after Undo and Redo, drawn by hand (a cube, a
  floor plan, both halves), named for accessibility and on hover: the 3D view alone, the plan alone, or both, the 3D
  view first (left, or above in a window higher than wide), a divider between them dragged to share the room, each
  keeping 15 % at least, and 200 points where the room allows (the edit mode's tools on their narrowest lines); a
  tap on the divider, or a press that closes a menu, moves nothing (`app/views.rs`). The plan hidden, its edit mode's
  panel goes with it, and a gesture under way in it ends (its keys are read there alone); the status bar then speaks
  of the 3D view. The choice holds for the session. A plan too short to leave a third of its height under the
  panel's band is fitted whole, under the panel or not.
* **A status bar** along the window's bottom, under the side panel too ([R1](#r1)), one line of a fixed height: first
  the news of the last action ([R2](#r2)): a report (the cleanup's, a save's) and why an edit or an opening was refused,
  in the error's colour, until the next edit, another project, or (a refusal) another tool; at most three fifths of
  the bar, cut short beyond, shown whole in a window when tapped; then what a tap or a drag does with the tool chosen,
  and how a gesture under way goes on, cut short where the window is narrow (`app/status.rs`).

## 4. Why

* **A menu bar rather than the side panel.** The side panel grew with each lot; what is used once in a while (open,
  export, the layers, the diagnostics) now waits in a menu, and what changes with each tap (the selection, the
  tool's settings) stays in view.
* **A menu bar rather than a toolbar of icons.** Menus name their actions, hold lists (the projects kept, the levels,
  the layers) and need no icons drawn.
* **A modal window for the settings rather than a section.** The user's choice: settings are set once, and more are
  coming (the hidden elements' look in plan, 4o).
* **Undo and Redo on the bar rather than in the Edit menu.** On the iPad there is no ⌘Z: one tap, not two, for the
  most frequent action.
* **The level in a menu rather than a list in the side panel.** The list grew with the storeys; the menu's title
  says the level shown, and the side panel stays short.
* **The storey below's switch in Layers rather than in the settings** ([R-new-storey-below](#r-new-storey-below)).
  It is turned on and off as the work goes, as the site under the storeys is, beside which it sits, and holds for
  the session; the settings hold what is set once for every project.
* **Align with the storey below in Edit, beside Clean up walls, rather than in the Level menu.** It is an edit, undone
  as one; the Level menu only chooses what is shown.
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
* **The news in the status bar rather than the side panel** ([R2](#r2)). The user's request: the line the eye goes to
  for what to do next says what the last action did, or why it did nothing; the side panel's top was out of view once
  the selection's fields grew.
* **A fixed height rather than a bar that grows** ([R2](#r2)). The views keep their size, the plan its fit, whatever
  the bar says; a long message, cut short, reads whole on a tap, which a finger can do where a hover cannot.

## 5. What would change our mind

* The divider (10 points) or the view icons (26 by 18) too fine for a finger on the iPad: wider ones.
* The iPad's narrowest split view (a third of the screen, the side panel leaving the plan some 80 points): the tools
  run past it; the plan alone, or a side panel that folds.
* Switching menus by touch proving slow: egui closes an open menu on a tap elsewhere without opening the one tapped,
  so two taps go from one menu to another.
* The level shown needing to change often enough that two taps are too many: a selector of its own would come back.
* Windows piling up on the iPad's screen: they would become panels or tabs.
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

<a id="r-new-storey-below"></a>
### R-new-storey-below — 2026-12-09

Outside a step, at the user's request: Edit's Align with the storey below (journal/D-009, R-new-plumb), Layers'
switch for the storey below drawn faintly in the edit mode, and the edit mode's Align with below after Merge with…,
shown with a wall selected upstairs.
