# Similar projects and useful building blocks

Researched on 2026-12-07 by web search, to know what exists before building, what to reuse, and what to learn from.
Each claim names its source (list at the end). Some facts could not be confirmed from primary sources; they are marked
**unconfirmed** and must be checked before anything relies on them. Update this file rather than writing a new one.

## Summary

* No mature open-source Rust application does what `home3d` aims at. The closest applications are in Java, C++ or
  Python, inside Blender or FreeCAD.
* **Rerun** uses our exact stack (egui, eframe, an own renderer on `wgpu`, native and web, WebGPU with a WebGL
  fallback): the reference to read before step 3 (journal/D-002).
* **Sweet Home 3D** is the nearest equivalent of Live Home 3D. Its free furniture libraries are a possible source of
  models, under per-library licences, and its `.sh3d` format a possible second importer. Its own licence situation
  is unclear since version 7.6.
* **Bonsai** (Blender + IfcOpenShell) and **FreeCAD** (BIM + TechDraw) are the references for plans, sections and
  technical networks (steps 6 and 7).
* Rust CAD kernels are not a safe base: Fornjot was shut down in 2026, and truck lost a major user to an in-house
  kernel. Our geometry (extruded walls, cut openings, section planes) stays our own, on polygon crates.

## Applications in the same domain

| Project | Language, licence | State (as found) | What it gives `home3d` |
|---|---|---|---|
| **Sweet Home 3D** | Java; GPL per its licence page | Licence page (dated 2024) says the free application and Sweet Home 3D JS are GPL; copyright and trademark now held by Space Mushrooms. Forum users report that 7.6 shipped without published source; **unconfirmed**, no primary source found | The closest functional model (2D plan, 3D view, furniture catalogue, plugins). Its `.sh3d` file (a zip holding the home's XML) is a candidate second importer; read its format from the GPL 7.5 source if we do |
| **Sweet Home 3D furniture libraries** | per library: GPL or CC-BY (default catalogues since 6.0, at the user's choice), CC-BY (Scopia, KatorLegaz, BlendSwap CC-BY, Reallusion), CC-0 (BlendSwap CC-0), Free Art License (Contributions, LucaPresidente) | Distributed as `.sh3f` libraries on SourceForge and the official site | Models we may redistribute with attribution. Libraries containing 3D Warehouse models may **not** be redistributed. Some libraries are jointly copyrighted (Scopia): keep each model's licence and author with it |
| **Bonsai** (formerly BlenderBIM), on **IfcOpenShell** | Python, Blender add-on; GPL/LGPL family (to check per component) | 0.8.5 in April 2026 (Blender 5.1+, MEP port improvements, drawing fixes); 0.9.0 announced in October 2026 (faster IFC opening, lower memory) | IFC authoring inside Blender, drawings generated as SVG, MEP modelled as IFC systems, ports, segments and fittings: the vocabulary to borrow for step 7's networks, and a possible IFC export path later |
| **FreeCAD** (BIM workbench, TechDraw) | C++ and Python; LGPL | 1.1 released 24 March 2026; BIM views placed on a TechDraw page now follow the page's scale | How plans and sections are produced from a model: a section plane gives no drawing by itself, a TechDraw page does. A reference for step 6's conventions |
| **web-ifc** | C++ compiled to wasm; MPL-2.0 (from a 2020–2021 licence copy) | current owner and licence **unconfirmed** | Shows IFC parsing and viewing in the browser |
| **xeokit** | JavaScript; AGPL-3.0, or a commercial licence | active | A web BIM viewer; AGPL keeps it a reference, not a dependency |

## Rust references for our own architecture

| Project | State (as found) | Why it matters |
|---|---|---|
| **Rerun** (`re_viewer`, `re_renderer`) | active; `re_viewer` 0.33 on docs.rs | egui + eframe on native and web from one codebase, a custom renderer on `wgpu` (`re_renderer`, with resource reuse and lazy loading), WebGPU preferred on the web with a WebGL fallback of reduced features. The same choices as D-002: read its renderer and picking before step 3 |
| **Graphite** | browser editor usable; desktop release candidates (December 2025, January 2026), no stable desktop release yet | An editor whose core is Rust in wasm (with a Svelte UI, unlike ours): a reference for a document model with undo in the browser (step 4) |

## Rust CAD kernels

| Project | State (as found) | Verdict for `home3d` |
|---|---|---|
| **Fornjot** | repository archived on 2026-06-19; the project says it was shut down before reaching its goals | not a base |
| **truck** (RICOS) | still published; its main known user, the CAD tool SolidCraft, replaced it with its own kernel from version 0.40 (November 2026); a fork, `monstertruck`, exists | possible for later booleans; not needed for walls, openings and sections, which our own polygon geometry covers |
| **CADmium** (browser CAD on truck) | described as active in 2024; current state **unconfirmed** | a proof of Rust CAD in the browser, nothing to reuse |
| **KCL** (Zoo, formerly KittyCAD; `kcl-lib`) | the language is Rust, in the `modeling-app` repository; its geometry engine is Zoo's service; licence **unconfirmed** | not applicable: code-CAD on a remote engine |

## Rust building blocks

| Need | Crate | State (as found) | Use |
|---|---|---|---|
| polygon booleans (wall joins, rooms, areas, section cuts) | `i_overlay` | 8.0.0; MIT OR Apache-2.0 | steps 1–3, 6 |
| DXF export | `dxf` (IxMilia) | 0.6.1; MIT; reads and writes DXF; a fork under LibreDWG and an alternative, `acadrust` | step 6 |
| PDF export | `krilla` (on `pdf-writer`) | 0.8.2; MIT OR Apache-2.0; minimum Rust 1.92; Typst's PDF exporter uses it | step 6 |
| IFC, if ever needed | `ifc-lite-core` (5.x), `bimifc-*`, `ifc_rs` (alpha) | several young crates; none checked in depth | an import or export later, not planned (D-003) |

Also in view, not researched here: `geo` (2D geometry), `gltf` (reading our assets), `zip` (the bundle, D-003),
`parry` (geometric queries).

## What we take from it

* **Step 1 and later**: a Sweet Home 3D importer is a candidate after the LH3D one (roadmap, "later"). Read the
  `.sh3d` format from the GPL 7.5 source, not from a newer release whose licence is unclear.
* **Step 3**: read Rerun's `re_renderer` and its picking before writing ours.
* **Step 5**: Sweet Home 3D's CC-BY, CC-0 and Free Art libraries may seed the catalogue; each model keeps its licence
  and author (attribution required), and no library with 3D Warehouse content is used. Our own Blender assets
  (D-004) stay the default.
* **Step 6**: `i_overlay` for the cuts, `krilla` for PDF, `dxf` for DXF; FreeCAD TechDraw and Bonsai for the
  drawing conventions.
* **Step 7**: Bonsai's MEP model (systems, ports, segments, fittings) as the vocabulary for technical networks.

## Still to check

* Sweet Home 3D's licence from 7.6 on (source availability, any change of terms): the official release notes or the
  SourceForge repository.
* The current licences of web-ifc, Bonsai's components and `kcl-lib`, in their repositories.
* CADmium's state on GitHub.

## Sources

* Sweet Home 3D: [licence](https://www.sweethome3d.com/license/), [3D model sources and libraries](https://www.sweethome3d.com/import-models/),
  [1000 free models](https://www.sweethome3d.com/blog/1000-free-3d-models/), [version history](https://sweethome3d.com/history.jsp),
  forum threads ["SH3d now not free?"](https://www.sweethome3d.com/support/forum/viewtopic.php?p=72597) and
  ["New SH3D 7.6"](https://www.sweethome3d.com/support/forum/viewtopic.php?p=72618)
* Bonsai: [0.8.5 release](https://osarch.org/2026/04/17/bonsai-0-8-5-released/), [Blender extension versions](https://extensions.blender.org/add-ons/bonsai/versions/)
* FreeCAD: [1.1 release notes](https://wiki.freecad.org/Release_notes_1.1), [Arch SectionPlane](https://wiki.freecad.org/Arch_SectionPlane/en)
* web-ifc and xeokit: [web-ifc licence copy](https://unpkg.com/angular-3d-viewer@0.3.0/libs/loaders/web-ifc.license.md),
  [xeokit SDK](https://github.com/xeokit/xeokit-sdk), [OSArch thread on xeokit's licence](https://community.osarch.org/discussion/289)
* Rerun: [ARCHITECTURE.md](https://github.com/rerun-io/rerun/blob/main/ARCHITECTURE.md), [re_renderer](https://docs.rs/crate/re_renderer/0.31.3/source/README.md)
* Graphite: [It's FOSS article](https://itsfoss.com/graphite-graphics-editor/)
* Kernels: [Fornjot](https://github.com/hannobraun/fornjot), [truck](https://github.com/ricosjp/truck),
  [SolidCraft review (Monoist, Japanese)](https://monoist.itmedia.co.jp/mn/articles/2611/16/news011_2.html),
  [monstertruck](https://docs.rs/crate/monstertruck/latest/source/README.md), [CADmium](https://github.com/CADmium-Co/CADmium),
  [kcl-lib](https://docs.rs/crate/kcl-lib/latest)
* Crates: [i_overlay](https://docs.rs/crate/i_overlay/8.0.0), [dxf](https://github.com/ixmilia/dxf-rs),
  [krilla](https://github.com/LaurenzV/krilla), [ifc-lite-core](https://docs.rs/crate/ifc-lite-core/5.0.0),
  [bimifc-parser](https://docs.rs/bimifc-parser), [ifc_rs](https://docs.rs/crate/ifc_rs/latest/source/src/lib.rs)
