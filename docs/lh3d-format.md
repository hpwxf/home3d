# The Live Home 3D project format (`.lhzd`), as observed

Observed on 2026-12-07 on one file saved by *Live Home 3D (Mac; Version 4.10.4; Build 1604; Pro)*,
`serializeVersion="335"`. No public specification exists; everything here is read from that file and may not
generalise. Update it whenever the importer meets something new.

## Container

A zip archive (method *store*), about 120 entries:

| Path | Content |
|---|---|
| `project.xml` | the whole model (≈ 540 KB) |
| `Meshes/*.mesh` | gzip-compressed **Ogre-Next binary meshes**, header `[MeshSerializer_v1.8]` |
| `Materials/scripts/*.mat_json` | Ogre-Next **HLMS JSON** materials (samplers, macroblocks, PBS datablocks) |
| `Materials/textures/<category>/*` | PNG/JPEG textures (diffuse, `_Normals`, `_Roughness`, `_Metallic`) |
| `Images/*.png`, `Images/shared_*.svg` | underlay images (scanned plans, site) and 2D symbols for doors/windows |
| `Icon.jpg` | thumbnail |

## `project.xml`

* Root `<Document>`, then `<InterfaceSettings>` and `<Project GUID=…>`.
* **Lists** are encoded as `<name count="N">` with children `<_0>`, `<_1>`…; scalar lists as attributes
  `_0="…" _1="…"` (e.g. `<materials count="5" _0="{guid}" _2="fx/9001_cream_matte_paint" />`).
* **Objects** carry `class="…"` and a `GUID`. Seen: `Building`, `BuildingStorey` (`storeyHeight`), `Wall`
  (`thickness`, `wallType`, `wallConnect0/1` with neighbours by GUID), `Opening`, `Door`, `Window`, `RoomSlab`,
  `BuildingSlab`, `SlabOpening`, `Roof`, `RoofSide`, `WallPanel`, `Furniture`, `PathBasedBlock`, `Measurement`,
  `Image`, `Sprite`, `PlanarTerrain`, `Compass`.
* **Placement**: `<place location="x,y,z" direction="qx,qy,qz,qw" scale="sx,sy,sz">`; units are metres, `z` up.
  Storeys nest their content; storey elevation is the running sum of heights (to be confirmed).
* **2D outlines** are SVG-like path strings: `F1M x y x y … Z` (`materialContour`, `customContour`, `shape2D`).
* **Representations** per object, by `viewType` (`3` = 3D, `4` = plan, `7` = elevation/section). A 3D item names
  its mesh: `mesh3Dname="door_04__….mesh"`, with `meshAabb`.
* **Materials** are referenced by GUID (defined in the `.mat_json` files) or by built-in name (`fx/…`), with
  per-slot transforms `materialTransforms` (`sx,sy,ox,oy,angle`).
* `projectSetup` holds the geographic position (`latitudeCoef`, `longitudeCoef`, `worldOrientationAngle`,
  `timeZone`), useful for sun studies.

## Not yet understood

* The binary layout of `MeshSerializer_v1.8` (Ogre-Next's own serializer; the Ogre source is the reference).
* `flags` bit fields, `wallType`, `control0..2` on walls, `slabType`.
* How openings bind to their host wall (`openingOffset`, `glueOpt`, `gluedBy`).
