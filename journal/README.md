# Decision journal — `home3d`

A journal of ADRs (*Architecture Decision Records*): one file per architectural trade-off, with the options
rejected and what would change our mind. The format is the one of the sibling repository `../Alambic`
(its `journal/README.md`).

## What goes here

What **the goal does not settle**. The goal (model a house, view it in 2D and 3D, draw plans and sections, record
technical networks and located notes, import the existing Live Home 3D project, run on a computer and a tablet)
says what must work. It does not say the platform, the rendering stack, the file format, the data model, the asset
pipeline or the tooling policy. That is this journal's scope. A measurement goes in the step's progress file, not
here.

## Format

One file per decision, `D-NNN-english-slug.md`, in English. An entry reads in two parts:

* **the text in force** (header and fields 1 to 5): what holds today, revisions included;
* **the revisions**, at the end of the file: the history. To read the text in force alone:
  `sed '/^## Revisions/q' D-NNN-*.md`.

**Header**: identifier; date of the last revision, with a link to it; author; status (`proposed` / `adopted` /
`adopted, revised` / `abandoned`); changes; relations.

**Five fields**, all required:

1. **Context** — the question that arose, and the needs that appeared since, each with its link (`[R2](#r2)`);
2. **Options considered** — by axis of choice, at least two options per axis, with what tells them apart;
3. **Decision** — what is chosen, as it stands. A point that comes from a revision carries its link;
4. **Why** — one point per choice, in the form "X rather than Y", with the reason to reject Y;
5. **What would change our mind** — the signals still valid.

A `proposed` entry has fields 1 and 2 filled in; field 3 says what is left to settle and how (a spike, a
measurement, a question to the user). It becomes `adopted` in the change that settles it.

**Revisions**: a `## Revisions` section, one subsection per revision in date order, each preceded by an anchor
`<a id="rN"></a>`. `R0` sums up the initial decision and its date; `R1`… give the date, the lot, what changes and
why. A revision summarises; the detail stays in the version history.

**Style**: one idea per sentence; lists for procedures, rules and options; code names as they are today; the terms
of [`docs/GLOSSARY.md`](../docs/GLOSSARY.md). An entry does not say who proposed what; a reason absent from the
record is not invented.

## Precedence rule

An entry is committed **before or with** the code it describes, as the first file of that change. If the
implementation deviates from a recorded decision, the entry is **revised**, never replaced.

Numbers are given on landing (D-001, R6). On a parallel line, a new entry is `D-new-<slug>.md`, its
identifier `D-new-<slug>`; a new revision of an entry already on `master` is `R-new-<word>`, anchored
`<a id="r-new-<word>"></a>`, the word unique in the tree; a slug or a word is lowercase ASCII letters, digits and
`-`. `cargo xtask adr land` numbers them on the rebased line, before it lands: entries after the last on `master`,
in the order of this index; revisions after their entry's last. Numbers on `master` run from D-001 without gap,
and are never reassigned. A line's revisions of one entry that go back and forth on the same points are merged into
one before it lands; distinct points stay apart.

## Index

Each line describes the decision in force, not its history.

| ID | Decision | Status |
|---|---|---|
| [D-001](D-001-repository-conventions.md) | repository conventions: `AGENTS.md` as the single agent guide, `PLAN.md` as a slim index, the journal, everything in English, `jj` colocated with git, personal data out of the repository and checked against a term list, definition of done with acceptance tests written first and a fresh review per lot (reviews outside a step in their last commit message, open reserves in the roadmap, corrections said in the progress file), parallel lines (branches, wherever worked) read from the repository, not recorded on `master`; ADRs named provisionally on a line and numbered on landing | adopted, revised |
| [D-002](D-002-platform-and-rendering-stack.md) | platform and rendering stack: a UI-agnostic Rust core, web first through WebAssembly, Safari on iPad as the reference, browser storage (`IndexedDB`: a project kept on demand, or after each edit with autosave on; its model at each keeping, its bundle when its files change, the date it was saved; several removed or one renamed in a window) with bundle import and export, files saved on the desktop, the settings in eframe's storage; `egui`/`eframe` with an own `wgpu` renderer (WebGPU, WebGL2 fallback); hosted over HTTPS; photorealism through Blender; one app crate over a `Platform` trait, native extras never required to edit a project; no native iPad app for now; the assets the user imports kept beside the projects, natively also a directory of them | adopted, revised |
| [D-003](D-003-native-format-and-lh3d-import.md) | an own project format (zip bundle, versioned JSON model, glTF meshes, photos), its bundles read by every later version from schema 3; a stair's void derived, not stored; a one-way Live Home 3D importer; no IFC | adopted, revised |
| [D-004](D-004-asset-pipeline-blender.md) | asset pipeline: a source per asset in `assets/src/<category>/…/<name>/` (a `build.py` building it through Blender's API, a `.blend` only when modelled by hand), tracked `.glb` exports in a tree of categories, each describing itself in its glTF `extras`, with a picture rendered by Blender, `cargo xtask assets` running Blender headless, a detailed level built locally into `assets-hd/` (`--detail`), a manifest of source hashes (each asset's own and the shared modules it imports) checked by a test without Blender, the same source exporting the same bytes | adopted, revised |
| [D-005](D-005-domain-model.md) | the domain model: a site level and storeys holding parametric elements (walls, openings with their leaves: count, sliding or sectional, hinge side and swing, and their filling's mesh in the opening's frame, mirrored to the hanging set, rooms as polygons with a floor offset for split levels, slab openings, roofs with each side's materials and panel layout, stairs straight, L or U, each riser climbing 13 to 22 cm, free texts, measurements, underlays, objects, a library mesh scaled onto its box), heights measured from the floor an element stands on (a room's floor out to its walls' faces, a doorway at its higher side, the door from it; a window from its lower side, outdoors none), a sectional leaf running up to the face it opens to, metres in `f64`, UUIDs kept from LH3D; joins, areas and meshes derived; roofs generated from their outline and sides, an imported roof's faces kept until it is edited, a roof made in home3d on its storey's top, a side's slope frame from its stored edge; the model and bundle in `h3d-core`, the LH3D importer on bytes in `h3d-lh3d`; an element's own texture transform a variant of its material | adopted, revised |
| [D-006](D-006-code-conventions.md) | code conventions enforced by tools: workspace lints with `#[expect(…, reason)]` (no outer `#[allow]`, no `unwrap` outside tests, `unsafe` denied), `cargo xtask arch` (UI-free core, `cfg(target_arch)` confined, a personal-data guard), `cargo xtask adr` checking the journal's numbers and numbering provisional ADR identifiers, rules on the repository split by hermeticity (also a test on the tree, or a command only), one definition of done checked against its copies (`--locked`, `cargo machete`, a workflow reader refusing what changes a step), `thiserror` in libraries and `anyhow` in binaries, `proptest` and `insta` in tests, no state in `AGENTS.md` | adopted, revised |
| [D-007](D-007-plan-geometry-and-drawing.md) | plan geometry and drawing: derived in `h3d-core` (`plan`) as a drawing of primitives (fills with their triangles, lines, arcs, text, underlay pictures; sizes in metres or output points) tagged by layer and element; wall joins derived per node (L, Y, X, T) by the rules LH3D applies, measured against its corners; booleans with `i_overlay`, triangles with `i_triangle`; room labels at the pole of inaccessibility; a split level's risers as heavier lines; free texts sized in metres, selected by the box their letters take; door and window symbols, French by default or LH3D's look, a sectional door's leaf and, dashed, where it lies open; stairs drawn whole, their risers and way up; identifiers drawn on demand; the app paints with egui, underlays decoded by `image`; files through the `Platform` trait with `rfd` and drag and drop | adopted, revised |
| [D-008](D-008-3d-geometry-and-rendering.md) | 3D geometry and rendering: meshes derived in `h3d-core` (`solid`) per level, tagged by element and surface; walls built from their joined footprints in horizontal bands, cut by every opening crossing them as the plan is; slabs extruded, less their slab openings and the voids of the stairs reaching them, roofs from their imported faces until edited, else generated over convex outlines or outlines of right angles; stairs as waist flights and landings climbing to the next storey's floor; a split level's slab in pieces of one height, risers before its steps, openings and objects raised by their floor, cut by the windows on their slopes; meshes read with `gltf`; our `wgpu` pipeline drawing into its own multisampled targets, lit, a colour per vertex, within WebGL2; picking by a ray in the core, each part naming the surface its material dresses; orbit and walk cameras; the storey chosen and those below shown (every level from the site), as the user chose, until each level's eye in 3D says otherwise | adopted, revised |
| [D-009](D-009-editing.md) | editing the model: an edit a value in the core (`h3d_core::edit`) applied with its consequences to the levels it names, refused when it adds an issue; undo and redo by snapshots of the levels changed (every storey for an edit of the storeys), the materials' table and imported pictures outside the history; a drag one previewed edit; a moved wall carrying the walls joined to it and its openings, rooms, slab openings and floor slabs following the walls whose faces they lie on, measurements keeping their points; the storeys above following a storey's top; elements copied to another level with fresh identifiers; one surface's material set; roofs edited whole; hidden marks and layers as edits; underlays placed by two points; only the levels changed derived again; snapping in the core to points, then lines, then steps, naming what it took, a forced direction first; the selection the app's, a set; an edit mode in the plan with its tools (as built in `docs/ui.md`); the cleanup of imported walls and a storey's walls aligned with the storey below (outer face else axis, within 5 cm and 2°, the rest squared to its frame) as edits on demand | adopted, revised |
| [D-010](D-010-menus.md) | the app's layout: a menu bar over the views (File, Edit, View, Level, Undo and Redo, home3d's name a link to its repository), the side panel kept for the project's state, the tool's settings and the selection, its fields in fixed places under a header of a fixed height, folding to its triangle, the settings in a modal window, the projects kept managed in a window, the element list, diagnostics, import report and materials' picker in windows; the edit mode a panel floating over the plan, its tools unfolding sideways in two rows, over what lies beside a plan too narrow or short for them, Align with below shown with a wall selected upstairs; a status bar saying what the last action did and what to do, a choice whose effect the plan does not show also said under it; the views chosen by icons on the menu bar, a divider between them; File > New, Import underlay… from the Level menu, the plan's framing kept per level; a Storeys window from the View menu, each level with an eye for the plan and one for 3D following the level shown until tapped, its underlays listed under it; Add and Select on the edit mode's first row, the kinds under them; the element list's window resized; the walls see-through in the edit mode, a setting | adopted, revised |
| [D-011](D-011-asset-library.md) | the asset library: a directory tree of `.glb` exports describing themselves (kind, label, placement, plan symbol in the glTF `extras`), named by their stem and kept forever; a few embedded within 1 MiB, the others imported on demand from the disk and kept (natively also a directory read in place), a project carrying a copy of those it uses, that copy first when a name is in several sources; objects standing by their bounds' bottom centre; doors and windows with no asset assembled by the core from implied Blender kits (a sectional door's sections repeated to its height, a roof window to its size on the slope), LH3D's meshes mirrored for their hanging; library meshes scaled onto their box; LH3D's tree sprites imported as trees; a detailed level built locally for the native app, standing in for the low one | adopted, revised |
| [D-012](D-012-build-id.md) | the build identifier: the short commit hash, `-dirty` when tracked files differ from it, read with the `git` binary by a host crate `h3d-buildinfo` without dependencies, from the build scripts of `h3d-app` and `h3d-cli`, shown beside the version in the menu bar and by `home3d --version`; empty outside the workspace's own checkout or without `git`, imposed by `H3D_BUILD_ID` when set; the core free of it | adopted |
| [D-013](D-013-layers.md) | layers of the project's own: named, shared by every level, at least one (Main); each element on one through a map on its level, the first by default; their edits, what an edit adds put on the layer chosen as one edit; their eyes in plan and in 3D in the Storeys window, the views' choice for the session; an element's layer set in the side panel | adopted |
| [D-014](D-014-drawings.md) | drawings for print: sheets made at export from a view, a scale and a paper, never stored, as a drawing in paper space with a frame and a title block; a print style of ISO 128's pens; a level's plan, sections cut from the solids by a vertical plane, elevations, beyond the cut in the painter's order; the façades' chained dimensions generated; SVG and PDF (`krilla`, a font embedded) written by `h3d-print`; File > Export drawing… with a preview, section lines placed for the session | adopted, revised |
| [D-015](D-015-releases.md) | releases: a tag `vX.Y.Z` on `master`, equal to the workspace's version, builds the web bundle in `release.yml`, attaches it zipped to a GitHub release and deploys it to GitHub Pages; no native builds; CI's success on the commit checked, not replayed | adopted |
| [D-016](D-016-web-compatibility.md) | the browsers the web build claims: a minimum per browser estimated from the build's own requirements (WebAssembly features, JavaScript and Web APIs called unguarded, CSS without a fallback, WebGL2) against published tables, two minimums when one function alone needs more (to start and edit, for everything), the glue's imports kept as a list to compare with, apart from the versions confirmed by runs recorded with their build; all in `docs/web-compatibility.md`, the minimums near the top of the README; estimated again in the change that may move it | adopted |
| [D-new-localisation](D-new-localisation.md) | the app's text in the user's language: Fluent messages in a UI-free crate `h3d-l10n`, packs from text (English and French embedded), English the fallback message by message, readable identifiers through `t!`, the language the thread's; the setting automatic (the platform's preferred languages) or a language tag; identifiers and arguments checked on the tree by `cargo xtask arch`; packs fetched on demand later | adopted |
