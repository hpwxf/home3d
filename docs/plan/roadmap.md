# Roadmap

The steps after step 0, in more detail than `PLAN.md`, and the open questions. A step gets its own plan
(`docs/plan/etape-N-*.md`) when it opens.

## Steps

| Step | Expected content | Depends on |
|---|---|---|
| 1 — model and import | crates for the domain model (storeys, walls, openings, slabs, rooms, roofs, furniture, stable UUIDs) and the native bundle; `.lhzd` importer and `lh3d2home3d` converter; validated on the user's project (element counts, a text dump compared with LH3D) | D-003 |
| 2 — plan view | per-storey plan from the model: wall outlines with joins, openings with swing symbols, room labels and areas; underlay images (LH3D's `Images/`) | 1, D-002 |
| 3 — 3D view | wall meshing with openings cut, slabs, roof sides; Ogre-Next mesh reader → glTF for imported doors, windows and furniture; materials approximated from HLMS JSON | 1, D-002 |
| 4 — editing | tools for walls, rooms, openings, furniture; snapping; undo/redo as model commands; save/open; tablet storage (OPFS or a wrapped build) | 2, 3 |
| 5 — asset library | `assets/src/<name>/{<name>.blend, build.py}` → `assets/<name>.glb` by `cargo xtask assets`; first catalogue (doors, windows, sockets, switches, sanitary) | 0e |
| 6 — drawings | sheets with scale, title block, dimensions; plan, elevation and section by cutting the 3D model with a plane; SVG and PDF export | 2, 3 |
| 7 — technical networks | per-network graph (nodes, runs with diameter, section or slope, fixtures with type), drawn in plan with standard symbols and in 3D; filters per network | 4, 6 |
| 8 — located notes | notes anchored to a point or element, with text, date and photos (camera on the tablet); listed and shown as pins in plan and 3D | 4 |
| later | IFC export; sun study (the project's latitude and orientation are in the LH3D file); renders; DXF export | — |

## Open questions to the user

1. **Tablet**: which one (iPad, Android)? Offline use required? Where should project files live on the tablet
   (browser storage, iCloud/Files, a small sync server)? — D-002.
2. **Stack**: any preference or aversion between Bevy, `egui` + own renderer, or a TypeScript UI over a Rust core?
   — D-002.
3. **LH3D**: one-shot import, or keep editing in LH3D in parallel (round trip)? Which objects matter most (furniture,
   materials and textures, terrain, cars, lights)? — D-003.
4. **Drawings**: expected standards and outputs (French conventions, 1/50 and 1/100, PDF, DXF for an architect or
   an electrician)?
5. **Technical networks**: documentation of the existing (schematic, enough to find a pipe in a wall), or design
   with sizing (cable sections, drainage slopes, NF C 15-100 checks)?
6. **Notes and photos**: how many photos per project, taken on the tablet? Shared with others (read-only web link)?
7. **Users**: single user, or several people editing the same house?
8. **Repository**: public or private on GitHub? Licence?
