# Step 3 — the 3D view

Plan: [etape-3-3d-view.md](../etape-3-3d-view.md), while the step is open.

## Done

| Lot | Change | Content |
|---|---|---|
| 3a — 3D geometry and rendering | its own change | D-008 adopted: meshes derived in `h3d-core` (a `solid` module) per level, each part tagged by its element and its surface; walls built face by face from their joined footprints, openings cut in the wall's plane with `i_overlay` and closed by their reveals; slabs extruded with their voids, roofs from their imported faces; meshes read with `gltf`; our pipeline drawing into its own multisampled targets, a colour per vertex, lit; picking by a ray in the core; orbit and walk cameras; the storey chosen and those below shown (a default, to confirm at 3b). Glossary: reveal, sill and head, solid, surface, orbit and walk cameras. See Measured for the spike. **Review** (a fresh Claude Code subagent, `docs/plan/review.md`): no blocking finding; fixed: the storeys shown and the walk's controls on the iPad marked as defaults until the user answers (3b, 3g), not as settled; why `gltf` narrowed to what our Blender exports use; the separate canvas's rejection stated; openings clipped to the stretch of axis both faces cover, placed on a face by their distance along the axis; one draw per level made consistent; the done lot dropped from `PLAN.md`; the depth target multisampled too, the vertex colour RGBA8 in sRGB, where a part's colour comes from, the ray's cost an estimate, units of the spike in KiB, slab openings through the storey's own floor, the selection drawn as a second pass, walls without a footprint; glossary: reveal no longer « tableau » (the jamb's), solid closed only for walls and slabs, surface added |

## Measured

* `gltf` 1.4.1 without its default features (lot 3a's spike): the user's project's 11 meshes, as the importer writes
  them, read whole (22 261 triangles, 853 KiB of `.glb`); the web build's wasm 6413 KiB raw, 2484 KiB with
  `gzip -9` without it, 6632 KiB and 2549 KiB with it (+219 KiB raw, +3.4 %; +65 KiB compressed, +2.6 %).
