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

## Where objects live

Objects (elements with a `class`) sit in containers (`products`, `auxiliaryProducts`, `openingFillings`), as list
items `_0`, `_1`…:

| Path | Classes |
|---|---|
| `Document/Project/Site/auxiliaryProducts` | `Image` (the site underlay), `Compass` |
| `Document/Project/Site/products` | `Wall` (fences, low walls), `Furniture` (outdoor objects), `Sprite`, `PathBasedBlock` (garden paths), `PlanarTerrain`, `Building` |
| `Building/products` | `BuildingSlab` (the structural slab under a storey), `BuildingStorey`, alternating upwards |
| `BuildingStorey/auxiliaryProducts` | `Image` (the storey's underlay), `Measurement` |
| `BuildingStorey/products` | `Wall`, `Opening`, `RoomSlab`, `SlabOpening`, `Roof`, `Furniture` |
| `Opening/openingFillings` | `Door`, `Window` |
| `Roof/products` | `RoofSide`, `Opening` (roof windows), `WallPanel` |

A storey's `place` gives its elevation (`location` `z`); its content's positions are relative to it.

## Elements

* **Wall**: `place` gives the axis's start and its direction (a rotation about `z`); `thickness` is centred on the
  axis; `control0..2` are `along,0,height` at the start, middle and end: the length is `control2`'s first number and
  the top may slope (heights 2, 3, 4). `openings` lists the GUIDs of the wall's `Opening`s. `wallConnect0/1` give, at
  each end, the neighbouring walls and the footprint's corner points (wall-local), computed by LH3D. `wallType` is 0
  inside the building, 1 for most site walls and some low walls, 2 seen once: meaning not established.
* **Opening**: `place` on the wall's axis; `materialContour` its outline in the wall's plane (`x` along, `y` up, e.g.
  `0 0 0.88 0 0.88 2 0 2`); `thickness` the wall's. Its filling (`Door`, `Window`) has its own `place` and mesh.
* **RoomSlab**: `materialContour` relative to `place`; `slabType` 0 is the floor (its area is the one LH3D displays),
  1 the ceiling.
* **Roof**: `customContour` its base outline, `place` `z` its base height in the storey. One `RoofSide` per edge,
  with `roofAttributes` `_0="kind,value,?,thickness,overhang"`: kind 0 is a slope whose `value` is the pitch's
  cotangent (5.671282 for 10°, 3.73205 for 15°), kind 1 appears on gables, kind 2 once. `roofFaces` hold the faces LH3D
  computed: a `matrix4` and a `polyContour` each.
* **Measurement**: `measurementLimits` holds the two ends, each a `spatialPoint`, bound to an element
  (`isBoundToElement`, `boundElementGUID`, `measurementPointIndex`) or free; `distanceToLine` offsets the line. Its
  label is RTF.
* **Image**: the item of its plan representation names the file (`image2Dname`, in `Images/`) and its rectangle
  `rect="x,y,width,height"` in metres around `place`; `image2DOpacity` its opacity.
* **Furniture**: the item of its 3D representation names its mesh (`mesh3Dname`, in `Meshes/`) and its bounding box
  (`meshAabb`, `aabb`); `place` may scale it.
* **North**: `projectSetup`'s `worldOrientationAngle` (radians), imported as is: its sign and reference against the
  `Compass` drawing are not checked yet.

## Not yet understood

* The binary layout of `MeshSerializer_v1.8` (Ogre-Next's own serializer; the Ogre source is the reference).
* `flags` bit fields, `wallType`, `slabType` beyond 0 and 1, roof side kinds beyond 0 and 1.
* The frame of a roof face's `matrix4` and `polyContour`.
