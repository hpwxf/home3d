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
  each end, the neighbouring walls (`leftWall`, `rightWall`) and the footprint's corner points (`leftPoint`,
  `rightPoint`, wall-local `along,across`; left and right looking out of the end), computed by LH3D. It joins ends a
  few centimetres apart (within half the thicker wall), L corners whose walls overshoot, and walls nearly in line
  with a long mitre; the rules our joins follow are in journal/D-007. `wallType` is 0
  inside the building, 1 for most site walls and some low walls, 2 seen once: meaning not established.
* **Opening**: `place` on the wall's axis; `materialContour` its outline in the wall's plane (`x` along, `y` up, e.g.
  `0 0 0.88 0 0.88 2 0 2`); `thickness` the wall's. Its filling (`Door`, `Window`) has its own `place` and mesh.
    The filling's own `place` is in the storey's frame, as a piece of furniture's, not in its opening's: the
  opening's rotation, centred on the opening's middle, its `z` the sill; it may scale the mesh unevenly (stretched to
  the opening). The filling's `representations` list its views: `viewType="3"` the 3D mesh (`mesh3Dname`), `viewType="4"` the 2D
  symbol of the plan, an item with `image2Dname` (an SVG of LH3D's library, copied into `Images/`:
  `shared_door_1.svg`, `shared_door_2_eq.svg`, `shared_door_2_g.svg`, `shared_sliding_door.svg`, `shared_win_2.svg`,
  `shared_win_3.svg`, `shared_win_rect.svg`) and `rect` (`x,y,width,height` in the filling's frame, `x` along the
  opening). A door opens towards its symbol's `+y`; a rectangle lying below `y = 0` is the symbol turned over,
  opening the other way. Its hinges are at the opening's `-x` end, or at its `+x` end when the opening is mirrored:
  its `materialContour` then starts at its far end (`F1M1 0 1 2.1 0 2.1 0 0 1 0` rather than `F1M0 0 1 0 1 2.1 0
  2.1`); found by comparing three single doors with LH3D's plan, `flags` and the scales telling them apart in no way.
  The window symbols draw a frame, the glazing and mullions, no swing: a window's hanging is not read, nor a door's
  whose symbol has no rectangle, and the importer counts both (lot 5c). A door's 3D mesh shows the hanging its symbol
  does, as the importer keeps it (`Filling::mesh_hanging`) to mirror the mesh when the user flips a leaf; to compare
  with LH3D's 3D view by eye (lot 5j).
* **RoomSlab**: `materialContour` relative to `place`; `slabType` 0 is the floor (its area is the one LH3D displays),
  1 the ceiling. A floor's `place` `z` is zero on every storey of the user's project, a ceiling's not (lot 9x): no
  floor there lies off its storey's, and a split level drawn in LH3D was not seen; the importer leaves every room's
  floor offset at zero rather than read a `z` whose meaning on a floor is a guess.
* **Roof**: `customContour` its base outline (a custom roof, drawn by LH3D Pro's Roof Rect or Roof Poly: every roof
  of the user's project, `docs/research/lh3d-roofs.md`), `place` `z` its base height above the storey's floor (LH3D's
  Elevation), `soffitType` and `fasciaHeight` (LH3D's Soffit type and Fascia; which number is which soffit type is not
  known). One `RoofSide` per edge (`roofIndex`, and the edge as `roofBasePt0`, `roofBaseOri`, `roofBaseLen`; on most of
  the user's roofs `roofIndex` runs against the contour's order, the edge given from either end: the importer
  pairs a side with its edge by where it starts and which way it runs, lot 11c), with
  `roofAttributes`: `count` its segments, stacked from the eaves up (one on every side of the user's project), and
  `_0`, `_1`… each segment's `"kind,value,height,thickness,overhang"`. Kind 0 is a slope whose `value` is the pitch's
  cotangent (5.671282 for 10°, 3.73205 for 15°), 1 a gable, 2 a hole (LH3D's Slope, Gable and Hole; the hole seen
  once, on a side a couple of metres long, which has no face: the lean-to left open there; a side a couple of
  centimetres long beside it is a gable); `value` is 1 on a gable or a hole; `height` is 2
  on every side seen, LH3D's Height, which it does not let the top or a sole segment set. The importer reads every
  segment (lot 11g): over the first, a slope stays one, a gable becomes a vertical side of the roof's own (a slope at
  90°), a hole stays one; each starts where the one under it ends, that segment's `height` read as its own, summed
  from the roof's base (not checked against a project of LH3D's with segments: the user's has none; to check at 11j:
  the two readings, a segment's own height or a height above the base, agree up to two segments only), and its
  `overhang` is not kept, the side's being its first segment's. `roofFaces` hold the faces
  LH3D computed: a `segment`, a `kind`, a `matrix4` and a `polyContour` each (below, "Roof faces").
* **Measurement**: `measurementLimits` holds the two ends, each a `spatialPoint`, bound to an element
  (`isBoundToElement`, `boundElementGUID`, `measurementPointIndex`) or free; `distanceToLine` offsets the line. For
  a wall, the index names a corner of its footprint, as observed on the user's project (2026-12-10, two ends bound
  to walls): 1 at its start on its left face, 3 at its end on its right face; 0 and 2 not seen (the other two
  corners, presumably). home3d reads where the end stands rather than the index (D-009). Its
  label is RTF.
* **Image**: the item of its plan representation names the file (`image2Dname`, in `Images/`) and its rectangle
  `rect="x,y,width,height"` in metres around `place`; `image2DOpacity` its opacity.
* **Sprite**: an upright picture, a tree on the user's project: its `place`; a plan symbol (`viewType="4"`, an item
  `shared_circle.svg` whose `rect` is the crown's square); one slot, its material a picture, its `materialTransforms`
  `_0` giving the picture's width and height in metres (its width the rectangle's).
  Imported as our broadleaf tree (lot 5e), every sprite: its box the rectangle, centred where it lies, as high as the
  second number. No sprite of the user's project has a `scale` in its `place`: whether LH3D writes the rectangle and
  the transform scaled is not known, and the scale is not applied. Not yet compared with LH3D's 3D view by eye.
* **A car** (`Furniture` of LH3D's library): its mesh's box, `meshAabb`, longer along the element's own `y` than
  along `x` on the user's project: a car lies along `y`. Which end is its front is not established; ours faces `-y`,
  as every asset of ours (lot 5h).
* **Furniture**: the item of its 3D representation names its mesh (`mesh3Dname`, in `Meshes/`) and its bounding box
  (`meshAabb`, `aabb`); `place` may scale it.
* **North**: `projectSetup`'s `worldOrientationAngle` (radians), imported as is: its sign and reference against the
  `Compass` drawing are not checked yet.

## Meshes (`Meshes/*.mesh`)

Gzip, then Ogre's classic binary serializer, `[MeshSerializer_v1.8]` (read by `crates/h3d-lh3d/src/ogre.rs`):

* a `u16` header id `0x1000` and the version string ended by a newline; then chunks, each a `u16` id and a `u32`
  length that counts the 6-byte chunk header; little-endian;
* `0x3000` mesh (a `bool` skeletal flag, then chunks) → `0x4000` submesh: material name and newline, `bool` shared
  vertices, `u32` index count, `bool` 32-bit indices, the indices, then `0x5000` geometry (`u32` vertex count,
  `0x5100` declaration of `0x5110` elements `source, type, semantic, offset, index` as `u16`, `0x5200` buffer
  `bind, vertex size` holding `0x5210` raw data) and `0x4010` operation; `0x9000` bounds, `0xA000` submesh names;
* in every mesh of the user's project: one geometry per submesh (not shared), 16-bit indices, triangle lists, a
  48-byte vertex: position and normal (`float3`), texture coordinates (`float2`), tangent (`float4`);
* the points are in the object's frame, `z` up; the furniture's 3D item adds a `location`, `direction` and `scale`,
  and the object's `place` a scale.

## Roof windows

* A `Roof`'s products hold, beside its `RoofSide`s, its windows: `Opening`s with a `Window` filling (windows and
  glazed bays alike), and its wall panels (solar panels, below). The opening's `place` is in the roof's frame, its `direction` a whole quaternion
  that tilts it onto its slope; its `materialContour` is an opening's outline (`x` along, `y` up before the tilt).
  The filling's `place` is a piece of furniture's, in the roof's frame too, with the same tilt and a scale that
  stretches its mesh (`x` its width, `z` its height along the slope).
* The outline lies halfway through the roof's thickness: the opening's `thickness` (0.15 or 0.2 m on the user's
  roofs) split by its `thicknessSplitRatio` (0.5), 7.5 to 10 cm from the slope's top and underside.
* A window in a gable is upright: its `direction` only turns it about `z`, like a wall opening's (seen once, its
  `flags` with the high bit set; what the bit means is not known).

## Roof faces

* A face's `kind`: on a slope, 2 its top (its `height` the ridge's rise above the outline), 3 its underside, 6 and 7
  its edges, and its soffit's and fascia's by the roof's `soffitType` (10 and 12 with type 3; 8, 9, 11 and 13 with
  type 2); on a gable, 4 its outside, 5 its inside, 1 its rakes (under the slopes' edges) and 14 its bottom. A face's
  `segment` is 0 on the user's project, one segment per side.
* A gable is a slab of its side's thickness, upright: its outside face in the plane of the outline's edge, which its
  side's overhang does not move (the slopes reach past it by their own), its inside face the thickness inwards, from
  the roof's base up to the slopes' underside. On the user's roofs, the outside face's `height` is the slopes' top
  face's less their thickness over the cosine of their pitch, and the triangle starts in from each corner by the
  slopes' thickness over the sine of their pitch, where their underside meets the base.

## Materials (`Materials/scripts/*.mat_json`)

* Ogre-Next HLMS JSON: `samplers`, `macroblocks`, `blendblocks`, and `pbs`, the datablocks, each named by a GUID.
  A datablock has its library name (`li3d_names`, quoted: `"Glass/Light_blue"`), a `diffuse` with its `value` (an
  RGB multiplier) and often a `texture` (a path under `Materials/textures/`, its case not always the file's), a
  `transparency` (`value`, and `mode`: `None`, `Transparent` or `Fade` for glass), `normal`, `roughness`,
  `metalness`, and a `li3d_tilesize` (the size one copy of the texture covers, metres, `[width, height]`; on most
  textured datablocks, not only walls'). The importer copies each texture into the bundle (`textures/…`), the
  material's texture tinted by the diffuse value (lot 3k). `li3d_texscale` (`[sx, sy]`) and `user_values` go
  together: `user_values` `"0"` and `"1"` are the rows `[a, b, _, c]` of the coordinates' transform, `u' = a·u + b·v
  + c`, a scale of `1 / texscale` about the picture's middle (`c = -(s - 1) / 2`), the identity without a texture
  scale; one copy of the picture then covers tile size × texture scale. `alpha_test` (`["greater_equal", 0.5,
  false]`) cuts the picture's clear pixels out (cars, trees); `transparency.use_alpha_from_textures` goes with it on
  trees.
* Meshes (`.mesh`, Ogre's binary format) give their texture coordinates as a vertex element of semantic 7
  (`VES_TEXTURE_COORDINATES`), two floats, the first set (index 0) the one read; a part's texture is its slot's
  material's.
* An element names its materials in its `materials` child, `_0`, `_1`…: a datablock's GUID, or a library name not
  in the file (`fx/9001_cream_matte_paint`). Read so far (lot 3f), some of it a guess to check against LH3D:
  * a `Wall` has ten slots: `_0`, `_1`, `_2`, `_3`, `_4` taken as its left face, right face, start, end and top (the
    top is brick on the walls LH3D shows with a red coping); `_3` not read, its ends taking `_2`; `_5` to `_9`, all
    one paint on the user's project, not understood; which of `_0` and `_1` is which face is not settled, most walls
    having the same material on both;
  * a `RoomSlab`'s `_0` taken as its floor (`_1` differs on one floor of the user's project: not settled); a
    `BuildingSlab`'s `_0`, `_1`, `_2` taken as its top, edge and underside;
  * a `RoofSide`'s `_0` its covering (slate, asphalt, or render on gables), `_1` its inside, `_2` to `_4` wood and
    tiles of its edges; its faces (`roofFaces`) have a `kind`: 2 and 3 only on sloped sides, 4 and 5 the large
    vertical faces of gables, taken as their outside (`_0`) and inside (`_1`), the others as edges (`_2`);
  * a piece of furniture's, a door's or a window's slot `_i` dresses its mesh's submesh `i`, whose own material
    names a library material (`BaseWhite`, or a GUID not in the file).
* An element's `materialTransforms` gives, slot by slot as its `materials`, `sx,sy,ox,oy,angle`: read (lot 4k) as the
  size one copy of the picture covers, metres, in place of the material's `li3d_tilesize` (201 of the 219 textured slots
  the importer reads on the user's project give exactly the material's tile size: LH3D writes it unless the element's
  differs), a shift in copies, a turn in degrees counter-clockwise; `1,1,0,0,0` is a 1 m tile, the identity only on a
  1 m material. On the user's project: walls (tiles of 0.5 to 2.56 m, no turn), roofs, slabs, rooms' floors, doors,
  windows, furniture (down to 0.01), and the solar panels' faces turned 90°. Read for the slots the conversion reads of
  surfaces the core derives; a mesh's parts ignore it. On a mesh's parts (lot 5i, on the user's project): of 135
  transforms of furniture's, doors' and windows' slots, 118 are of materials of LH3D's library (`fx/…`) or without a
  texture, where a transform changes nothing (every scale of 0.01 or 0.04 is among them); of the 17 of a textured
  material, 6 give its own tile size and 11 another (1.28 or 2.56 m for tiles of 1.52, 2 or 2.2 m): what that size
  does to a mesh's own texture coordinates is not established, to compare with LH3D's 3D view by eye. Turned and
  shifted about
  the project's origin, not the element's: LH3D's pivot is not known, so a panel's cells may not line up with its edges
  as LH3D draws them.

## Wall panels

* A `WallPanel` is a flat panel: its `materialContour` an outline (`x` along, `y` up, like an opening's), its
  `thickness`, extruded towards its own `-y` (its `largestMeshPlanes` plane at `y = -thickness`, facing `-y`: its
  outer face), its `place` a whole quaternion, tilted onto a roof's slope for solar panels; `materials` `_0` its
  face, `_1` the rest. LH3D's solar panels are wall panels in a "Technical/Solar Panel" material, among a `Roof`'s
  products, placed in the roof's frame as its windows are (lot 3l).

## Not yet understood

* `flags` bit fields, `wallType`, `slabType` beyond 0 and 1, which `soffitType` is which of LH3D's soffit types.
* The frame of a roof face's `matrix4` and `polyContour`.
