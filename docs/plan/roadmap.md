# Roadmap

The steps after step 0, in more detail than `PLAN.md`, the open questions, and the reserves still open from
reviews, under the step that will treat them (`AGENTS.md`). A step gets its own plan
(`docs/plan/etape-N-*.md`) when it opens.

## Steps

| Step | Expected content | Depends on |
|---|---|---|
| 4 — editing | open, [its plan](etape-4-editing.md): tools for walls, rooms, openings, furniture; the settings (door and window convention, keyboard layout) kept from one session to the next, on the tablet too; frame times on the iPad view by view (each storey, the site, the walk) with their p95, at the next measurement there (a reserve from 3i's review); corrections by hand of what the import gives loosely (floors and slab openings, walls' footprints), the data model made more robust where it needs to be; snapping; undo/redo as model commands; save/open; tablet storage (OPFS or a wrapped build), keeping the doors and windows corrected by hand at 2d (the windows that slide among them: neither LH3D's symbols nor its meshes tell them, a reserve from 2d and 3e); a cleanup of imported walls (ends snapped together, duplicates merged, walls nearly in line aligned), so that each wall's footprint is a plain shape, not only their union; reserves from 4c's review: macOS's ⌘Q quits without asking about unsaved changes (winit sends no close request: an own menu, or `applicationShouldTerminate`), two tabs editing one project kept in a browser (the last to write wins); reserves from step 3 routed at 4d's review: a panel's face not checked as a simple polygon (3l), the 3D view's rectangle written out in two UI tests (3g); from 4e's review: a wall moved whole snaps by one end, lifting its other end off the wall it stood on (its ends to slide along the walls they stand on); from the user's check of 4f: the rear façade of the user's project wants more than the cleanup does, to look at with them; from 4h's review: an edit refused by `validate` names the element by a short identifier the user never saw, where a plain sentence would do; from 4l, at the user's next measurement on the iPad: the frame times view by view with their 95th percentile, an edit's redraw times, what the floors and slab openings needed, and 4k's reading of LH3D's texture transforms by eye on the build after its correction (the solar panels' cells, the walls', the roof); from 4j's review: an object's copy placed beside it without looking where it lands (through a wall, out of the house), no guide drawn when an object stands on a wall's face, heights below the floor not typed; from 4p's second review: a wall's solid comes out open when an opening's cut has an edge a few micrometres (1 to 8 µm) from a footprint's edge (an opening ending that far short of a joint between walls in line, or reaching that far into a neighbour's outer face; LH3D's noise is of that order), the bands' booleans then leaving slivers: snap a cut's points onto the footprint's edges within about 10 µm before the booleans; a wall with a sloping top left open when an opening's sill or head lies within `SAME_HEIGHT` of its lowest top without being on it (`half` in `solid/wall.rs` then gives no half-plane, and the sloping prism's end side is skipped while its bottom and lid stay): such a height snapped to the lowest top, with a test drawing it (a reserve from the review of the hotfix keeping a micrometre band edge's side); from the review of saving on demand (outside a step): on the iPad by eye, the projects kept before listed with "date unknown", opened, saved, then dated; a tab closed or reloaded with changes not saved (whether Safari asks); a rename and a removal of several in the real `IndexedDB`; no test yet of a failed keeping answered while a later Save first is under way (the question's follow-up kept) | 2, 3 |
| 6 — drawings | sheets with scale (1/50, 1/100), title block, dimensions, bound to the elements they measure (D-005's bindings, stale after an edit at step 4, D-009); plan, elevation and section by cutting the 3D model with a plane; PDF, SVG and DXF export | 2, 3 |
| 7 — technical networks | per-network graph (nodes, runs, fixtures with type), drawn in plan with standard symbols and in 3D; filters per network. Documents the existing first; attributes (diameter, cable section, slope) kept open to later sizing and checks (NF C 15-100, drainage slopes) | 4, 6 |
| 8 — located notes | notes anchored to a point or element, with text, date and photos (camera on the iPad); listed and shown as pins in plan and 3D | 4 |
| 9 — modelling from scratch | open, [its plan](etape-9-modelling-from-scratch.md), worked before steps 6 to 8 (9d awaits the user's reproduction saved as a `.h3d` and its extension's walls copied into `projects/expectations.toml`, for `the_user_s_extension_redrawn_is_enclosed` to run, a reserve from 9d's review): a project modelled in home3d alone (new project, storeys, underlays, roofs, stairs, materials, annotations), drawing and selection made precise, in lines for parallel agents; asked by the user since: split-level floors (a room's floor a riser above or below its storey's, 9x; several steps within a storey, a half storey, later), underlays placed by matching points with the storey below seen through (9j); reserves treated there: from the review of the alignment with the storey below, rooms and floor slabs staying as drawn when a wall lines up; from 4u's and 4w's reviews, the edit mode's tools in a narrow plan | 4, 5 |
| when public | publish the web build over HTTPS on GitHub Pages (WebGPU on the iPad), with a deploy workflow run by hand | D-002 |
| to decide | the site's terrain (its ground, grass) and LH3D's paths (`PathBasedBlock`: paved drives and walks, skipped by the importer), seen in LH3D's 3D view of the user's project | 1, 3 |
| after 5 — the asset library | the reserves step 5 left open: from 4k's review: LH3D's per-element `materialTransforms` on meshes' parts (what a scale of 0.01 means there), and the pivot of a slot's turn and shift (the element's, not the project's origin?); from 5i: the 11 textured mesh slots of the user's project whose `materialTransforms` differ from their material's tile, and the pivot of a slot's turn and shift, read once compared by eye with LH3D (the 0.01 scales are on materials without a texture, `docs/lh3d-format.md`); from 5m's review: detailed exports not checked against their sources (one built before a change, or of an asset removed, is used as it is); from 5n: the 3D view's texture array has layers of 256 pixels square, where the detailed assets' baked pictures are 1024 (a larger layer, or a second array, for the native app); from 5k's review: a way to forget an asset kept (natively and in a browser), short of clearing the site's data, and to see which of two kept files of one name wins | 0e; from 5j: the detailed assets by eye in the native app, and frame times on the iPad with the catalogue's objects placed, not reported | 5 |
| later | a Sweet Home 3D (`.sh3d`) importer and its free furniture libraries, licences permitting (`docs/research/similar-projects.md`); network sizing and checks; sun study (the project's latitude and orientation are in the LH3D file); renders; IFC export (not requested) | — |

## Framing answers (2026-12-07)

| Topic | Answer | Recorded in |
|---|---|---|
| Tablet | iPad, Safari first | D-002 |
| Storage on the tablet | browser storage, import and export of the bundle; no server; offline | D-002 |
| UI stack | spike between Bevy and `egui` + own `wgpu` renderer (lot 0c) | D-002 |
| Live Home 3D | one-shot, one-way import | D-003 |
| Technical networks | document the existing first, sizing later | step 7 |
| 2D outputs | PDF to scale, SVG, DXF | step 6 |
| Photos | a few dozen per project, single user | D-003 |
| Repository | public on GitHub, MIT OR Apache-2.0 | `README.md` |
| Bundles across versions (2026-12-07) | the data model may change for robustness; reading older `.h3d` bundles is not a goal; superseded at 4c (2026-12-08): from schema 3, every later version reads them | D-003, R2 |

## Open questions to the user

* **Drawings**: French drawing conventions to follow (line weights, symbols, title block)? To ask at step 6.
* **LH3D**: which imported objects matter most (furniture, materials and textures, terrain, cars, lights)? To ask at
  step 1.
* **Step 9**: underlays from a PDF now, or later (a PDF renderer in the wasm build)?
* **A level is not one floor** (asked by the user, 2026-12-09, to brainstorm with them when the time comes): partial
  floors within a level (split levels of several steps, mezzanines, landings) joined by stairs, even of one step. 9x's
  floor offset per room covers one riser between rooms; the general model (several floors per level, each with its
  height and outline, and stairs between floors rather than between storeys) is to be designed with the user before
  9x's offset is generalised, and 9h's schema should not close the door on it.
