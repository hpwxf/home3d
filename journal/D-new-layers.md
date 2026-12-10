# D-new-layers — Layers of the project's own: named, project-wide, each element on one, shown or hidden by their eyes

| | |
|---|---|
| **Identifier** | D-new-layers |
| **Date** | 2026-12-10 ([R0](#r0)) |
| **Author** | Pascal Havé |
| **Status** | adopted |
| **Changes** | lot 9za |
| **Relations** | D-003 (the bundle, its schema); D-005 (the domain model); D-007 (the drawing's families, layers until 9za); D-009 (edits and their history); D-010 (the Storeys window, the eyes) |

## 1. Context

The user, after lot 9j, asked for several layers, "for different plans and for the networks (electricity, water,
telecom), each shown or hidden on its own"; with lot 9y, for their management in the Storeys window beside the
levels', each with its eyes. A layer is what the user names and puts elements on: the existing state of a wall and
its demolition, the electricity's sockets and runs, a project's variant. Until now every element of a level was
drawn whenever its level was, a hidden mark (D-005, R11) aside, set element by element.

## 2. Options considered

* **Where layers live**:
  * on each level, each its own list: what the plan used to say, but the electricity of four storeys would be four
    layers to name and to hide;
  * **in the project, shared by every level**: one Electricity hidden everywhere at once, the levels' eyes
    (D-010) saying which levels show.
* **How an element is on a layer**:
  * a field on every kind of element (walls, openings, rooms, objects…): every struct, every constructor, every
    import touched;
  * **a map on its level, from an element to its layer**, as the hidden marks are a set on it: the elements' kinds
    untouched, an element absent from it on the first layer.
* **What a new element is put on**:
  * the first layer always, moved by hand after: a step more for each element drawn on Electricity;
  * **the layer chosen in the Storeys window**: each edit that adds wrapped so that what it adds goes on it, one
    edit with it.
* **Whether a layer hidden is a model's mark or the view's**:
  * a mark kept in the bundle, undone as an edit: a layer hidden to look at something else would fill the history;
  * **the views' choice, as the levels' eyes are** (D-010): two eyes a layer, the plan's and the 3D view's, held for
    the session.
* **The word** (the user's choice): *layers* for these, as every CAD tool names them; the drawing's fixed kinds of
  primitive, layers until then, named families (D-007).

## 3. Decision

* **The project holds its layers** (`model::Layer`: an identifier and a name), in their order, at least one; a
  project made or read without any is given one, **Main**. Each level maps an element to its layer
  (`Level::layer_of`); an element absent from the map, or named there with the first layer, is on the first layer.
  The bundle's schema 9 (D-003) holds both, a bundle of schema 8 or older read with Main alone.
* **Edits** (D-009), each undone at once:
  * `Edit::AddLayer`, `Edit::RenameLayer` (a name left empty refused), `Edit::RemoveLayer` (the last one refused;
    its elements go to the first layer);
  * `Edit::SetLayer`, elements of any levels put on a layer;
  * `Edit::OnLayer`, an edit and the layer what it adds goes on: the elements new after it, and on no layer yet,
    go on that one. A copy, a Duplicate and the halves of a cut keep the layer of what they come from.
* **What the views show**: in the Storeys window, under the levels, the layers, each with an eye in plan (2D) and in
  3D, as a level's; a layer's elements, its eye shut, are neither drawn nor tapped in that view, on any level. One
  layer is the one chosen (its name tapped), what is added going on it. The layer chosen is renamed there, a layer
  added or removed.
* **An element's layer** is set in the side panel, for the selection, one edit; the Elements window lists a level's
  elements by layer too.

## 4. Why

* **Layers shared by the project rather than each level's.** The networks the user named run through every storey;
  the levels' eyes already say which levels show.
* **A map on the level rather than a field on each kind of element.** As the hidden marks (D-005, R11): the kinds,
  their constructors and the LH3D import untouched, and an element removed takes its entry with it, as it does its
  mark.
* **What an edit adds on the layer chosen rather than on the first.** Drawing the electricity's runs on Electricity
  is the common case; a wrapper edit keeps the tools unaware of layers, and the history one entry per gesture.
* **The views' choice rather than a mark in the bundle.** Showing and hiding is looking, not changing the house; the
  hidden marks stay for an element the user wants out of every view.

## 5. What would change our mind

* Layers wanted per level after all (a variant of one storey only): a layer's levels, or a level's own layers.
* Layers hidden wanted to survive a session: the eyes' choice kept with the settings, per project.
* An element wanted on several layers at once: a set rather than one layer.

## Revisions

<a id="r0"></a>
### R0 — 2026-12-10

The initial decision, at 9za: layers of the project's own, named, at least one (Main), each element on one through
a map on its level, the first by default; their edits, an edit that adds wrapped to put what it adds on the layer
chosen; their eyes in the Storeys window, in plan and in 3D, the views' choice; an element's layer set in the side
panel.
