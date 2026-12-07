# D-002 — Platform and rendering stack

| | |
|---|---|
| **Identifier** | D-002 |
| **Date** | 2026-12-07 (last revision, [R1](#r1)) |
| **Author** | Pascal Havé |
| **Status** | proposed |
| **Changes** | — |
| **Relations** | D-003 (the model the stack renders and the bundle it stores) |

## 1. Context

The tool must run on a desktop computer and on a tablet, be written in Rust, and show a plan view, a 3D view, and
later sections and printable drawings. The scenes are small by 3D standards (one house, a few hundred elements, a few
dozen furniture meshes), so raw rendering performance is not the constraint; touch interaction, start-up time,
offline use and file access on a tablet are.

The target tablet is an **iPad, through Safari**; the tool must work offline and needs no server ([R1](#r1)).

## 2. Options considered

**Delivery:**

* **Web first**: Rust compiled to WebAssembly, served as a web page installable as a PWA; the same crates also build
  a native desktop binary. One code path reaches iPad, Android, macOS, Windows, Linux. Limits: browser storage and
  file access on iPadOS (no File System Access API in Safari), wasm size.
* **Native only**: desktop binaries, and a native iPad app. Full file access and performance, but iOS builds of a Rust
  GUI are immature and need the App Store or a developer account.
* **Wrapped web**: the web build inside Tauri (desktop and, since Tauri 2, mobile). Native file access, one more
  toolchain.

**Project storage on the tablet** ([R1](#r1)):

* browser storage (Origin Private File System), with manual import and export of the bundle file through the iPad's
  Files and share sheet;
* the file system through a wrapped build;
* a sync server.

**UI and rendering framework:**

* **Bevy** (+ `bevy_egui` for panels): ECS, `wgpu`, picking, gizmos, cameras, glTF loading, wasm support. Heavy
  (wasm of several MB, long compile times); its editor-style UI is still young.
* **`egui`/`eframe` + an own `wgpu` renderer**: immediate-mode UI that runs natively and on the web, touch support,
  small; the 3D renderer (and picking) is ours to write, `three-d` or plain `wgpu`.
* **Rust core in wasm + TypeScript UI + three.js**: the richest web UI and 3D ecosystem, but the UI and the renderer
  are not Rust, and the native desktop build disappears.

**Graphics API:** `wgpu`, WebGPU where available, WebGL2 as the fallback.

## 3. Decision

Proposed, to settle at step 0:

* **The core is UI-agnostic Rust**: the model, geometry, drawings and file formats live in crates that know nothing
  of the UI or the renderer, tested on the host. Whatever the framework, it is only a front end.
* **Web first**, through WebAssembly and `wgpu`, with a native desktop build of the same front end. Safari on iPad is
  the reference browser: a feature that fails there is not done ([R1](#r1)).
* **Storage on the tablet**: the browser's private file system, with import and export of the bundle (D-003); no
  server, no wrapped build for now ([R1](#r1)).
* **The framework (Bevy or `egui` + own renderer)** is settled by a spike (lot 0c): the same minimal scene (a few
  extruded walls, orbit camera, a plan view with pan and zoom, a side panel) built with both, measured on wasm size,
  start-up time, frame time and touch handling on the iPad. The TypeScript option is not part of the spike
  ([R1](#r1)).

## 4. Why

To be written when adopted.

## 5. What would change our mind

* Safari on iPad lacking what the spike needs (WebGPU or WebGL2 limits, memory): consider the wrapped or native
  delivery.
* The browser's private file system proving unreliable on iPadOS (storage evicted, import and export too awkward for
  daily use): a wrapped build (Tauri).

## Revisions

<a id="r0"></a>
### R0 — 2026-12-07

Proposed at the opening of the repository; the framework is left to a spike.

<a id="r1"></a>
### R1 — 2026-12-07

The user's framing answers: iPad and Safari as the target, offline, browser storage with import and export of the
bundle, no server; the spike compares Bevy and `egui` + own renderer only.
