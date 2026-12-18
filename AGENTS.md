# AGENTS.md — technical specifics of this repository

**This file is the single source of truth for agents** (Claude Code, Junie, Codex, …). Tool-specific files such as
`CLAUDE.md` are local, untracked, and only point here plus tool-specific notes; anything that matters for the
repository belongs in this file or in a file it routes to (journal/D-001).

## What this is

`home3d`: a 3D modelling tool for a house or flat, written in Rust, usable on a desktop computer and on a tablet.
Inspired by *Live Home 3D* (LH3D), whose existing project (`projects/*.lhzd`) must be imported. Beyond LH3D's plan
and 3D views, the goals are: 2D plans for print, sections, technical networks (electricity, water, telecom,
drainage…) and notes located in space, with photos.

The stack (journal/D-002): web first through WebAssembly, `egui`/`eframe` with an own `wgpu` renderer, Safari on
iPad as the reference browser. Where the project stands is in `PLAN.md`, and only there.

## Where to read

| Need | Read |
|---|---|
| Project state, the lots pending | **`PLAN.md`, first** |
| Steps to come, open questions | `docs/plan/roadmap.md` |
| Reviewing a lot before it closes | `docs/plan/review.md` |
| The decisions in force | the index in `journal/README.md` |
| Why a choice was made | `journal/` (ADRs in English; format in `journal/README.md`). Fields 1–5 are the text in force; read `## Revisions` only for history (`sed '/^## Revisions/q'`) |
| How the app's UI behaves, tool by tool | `docs/ui.md` |
| Which browsers the web build runs in: the minimum estimated, the versions confirmed | `docs/web-compatibility.md` |
| Terms (English ↔ French, building vocabulary) | `docs/GLOSSARY.md` |
| The Live Home 3D file format, as observed | `docs/lh3d-format.md` |
| Similar projects, references to read, crates to use, licences of third-party models | `docs/research/similar-projects.md` |
| How Live Home 3D designs roofs (its help, the Pro edition) | `docs/research/lh3d-roofs.md` |

## Working rules

* **This file holds rules and routes, never state** (journal/D-006): no step number, no "not yet", no "a placeholder
  until". State is `PLAN.md`'s; a sentence here that the next lot would make false belongs there. The layout
  table below is a route: the change that adds or moves a module updates it.
* **Read `PLAN.md` first**, then only what the current lot needs. Keep `PLAN.md` slim: one short line per step,
  and for a step in progress its pending lots only. A lot done moves, in the change that ends it, to
  `docs/plan/avancement/etape-N.md` (with its measurements). A step's plan (`docs/plan/etape-N-*.md`) lives only
  while the step is open.
* **Architectural decisions go in `journal/` as ADRs** (format in `journal/README.md`), committed *before or with*
  the code they describe, as the first file of that change. If the implementation diverges from a recorded
  decision, *revise* the entry (status `adopted, revised`, a dated `Rn` under `## Revisions`, fields 1–5 updated)
  rather than opening a new one. A line names its new entries and revisions provisionally, and they get their
  numbers when it lands (see "Parallel work"); a number on `master` is final and never reassigned. A line's
  revisions of one entry that go back and forth on the same points are merged into one before it lands; distinct
  points stay apart (journal/D-001, R6). Keep the index in `journal/README.md` current.
  An assistant plan that carries an architectural decision must be tracked.
* **Language**: everything in the repository is in **English** (code, comments, commit messages, `PLAN.md`,
  `docs/`, `journal/`), with the terms of `docs/GLOSSARY.md`. Conversation with the user is in French; the
  glossary's French column keeps the translation stable (journal/D-001).
* **Deviations are recorded, not silently corrected** (journal/D-001, R7): when a lot finds the plan,
  a document or an earlier claim wrong, it corrects it in the same change and says so, in the progress file's
  "Corrected" section, or for work outside a step in its change's message.
* **Measurements** (wasm size, frame times, import timings) go in `docs/plan/avancement/`, never here.
* **Version control is `jj`, colocated with git** (`jj git init --colocate`): the repository stays a plain git
  repository for GitHub and for contributors who use git only. One `jj` change per lot, described in English.
  The main branch (the `jj` bookmark) is **`master`**, never `main`; CI triggers on it.
  `jj` snapshots every file that is not ignored, at every command: a new directory that will hold build outputs
  (a `target/`, a `dist/`) is added to `.gitignore` *before* the first build in it.
* **A lot starts from its acceptance tests** (journal/D-001, R3). In the step plan, each lot's "Done when" says
  how each criterion is checked: by a test, named, or, for what no test can show (on the iPad, by eye against
  LH3D, a frame time), by which check, recorded where. The tests come first in the lot's change: written, run once
  to see them fail for the reason the lot addresses, then made to pass by the code. A test on the user's project
  skips when `projects/` is absent; its expected values live in `projects/expectations.toml`.
* **Definition of done**: a lot is done only when its acceptance tests pass, it has been reviewed (next rule), and
  these pass locally (the exact commands CI will replay):

```sh
cargo fmt --all -- --check
cargo machete
cargo clippy --locked --all-targets --all-features --no-deps -- -D warnings
cargo test --locked --all-features
cargo clippy --locked --package h3d-core --package h3d-app --package h3d-lh3d --package h3d-print --package h3d-l10n --target wasm32-unknown-unknown --no-deps -- -D warnings
cargo xtask arch
cargo xtask adr check
```

  `cargo xtask ci` runs exactly these (`xtask/src/main.rs`, `CI_STEPS`), and `.github/workflows/ci.yml` replays
  them one per step, in the same order; a change to one changes all three, and `xtask`'s tests fail until it
  does. The workflow keeps the plain form those tests read: no other `cargo` command, none of the keys or
  `$GITHUB_ENV`/`$GITHUB_PATH` writes that skip a step or change what it runs (journal/D-006, R2, R4).
  `cargo machete` is `cargo-machete` 0.9 or later (0.7 chokes on `resolver = "3"`):
  `cargo install cargo-machete --locked`.
* **A lot is reviewed by a fresh context before it closes** (journal/D-001, R3). Once the commands pass, someone
  with no part in the lot reviews its diff against its row of the step plan and `AGENTS.md`, following
  `docs/plan/review.md`: a new session of any agent given that brief, or a person. A command that follows its own
  review recipe, or may run in the author's session, is not such a review. Each finding is fixed in the lot's
  change or recorded as a reserve in the progress file; the lot's row there says who reviewed it and what came of
  it. Work outside a step has no progress file: its review goes in the message of its last change
  (who reviewed, what was fixed, what was set aside and why). A reserve still open, from any review, also goes in
  `docs/plan/roadmap.md`, under the step that will treat it, and leaves it when treated.
* **CI minutes are counted while the repository is private**: run `cargo xtask ci` locally before any push, push
  only when the user asks, several changes at once rather than one by one. Documentation-only changes
  (`**.md`, `docs/`, `journal/`) do not run CI.
* **A release is a tag `vX.Y.Z` on a commit of `master` whose CI has passed** (the workflow checks it), `X.Y.Z` the workspace's version in
  the root `Cargo.toml`, raised beforehand in a change of its own (journal/D-015). Pushing the tag, when the
  user asks, runs `.github/workflows/release.yml`: the web build attached to a GitHub release and deployed to GitHub
  Pages. That workflow is not the definition of done and `xtask` does not read it.

## Parallel work

Several agents, or people, may work at once, each on its own branch (journal/D-001, R2, R5, R6). Where a
branch is worked does not matter to these rules: another working tree on this machine, another clone on another
machine, a session in the cloud. They hold the same with git or `jj`; only the commands differ.

* **A parallel line** is a branch (a bookmark, in `jj`) from `master`. On this machine it gets its own working tree:
  `git worktree add ../home3d-<name> -b <name> master`, or `jj workspace add ../home3d-<name>` then
  `jj bookmark create <name>`; `projects` there is a link to the main one's (`ln -s ../home3d/projects`), ignored
  like it. On another machine it is a clone, with its own copy of `projects/`, never committed.
* **Lines are not recorded on `master`.** What is open is read from the repository itself: the branches
  (`jj bookmark list --all`, `git branch -r`), the pull requests (`gh pr list`), what a line rewrites
  (`git diff --stat master...<branch>`). A line that wants to be seen pushes its branch, when the user asks; it
  opens its pull request only once numbered (below), since CI refuses provisional identifiers bound for `master`.
  An experimental line announces nothing. `PLAN.md` on `master` says only which branch carries a step in
  progress; a session on a line reads `master`'s rules from `master` (`jj file show -r master AGENTS.md`), its own
  `PLAN.md` being the line's.
* **On another machine, `master` is what was last pushed.** A line there fetches and rebases onto `origin/master`
  (`master@origin` in `jj`); a rule that must reach it is pushed first, when the user asks.
* **`master` has priority.** A line rebases onto `master` before landing, never the reverse; it resolves the
  conflicts, adopts the rules `master` gained meanwhile, and replays `cargo xtask ci` on its rebased tip.
* **ADR identifiers are provisional on a line, numbered when it lands** (journal/D-001, journal/D-006):
  * a new entry is `journal/D-new-<slug>.md`, cited `D-new-<slug>` (its index row too); a new revision of an entry
    already on `master` is `R-new-<word>`, its anchor `r-new-<word>`, the word unique in the tree; a slug or a word is
    lowercase ASCII letters, digits and `-`; a new entry's own revisions are `R1`, `R2`… as usual;
  * they are cited anywhere in the tree, never in a commit message, which is not rewritten: a message names the
    entry in words;
  * once rebased, the line runs `cargo xtask adr land` as its last change: it numbers the entries after `master`'s
    last, in the order of the index, and each new revision after its entry's last; renames the files; rewrites
    every citation; prints the numbers, for the pull request. The numbering stays a change of its own: if `master`
    takes a number before the line lands, the line drops that change, rebases, and runs `adr land` again;
  * `cargo xtask adr check` refuses a gap or a repeat among numbered entries or an entry's revisions, a provisional
    identifier outside the grammar or that names nothing, and any provisional identifier bound for `master` (a pull
    request into it, a push to it, a git branch `master` checked out). A pull request that changes only
    documentation runs no CI: `adr land` before it is the guard.
* **Two lines avoid rewriting the same area.** Before starting, a session looks at what the open lines rewrite
  (above); when two must, the line that lands second pays the merge.
* **Decisions shared between agents go in the repository**, never only in one tool's memory: an agent of another
  tool, or a person, must find them (journal/D-001).

## Commands

```sh
cargo xtask ci                      # the commands of the definition of done, stops at the first failure
cargo xtask arch                    # the architecture rules alone (journal/D-006)
cargo xtask adr check               # the journal's rules alone (journal/D-006)
cargo xtask adr land                # numbers a line's provisional ADR identifiers: its last change before landing
cargo test -p h3d-core some_name    # one crate, one test
cargo run -p h3d-app [-- <project>]  # the app, native, opening a .h3d or a .lhzd if named
cargo xtask web                     # the app for the browser, into dist/web/
cargo xtask serve                   # builds, then serves dist/web/ on port 8642 to the local network (an iPad)
cargo xtask assets [door …]         # exports assets with Blender, headless, and rewrites assets/MANIFEST
cargo xtask assets --detail [door …]  # the detailed exports for the native app, into assets-hd/ (local, ignored)
cargo run -p h3d-cli -- import <in.lhzd> [-o <out.h3d>] [--svg <dir>] [--force]   # LH3D → bundle, report, SVGs
cargo run -p h3d-cli -- info <project.h3d>   # what a bundle holds
cargo run -p h3d-cli -- drawing <project> [--level <name|n>] [--scale 100] [--paper a3] [--portrait] [--date …] [--section x0,y0,x1,y1 [--depth m] | --elevation north|south|east|west | --roof-plan] [--site] -o <file.svg|.pdf>   # a level's plan, a section, an elevation or the roof plan on a sheet
```

`cargo xtask` is an alias in `.cargo/config.toml`. The toolchain (1.100.0, with the `wasm32-unknown-unknown`
target) is pinned in `rust-toolchain.toml`. `cargo xtask web` needs the `wasm-bindgen` CLI at exactly the version
`Cargo.lock` gives the crate (pinned in the root `Cargo.toml`); it checks and prints the install command.
`cargo xtask serve` is plain HTTP: browsers give the page WebGL2, not WebGPU, which the renderer must handle.
`cargo xtask assets` finds Blender through `BLENDER`, the `PATH`, or `/Applications/Blender.app`. Convert the user's
project into `projects/out/` (ignored, like all of `projects/`); its expected values are in `projects/expectations.toml`.

## Layout

| Path | Role |
|---|---|
| `crates/h3d-core` | the UI-agnostic core (D-002, D-005): `model.rs` (levels and parametric elements, the project's layers), `edit/` (edits applied with their consequences, and their history, D-009: `mod.rs` the edits, their errors and `apply`, `elements.rs` an element put, removed or moved, several removed at once, `walls.rs` a wall's end moved, a wall cut, walls merged, `gables.rs` a roof's gables closed by walls, the walls following a ridge turned or a roof put whose gables' edges changed, `regions.rs` rooms cut and merged, `follow.rs` rooms, slab openings and floor slabs following the walls an edit moved, measurements' ends bound to a wall following it, `history.rs` undo, redo, a drag as one edit, `storeys.rs` storeys added, removed and set, `materials.rs` a surface's material set, `copy.rs` elements copied to another level, a storey's walls from the outer walls below, `layers.rs` the project's layers added, renamed, removed, elements put on one, what an edit adds put on the layer chosen), `snap.rs` (a point snapped to the level's points, lines and steps, saying which, or along a direction forced; an opening slid along its wall's free stretches, or fitted to one, shrunk; an object's box stood against a wall's face, D-009), `cleanup.rs` (imported walls put right: joints, walls in line, duplicates, stubs; D-009), `align.rs` (a storey's walls lined up on the storey below's: the outer face, else the axis; the others squared to its frame; D-009), `underlay.rs` (an underlay placed by two points and the distance between them, or by two points matched to the plan, D-009), `floors.rs` (a split level's floors: rooms' zones out to the walls, doorways; what stands on them, the risers where they meet; D-005), `units.rs` (lengths and angles), `geometry.rs`, `id.rs`, `bundle.rs` (the `.h3d` file), `library.rs` (a library of our assets read from its files: names, categories, what each export says of itself, D-011), `sample.rs` (a synthetic house), `roof_plan.rs` (a roof plan, D-014: the tops of every level's roofs seen from above, their lines, what one hides of another dashed), `demo.rs` (the roof demo: a house on a cross plan, its roofs using every kind of side and segment, its gables closed), `section.rs` (a section or an elevation, D-014: the solids cut by a vertical plane, element by element, what lies beyond in the painter's order, the ground line, the storeys' level marks), `sheet.rs` (a sheet for print, D-014: a paper, a scale, a view placed on it in paper space, the frame and the title block, the print style's pens by family; a level's plan as printed, with its façades' dimensions, a section or an elevation, the site's elements on demand; any view placed, its north if it has one; made at export, never stored), `roofing.rs` (a roof made over a storey's walls, those below on a storey without walls, a room, or an outline drawn, standing on the storey's top or its floor, its sides from a template, a roof made again from one, turned a quarter; a sloped side's frame, a window placed on it, an edge split, a corner moved or removed, a side's segments added, removed and set; the roofs a wall may rise to, its top under them; D-009), `testing.rs` (what its unit tests share: `.glb` files written by hand), `plan/` (plan geometry derived from a level, D-007: `joins.rs` wall joins, `shapes.rs` booleans and triangles, `label.rs` room labels, `regions.rs` the regions the walls enclose, for rooms, floors and a roof over several, and where they leak, `drawing.rs` the primitives and their families, what a tap or a box selects, `level.rs` a level's drawing, the voids the stairs below open, `facades.rs` the façades' chained dimensions, generated for print, `symbols.rs` door and window symbols, `stairs.rs` a stair laid out, what it covers, its symbol), `solid/` (a level's solids in 3D, D-008: `mesh.rs` meshes and faces, `wall.rs` walls from their footprints, openings cut, a top turning at its apex or under the roof they rise to, `slab.rs` floor slabs, cut by the walls they rest on, and rooms' floors, `riser.rs` a split level's risers, `roof.rs` roofs from their imported faces, else generated from their outline and sides, their tops for a roof plan, a side's segments as bands, a slope's top at a point, each side's top, underside and edge in its materials and cut by the windows on their slopes, which it draws too, joined to the roofs it crosses, of any level, at their valley, a side's segment found under a point or a tap and drawn alone, `skeleton.rs` the weighted straight skeleton generated roofs are made by, `panel.rs` panels (solar panels), `glb.rs` meshes read with `gltf`, and the pictures a library export embeds, `kit.rs` doors and windows assembled from a kit, `meshes.rs` objects, doors and windows placed, `stair.rs` stairs' flights and landings) |
| `crates/h3d-app` | the application, native and web from one crate: `app.rs` (the frame and the views), `render.rs` (our `wgpu` pipeline in an egui paint callback, drawing into its own targets), `scene.rs` (the solids packed for the GPU and kept for picking, the texture array's layers, the selection's tinted parts, a roof's segment shown tinted over them, the palette by surface), `camera.rs`, `library.rs` (the assets embedded in the app, within their budget), `settings.rs` (what holds across projects: the language, automatic or chosen, the door and window convention, the keyboard's layout, the hidden elements' look in the plan, autosave in a browser, the walls see-through in the edit mode), `platform.rs` (the `Platform` trait: capabilities, the languages the user prefers, file picker, dropped files, files saved, drawings exported (PDF written natively), the clock, the browser's store of projects in `IndexedDB`), `app/editing.rs` (the edit mode in the plan: its state and tools, a tap, a hover or a drag sent to the tool chosen, the selection's handles painted), `app/editing/` (a module per tool: `panel.rs` the panel and its tools' buttons, Add and Select before the kinds, `select.rs` a drag moving what it starts on (a roof's corner, or a side's middle adding one) or drawing a rectangle that selects, Select narrowed to a kind, `wall.rs` walls drawn tap by tap, by a face or the axis, squared, their points typed, `snap.rs` what the tools snap to, said and named in the plan), `app/saving.rs` (saving and opening: deliveries, keeping in the browser, Save and Save as, File > New, the question before changes are lost, the settings kept), `app/kept.rs` (the projects a browser keeps: File > In this browser with Autosave and their saved dates, the Manage window removing several or renaming one, Save as… keeping a copy under a name typed), `app/loading.rs` (a project opening, shown step by step), `app/openings.rs` (doors and windows placed at the tool's sizes and fitted to their wall, or on a roof's slope, sized, duplicated, taken by their gap, dragged onto another wall), `app/regions.rs` (rooms, slab openings and floors filled or drawn, the gaps marked where a fill leaks), `app/menus.rs` (the menu bar and the windows it opens, D-010), `app/elements.rs` (the Elements window: the level's elements as a tree, or every level's by storey, or the level's by layer, several selected, a category deleted, hidden or shown at once, the storey's floor slab), `app/levels.rs` (the selection copied to another level, a storey's walls from the one below), `app/splits.rs` (walls and rooms cut, rooms merged), `app/split_levels.rs` (a room's floor offset typed), `app/objects.rs` (furniture: its angle, tilt and height typed, its copy, its turning handle; laid on a roof's slope), `app/stairs.rs` (the Stair tool: a stair placed by two taps, its shape and risers in the side panel; a stair selected set there), `app/roofs.rs` (the Roof tool: a roof over the walls, a room or regions chosen, or over a rectangle or a polygon drawn; a roof's elevation, its gables closed by walls, a template applied to it; a window placed on a slope, the Window tool's; a roof's sides set one by one, a side shown by a tap in the plan or in 3D, the segment shown drawn in both views and chosen by a tap in 3D, the pitch of every slope; its corner chosen, removed; a roof taken by a tap inside it), `app/annotations.rs` (the Measure and Text tools, a measurement's, a free text's and a room's name's fields), `app/exporting.rs` (File > Export drawing…: a sheet of a plan, the roof plan, a section placed in the plan or an elevation, previewed as printed, written through the platform; the session's section lines drawn in the plan, D-014), `app/catalogue.rs` (our assets: the catalogue, objects placed and replaced, assets imported, the library the views use), `app/status.rs` (the status bar: the last action's news, what to do with the tool chosen), `app/side.rs` (the side panel: its header of a fixed height, the selection's actions and fields in fixed places within a field column, its fold; the selection's layer), `app/materials.rs` (the Materials window: the surface tapped, the project's materials set on it, a picture or a colour made a material), `app/views.rs` (the views shown: 3D, plan or both, the divider; the roof plan in the plan's pane), `app/typing.rs` (the fields the user types into, marked when pressed, for a tablet's keyboard; the number fields, built by `number` alone, reading a decimal comma, and the language's separator in egui's formatter), `app/underlays.rs` (underlays imported through the file picker, their fields, their picture replaced in place, placed by two points tap by tap, the storey below's seen through meanwhile), `app/storeys.rs` (the Storeys window: storeys added, removed, renamed, their elevation and height; each level's eyes in plan and in 3D, its underlays shown, hidden and selected; the project's layers, their eyes, the one chosen), `app/shown.rs` (the levels each view draws besides the one shown, following it until an eye is tapped; the layers each view hides), `app/eye.rs` (the eye, every switch of what is shown), `project.rs` (the project open: a bundle, an LH3D import, the demos (the sample, the roofs); an edit refused as the user reads it, `Refusal`; a storey's name, else its rank's), `said.rs` (the core's errors and problems in the user's language, an exhaustive `match` per error, D-017), `painting.rs` (a plan drawing painted with egui, or a sheet previewed as printed), `mipmaps.rs` (a picture's mip chain, for underlays and the 3D view's textures), `web/index.html` (the page), `tests/app/` (UI tests with `egui_kittest`, headless: one test crate, `main.rs` the fake platform and the helpers shared, a module per area: `walls.rs`, `openings.rs`, `regions.rs`, `select.rs`, `edit_mode.rs`…) |
| `assets-hd/` | ignored: the detailed exports `cargo xtask assets --detail` builds for the native app, textured, each with its picture (D-011, R1) |
| `assets/` | a library (D-011): tracked `.glb` exports with their `.png` pictures in a tree of categories (`assets/<category>/…/<name>.glb`), and `MANIFEST`; `assets/src/<category>/…/<name>/` the source of each (`build.py`, a `.blend` if modelled by hand), `assets/src/_lib/` the Python they share (D-004) |
| `crates/h3d-lh3d` | the Live Home 3D importer (D-005), on bytes: `archive.rs` (the `.lhzd`), `xml.rs` (places, numbers, contours), the conversion, `ogre.rs` and `glb.rs` (meshes), `materials.rs` (HLMS datablocks to materials), `roofs.rs` (LH3D's roofs generated where they come out as its faces: the faces compared, its windows sorted onto their slopes or into their gables' walls, D-005), `debug_svg.rs`, `joins.rs` (LH3D's wall corners, to measure our joins); `tests/fixtures/house.xml`, an invented project; tests on the user's project skip when `projects/` is absent |
| `crates/h3d-print` | the drawings for print (D-014), UI-free: `svg.rs` (a sheet written as SVG, in millimetres, each family in its pen's ink and fill), `pdf.rs` (a sheet written as PDF with `krilla`, egui's font embedded; behind the feature `pdf`, natively only), `paper.rs` (what both share); `tests/` the sample's sheets as `insta` snapshots, the PDF's page |
| `crates/h3d-l10n` | the app's text in the user's language (D-017), UI-free: `lib.rs` (`Catalogue` of packs parsed once, English first; `Localizer`, a language negotiated with English behind it, message by message; the thread's language, `install`; `t!`; `number`, `signed`, `parse_number`, a number written and read in the thread's language), `locales/<language>/home3d.ftl` the packs, English the reference, French built in; every `t!` checked against the English pack by `cargo xtask arch` |
| `crates/h3d-cli` | the `home3d` command line (clap, native only): `import`, `info`, `drawing`; `tests/cli.rs` runs the binary |
| `crates/h3d-buildinfo` | the build identifier (short commit hash, `-dirty`) beside the version, D-012: `emit()`, called by the `build.rs` of `h3d-app` and `h3d-cli`, sets `H3D_BUILD_ID` and `H3D_VERSION` for `env!`; host only, never a dependency of the core |
| `xtask` | development automation, standard library and a few small crates (`anyhow`, `unicode-normalization`): `ci`, `arch` (`arch.rs`, the architecture rules; `messages.rs`, each `t!` against the English pack, and no literal text in the app's widgets, `MIGRATED`, nor a number field built outside `app/typing.rs`), `adr check` and `adr land` (`adr.rs`, the journal's numbers and provisional identifiers), `repo.rs` (what git and `jj` say: the files to commit, unpushed messages, the branch targeted), `web`, `serve`, `assets` |

## Rules that are easy to break

* **Personal data stays out of the repository, which is meant to be public.** `projects/` holds the user's real house
  (address, plans, photos) and is ignored by git. Nothing from it reaches a commit: no address, no dimensions or
  photos of the house in fixtures, docs or commit messages. Tests that need it skip when it is absent; committed
  test fixtures are synthetic. `cargo xtask arch` fails on any term of `projects/private-terms.txt` (UTF-8, one
  term of at least 4 characters per line, `#` comments; the user keeps it, ignored) found in a file that would be
  committed or in a commit message not yet pushed; case and Unicode form do not matter.
* **LH3D content is not ours to redistribute.** Meshes and textures inside a `.lhzd` come from LH3D's library: the
  importer may read them into the user's own project, but they never enter the repository as assets.
* **Every asset made with Blender keeps its source** (journal/D-004). Its source is
  `assets/src/<category>/…/<name>/` (`build.py`, plus a `.blend` only if modelled by hand); its export,
  `assets/<category>/…/<name>.glb`, and its picture beside it are regenerated by
  `cargo xtask assets <name>`, never edited by hand, and committed with the source and `assets/MANIFEST` in the same
  change: a test fails when a source changed without a new export. Never edit `MANIFEST` by hand.
* **Units and frame are fixed** (journal/D-005): metres in `f64`, angles in radians, `z` up; `x` and `y` as the
  LH3D file has them (roughly east and north), never rotated to true north, which is a property of the project (its
  compass); plan coordinates absolute, heights relative to the level's elevation. LH3D writes metres too; another
  unit is converted once, at the border (degrees typed by the user, the UI's `f32` when drawing).
* **Geometry is derived, never stored as the truth.** Walls, openings, slabs and roofs are parametric; meshes, plan
  outlines and sections are computed from them (journal/D-003).
* **The core never depends on the UI.** Model, geometry, drawings and formats know nothing of egui or `wgpu`
  (journal/D-002); the front end consumes them; `cargo xtask arch` fails if `h3d-core`, `h3d-lh3d`, `h3d-print` or `h3d-l10n`
  depends on a UI or browser crate. The renderer keeps to what WebGL2 allows: no compute shaders, no
  storage buffers.
* **What differs between native and web goes through `h3d_app::platform::Platform`** (journal/D-002, R3): the UI
  asks for capabilities rather than testing `cfg(target_arch)`, which stays in `platform.rs`, `stats.rs`'s clock
  and `main.rs` (`cargo xtask arch` checks it). A native-only feature may add, never be required to read or edit a
  project.
* **The web build's browser minimum moves with the toolchain and the dependencies**
  (journal/D-016). A change that may move it (the toolchain; a crate that depends on `web-sys` or
  `js-sys`: eframe, egui, wgpu, `wasm-bindgen`, rfd…; a WebAssembly target feature or flag; a `web-sys` feature, or
  JavaScript in the page or its script; CSS in `index.html`) estimates it again as `docs/web-compatibility.md` says,
  and updates that file and `docs/web-compatibility-imports.txt`, and the README's line when the minimum moves. A
  browser version seen to run is recorded there with its build.
* **Text the app shows is read from the language packs** (journal/D-017): through `t!` with a message
  added to both packs (`crates/h3d-l10n/locales/`), the French in the glossary's terms, a no-break space before `:`
  `;` `?` `!`; a number written with `h3d_l10n::number`, a number field built by `app/typing.rs`; an error of the core
  said by `said.rs`. `cargo xtask arch` refuses a literal text in a widget and a message missing from English; the UI
  tests run in English.
* **UI tests see what accessibility sees**: `egui_kittest` finds widgets by label. Text a test must find is a
  widget (`Label`), not painted text.

## Code style and lints

* Edition 2024; MSRV equal to the pinned toolchain (`rust-version` in the root `Cargo.toml`).
* Workspace lints in the root `Cargo.toml` (`clippy::pedantic` warn, `missing_debug_implementations`,
  `missing_docs`, `unreachable_pub`, `rust_2018_idioms`, `unsafe_code` denied, `clippy::allow_attributes`,
  `clippy::unwrap_used` outside tests); every crate opts in with `[lints] workspace = true`. Only
  `module_name_repetitions` is allowed workspace-wide (journal/D-006).
* A lint is silenced on the narrowest item, with `#[expect(lint, reason = "…")]`: an expectation that no longer
  holds fails, an `allow` would outlive its cause; clippy refuses an outer `#[allow]` and a missing `reason`. An
  inner `#![allow(lint, reason = "…")]` only where an expectation cannot hold, at a module's or a test crate's top
  (a module shared by several test files; `unwrap` in integration-test helpers). Prefer restructuring to silencing.
* Doc comments explain **why**, not what; every `pub` item has one (`missing_docs`). They say what the signature
  cannot: the unit, the frame, the sign convention, the case that returns `None`.

```rust
/// Returns the signed area.                                                    // no: the name said it
/// The area enclosed, positive when the points turn counter-clockwise.        // yes: the sign convention
```

* Prefer real types to aliases of primitives (a length, an angle, an identifier gets a newtype).

```rust
pub rotation: f64,    // no: radians? degrees, as the user types them?
pub rotation: Angle,  // yes: `Angle::degrees(90.0)` converts once, at the border
```

* Silencing a lint, the narrow way:

```rust
#[expect(clippy::cast_possible_truncation, reason = "a frame lasts milliseconds, far inside f32")]
let frame_ms = (now - last) as f32;
```

## Tests

* Unit tests in a `mod tests` at the end of the file; tests of a crate's public behaviour in its `tests/`;
  fixtures synthetic (`h3d_core::sample`, `crates/h3d-lh3d/tests/fixtures/`), never from `projects/`.
* **A rule on the repository splits by hermeticity** (journal/D-006): its logic in pure functions tested on
  synthetic cases; what reads only the files git would commit also runs as a test on the tree (`cargo test` alone
  sees a breach; it skips outside a git work tree); what depends on the environment (git history, CI's variables,
  an ignored file) or is too costly for `cargo test` (`cargo tree`) is an `xtask` command in the definition of
  done.
* **`proptest`** for invariants of geometry and numbers (an area survives a translation, a length reads back
  exactly): generators at the model's scale, tolerances relative. A failure writes `proptest-regressions/`, committed
  with the fix.
* **What the app draws is tested as data** where it can be: the drawing the core derives (primitives, with
  `insta`), the widgets through accessibility (`egui_kittest`). Image snapshots (`egui_kittest`'s `snapshot` and
  `wgpu` features) only from a lot that adopts them and shows they hold on CI, which has no GPU.
* **`insta`** for text outputs too long to assert by hand (SVG, reports, `home3d info`): snapshots in
  `tests/snapshots/`, committed and reviewed as diffs (`cargo insta review`, or `INSTA_UPDATE=always cargo test`
  then read the diff). Strip from a snapshot what home3d does not decide (a compressed size, embedded bytes,
  last-bit float noise between platforms); never put personal data in one.

## Errors

* **Libraries** (`h3d-core`, `h3d-lh3d`) expose `thiserror` enums, never `anyhow`: a caller can match on them.
  A cause is the error's `source()` (`#[from]`, `#[source]`), not repeated in its `#[error("…")]` message.
* **Binaries** (`home3d`, the app's native entry point) **and `xtask`** use `anyhow` and add context at each step
  (`.with_context(|| format!("cannot read {}", path.display()))`); they print an error with `{:#}`, which gives
  the whole chain on one line. The app's web entry point is the exception: its failure is a JavaScript value,
  handed to the browser's console. A report that keeps text, not errors, writes the chain the same way
  (`with_causes` in `h3d-lh3d`).
* No `unwrap` in library code outside tests. `expect("…")` only where a failure would be a bug, its message
  stating the invariant (`expect("the zip was written by this function")`).
