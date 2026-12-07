# D-003 — Native project format and Live Home 3D import

| | |
|---|---|
| **Identifier** | D-003 |
| **Date** | 2026-12-07 (initial, [R0](#r0)) |
| **Author** | Pascal Havé |
| **Status** | proposed |
| **Changes** | — |
| **Relations** | D-002 (the stack that reads it); `docs/lh3d-format.md` (the observed LH3D format) |

## 1. Context

The user's house exists as a Live Home 3D project (`.lhzd`) that must be recovered. The tool also needs what LH3D
cannot hold: technical networks, located notes with photos, drawing sheets. The LH3D format has no public
specification: a zip with a serialised object tree (`project.xml`, serialisation version 335), Ogre-Next binary meshes
and HLMS JSON materials (`docs/lh3d-format.md`).

## 2. Options considered

**Native format:**

* **Keep `.lhzd`**: no converter, but an undocumented format we do not control, with nowhere to put networks and
  notes, and Ogre meshes to read and write.
* **An own bundle**: a zip holding a versioned JSON model (`serde`), glTF binary meshes (`.glb`), images and photos.
  Diffable model, standard meshes, readable by other tools.
* **SQLite**: transactional, incremental saves, good for many photos; opaque to diff, heavier in wasm.
* **IFC** (the BIM standard: storeys, walls, openings, MEP distribution systems): rich and interoperable, but a very
  large schema for a native editing format; better as an export.

**Converter direction:**

* one-way import, LH3D → native;
* round trip, native ↔ LH3D.

## 3. Decision

Proposed, to settle at step 1:

* **An own bundle** (zip, versioned JSON model with stable UUIDs, `.glb` meshes, images), parametric: walls,
  openings, slabs, roofs are stored as parameters, their geometry computed.
* **A one-way importer** from `.lhzd`, in its own crate, also available as a command-line converter; the model's
  structure first (storeys, walls, slabs, openings, roofs, furniture placements), then meshes (Ogre-Next → glTF) and
  materials.
* **IFC as a later export**, not a native format.
* Open questions to the user: is a round trip to LH3D needed; how many photos per project (it decides JSON in a zip
  against SQLite).

## 4. Why

To be written when adopted.

## 5. What would change our mind

* Projects with hundreds of photos and frequent saves on a tablet: SQLite, or a bundle with incremental writes.
* A need to keep editing in LH3D in parallel: the round trip becomes required.

## Revisions

<a id="r0"></a>
### R0 — 2026-12-07

Proposed at the opening of the repository, after reading the user's `.lhzd`.
