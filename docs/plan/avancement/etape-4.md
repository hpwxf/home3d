# Step 4 — editing

Plan: [etape-4-editing.md](../etape-4-editing.md), while the step is open.

## Done

| Lot | Change | Content |
|---|---|---|
| 4a — editing the model | its own change | D-new-editing adopted: an edit is a value in the core (`h3d_core::edit`), applied with its consequences to the levels it names (`Site` or a storey's identifier; one, but the cleanup's every level), refused when it adds an issue to `Project::validate`'s, which grows with the edits; undo and redo by snapshots of the levels changed (a storey with its floor slab), the last 200 edits kept; a drag one edit, previewed from the state before it, its last state that held shown when refused, cancelled by Escape or a second finger; a wall's end carrying the walls' ends joined to it and those standing on it, its openings kept from its end that does not move, removed with it; rooms and floors as drawn, measurements keeping their points (bindings to step 6); only the levels changed derived again, the textures when a project opens, the 3D view after a drag; an edit mode in the plan with its tools (Select, Wall, Door, Window, Opening, Room, Slab opening, Floor), the selection panel editing any selection; snapping in the core to points, then lines, then steps of 15° and a centimetre from the point dragged from, within the tap's tolerance; a tap inside walls making a room of their joined footprints; the cleanup of imported walls an edit on demand. D-005 revised (R-new-panels): parametric panels left to the roadmap. The user's answers (2026-12-08) on saving, rooms, the edit mode and the cleanup, in the plan. Glossary: edit, history, undo and redo, edit mode and tool, handle, snapping and reach, cleanup. See Measured for the spike. **Review** (a fresh Claude Code subagent, `docs/plan/review.md`, 2026-12-08): blocking, fixed: a moved end said nothing of the walls joined to it (now carried: ends at its node, ends standing on it); fixed: the 3D view following a drag each frame against the plan (now when it ends), a cleanup per level against the plan's one undo (now every level, one entry), the floor slab outside a level's snapshot, the snapping order and the steps' origin, what a refused drag frame shows, a room's inside as a handle (no longer), what a tap inside walls makes, the tools (Floor added; the panel, Delete, Duplicate and the cleanup placed), roofs, roof windows and panels (only removed whole; D-005's parametric panels corrected), `validate`'s gaps (it grows at 4b), the history's memory (about 11 MB at most, measured at 4b), options and reasons missing (levels by identifier, new issues only, 200 edits, the selection in the app, the steps, a grid), the claim that textures are built once per project (they are built at every change today: fixed at 4b), the relation to the plan, which goes at the step's close; remarks taken: the reach's figures, issues as a multiset, a drag's cancel, undo and saving, an opening's move and a typed length, the header's "initial", the glossary's handle. |

## Corrected

* D-005 said parametric panels come with step 4; step 4 leaves panels as imported, removed only whole (lot 4a,
  D-005 R-new-panels; roadmap, later).
* The step's plan, at 4a's review: 4b also grows `validate`, carries joins with a moved end and builds the textures
  once per project, not at each edit; 4e's Select tool says what a drag moves; 4i gains the Floor tool and what a tap
  in a room makes.

## Measured

* What an edit costs on the user's project (lot 4a's spike, natively, release build): the model 87 KB of JSON in
  all over 5 levels, the largest level 27 KB (27 walls, 12 openings); a level cloned in 3 µs at most, the whole
  project in 10 µs; the largest level's plan drawn in 0.6 ms and its solids built in 1.9 ms, the other levels'
  under 0.5 ms.
