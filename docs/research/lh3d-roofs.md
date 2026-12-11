# How Live Home 3D designs roofs

Researched on 2026-12-10, for step 11 (roofs) and step 10's minimum: Live Home 3D's help (macOS, and iOS in French,
the Pro edition mainly) and what the user's project holds (its file format in `docs/lh3d-format.md`). Each claim names
its source (list at the end); what the help does not say is marked **not said**, and what we infer **inferred**.

## Two kinds of roof

* **The auto roof** (Standard and Pro): added from the Inspector's Building tab, on the current storey or the one
  above (the storey above made if needed); its outline is "the contour of the external walls, or the contour of the
  floor", and it follows the external walls below when they change; its height is not bound by the storey's height.
  Removed by "Remove autoroof from the current story". [adding], [intro]
* **The custom roof** (Pro only): drawn on the plan by the **Roof Rect** tool (a drag between two corners) or the
  **Roof Poly** tool (a tap per corner, ended by a double-click, or by Done on iOS), on any storey, with no wall
  needed. Its outline is edited with **Edit Contour** (a double tap on iOS): **Add Point**, **Remove Point**, handles
  at the corners and on the sides. It is moved one storey up or down from the Roof Assistant. [adding], [plan-view],
  [rect]
* A custom roof takes the area drawn, the auto roof the rest; several roofs never merge into one. [intro]
* Every roof of the user's project is a custom roof (its `customContour`), the main one on a storey without walls, at
  its floor.

## The model: a side per edge, a stack of segments per side

* A roof has a side per edge of its outline; "gables are also considered as roof sides". A side "can have several
  segments". [intro]
* The Object Properties of a roof (Inspector): **Soffit type** (basic, simple, horizontal, box end), **Fascia** (its
  largest size), **Elevation** (above the storey's floor); two buttons going through the sides one by one; for the
  side shown, its list of segments, with **Add segment above / below the selected one** and **Delete**; for the
  segment selected, its **type** — **Slope** (tilted, its **Angle** set), **Gable** (upright), **Hole** (the segment
  disappears) — its **Height** (not for the top segment, nor a sole one), its **Thickness** and its **Overhang**.
  [properties]
* The segments stack from the eaves up (**inferred** from "above / below", the gambrel's steps adding a steeper
  segment below, and the file: `roofAttributes` `count` and one `_i` per segment, `docs/lh3d-format.md`).
* Every roof type of LH3D's article fits that model (**inferred**: the article describes the types, not their
  settings): flat, shed, gable and hip roofs are one segment per side; a **gambrel** and a **mansard**, two sloped
  segments on a side, the lower steeper; a **mansard segmental**, three; **gable with small hips** (a jerkinhead), a
  gable segment under a sloped one; **hip with small gables** (a Dutch gable), a sloped segment under a gable; a
  **saltbox** and a **bonnet**, sides of different pitches or heights; a **barn hip** (not checked). [types]
* The **Roof Assistant** (after a roof is added, or by **Change Roof Type**) offers templates (gable, hip, mansard…),
  a soffit type, a preview, and the roof's turn by quarter turns. Change Roof Type and **Make Roof Editable** make
  the roof again from nothing: its materials are lost, and "all objects installed into the roof (e.g. windows or
  dormers) can disappear". [adding]
* How LH3D computes the faces (ridges, hips, two pitches meeting, segments of a side meeting its neighbours') is
  **not said**.

## Gables

* A gable is a segment of type Gable: upright. [properties]
* It is the roof's own: the roof draws it, a slab of the side's thickness from the roof's base up to the slopes'
  underside, its outside face in the plane of the outline's edge (the user's project, `docs/lh3d-format.md`, "Roof
  faces"). No option of the help attaches a wall to a roof or trims it under one (**not said**).
* **Loft walls** are walls of their own type, used under a roof: their height follows the ceiling, even sloped; they
  do not change the roof; they join each other, not the storeys' walls; they can make external walls under a raised
  roof. The wall tool switches to them in a loft. [loft]

## Windows, openings and dormers on a roof

* A **skylight** is a window of the library dropped on the roof, easiest in the 3D view; the plan aligns those placed.
  Openings, niches and panels go on a roof the same way. [skylight]
* In the **2D Elevation view** (Pro), a roof side is chosen (**Front side**, **Back side**) and openings, niches and
  panels are drawn on it, rectangles or polygons, their outlines edited by their points and bent into arcs.
  [elevation]
* A window in a gable is upright (the user's project, `docs/lh3d-format.md`, "Roof windows").
* A **dormer** comes from the library's Dormers category, dropped on the roof and moved into place; it is made of
  the same segments as roofs, its width and its segments' angles set (its top view a rectangle, a trapezium or a
  parallelogram), its window replaced by any window or opening; it can be saved to the library. [dormer],
  [properties]

## Pro and Standard

Pro only, as the help says: custom roofs (Roof Rect, Roof Poly), Edit Contour, Make Roof Editable, deleting a custom
roof, the 2D Elevation view and what is drawn on a roof in it. The Standard edition has the auto roof and the Roof
Assistant (**inferred**: the help does not say it outright). [adding], [plan-view], [intro], [elevation], [store]

## What it means for home3d

What we have against it (journal/D-005, D-008, D-009): a roof's outline is taken from the walls or a room of the
storey shown, its base at the storey's top; a side is one segment, sloped or a gable (LH3D's hole imported as a kind
not built); a gable draws only a band of the roof's thickness under the slopes, its triangle open; a window goes on a
slope only; the generator takes a convex outline or one of right angles. Step 10 takes the minimum the reproduction
needs (a roof drawn on any level, gables closed by walls, which take a door or a window as any wall: the user's
choice, rather than LH3D's gable of the roof's own). Step 11 makes the model hold what LH3D's
roofs hold, so every one imports and stays editable, and designs our own way of making them, LH3D's interface one
source among others (`docs/plan/roadmap.md`).

## Sources

* [intro] https://www.livehome3d.com/support/help/mac/en/working-with-roofs-introduction-to-roofs
* [adding] https://www.livehome3d.com/support/help/mac/en/working-with-roofs-adding-and-deleting-roofs, and in
  French for iOS, https://www.livehome3d.com/support/help/ios/fr/working-with-roofs-adding-and-deleting-roofs
* [properties] https://www.livehome3d.com/support/help/mac/en/working-with-roofs-roof-properties
* [style] https://www.livehome3d.com/support/help/mac/en/working-with-roofs-modifying-the-style-of-a-roof
* [skylight] https://www.livehome3d.com/support/help/mac/en/working-with-roofs-adding-a-skylight-to-the-roof
* [dormer] https://www.livehome3d.com/support/help/mac/en/working-with-roofs-adding-a-dormer-window
* [loft] https://www.livehome3d.com/support/help/mac/en/working-with-roofs-interior-walls-in-the-loft
* [elevation] https://www.livehome3d.com/support/help/mac/en/live-home-3d-workspace-the-2d-elevation-view
* [plan-view] https://www.livehome3d.com/support/help/mac/en/live-home-3d-workspace-the-2d-plan-view
* [rect] https://www.livehome3d.com/support/lh3d-help/help-instructor-roof-rect-tool
* [types] https://www.livehome3d.com/useful-articles/12-basic-roof-types
* [store] https://www.livehome3d.com/store/
