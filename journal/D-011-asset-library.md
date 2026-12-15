# D-011 — The asset library: a tree of self-describing exports, a few embedded, the rest imported on demand; doors and windows assembled from kits

| | |
|---|---|
| **Identifier** | D-011 |
| **Date** | 2026-12-15 (last revision, [R-new-fixed-kit](#r-new-fixed-kit)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Changes** | lot 5a; a level of detail, detailed assets built locally for the native app, textured, at 5m and 5n ([R1](#r1)); a sectional door's kit and a roof window's, at step 9's G2 ([R2](#r2)); the roof window's embedded, at 9l ([R3](#r3)); an export laid on a slope, the solar panel embedded, at 9t ([R4](#r4)); a fixed window's sash, outside a step ([R-new-fixed-kit](#r-new-fixed-kit)) |
| **Relations** | D-002 (the core knows no UI; the wasm downloaded by the iPad; the browser's stores; what differs goes through `Platform`; to be revised at 5k for the assets kept); D-003 (the bundle, read by every later version); D-004 (Blender sources and tracked exports; revised for this entry); D-005 (objects and openings' fillings, their assets; revised for this entry); D-008 (meshes placed in 3D); D-009 (edits and their undo); `docs/plan/avancement/etape-5.md` (the step) |

## 1. Context

Step 5 gives home3d objects of its own, modelled with Blender (D-004): doors and windows, sanitary fixtures, kitchen
units, sockets, switches, lights, basic furniture, trees, a car. The model already names such an asset
(`AssetRef::Library`, D-005), and nothing draws it. Several needs meet:

* **The wasm's size.** The iPad downloads the whole app (its size measured in
  `docs/plan/avancement/etape-4.md`, lot 4l). A catalogue of a few dozen meshes, trees among them, could double it.
  The user's answer: a few basic assets embedded, the others imported on demand from the disk; natively, a directory
  of assets indexed, a file tree perhaps being enough.
* **Projects that last.** A saved project names the assets it uses, and every later version reads it (D-003, R2). An
  asset renamed, removed, present on one machine only, or later shipped under the same name with another shape must
  not change or break it.
* **Doors and windows follow their leaves.** The user sets a door's or window's count of leaves, sliding or not, its
  hinges and the face it opens to (D-005, R2), and wants the 3D view to show them (roadmap, 2026-12-08). LH3D's meshes
  show only LH3D's hanging; a door placed in home3d has no mesh at all (4h).
* **Imported trees.** LH3D draws trees as upright pictures (`Sprite`), which the importer skips. The user wants
  trees of our own in their place, at their size (2026-12-09).
* **Two levels of detail** ([R1](#r1)). The user found the low-poly assets right for the web and asked for more
  elaborate ones in the native app (2026-12-09), built locally rather than committed, with refined shapes and
  textures.
* **The catalogue in the app.** The user browses it by category, with a picture of each asset, and places one where
  it belongs: on the floor, on a wall's face at a height (a socket, a switch), under the ceiling (a light), on the
  site (a tree, the car).

## 2. Options considered

**Where the library's assets are when the app runs:**

* all embedded in the binary and the wasm: always there, everything downloaded by the iPad each time;
* all fetched beside the page on demand: a small wasm, but a server to serve them and nothing offline (D-002 wants
  no server);
* a few embedded, the others imported by the user from the disk and kept: small and offline, the user choosing what
  to add.

**How much is embedded:**

* no limit, each asset judged when added: the wasm grows unnoticed;
* a budget in bytes of exports and pictures, checked by a test: a figure to revise, but growth seen.

**How a library is indexed:**

* a catalogue file listing every asset (name, category, label, placement): one file to keep in step with the
  exports, and a directory the user fills by hand has none;
* the directory tree as the index, each export describing itself (its metadata in the glTF file's `extras`), a
  picture beside it: any tree of exports is a library;
* a database (`SQLite`): more than a few dozen files need.

**What names an asset in a project:**

* its path in the library: moving it into another category breaks projects;
* its file's stem, unique within a library: a name kept forever once released, the category free to change.

**What a project holds of an asset it uses:**

* the name only: a project using an asset imported on demand opens without it on another device, and changes look
  when a later release ships another asset of that name;
* a copy of every asset it uses: embedded ones copied for nothing;
* a copy of the assets not embedded, in the bundle; the embedded ones named only.

**When one name is found in several places** (the bundle's copy, the embedded assets, the assets imported):

* refused wherever it happens: a project carrying `table` would no longer open once a release embeds a `table`;
* an order of precedence, the project's copy first: the project shows what it was made with;
* names of the user's assets kept apart from ours by a prefix: safe, but a prefix the user must type and see.

**How doors and windows follow their leaves:**

* a Blender export per variant (leaves, sliding, hinges, side): a combinatorial number of files, each stretched to
  its outline;
* built by the core from boxes, as walls are: no Blender, plain shapes only;
* built by the core from a kit, the parts of one Blender export (frame, leaf, sash, glass, handle, rail), each
  stretched or placed by its role: one kit per family, profiles and handles modelled once.

**What becomes of LH3D's door and window meshes when the user flips a leaf:**

* left as they are, as so far (D-005, R3): the 3D view contradicts the plan;
* dropped for our kit: every imported door changes look at the first flip;
* mirrored in the opening's frame: exact for hinges and side, our kit only when the leaves change.

**How an object's mesh meets its size:**

* the mesh at its own size, the box only for picking and the plan;
* the mesh scaled from its bounds onto the object's box, per axis.

**How an object stands on its position:**

* by the export's origin, wherever its author put it: each asset its own convention, the box drawn elsewhere;
* by its bounds' bottom centre, as the object's box already stands (D-008): one rule, the origin ignored.

**LH3D's tree sprites:**

* skipped, as so far: the user's trees missing;
* drawn as the upright pictures LH3D draws: what the user found ugly;
* imported as trees of the library, at their size.

**An object's symbol in plan:**

* its box from above, or a circle for a crown or a light: what exists, plus one shape;
* its mesh's outline from above: closer to a drawing, but a silhouette to compute and clean for each asset.

**Where the native app's detailed assets come from** ([R1](#r1)):

* committed beside the low ones: nothing to build, but tens of megabytes in the repository, Git LFS on GitHub;
* built by a CI job with Blender and downloaded from a release: no local Blender, a release to make for each change;
* built locally by the same scripts at a higher level of detail, into a folder git ignores, which the native app
  reads: the repository unchanged, Blender needed where they are built.

**An asset's picture in the catalogue:**

* rendered by the app's own renderer when the catalogue opens: no file, but the renderer at work for a list;
* rendered by Blender at export, a `.png` beside the `.glb`: one more file per asset, checked by the manifest.

## 3. Decision

* **A library is a directory tree of exports.** Each asset is `<category>/…/<name>.glb`, any depth, its picture
  `<name>.png` beside it when there is one. The tree is the index: its folders are the catalogue's categories; no
  catalogue file. Other files (`MANIFEST`, `src/`, anything not a `.glb` or its picture) are ignored, so that the
  repository's `assets/`, or a `.zip` of it, is a library as it is.
* **An export describes itself**, in its glTF scene's `extras` under `home3d`: its kind (`object`, `kit`, `tree`),
  its label, how it is placed (`floor`, `wall` with a height above the floor, `ceiling`, `site`, `slope`: laid on
  the roof's slope it is placed over, else on the floor, [R4](#r4)), its plan symbol
  (`box` or `round`), and its former names (`aliases`). An export without it is an object placed on the floor,
  labelled by its name; a value this version does not know reads as that default, so that an asset of a later
  release still draws.
* **An asset's name is its file's stem**: lowercase ASCII letters, digits and `-`. A file whose stem breaks the rule
  is left out, the import saying why; it is not renamed. Within one library, a name or alias is unique; a second one
  is left out, the import saying where both are. Once released, a name is kept forever: an asset renamed lists its
  former name among its `aliases`.
* **The core reads libraries, the app finds them.** `h3d_core::library` holds a `Library`: its assets by name and
  alias, each its metadata and its bytes, built from `(path, bytes)` pairs and searched by label and category; the
  core reads no directory. The app holds three sources:
  * **embedded**: a few basic assets in the binary and the wasm (the door and window kits, the sectional door's
    ([R2](#r2)), a socket, a switch, a
    ceiling light, a solar panel ([R4](#r4)), a broadleaf tree for imported sprites), within a budget of **1 MiB** of exports and pictures
    together, a test failing past it;
  * **imported**: `.glb` files or a `.zip` of a tree, picked by the user, kept by the app (in a browser in
    `IndexedDB` beside the projects; natively copied into the app's data folder); natively, also a directory named
    in the settings, read in place at each start. What reads a directory or keeps a file is asked of `Platform`;
    D-002 is revised at 5k for it;
  * **carried by the open project** (below).
* **Precedence, when one name is in several sources**: to draw an element, the project's copy first, then the
  embedded assets, then the imported ones; in the catalogue, the embedded assets hide an imported asset of the same
  name, the import saying so. A name found nowhere draws its object's box, and its door or window its hole, as
  before.
* **A project carries what it uses and is not embedded.** Placing an asset that is not embedded copies its export
  into the bundle, as `library/<name>.glb` (a folder the bundle accepts from then on); the element names it
  `AssetRef::Library(name)`. The copy is the app's doing, outside the edit (D-009): undoing the placement leaves it,
  and a file saved or exported leaves out any `library/` or `meshes/` file no element names; the browser's keeping
  holds every file, an undo there naming one again.
* **Doors and windows are assembled by the core** (`solid`) from a kit, one per kind (`door-kit`, `window-kit`,
  embedded): the nodes of one export, each node's role the prefix of its name before its first `_` or `.` (`jamb`,
  `head`, `sill`, `rail`, `leaf`, `sash`, `glass`, `handle`, and a sectional door's `section`, [R2](#r2)), a part under
  an unnamed node taking its nearest named ancestor's, the rest of the name free. Frames are stretched to the opening's
  outline, their width and the sill's height kept; leaves and sashes share its width (one to three; a fixed window's one
  sash, no handle, [R-new-fixed-kit](#r-new-fixed-kit)), their profile kept; a handle keeps its size on its leaf's latch
  side, at its height above a door leaf's foot, at a sash's middle; sliding sashes overlap by their profile (plain
  leaves by the frame's width), each on its own track within the frame's depth, their handles on their outer edges, the
  rails drawn then only; the hinges' end and the face it opens to mirror the assembly. Mullions wait for a kit that
  needs them.
  * A door or window **with no asset** is built from the kit of its kind: the kit is implied, never named in a
    bundle, so that one placed under schema 5 gets it too, and a later kit replaces it.
  * **A sectional door** (D-005), with no asset, is built from `sectional-door-kit` ([R2](#r2)): its frame stretched as
    a door's; one `section` modelled at the leaf's foot, the leaf from it to under the head cut into the count of
    sections nearest to the modelled one's height, each the section's parts scaled onto it, across the frame's
    inside; its handles at their size, at their height above the leaf's foot (the outline's bottom, a sill's top
    when it has one), in the leaf's middle; the leaf and its handles moved across the wall so that the leaf's outer
    face lies on the wall's face it runs up to, where the plan draws it (D-007), behind it to run up past the lintel;
    the frame in the wall, mirrored to that face. Its leaves, sliding and hinges are not read.
  * **A window on a roof's slope** (D-005's `SlopeWindow`) with no asset is built from `roof-window-kit`,
    implied as a door's kit is ([R2](#r2)): modelled as a window, its `z` up the slope and its `+y` out of the
    roof, `0` on the roof's top face; assembled as a window of one sash to the window's size on the slope, its
    frame's widths kept, then given in the window's frame (`x` along the side's edge, `y` up the slope, `z` out of
    the roof), which the 3D view carries onto the slope's frame (D-005, D-008), cutting the roof by the window's
    outline. One kit, a skylight closed, whether it pivots at its middle or hangs from its top; embedded
    ([R3](#r3)).
  * An imported door or window keeps LH3D's mesh, **mirrored in its opening's frame** when its hinges or its side
    differ from the hanging its mesh shows (kept with it, D-005): along the wall about the outline's middle, after
    the stretch onto the outline (D-005, R10); across it about the wall's axis. Where the import could not read that
    hanging, nothing is mirrored, and the selection's panel lets the user say that the mesh shows the hanging set;
    flips then mirror it.
  * An imported door or window **switches to our kit**, its asset dropped, when its count of leaves or sliding
    changes; its LH3D mesh stays in the bundle while an undo may want it, and a file saved or exported leaves it out
    once no element names it.
* **An object stands by its bounds' bottom centre** at its position, as its box does; the export's origin is
  ignored. A library mesh is **scaled onto its object's box**, per axis, from its own bounds; a placed asset's box is
  its mesh's bounds. An LH3D mesh, baked at its size by the importer, is not scaled. An object's front faces its own
  `-y` (D-004): placed on a wall's face, its back stands against the face, its front facing out.
* **LH3D's sprites become trees**, every one of them (the user's are trees, and LH3D's library's people or potted
  plants have not been met): an object named as the sprite, the embedded broadleaf, its box its plan symbol's
  rectangle (`rect`, centred where it lies) and as high as its slot's `materialTransforms` second number, the
  picture's height in metres. The sprite's `place` scale is not applied, none having been met (`docs/lh3d-format.md`);
  a size not given takes a common tree's, the report saying which.
* **Two levels of detail** ([R1](#r1)). Each asset's script builds it at a level: `low`, as committed, embedded and
  imported, the web's; or `high`, natively only: refined shapes (rounded edges, smooth shading, more segments, trees'
  leaves in clusters) and textures baked by Cycles from procedural materials named by their role (wood, fabric, bark,
  stone, water, foliage), each the picture of its material's objects joined and unfolded, embedded in the export; a
  kit is not baked, its parts' names being its roles. Both of one size, the high level fitted onto the low one's
  bounds: an object's box is the same whichever draws it. `cargo xtask assets --detail` writes the detailed exports
  into `assets-hd/`, in the tree of categories, each with its picture rendered textured, ignored by git and never
  committed. The native app reads a detailed directory named in the settings; a detailed export stands in, natively,
  for the asset of its name wherever it is drawn: before the project's copy, the embedded asset and the imported one;
  the catalogue shows its picture, the low one's where it has none; the catalogue and the plan keep the low one's
  metadata. The core reads a library export's embedded pictures (an object's part names the picture it is dressed
  in, its bytes found in the export its mesh came from) and the 3D view lays them into its texture array with the
  mesh's own coordinates, as it does LH3D's textures (D-008, R9), at the array's one size.
* **Pictures are rendered by Blender** at export, `<name>.png` beside the `.glb`, covered by the manifest (D-004).
* **In plan**, an object stays its box from above and its name, or a circle for a `round` symbol; drawn symbols of
  fixtures belong to the drawings (step 6).
* **Materials are named by their role** (`frame`, `leaf`, `glass`, `handle`, `foliage`, `bark`…), as D-004 says;
  overriding them per element is left for later.
* **Adding an object and replacing one are edits** (D-009), of the model only: adding puts an element; Replace with…
  keeps the object's identifier, place and turn, and its box unless the user asks for the new asset's (one of ours in
  the exact place of one of LH3D's, a carport, a pond: the user's request, lot 5l). ## 4. Why
* **A few embedded, the rest imported, rather than all embedded or fetched.** All embedded would grow what the iPad
  downloads with every asset added; fetched would need a server and fail offline (D-002). The user chose this split.
* **A budget rather than judging each asset.** Growth by small additions goes unseen; 1 MiB holds the kits and a few
  low-poly fixtures and trees, a small share of what the iPad already downloads.
* **The tree as the index rather than a catalogue file.** A directory the user fills or copies is a library as it
  is, natively as in a `.zip` for the browser; a catalogue file would have to be written for each, and kept in step.
* **Metadata in the export rather than beside it.** One file per asset to copy, import and carry in a bundle; glTF's
  `extras` are made for this, and Blender writes them from the scene's custom properties.
* **The stem rather than the path as the name.** A category is presentation and may change; a project's reference
  must not.
* **A copy in the bundle rather than the name alone.** A project opened on the iPad, where the user never imported
  that asset, still shows it; embedded assets are always there and are not copied.
* **The project's copy first rather than refusing duplicates or prefixing names.** A refusal would stop a project
  from opening the day a release embeds a name it carries; a prefix burdens every name. Duplicates within one
  library are still refused, being a mistake there.
* **A kit assembled by the core rather than an export per variant or plain boxes.** Variants multiply (three counts of
  leaves, sliding or not, two hinges, two sides, any size); boxes alone give no profile nor handle. The assembly is
  derived geometry, as walls are (D-003); the kit keeps the modelling in Blender (D-004).
* **The kit implied rather than named in the bundle.** A filling with no asset already means "ours" to the user; a
  kit's name in every bundle would be one more name to keep forever.
* **LH3D's meshes mirrored rather than left or dropped.** Left, the 3D view contradicts the plan; dropped, the
  user's imported doors change look; a mirror is exact for hinges and side, and only a change of leaves needs
  another mesh.
* **Scaled onto the box rather than drawn at its size.** A tree sized from its sprite, a hedge of any length, a
  cabinet resized: the box is the size the user sets, the mesh follows it.
* **The bounds' bottom centre rather than the origin.** The box, the plan, picking and snapping against a wall's face
  (D-009) already use it; an origin would be one more convention for each asset's author to follow.
* **Sprites as trees rather than skipped or kept as pictures.** The user's request; LH3D gives the size.
* **The object's box kept rather than the asset's on Replace with….** An imported object's box is LH3D's own
  footprint and height; one of ours put in its place keeps them, as the user asked for the carport and the pond. The
  asset's own box stays a tick away.
* **A box or a circle rather than the mesh's outline in plan.** Enough to place and select; a drawn symbol is step 6's.
* **Built locally rather than committed or downloaded** ([R1](#r1)), the user's answer: the repository stays small,
  and the user has Blender where the native app runs.
* **The detailed export before the project's copy, natively** ([R1](#r1)). A copy is the low export, carried so that
  the project opens anywhere; the detailed one is the same asset drawn better, of the same size, and the project's
  file never names a level.
* **Pictures from Blender rather than the app's renderer.** Blender renders them once, with its lights; the
  catalogue then shows files, at no cost in the app.

## 5. What would change our mind

* The embedded budget too small for what the user wants at hand on the iPad, or the wasm's download felt: fetch
  embedded assets beside the page, cached by the browser.
* Libraries of hundreds of assets: an index file written by `cargo xtask assets`, read instead of every export's
  header.
* Assets reused across many projects bloating bundles: a shared store of assets by hash, the bundle naming the hash.
* Kits that cannot express a door or window the user needs (an arched leaf, a fanlight): exports per variant for
  those, or parts of more roles. A garage door that rolls up or tilts over: a kit of its own beside the sectional
  one, or a kind of leaf more (D-005).
* A mirrored LH3D mesh that looks wrong (a handle's text, an asymmetric profile): our kit in its place.
* A fixture whose box misleads in plan (a corner bath, a curved sofa): its outline from above.

## Revisions

<a id="r0"></a>
### R0 — 2026-12-09

Lot 5a: the asset library as a directory tree of self-describing `.glb` exports, named by their stem, with aliases,
kept forever; a few embedded within 1 MiB, the others imported on demand from the disk and kept, a project carrying
a copy of those it uses, that copy first when a name is in several sources; doors and windows assembled by the core
from implied kits, nodes' roles by their names' prefixes, LH3D's meshes mirrored for their hanging; library meshes
standing by their bounds' bottom centre and scaled onto their object's box; LH3D's tree sprites imported as trees;
pictures rendered by Blender.

<a id="r1"></a>
### R1 — 2026-12-09

Lots 5m and 5n, at the user's request: detailed assets for the native app, built locally by the same scripts at a
`high` level of detail (refined shapes, fitted onto the low level's bounds; textures baked by Cycles and embedded,
which the core reads and the 3D view draws) into `assets-hd/` with their pictures, never committed; read natively from
a directory the settings name, a detailed export standing in for the asset of its name before the project's copy and
the embedded asset, its picture shown in the catalogue, the low one's metadata kept for the catalogue and the
plan.

<a id="r2"></a>
### R2 — 2026-12-09

Step 9's G2: two kits more, embedded and implied as the door's and the window's. A sectional garage door, the kind
of leaf 9h reserved (D-005), is assembled from `sectional-door-kit`: a role more, `section`, one section modelled and
repeated up the leaf to the count nearest its height, rather than a leaf stretched (its ribs and seams would stretch
with it) or a kit per height. A window on a roof's slope with no asset (D-005's `SlopeWindow`) is assembled from
`roof-window-kit` as a window of one sash, to its size, in the window's frame on the slope; placing it there and
cutting the roof are the roof tool's (9l). Both generic: a ribbed steel leaf, a skylight clad in grey metal. The
sectional leaf lies behind the wall's face it runs up to, as the plan draws it. Only the sectional kit is embedded,
the embedded assets growing by 47,744 bytes (to 371,641, within the 1 MiB budget); the roof window's, which nothing
draws until the roof tool places one, is embedded by that lot.

<a id="r3"></a>
### R3 — 2026-12-09

Lot 9l, whose roof tool places windows on a slope: the roof window's kit is embedded with the door's, the window's
and the sectional door's, so that a window placed in a browser is drawn without the library imported first. The
embedded assets grow by 67,995 bytes (22,676 of export, 45,319 of picture), to 439,636, within the 1 MiB budget.

<a id="r4"></a>
### R4 — 2026-12-10

Lot 9t: a solar panel is an asset of the library (`utility/solar-panel`, 60 cells on two rails, 1.13 by 1.72 m),
placed `slope`: placed over a roof's top (`solid::slope_at`: its generated top, or for a roof keeping LH3D's faces
the highest of them) of its level or of a level above, it is laid on the highest (by a tap in the 3D view, on the
one it met), and belongs to that roof's level, its bottom's centre 1 cm over the top at the point tapped, its front
(`-y`) down the slope, tilted at the slope's pitch (D-005, R20); dragged over another slope, laid on that
one; elsewhere (no roof, a window's hole, generated or imported), it stands on the floor as any object, its tilt
then typed. A field of panels is copies (Duplicate along its width keeps it on the slope). It is embedded, every
roof being a place for one: 117,391 bytes (its export 80,760, its picture 36,631), the embedded assets 557,027 bytes
of the budget's 1,048,576. At the user's check of 9t: a panel placed over their imported roof stood on the floor,
and the roof the Roof tool puts on the top storey is not the level shown when placing from below: LH3D's faces read,
and the levels above.

<a id="r-new-fixed-kit"></a>
### R-new-fixed-kit — 2026-12-15

Outside a step, with a window's fixed glazing (D-005, R-new-fixed): the window kit assembled for no leaf is its frame
and one sash with its glass across the opening, as a single leaf's, without its handle, on no rail whatever its
sliding says. No new part: the kit's own sash stands for the fixed frame's glazing bead.
