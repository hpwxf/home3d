# D-003 — Native project format and Live Home 3D import

| | |
|---|---|
| **Identifier** | D-003 |
| **Date** | 2026-12-16 (last revision, [R-new-compared](#r-new-compared)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Changes** | the change recording the framing answers; bundles kept readable, at 4c ([R2](#r2)); stairs parametric, their void derived, at 9h ([R3](#r3)); LH3D's roofs generated where they come out alike, at 11c ([R-new-compared](#r-new-compared)) |
| **Relations** | D-002 (the stack that reads it, the storage on the tablet); `docs/lh3d-format.md` (the observed LH3D format) |

## 1. Context

The user's house exists as a Live Home 3D project (`.lhzd`) that must be recovered. The tool also needs what LH3D
cannot hold: technical networks, located notes with photos, drawing sheets. The LH3D format has no public
specification: a zip with a serialised object tree (`project.xml`, serialisation version 335), Ogre-Next binary meshes
and HLMS JSON materials (`docs/lh3d-format.md`).

The import is needed once: after it, the house is edited in `home3d` only. A project holds a few dozen photos, for a
single user ([R1](#r1)).

From step 4 the user corrects and edits their house in `home3d` and saves it ([R2](#r2)): their
bundles then hold work that no re-import gives back. Until then the model's schema changed freely, an older bundle
refused with a request to import its LH3D project again (D-005, R4).

From step 9 stairs are drawn in home3d ([R3](#r3)): a stair opens the slab of the storey it reaches, which LH3D's
projects hold as a slab opening drawn by hand.

## 2. Options considered

**Native format:**

* **Keep `.lhzd`**: no converter, but an undocumented format we do not control, with nowhere to put networks and
  notes, and Ogre meshes to read and write.
* **An own bundle**: a zip holding a versioned JSON model (`serde`), glTF binary meshes (`.glb`), images and photos.
  Diffable model, standard meshes, readable by other tools.
* **SQLite**: transactional, incremental saves, good for many photos; opaque to diff, heavier in wasm.
* **IFC** (the BIM standard: storeys, walls, openings, MEP distribution systems): rich and interoperable, but a very
  large schema for a native editing format.

**Bundles across versions** ([R2](#r2)):

* each schema reads only its own bundles, an older one imported again from LH3D;
* **every later version reads the bundles of a schema kept**, a change of schema adding fields with defaults or
  migrating the schema before.

**Converter direction:**

* one-way import, LH3D → native;
* round trip, native ↔ LH3D.

## 3. Decision

* **An own bundle**: a zip holding a versioned JSON model with stable UUIDs, `.glb` meshes, images and photos.
  The model is parametric: walls, openings, slabs, roofs and stairs are stored as parameters, their geometry
  computed; a stair's void in the slab above is part of that geometry, never stored ([R3](#r3)).
* **A one-way importer** from `.lhzd`, in its own crate, also available as a command-line converter; the model's
  structure first (storeys, walls, slabs, openings, roofs, furniture placements), then meshes (Ogre-Next → glTF) and
  materials ([R1](#r1)). What LH3D computed from parameters it also gives is compared with what home3d derives
  from them, and dropped when alike: a roof's faces ([R-new-compared](#r-new-compared)).
* **No IFC** for now; it is not a requested output ([R1](#r1)).
* **Bundles kept readable** ([R2](#r2)): from schema 3, every later version of `home3d` reads every
  schema's bundles. A change of schema adds fields with defaults or migrates the schema before it; a synthetic
  bundle of each schema is committed and read by a test. Bundles of schemas 1 and 2, before the user saved any work,
  are still refused.

## 4. Why

* **An own bundle rather than `.lhzd`.** LH3D's format is undocumented, cannot hold networks or notes, and its
  meshes are in Ogre-Next's private serialisation.
* **A zip of JSON rather than SQLite** ([R1](#r1)). A few dozen photos rewrite in a fraction of a second; JSON diffs
  and reads in any tool, and stays light in wasm.
* **A zip of JSON rather than IFC.** IFC's schema is far larger than what the editor needs, and nobody asked for it.
* **A stair's void derived rather than stored** ([R3](#r3)). Stored, it would go stale when the stair moves or
  turns, as every stored geometry would; a slab opening drawn by hand stays for the voids that are no stair's, and
  for LH3D's imported ones.
* **Bundles kept readable rather than one schema at a time** ([R2](#r2)). Once the house lives in
  `home3d`, a refused bundle would lose the user's corrections; re-importing gives back only LH3D's state.
* **One-way rather than a round trip** ([R1](#r1)). The user stops using LH3D after the import; writing an
  undocumented format would be cost with no use.

## 5. What would change our mind

* Projects with hundreds of photos, or saves that become slow on the iPad: SQLite, or a bundle with incremental
  writes.
* An architect or a tool that only reads IFC: add an IFC export, not a change of native format.
* Migrations piling up beyond what a test per schema keeps honest: a schema rewritten once, with a converter for the
  user's bundles.

## Revisions

<a id="r0"></a>
### R0 — 2026-12-07

Proposed at the opening of the repository, after reading the user's `.lhzd`.

<a id="r1"></a>
### R1 — 2026-12-07

Adopted on the user's framing answers: the import is one-shot, a project holds a few dozen photos for a single user,
IFC is not requested.

<a id="r2"></a>
### R2 — 2026-12-08

Lot 4c: the user saves their corrected house from now on, in the browser's storage on the iPad and as files on the
desktop. Reading older bundles, not a goal while the house lived in LH3D (the framing answer of 2026-12-07, D-005
R4), becomes one from schema 3, the schema in force when saving arrives: a later schema reads it, and a synthetic
bundle per schema is read by a test.

<a id="r3"></a>
### R3 — 2026-12-09

Lot 9h, schema 7 (D-005): stairs join the parametric elements, and the void a stair opens in the slab of the storey
it reaches is derived from it, never stored as a slab opening. The schema's synthetic bundle is committed and read by
the test of every schema's bundle, as R2 asks.

<a id="r-new-compared"></a>
### R-new-compared — 2026-12-16

Lot 11c (D-005): the importer generates a roof from its parameters when the result lies on LH3D's faces, and drops
them; it keeps them, as an imported shape, otherwise. The parametric model is the import's aim; LH3D's computed
geometry is a check of it rather than a second truth.
