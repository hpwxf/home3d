# D-004 — Asset pipeline: Blender sources, headless exports to glTF, a manifest checked without Blender

| | |
|---|---|
| **Identifier** | D-004 |
| **Date** | 2026-12-07 (initial, [R0](#r0)) |
| **Author** | Pascal Havé |
| **Status** | adopted |
| **Changes** | lot 0e |
| **Relations** | D-001 (every Blender asset keeps its source); D-002 (Blender also renders the photorealistic images); D-003 (`.glb` meshes in the bundle) |

## 1. Context

The tool needs 3D objects of its own: doors, windows, sockets, switches, sanitary fixtures, furniture. Live Home 3D's
library cannot be redistributed. The user asked that they be modelled with Blender, installed locally, always keeping
the source they are built from so that they can be changed later. The app reads glTF (D-003). CI has no Blender, and
contributors may not have it either.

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

## 3. Decision

* **An asset is a directory `assets/src/<name>/`** holding its source: `build.py`, a script that builds the object
  through Blender's API, and, when the object is modelled by hand, `<name>.blend`, which `build.py` then opens and
  exports. Code that several assets share is in `assets/src/_lib/`.
* **Scripts first**: an object regular enough to describe in code is a script, parametric where useful; a `.blend`
  is kept for what is not.
* **Exports are tracked**, as `assets/<name>.glb` (glTF binary), so that building and testing the app needs no
  Blender.
* **`cargo xtask assets [<name>…]`** runs Blender headless (`--background --factory-startup`) on each source and
  rewrites the manifest `assets/MANIFEST`: one line per asset with the hash of its sources, the shared code included,
  and the Blender version that exported it.
* **A test compares the manifest with the sources** (`cargo test`, so CI): an edited source without a new export, an
  export without a source, or a source without an export fails it. The hash is FNV-1a 64-bit, enough to notice a
  change; it is not a security measure.
* **Conventions of an export**: metres; the model's `z` up in Blender, glTF's `y` up in the file (the exporter
  converts, the app converts back at load); origin on the floor at the object's insertion point; materials named for
  their role (`frame`, `leaf`, `handle`) so the app can override them.
* **Blender is found** through `BLENDER`, then `blender` on the `PATH`, then the macOS application bundle.

## 4. Why

* **Scripts rather than `.blend` files only.** A script diffs and reviews in a pull request, takes parameters (one
  door script gives every door width), and survives Blender versions better than a binary file. A `.blend` stays
  possible because some objects are not worth describing in code.
* **Tracked exports rather than built ones.** Blender is a large, interactive install: requiring it for every build
  and in CI would cost more than a few hundred kilobytes of `.glb` in the repository.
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
