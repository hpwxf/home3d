# D-003 — Native project format and Live Home 3D import

| | |
|---|---|
| **Identifier** | D-003 |
| **Date** | 2026-12-07 (last revision, [R1](#r1)) |
| **Author** | Pascal Havé |
| **Status** | adopted |
| **Changes** | the change recording the framing answers |
| **Relations** | D-002 (the stack that reads it, the storage on the tablet); `docs/lh3d-format.md` (the observed LH3D format) |

## 1. Context

The user's house exists as a Live Home 3D project (`.lhzd`) that must be recovered. The tool also needs what LH3D
cannot hold: technical networks, located notes with photos, drawing sheets. The LH3D format has no public
specification: a zip with a serialised object tree (`project.xml`, serialisation version 335), Ogre-Next binary meshes
and HLMS JSON materials (`docs/lh3d-format.md`).

The import is needed once: after it, the house is edited in `home3d` only. A project holds a few dozen photos, for a
single user ([R1](#r1)).

## 2. Options considered

**Native format:**

* **Keep `.lhzd`**: no converter, but an undocumented format we do not control, with nowhere to put networks and
  notes, and Ogre meshes to read and write.
* **An own bundle**: a zip holding a versioned JSON model (`serde`), glTF binary meshes (`.glb`), images and photos.
  Diffable model, standard meshes, readable by other tools.
* **SQLite**: transactional, incremental saves, good for many photos; opaque to diff, heavier in wasm.
* **IFC** (the BIM standard: storeys, walls, openings, MEP distribution systems): rich and interoperable, but a very
  large schema for a native editing format.

**Converter direction:**

* one-way import, LH3D → native;
* round trip, native ↔ LH3D.

## 3. Decision

* **An own bundle**: a zip holding a versioned JSON model with stable UUIDs, `.glb` meshes, images and photos.
  The model is parametric: walls, openings, slabs and roofs are stored as parameters, their geometry computed.
* **A one-way importer** from `.lhzd`, in its own crate, also available as a command-line converter; the model's
  structure first (storeys, walls, slabs, openings, roofs, furniture placements), then meshes (Ogre-Next → glTF) and
  materials ([R1](#r1)).
* **No IFC** for now; it is not a requested output ([R1](#r1)).

## 4. Why

* **An own bundle rather than `.lhzd`.** LH3D's format is undocumented, cannot hold networks or notes, and its
  meshes are in Ogre-Next's private serialisation.
* **A zip of JSON rather than SQLite** ([R1](#r1)). A few dozen photos rewrite in a fraction of a second; JSON diffs
  and reads in any tool, and stays light in wasm.
* **A zip of JSON rather than IFC.** IFC's schema is far larger than what the editor needs, and nobody asked for it.
* **One-way rather than a round trip** ([R1](#r1)). The user stops using LH3D after the import; writing an
  undocumented format would be cost with no use.

## 5. What would change our mind

* Projects with hundreds of photos, or saves that become slow on the iPad: SQLite, or a bundle with incremental
  writes.
* An architect or a tool that only reads IFC: add an IFC export, not a change of native format.

## Revisions

<a id="r0"></a>
### R0 — 2026-12-07

Proposed at the opening of the repository, after reading the user's `.lhzd`.

<a id="r1"></a>
### R1 — 2026-12-07

Adopted on the user's framing answers: the import is one-shot, a project holds a few dozen photos for a single user,
IFC is not requested.
