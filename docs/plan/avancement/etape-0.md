# Step 0 — foundation (2026-12-07)

## Summary

**0** — foundation (2026-12-07): ✅ conventions after `../Alambic` (D-001), everything in English, `jj` on `master`;
the user's framing answers (D-002 R1, D-003 adopted); a Cargo workspace with `cargo xtask ci` replayed by GitHub
Actions; a spike that chose egui with an own `wgpu` renderer over Bevy, measured on desktop, iPhone and iPad
(D-002 R2); the `h3d-app` skeleton, native and web, over a `Platform` trait (D-002 R3), checked by the user on macOS
and the iPad; the Blender asset pipeline with a manifest checked in CI (D-004). Deferred: publishing on GitHub Pages,
until the repository goes public (roadmap).

## Done

| Lot | Change | Content |
|---|---|---|
| 0a — repository and rules | the opening change | `jj` colocated with git, `AGENTS.md`, `PLAN.md`, `docs/plan/`, journal with D-001 adopted and D-002, D-003 proposed, glossary, observed LH3D format, `.gitignore` keeping `projects/` out |
| — framing answers | its own change | the user's answers recorded: D-002 revised (R1), D-003 adopted, roadmap, README, MIT OR Apache-2.0 |
| 0b — workspace and CI | its own change | Cargo workspace (toolchain 1.100.0, edition 2024, pedantic lints), placeholder `h3d-core`, `cargo xtask ci`, GitHub Actions; the wasm check added to the definition of done |
| 0c — stack spike | `cbc7cb92` (spike), its own change (adoption) | the same scene in egui + own `wgpu` renderer and in Bevy + `bevy_egui`, measured on desktop, iPhone and iPad (below); D-002 adopted (R2): egui. `spikes/` removed; read it with `git show cbc7cb92:spikes/<path>` (the egui renderer and touch handling are the starting point of 0d) |
| 0d — app skeleton | its own change | `h3d-app`: egui frame (top bar, side panel, 3D and plan views, stacked when taller than wide), our `wgpu` grid pipeline in a paint callback, the spike's touch gestures, diagnostics (first frame, frame times, capabilities); the `Platform` trait (D-002 R3); four headless UI tests with `egui_kittest`; `cargo xtask web` and `cargo xtask serve` (std-only HTTP server, LAN address printed); wasm clippy in the definition of done. Checked by the user: native macOS, Chrome on macOS, the iPad over the local network. GitHub Pages deferred to the repository going public |
| 0e — asset pipeline | its own change | D-004 adopted; `assets/src/door/build.py` (a parametric interior door: frame, leaf, lever handles, materials `frame`, `leaf`, `handle`) and the shared `assets/src/_lib/h3d_assets.py`; `cargo xtask assets` runs Blender headless and rewrites `assets/MANIFEST`; a test (no Blender) fails when a source changed without a new export, or an export has no source |

## Measured

* `cargo xtask ci` on the empty workspace (warm cache): every step under a second.
* GitHub Actions, first run (cold cache, `workflow_dispatch`, at the end of the step): green in 6 min 09 s.

### Lot 0e — asset pipeline (2026-12-07)

* `cargo xtask assets` (the door), Blender 5.3.0 headless: 3 s; `door.glb` 16 KiB.
* Two exports of the same source are byte-identical: the exporter is deterministic here.

### Lot 0d — app skeleton (2026-12-07)

* `cargo xtask web`, profile `web` (`opt-level = "s"`, fat LTO, `panic = "abort"`), names removed: wasm 5.2 MiB,
  1 min 05 s from a cold `target/`.
* Chrome on the desktop (localhost, WebGPU): first frame 85 ms.

### Lot 0c — stack spike (2026-12-07)

The same scene (`git show cbc7cb92:spikes/README.md`) in egui 0.38 + own `wgpu` 30 renderer, and in Bevy 0.20.1 +
`bevy_egui` 0.43. Desktop: MacBook Pro M1 Max, Chrome, page served from `localhost`; release wasm built `opt-level
= "s"`, fat LTO, `panic = "abort"`, name section removed, no `wasm-opt`.

| | egui + own renderer | Bevy + `bevy_egui` |
|---|---|---|
| wasm, raw | 5.3 MiB | 30.4 MiB |
| wasm, `gzip -9` | 2.0 MiB | 8.6 MiB |
| code / data sections (before removing names) | 4.0 / 1.2 MiB | 24.5 / 5.7 MiB |
| browser backend chosen | WebGPU (WebGL2 fallback built in) | WebGL2 (one API per build) |
| first frame, Chrome, warm cache | 101 ms | 336–473 ms |
| first frame, Chrome, first load | 2.4 s | not measured |
| frame time, continuous redraw | 16.7 ms mean, 17.7 ms p95 (vsync-bound) | 16.7 ms mean, 17.5 ms p95 (vsync-bound) |
| first frame, native debug build (Metal) | 547 ms | 423 ms |
| first dev build from scratch | not measured | 4 min 33 s |
| release wasm build from scratch | ≈ 28 s | ≈ 5 min 15 s |
| incremental dev rebuild (touch `main.rs`) | 2.8 s | 5.2 s |
| lines of front-end code | `main.rs` + `renderer.rs` (own pipeline, WGSL shader) | `main.rs` only |

Observations:

* Both draw the scene, the plan and the selection correctly and stay at 60 fps; neither is pushed by this scene.
* In WebGL2, Bevy turns off what needs compute or storage buffers (SSAO, OIT, GPU clustering and preprocessing,
  atmosphere, environment maps): its PBR runs, its advanced features do not.
* Safari exposes WebGPU only to secure contexts: served over plain HTTP on the local network, the iPad gets WebGL2
  from both. Hosting the real app over HTTPS gives WebGPU where the browser has it.
* `jj` snapshotted `spikes/target` before it was ignored (17 626 files, 570 MB in `.git`); fixed by ignoring every
  `target/`, untracking, dropping the operation log and collecting garbage. Rule added to `AGENTS.md`.

On an iPhone (2026-12-07, by the user, page over plain HTTP on the local network, so WebGL2 for both):

| | egui + own renderer | Bevy + `bevy_egui` |
|---|---|---|
| Safari: first frame | 148 ms | 1425 ms |
| Safari: frame time, continuous redraw | 16.7 ms (60 fps, display-bound) | 37 ms (≈ 27 fps) |
| Chrome: first frame | 760 ms | 1838 ms |
| Chrome: frame time, continuous redraw | 16.7 ms (60 fps, display-bound) | 32 ms (≈ 31 fps) |

On an iPad (2026-12-07, by the user, same conditions):

| | egui + own renderer | Bevy + `bevy_egui` |
|---|---|---|
| Safari: first frame | 629 ms | 3599 ms |
| Safari: frame time, continuous redraw | 16.7 ms (60 fps, display-bound) | 30 ms (≈ 33 fps) |
| Chrome: first frame | 908 ms | 2154 ms |
| Chrome: frame time, continuous redraw | 16.7 ms (60 fps, display-bound) | 30 ms (≈ 33 fps) |

