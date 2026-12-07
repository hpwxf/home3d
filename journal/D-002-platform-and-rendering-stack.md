# D-002 — Platform and rendering stack

| | |
|---|---|
| **Identifier** | D-002 |
| **Date** | 2026-12-07 (initial, [R0](#r0)) |
| **Author** | Pascal Havé |
| **Status** | proposed |
| **Changes** | — |
| **Relations** | D-003 (the model the stack renders) |

## 1. Context

The tool must run on a desktop computer and on a tablet (an iPad at least, to be confirmed), be written in Rust, and
show a plan view, a 3D view, and later sections and printable drawings. The scenes are small by 3D standards (one
house, a few hundred elements, a few dozen furniture meshes), so raw rendering performance is not the constraint;
touch interaction, start-up time, offline use and file access on a tablet are.

## 2. Options considered

**Delivery:**

* **Web first**: Rust compiled to WebAssembly, served as a web page installable as a PWA; the same crates also build
  a native desktop binary. One code path reaches iPad, Android, macOS, Windows, Linux. Limits: browser storage and
  file access on iPadOS (no File System Access API in Safari), wasm size.
* **Native only**: desktop binaries, and a native iPad app. Full file access and performance, but iOS builds of a Rust
  GUI are immature and need the App Store or a developer account.
* **Wrapped web**: the web build inside Tauri (desktop and, since Tauri 2, mobile). Native file access, one more
  toolchain.

**UI and rendering framework:**

* **Bevy** (+ `bevy_egui` for panels): ECS, `wgpu`, picking, gizmos, cameras, glTF loading, wasm support. Heavy
  (wasm of several MB, long compile times); its editor-style UI is still young.
* **`egui`/`eframe` + an own `wgpu` renderer**: immediate-mode UI that runs natively and on the web, touch support,
  small; the 3D renderer (and picking) is ours to write, `three-d` or plain `wgpu`.
* **Rust core in wasm + TypeScript UI + three.js**: the richest web UI and 3D ecosystem, but the UI and the renderer
  are not Rust, and the native desktop build disappears.

**Graphics API:** `wgpu`, WebGPU where available, WebGL2 as the fallback (Safari's WebGPU, older tablets).

## 3. Decision

Proposed, to settle at step 0:

* **The core is UI-agnostic Rust**: the model, geometry, drawings and file formats live in crates that know nothing
  of the UI or the renderer, tested on the host. Whatever the framework, it is only a front end.
* **Web first**, through WebAssembly and `wgpu`, with a native desktop build of the same front end.
* **The framework (Bevy or `egui` + own renderer)** is settled by a spike (lot 0c): the same minimal scene (a few
  extruded walls, orbit camera, a plan view with pan and zoom, a side panel) built with both, measured on wasm size,
  start-up time, frame time and touch handling on the target tablet.
* Open questions to the user: the target tablet(s); whether offline use and a wrapped (Tauri) build matter.

## 4. Why

To be written when adopted.

## 5. What would change our mind

* The target tablet's browser lacking what the spike needs (WebGL2 limits, memory): consider the wrapped or native
  delivery.
* File access on iPadOS proving unworkable for project files and photos: a wrapped build, or a small sync server.

## Revisions

<a id="r0"></a>
### R0 — 2026-12-07

Proposed at the opening of the repository; the framework is left to a spike.
