# Step 5 — asset library

Plan: [etape-5-asset-library.md](../etape-5-asset-library.md), while the step is open.

## Done

| Lot | Change | Content |
|---|---|---|
| 5a — the asset library | its own change | D-new-asset-library adopted: a library is a directory tree of `.glb` exports, its folders the catalogue's categories, each export describing itself in its glTF scene's `extras` (kind, label, placement, plan symbol; a door's or window's parts named by their role), its picture rendered by Blender beside it; an asset named by its file's stem, kept forever once released; `h3d_core::library` reads `(path, bytes)` pairs, the app finds them: a few embedded within 1 MiB, the others imported on demand (files or a `.zip`, natively also a directory named in the settings; kept in `IndexedDB` in a browser), the open project's copies (`library/<name>.glb`, made when an asset not embedded is placed); doors and windows assembled by the core from a kit, LH3D's meshes mirrored in their opening's frame for the hanging set and replaced by our kit when the count of leaves or sliding changes; library meshes scaled onto their object's box; LH3D's tree sprites imported as broadleaf trees at their size; adding and replacing an object as edits. D-004 revised (R-new-library): exports in a tree of categories, self-describing, with a picture. D-005 revised (R-new-hanging): a filling keeps the hanging its mesh shows, a library mesh scaled onto its box, the schema to 6 at the lot that writes it. Glossary: library, catalogue, embedded and imported asset, kit, hanging, sprite. **Review** (a fresh Claude Code subagent, 2026-12-09): one blocking finding fixed (which copy of an asset wins: the project's, then the embedded, then the imported, rather than two orders and duplicates undecided); fixed: the bundle's copy made by the app outside the edit, dropped at save when unnamed; objects standing by their bounds' bottom centre, D-004's origin convention following; `aliases` in the metadata; a kit's roles by its nodes' name prefixes; the kit implied for a door or window with no asset; imported assets kept natively in the app's data folder, D-002 to revise at 5f; axes and reasons added (the budget, precedence, the plan symbol, sprites, the LH3D meshes' own axis; D-004's tree of exports); the wasm's size cited from etape-4 rather than written in the journal; the plan's 5a row aligned and the corrections recorded below; remarks taken: the sprite's height as one number, to confirm at 5e; the mirror's axes, the hanging unknown and the mesh left after a switch; D-005's `Object` scale field; pictures within the budget; the bundle's `library/` folder and `gltf`'s `extras` feature in 5b; test names; stems breaking the rule; files a library ignores. Not taken: a revision of D-008, the new entry carrying the assembly and the scaling. |

## Corrected

* The plan's 5a row, from 5a: it asked for a catalogue file, an outline drawn from the mesh in plan and materials
  overridable per element; the ADR chose the tree as the index, a box or a circle in plan (drawn symbols at step 6)
  and materials named by role, their override left for later. Rows 5b to 5f made to follow the ADR (precedence of the
  project's copy, the kit implied, the `library/` folder, where imported assets are kept, the test names).
* D-005's text listed a `scale` field for `Object`, which the model never had (`model.rs`); removed with
  R-new-hanging.

## Measured
