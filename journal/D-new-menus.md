# D-new-menus — The app's layout: a menu bar over the views, a side panel for the project's state and the selection, the settings in a window

| | |
|---|---|
| **Identifier** | D-new-menus |
| **Date** | 2026-12-08 (initial, [R0](#r0)) |
| **Author** | Pascal Havé |
| **Status** | adopted |
| **Changes** | lot 4n |
| **Relations** | D-002 (egui, one crate for native and web, the iPad by touch); D-new-editing (the edit mode's bar over the plan, the tools' settings in the side panel); `docs/plan/avancement/etape-4.md` (the step) |

## 1. Context

Until lot 4n the side panel held everything: the project's actions (open, the sample, save, export, the projects the
browser keeps, the cleanup), undo and redo, the levels, the import's report, the tool's settings, the selection, the
element list, the layers, the views' controls, the diagnostics and the settings. Each lot added to it. The user found
it held too much, and asked for a menu bar and for the settings, more of them to come, in a window of their own. The
app is used by touch on the iPad as much as with a mouse.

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
* **The side panel** keeps the project's name and state (kept in the browser, saved, Keep again after a failure), an
  error's message, the tool's settings and the selection.
* **Windows**: the settings in a modal window, closed by Close, Escape or a tap outside; the element list, the
  diagnostics and the import's report in windows of their own, over the views' top right, moved and closed at will.
* **A menu open takes the input**: a press that begins while one is open closes it and does nothing in the views;
  the keys, while a menu or the settings window is open, are theirs (Escape closing them ends no gesture, Backspace
  deletes no selection, the walk does not step).
* The edit mode's toggle over the plan is named **Edit mode**, the Edit menu taking the name Edit.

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
* **A tap closing a menu alone rather than acting too.** On the iPad a tap elsewhere is the only way to close a
  menu: acting as well, it selected, started a wall or placed a door the user never meant.
* **"Edit mode" rather than "Edit" for the plan's toggle.** Two controls named alike would be one too many for the
  user and for the tests, which find widgets by label.

## 5. What would change our mind

* Switching menus by touch proving slow: egui closes an open menu on a tap elsewhere without opening the one tapped,
  so two taps go from one menu to another.
* The level shown needing to change often enough that two taps are too many: a selector of its own would come back.
* Windows piling up on the iPad's screen: they would become panels or tabs.

## Revisions

<a id="r0"></a>
### R0 — 2026-12-08

Lot 4n: a menu bar (File, Edit, View, Level, Undo and Redo) over the views; the side panel kept for the project's
state, the tool's settings and the selection; the settings in a modal window; the element list, the diagnostics and
the import's report in windows.
