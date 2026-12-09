# D-004 — Asset pipeline: Blender sources, headless exports to glTF, a manifest checked without Blender

| | |
|---|---|
| **Identifier** | D-004 |
| **Date** | 2026-12-09 (last revision, [R-new-detail](#r-new-detail)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Changes** | lot 0e; exports in a tree of categories, describing themselves, with a picture, at 5a ([R-new-library](#r-new-library)); a detailed export built locally, textured, at 5m and 5n ([R-new-detail](#r-new-detail)) |
| **Relations** | D-001 (every Blender asset keeps its source); D-002 (Blender also renders the photorealistic images); D-003 (`.glb` meshes in the bundle); D-new-asset-library (the library the exports make, and how the app holds it) |

## 1. Context

The tool needs 3D objects of its own: doors, windows, sockets, switches, sanitary fixtures, furniture. Live Home 3D's
library cannot be redistributed. The user asked that they be modelled with Blender, installed locally, always keeping
the source they are built from so that they can be changed later. The app reads glTF (D-003). CI has no Blender, and
contributors may not have it either.

At step 5 ([R-new-library](#r-new-library)) the exports become a library the app reads as it is (D-new-asset-library):
its categories, each asset's label and placement, and a picture for the catalogue.

## 2. Options considered

**What the source of an asset is:**

* a `.blend` file modelled by hand, with a small export script;
* a Python script that builds the object from nothing through Blender's API, parametric where it helps (a door's
  width and height);
* both, by asset: a script when the object is regular, a `.blend` when it is sculpted or too irregular to describe in
  code.

**Whether exports are tracked:**

* exports generated at build time: every build, and CI, needs Blender;
* exports tracked next to their sources: builds need no Blender, but an export can fall behind its source.

**How a stale export is caught:**

* not at all: trust the contributor;
* re-export in CI: needs Blender there;
* a manifest of source hashes, written by each export, compared with the sources by a test that needs no Blender.

**How exports are laid out** ([R-new-library](#r-new-library)):

* flat, `assets/<name>.glb`: simple, but the catalogue's categories would need a file of their own;
* in a tree of categories mirroring the sources' tree: the folders are the categories, as in any library the user
  fills (D-new-asset-library).

## 3. Decision

* **An asset is a directory `assets/src/<category>/…/<name>/`** ([R-new-library](#r-new-library)) holding its source: `build.py`, a script that builds the object
  through Blender's API, and, when the object is modelled by hand, `<name>.blend`, which `build.py` then opens and
  exports. Code that several assets share is in `assets/src/_lib/`.
* **Scripts first**: an object regular enough to describe in code is a script, parametric where useful; a `.blend`
  is kept for what is not.
* **Exports are tracked**, as `assets/<category>/…/<name>.glb` (glTF binary), so that building and testing the app
  needs no Blender: the export's folders are its source's below `assets/src/` ([R-new-library](#r-new-library)). The
  tree of `assets/` is a library as D-new-asset-library reads one, `src/` and `MANIFEST` ignored. An asset's name,
  its folder's, is unique across the tree.
* **An export describes itself** ([R-new-library](#r-new-library)): `build.py` sets the scene's custom properties
  under `home3d` (kind, label, placement, plan symbol, former names), exported as the glTF scene's `extras`; a door
  or window is a kit, each part's role the prefix of its object's name before its first `_` or `.`.
* **A picture of each asset**, `<name>.png` beside its export, rendered by Blender in the same run
  ([R-new-library](#r-new-library)).
* **`cargo xtask assets [<name>…]`** runs Blender headless (`--background --factory-startup`) on each source and
  rewrites the manifest `assets/MANIFEST`: one line per asset with the hash of its sources, the shared code included,
  and the Blender version that exported it.
* **A test compares the manifest with the sources** (`cargo test`, so CI): an edited source without a new export, an
  export without a source, or a source without an export or its picture fails it. The hash is FNV-1a 64-bit, enough
  to notice a change; it is not a security measure.
* **Conventions of an export**: metres; the model's `z` up in Blender, glTF's `y` up in the file (the exporter
  converts, the app converts back at load); an object stands by its bounds' bottom centre, its origin ignored
  (D-new-asset-library), its front facing `-y` (Blender's front view, the pictures' side), a kit's origin on the
  floor at the opening's middle, the kit lying in the `x`-`z` plane ([R-new-library](#r-new-library)); materials
  named for their role (`frame`, `leaf`, `handle`) so the app can
  override them.
* **A level of detail** ([R-new-detail](#r-new-detail)): `build.py` takes `--detail low` (the default, what is
  committed) or `high`; `cargo xtask assets --detail [<name>…]` exports the high level into `assets-hd/<category>/…/
  <name>.glb`, ignored by git, its picture beside it rendered textured, no manifest line, built again by hand when a
  source changes; at that level the script builds the low level first and fits the high one onto its bounds
  (`build_matched`), both of one size, then bakes the procedural materials its roles name (`_lib/h3d_bake.py`: wood,
  fabric, bark, stone, water, foliage) with Cycles into pictures the export embeds, each material's objects joined
  and unfolded first; a kit is left unbaked, its parts' names being its roles.
* **Blender is found** through `BLENDER`, then `blender` on the `PATH`, then the macOS application bundle.

## 4. Why

* **Scripts rather than `.blend` files only.** A script diffs and reviews in a pull request, takes parameters (a
  hedge's length, a car's dimensions), and survives Blender versions better than a binary file. A `.blend` stays
  possible because some objects are not worth describing in code.
* **Tracked exports rather than built ones.** Blender is a large, interactive install: requiring it for every build
  and in CI would cost more than a few hundred kilobytes of `.glb` in the repository.
* **Exports in a tree of categories rather than flat** ([R-new-library](#r-new-library)). The folders are the
  catalogue's categories, with no file to keep in step, and `assets/` reads as any library the user fills.
* **A manifest test rather than trust or a CI re-export.** It catches the one failure tracked exports invite, a
  source edited without re-exporting, with no Blender in CI.

## 5. What would change our mind

* Exports that change from one run to the next on the same source (non-deterministic exporter): compare the glTF
  content rather than accept any re-export.
* The tracked `.glb` growing past a few megabytes in total: move them to Git LFS, or build them in a CI job that has
  Blender.
* Many objects drawn by hand rather than scripted: a `.blend` library per family, with one export script.

## Revisions

<a id="r0"></a>
### R0 — 2026-12-07

Initial decision, lot 0e.

<a id="r-new-library"></a>
### R-new-library — 2026-12-09

Lot 5a: the exports become the library the app reads (D-new-asset-library). Sources and exports lie in one tree of
categories (`assets/src/<category>/…/<name>/`, `assets/<category>/…/<name>.glb`); an export describes itself in its
glTF scene's `extras` (kind, label, placement, plan symbol, former names; a kit's parts' roles by their names'
prefixes) and has a picture rendered by Blender beside it, which the manifest's test covers; an object stands by its
bounds' bottom centre, its origin ignored, its front facing `-y` (Blender's front view, the pictures' side), so that
one placed on a wall's face turns its front to the room. A tree rather than a flat directory because the folders are the catalogue's
categories, and a directory of exports the user fills is read the same way.

<a id="r-new-detail"></a>
### R-new-detail — 2026-12-09

Lot 5m: a level of detail for each script, `low` committed as before, `high` exported by `cargo xtask assets
--detail` into `assets-hd/` with its picture, ignored by git (D-new-asset-library, R1), fitted onto the low level's
bounds; its procedural materials baked by Cycles into pictures it embeds (lot 5n). No manifest for the detailed
exports: they are never committed, and are built again by hand when a source changes.
