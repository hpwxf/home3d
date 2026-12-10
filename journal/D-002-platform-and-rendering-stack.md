# D-002 — Platform and rendering stack

| | |
|---|---|
| **Identifier** | D-002 |
| **Date** | 2026-12-10 (last revision, [R-new-keyboard](#r-new-keyboard)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Changes** | the lot-0c spike (`cbc7cb92`, `spikes/`); adopted in the change that removes it; storage as built, at 4c ([R4](#r4)); saving on demand, saved dates and managing the projects kept, outside a step ([R5](#r5)); our assets imported, kept, at 5k ([R6](#r6)); the iPad's keyboard on a field's first tap, at the user's check of step 9 on the iPad ([R-new-keyboard](#r-new-keyboard)) |
| **Relations** | D-003 (the model the stack renders and the bundle it stores); `make_sound` journal/D-007 (egui chosen there too); `pdf-shrinker` journal/D-018 (the same core in the browser, on GitHub Pages) |

## 1. Context

The tool must run on a desktop computer and on a tablet, be written in Rust, and show a plan view, a 3D view, and
later sections and printable drawings. The scenes are small by 3D standards (one house, a few hundred elements, a few
dozen furniture meshes), so raw rendering performance is not the constraint; touch interaction, start-up time,
offline use and file access on a tablet are.

The target tablet is an **iPad, through Safari**; the tool must work offline and needs no server ([R1](#r1)).

Saving arrives at step 4 ([R4](#r4)). Until the repository is public, the iPad reaches the app
over plain HTTP on the local network: the page is not a secure context, and the Origin Private File System and
`navigator.storage` (its quota, its persistence) need one. A project's bundle is a few megabytes (the user's: 3.6 MB
of meshes and pictures); its model a few dozen kilobytes (87 KB). The user asked the iPad to save by itself after
every edit, with an export to Files by hand; then, using it, to save only on demand, autosave a choice, each
project kept with the date it was saved, and several removed or one renamed at once ([R5](#r5)).

## 2. Options considered

**Delivery:**

* **Web first**: Rust compiled to WebAssembly, served as a web page installable as a PWA; the same crates also build
  a native desktop binary. One code path reaches iPad, Android, macOS, Windows, Linux. Limits: browser storage and
  file access on iPadOS (no File System Access API in Safari), wasm size.
* **Native only**: desktop binaries, and a native iPad app. Full file access and performance, but iOS builds of a Rust
  GUI are immature (winit does not adopt `UIScene`; `make_sound` needed a UIKit shell, its D-010).
* **Wrapped web**: the web build inside Tauri (desktop and, since Tauri 2, mobile). Native file access, one more
  toolchain.

**Project storage on the tablet** ([R1](#r1)):

* browser storage (Origin Private File System), with manual import and export of the bundle file through the iPad's
  Files and share sheet;
* the file system through a wrapped build;
* a sync server.

**Which browser storage** ([R4](#r4)):

* the Origin Private File System: files, but only in a secure context;
* **`IndexedDB`**: a database of values, bytes included, in any context;
* `localStorage`: strings, a few megabytes in all.

**When a browser keeps a project** ([R5](#r5)):

* after every edit, as files would never be;
* **on demand** (Save), and after every edit only when the user turns autosave on, a setting kept across sessions.

**What is written after an edit** ([R4](#r4)):

* the whole bundle, zipped again;
* **the model alone** (`model.json`), the bundle written when its files change: at import, as no edit changes
  them.

**The settings** ([R4](#r4)):

* in the projects' database;
* **eframe's own storage** (its `persistence` feature): `localStorage` in a browser, a file natively.

**UI and rendering framework:**

* **Bevy** (+ `bevy_egui` for panels): ECS, PBR renderer with shadows, glTF loading, picking, gizmos, cameras, wasm
  support. Heavy, and its advanced features need WebGPU.
* **`egui`/`eframe` + an own `wgpu` renderer**: immediate-mode UI that runs natively and on the web, touch support,
  small; the 3D renderer (and picking) is ours to write.
* **Rust core in wasm + TypeScript UI + three.js**: the richest web UI and 3D ecosystem, but the UI and the renderer
  are not Rust, and the native desktop build disappears. Not part of the spike ([R1](#r1)).

**Graphics API:** `wgpu`, WebGPU where available, WebGL2 as the fallback.

**What differs between native and web** ([R3](#r3)):

* `cfg(target_arch = "wasm32")` wherever the UI needs it;
* one `Platform` trait, a native and a web implementation, the UI asking it for its capabilities;
* two front-end crates.

## 3. Decision

* **The core is UI-agnostic Rust**: the model, geometry, drawings and file formats live in crates that know nothing
  of the UI or the renderer, tested on the host. The front end consumes them.
* **Web first**, through WebAssembly, with a native desktop build of the same front end. Safari on iPad is the
  reference browser: a feature that fails there is not done ([R1](#r1)).
* **Storage on the tablet**: the browser's own storage, with import and export of the bundle (D-003); no server, no
  wrapped build for now ([R1](#r1)). As built ([R4](#r4)):
  * projects kept in `IndexedDB`, each under a name of its own (an import never overwrites a project kept): its
    bundle, written when it is first kept or its files change, and its model, written at each keeping, both in one
    transaction with the date and time of the keeping; each request answered with the ticket of the project it is
    about; a keeping failed said, tried again by Save again or, with autosave, the next edit, and asked about
    before another project opens;
  * a project is kept when the user asks (Save), or after every edit when autosave is on
    ([R5](#r5)): autosave a setting, off by default; changes not kept are changes that
    would be lost, asked about before another project opens (save first, export first, or go on without), and the
    page asks before its tab closes or reloads (`beforeunload`, through the `Platform` trait), which Safari on the
    iPad may not show;
  * a tablet's keyboard brought up by the first tap on a field: Safari shows it only when an input takes the focus
    within the touch, and eframe focuses its hidden input a frame later; each field the user types into marks the
    frames a finger presses it (`app/typing.rs`), the app tells the page through the `Platform` trait, and the page
    focuses eframe's hidden input as that finger lifts from a short tap ([R-new-keyboard](#r-new-keyboard));
  * a list in the app to open them again, each with the date it was last saved; a window to manage them, several
    removed at once, asked first, or one renamed, a name taken refused; the name a project is kept under is its
    name, its heading and its export's, the project open following its renaming;
    Export downloads the bundle, which Safari puts in Files; Open imports one;
  * on the desktop, projects are files: Save writes the bundle again where it was read or last saved, whole or not
    at all (written beside it, then renamed), Save as asks where, its name ending in `.h3d`, and changes not saved
    are asked about before they are lost (another project opened, the window's close button), save first then go
    on; macOS's ⌘Q excepted, which winit does not ask the app about (a reserve, roadmap);
  * the settings in eframe's storage, `localStorage` in a browser, written as soon as they change;
  * our assets the user imports (D-011) kept as the files imported, for the next session to import
    again ([R6](#r6)): in a browser in an `IndexedDB` store of their own (`assets`, the database's
    version 3), apart from the projects; on the desktop in the app's data folder (`assets/` in eframe's storage
    directory); natively also a directory of assets named in the settings, and one of detailed assets
    (D-011, R1), both read in place at each start;
  * all of it behind the `Platform` trait: its `save_file`, its `store`, which only a browser has, and its
    `keep_asset` and `kept_assets`.
* **`egui`/`eframe` with an own `wgpu` renderer** ([R2](#r2)): the 3D view is a paint callback drawing our pipeline
  inside egui's render pass, the plan is drawn with egui's painter. `egui-wgpu` picks WebGPU when the page has it and
  falls back to WebGL2 by itself; the renderer keeps to what WebGL2 allows.
* **Hosting over HTTPS** ([R2](#r2)): Safari exposes WebGPU only to secure contexts. The published app is a static
  site served over HTTPS (GitHub Pages, as `pdf-shrinker`'s D-018); plain HTTP on the local network stays a
  development convenience, in WebGL2.
* **Photorealistic images come from Blender**, not from the app's renderer ([R2](#r2)): the scene exported as glTF
  and rendered by Cycles, through the same headless Blender the asset pipeline drives (lot 0e).
* **One application crate for both targets, `h3d-app`, over a thin platform layer** ([R3](#r3)): what differs
  (storage, file dialogs, external tools such as Blender, several windows, all cores) sits behind the `Platform`
  trait, which also reports what the platform can do. The UI asks it; `cfg(target_arch)` stays in the platform
  module and the entry points.
* **Native may do more, never something required** ([R3](#r3)): a native-only feature never becomes necessary to read
  or edit a project. A project saved natively opens and edits on the web.
* **No native iPad app for now** ([R3](#r3)): the iPad is served by the web build.

## 4. Why

* **Web first rather than native only.** One build reaches the iPad without the App Store and without a UIKit shell;
  the desktop keeps a native binary from the same crates.
* **Browser storage with import and export rather than a wrapped build or a server.** The user works alone, with a
  few dozen photos per project (D-003); a server or a second toolchain would cost more than the manual export.
* **`IndexedDB` rather than the Origin Private File System** ([R4](#r4)). Over the plain HTTP
  that serves the iPad until the repository is public, a page has no secure context, and Safari gives it no private
  file system; `IndexedDB` holds bytes in any context. Rather than `localStorage`: a few megabytes of strings would
  not hold a bundle.
* **Keeping on demand, autosave a choice, rather than after every edit** ([R5](#r5)). The
  user, editing the house, wants to try things and keep only what they decide, as with a file; a keeping after
  every edit wrote over the version they would have gone back to. Autosave stays for those who prefer it.
* **The date kept by the store, in a store of its own, rather than in the model or the bundle**
  ([R5](#r5)). It is the browser's record, not the project's: an exported bundle does not
  carry it, and projects kept before it read as they were, without a date.
* **The name kept under as the project's name rather than two names** ([R5](#r5)). A
  project renamed in the list would otherwise show and export its old name. The name is read from the list when the
  project opens, so a renaming writes nothing else: a model not saved is not saved by it.
* **The page asking before it closes rather than nothing** ([R5](#r5)). With autosave off,
  a tab closed or reloaded would lose the changes without a word: the browser tells the app nothing, so the page's
  own `beforeunload` asks, while changes would be lost.
* **The model at each keeping rather than the whole bundle** ([R4](#r4)). The model is a few
  dozen kilobytes, written in milliseconds; zipping megabytes of meshes again after each edit would stall the iPad's
  one thread for nothing, the files being the same.
* **eframe's storage for the settings rather than the projects' database** ([R4](#r4)). It
  reads synchronously when the app starts, natively too; a few bytes fit `localStorage`.
* **egui + own renderer rather than Bevy** ([R2](#r2)). The spike measured the same scene in both
  (`docs/plan/avancement/etape-0.md`). On the reference target, Safari on the iPad, egui shows its first frame in
  629 ms against 3.6 s for Bevy, and holds 60 fps against about 33; the iPhone and Chrome give the same picture. The
  wasm is 2.0 MiB compressed against 8.6 MiB, and a release web build takes 30 s against 5 min. Bevy's strengths
  (PBR, shadows, atmosphere, compute-based passes) are mostly off in WebGL2, so the tablet would pay their weight
  without their benefit. Its ECS would also need a constant sync from the editor's document model (D-003), which
  owns undo and saving.
* **egui rather than a TypeScript UI.** The native desktop build and a single language are kept; `make_sound` chose
  egui for the same tool family (its D-007) and its practices carry over (offscreen tests with `egui_kittest`).
* **Blender for photorealism rather than a realistic real-time renderer.** It needs no code in the app and nothing on
  the tablet; Blender is already part of the toolchain.
* **A `Platform` trait rather than `cfg` through the UI, or two front ends** ([R3](#r3)). The UI stays one piece of
  code, built and tested once; a test hands it a fake platform with chosen capabilities. Two front ends would
  duplicate the UI; `cfg` scattered through it would leave the web paths untested on the host.
* **Native extras that are never required** ([R3](#r3)). The user wants more on the desktop (Blender, several
  windows, speed) as long as the web keeps a complete minimal tool; a project that only native could edit would
  split the user's data in two.

## 5. What would change our mind

* A need for a realistic real-time walkthrough on the tablet, once WebGPU is common: a Bevy front end can be added
  over the same core, as a separate viewer, without touching the model.
* The own renderer growing past what one person maintains (materials, shadows, picking, gizmos): reconsider Bevy, or
  a rendering crate on `wgpu`.
* Safari on iPad lacking what the app needs (WebGL2 limits, memory): consider the wrapped or native delivery.
* The browser's storage proving unreliable on iPadOS (projects evicted after days without a visit, import and export
  too awkward for daily use): the page added to the Home Screen, HTTPS and `navigator.storage.persist()`, or a
  wrapped build (Tauri).
* Touch handling in egui proving inadequate for drawing walls with a finger: a native gesture layer, or another UI.
* A field need the web cannot meet on the iPad (offline photos lost to storage eviction, iCloud files): a native iPad
  app, with a UIKit shell as `make_sound`'s D-010.
* Opening a `.lhzd` or a project from Finder ("Open With") becoming important: winit has no API for that event; an
  `objc2` patch of the application delegate, or Tauri.

## Revisions

<a id="r0"></a>
### R0 — 2026-12-07

Proposed at the opening of the repository; the framework is left to a spike.

<a id="r1"></a>
### R1 — 2026-12-07

The user's framing answers: iPad and Safari as the target, offline, browser storage with import and export of the
bundle, no server; the spike compares Bevy and `egui` + own renderer only.

<a id="r2"></a>
### R2 — 2026-12-07, lot 0c

Adopted after the spike: egui with an own `wgpu` renderer. Measured on a desktop, an iPhone and an iPad, in Safari
and Chrome (`docs/plan/avancement/etape-0.md`). Added: hosting over HTTPS for WebGPU, photorealism through Blender.
The spike's code was removed; it stays readable with `git show cbc7cb92:spikes/<path>`.

<a id="r3"></a>
### R3 — 2026-12-07, lot 0d

Native and web from one crate: the `Platform` trait and its capabilities, native extras never required to edit a
project, no native iPad app for now. Asked by the user: more features natively, as long as the minimal tool is shared
with the web.

<a id="r4"></a>
### R4 — 2026-12-08

Lot 4c: saving, as built. The iPad reaches the app over plain HTTP, where Safari gives no private file system: the
browser keeps projects in `IndexedDB`, the model after every edit (the user's choice) and the bundle when its files
change; the desktop saves files; eframe keeps the settings. The spike on the iPad (2026-12-08, Safari 27.2, which
reports a desktop user agent, a page served over plain HTTP on the local network, not added to the Home Screen): no
secure context, so no `navigator.storage` (no Origin Private File System, no persistence asked); `localStorage`
takes 1 MB and refuses 6 MB (`QuotaExceededError`); `IndexedDB` writes and reads back intact 10, 50 and 200 MB, in
70, 339 and 1150 ms, read in 7, 32 and 187 ms. A project kept there was still in the list, as corrected, after
Safari was closed and opened again (the user's check of lot 4c). How long Safari keeps it without a visit is not
measured.

<a id="r5"></a>
### R5 — 2026-12-09

Outside a step, at the user's request: a browser keeps a project on demand (File > Save), after every edit only when
autosave is on (a setting, off by default, in File > In this browser); changes not kept are asked about before they
are lost. Each keeping records its date and time, in a third object store (`saved`), the database's version 2;
projects kept before read without a date. File > In this browser > Manage… removes several projects at once, asked
first, and renames one, refusing a name taken; the name kept under is the project's name. The page asks before its
tab closes or reloads while changes would be lost.

<a id="r6"></a>
### R6 — 2026-12-09

Lot 5k, for step 5's library (D-011): the assets the user imports are kept for the next session, as
the files imported (an export or a zip), so that a session imports them again as the user did; in a browser in an
`IndexedDB` store of their own beside the projects (the database's version 3), on the desktop in the app's data
folder. Natively, a directory of assets named in the settings is read in place at each start, a library the user
fills by hand, and a directory of detailed assets (`cargo xtask assets --detail`'s), which stand in for the low ones
(lot 5m). `Platform` gains `keep_asset` and `kept_assets`, which a platform without storage leaves empty.

<a id="r-new-keyboard"></a>
### R-new-keyboard — 2026-12-10

The user's check of step 9 on the iPad (9w): the keyboard did not always come up when a text or number field was
tapped. eframe 0.38 brings it up on iOS by focusing a hidden input in its own `touchend`, but only when that input
already has the focus: egui gives a field the focus in the frame after the touch ends, outside it, where Safari
refuses the keyboard; a second tap brought it up. eframe's README says as much ("It doesn't always work"). The app now
tells the page, through `Platform::text_field_pressed`, whether a finger presses a field it marked (every `DragValue`
and `TextEdit`, added through `TypedFields`); the page's `touchend`, in the capture phase before eframe's, focuses the
hidden input (the canvas's next sibling) for what egui counts a click (within 6 points and 0.8 s), and eframe keeps it
focused. A drag on a number field is no tap: no keyboard. Natively and in the tests, nothing to do. Its review held that
a number field (a `DragValue`, a button until the frame after its click) would set no IME output in the click's frame,
so that eframe would blur the input again before the field's text edit focuses it outside the touch: a field clicked
now says it takes the keyboard in that frame (an IME output, unless the field gave one). The user's check on the iPad
found the keyboard on the first tap in most cases, a second tap bringing it in the configurations left, which were
not identified; accepted so. Left as they are:
a tap so quick that no frame runs between `touchstart` and `touchend` (a slow frame) falls back on a second tap; egui's
own fields of the colour picker are not marked.

