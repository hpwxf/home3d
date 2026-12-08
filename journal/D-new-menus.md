# D-new-menus — The app's layout: a menu bar over the views, a side panel for the project's state and the selection, the settings in a window

| | |
|---|---|
| **Identifier** | D-new-menus |
| **Date** | 2026-12-09 (last revision, [R3](#r3)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Changes** | lot 4n; the edit mode's panel and a status bar, at 4r and 4u ([R1](#r1)); the news in the status bar, at 4s ([R2](#r2)); the views chosen, at 4v ([R3](#r3)) |
| **Relations** | D-002 (egui, one crate for native and web, the iPad by touch); D-new-editing (the edit mode's panel at the plan view's top-left, its tools, their settings in the side panel); `docs/plan/avancement/etape-4.md` (the step) |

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
  * the panel floating over the plan, **its tools unfolding sideways**, their groups side by side: a strip of the
    plan's top hidden, a few rows high, the plan never moving.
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
  * **File**: Open…, Open the sample house, In this browser (the projects kept, each opened or removed), Save and
    Save as… where projects are files, else Export…, Import report… after an LH3D import, Settings…;
  * **Edit**: Delete the selection, Duplicate the selection (a door, a window, an opening), Clean up walls;
  * **View**: Reset views, Orbit or Walk, Every storey in 3D, Layers (a submenu that stays open for several), Elements…,
    Diagnostics…;
  * **Level: <name>**: the site or a storey, the one shown named in the menu's title;
  * **Undo** and **Redo** as buttons on the bar; home3d's version, the platform and the renderer's backend on its
    right.
* **The side panel** keeps the project's name and state (kept in the browser, saved, Keep again after a failure), the
  tool's settings and the selection; the news of the last action is the status bar's ([R2](#r2)).
* **Windows**: the settings in a modal window, closed by Close, Escape or a tap outside; the element list, the
  diagnostics and the import's report in windows of their own, over the views' top right, moved and closed at will.
* **A menu open takes the input**: a press that begins while one is open closes it and does nothing in the views;
  the keys, while a menu or the settings window is open, are theirs (Escape closing them ends no gesture, Backspace
  deletes no selection, the walk does not step).
* **The edit mode's panel**, floating over the plan view's top-left ([R1](#r1)): its header, **Edit mode**, its triangle
  pointing the way the tools open, turns the mode on and unfolds the tools to its right, or off and folds them; the
  panel takes the taps between its tools; the plan never moves for it. The tools in two groups side by side, going
  under one another where the plan is narrow: **Select**, with Split and Merge with… under it, and **Add**, in two
  columns (Wall, Door, Window, Opening; Room, Slab opening, Floor). The Edit menu keeps the name Edit.
* **The views** ([R3](#r3)), chosen by three icons on the menu bar after Undo and Redo, drawn by hand (a cube, a
  floor plan, both halves), named for accessibility and on hover: the 3D view alone, the plan alone, or both, the 3D
  view first (left, or above in a window higher than wide), a divider between them dragged to share the room, each
  keeping 15 % at least (`app/views.rs`). The plan hidden, its edit mode's panel goes with it; the choice holds for
  the session.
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
  the panel is a few rows high, a strip of the plan's top rather than its west side, and the plan pans from under it.
* **A status bar rather than words beside controls** ([R1](#r1)). One place to look, whatever the tool, which the
  side panel's length or a window over it cannot push out of view; one line, cut short where the window is narrow.
* **The news in the status bar rather than the side panel** ([R2](#r2)). The user's request: the line the eye goes to
  for what to do next says what the last action did, or why it did nothing; the side panel's top was out of view once
  the selection's fields grew.
* **A fixed height rather than a bar that grows** ([R2](#r2)). The views keep their size, the plan its fit, whatever
  the bar says; a long message, cut short, reads whole on a tap, which a finger can do where a hover cannot.

## 5. What would change our mind

* Switching menus by touch proving slow: egui closes an open menu on a tap elsewhere without opening the one tapped,
  so two taps go from one menu to another.
* The level shown needing to change often enough that two taps are too many: a selector of its own would come back.
* Windows piling up on the iPad's screen: they would become panels or tabs.
* The tools over a narrow plan (the iPad's split view) hiding too much of it: two columns of tools, or icons.

## Revisions

<a id="r0"></a>
### R0 — 2026-12-08

Lot 4n: a menu bar (File, Edit, View, Level, Undo and Redo) over the views; the side panel kept for the project's
state, the tool's settings and the selection; the settings in a modal window; the element list, the diagnostics and
the import's report in windows.

<a id="r1"></a>
### R1 — 2026-12-08

Lots 4r and 4u, at the user's requests: the edit mode a panel whose header unfolds its tools, in two groups (Select,
with Split and Merge with… under it; Add), floating over the plan and opening sideways (at 4r, a column beside the
plan, the plan fitted again beside it: the user preferred the panel floating); a status bar along the window's bottom
saying what to do with the tool chosen.

<a id="r2"></a>
### R2 — 2026-12-08

Lot 4s, at the user's request: the news of the last action, a report or a refusal, in the status bar, before what to
do, rather than in the side panel; the bar one line of a fixed height.

<a id="r3"></a>
### R3 — 2026-12-09

Lot 4v, at the user's request: the 3D view alone, the plan alone, or both with a divider to drag, chosen by three icons
on the menu bar.
