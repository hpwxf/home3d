# Web compatibility

Which browsers the web build runs in: a minimum **estimated** from what the build requires, and the versions
**confirmed** by a run. The two are kept apart, and how each is made is journal/D-016. The
README's top repeats the minimum: a change that moves it updates both.

Above the minimum, the build is expected to run, not promised to. Below it, the build is known to fail, without
saying why: the page stays on "Loading home3d…" when the module cannot compile, and shows a blank or frozen canvas
when a call fails once the module runs.

## Estimated minimum

| Browser | Starts and edits | Everything | Set by |
|---|---|---|---|
| Chrome, Edge | **96** (2021-11-15) | **96** (2021-11-15) | WebAssembly reference types |
| Firefox | **92** (2021-09-07) | **120** (2023-11-21) | to start: `ResizeObserverEntry.contentBoxSize` as an array, which eframe reads on every resize; to open a file from the disk: `navigator.userActivation`, which rfd reads for every file picked |
| Safari (macOS, iPadOS, iOS) | **15.4** (2022-03-14) | **16.4** (2023-03-27) | to start: `Array.prototype.at`, in eframe's resize; to open a file from the disk: `navigator.userActivation` |

Between the two columns, the app starts, draws, edits and keeps projects in the browser, but every file picked from
the disk fails: File > Open…, assets and underlays imported.

Estimated on 2026-12-11, on home3d 0.1.0 `e43b4d43` (its release build), with Rust 1.100.0, eframe 0.38.0,
wgpu 30.0.2, rfd 0.18.0 and `wasm-bindgen` 0.2.129; estimated again the same day on home3d 0.1.0 `e0b18f6f` (step 12,
localisation, its line rebased on `ff814b49`; its web build, the same toolchain and crates), whose web-sys features
`Navigator` and `Element` add three imports, all older than the minimum: unchanged. Versions from webassembly.org's
`features.json` (WebAssembly) and MDN's browser-compat-data (the rest, and the release dates). The glue's imports at
the last of these builds: `docs/web-compatibility-imports.txt`.

## Confirmed

Each run names its build; it holds for that build, and stays as evidence after it.

| Browser | Device, system | Backend | Served | Build | Date | By | Checked |
|---|---|---|---|---|---|---|---|
| Safari 27.2 | iPad | WebGL2 | plain HTTP, local network | step 4's (0.1.0, before the release) | 2026-12-08 | the user | step 4's checks on the iPad, `IndexedDB` 10 to 200 MB written and read back (`docs/plan/avancement/etape-4.md`); recorded before this file's checklist |
| Safari, version not recorded | iPad | WebGL2 | plain HTTP, local network | step 9's (0.1.0, before the release) | 2026-12-10 | the user | step 9's tools by touch (lot 9w, `docs/plan/avancement/etape-9.md`): the keyboard not always coming up on a field's first tap, since fixed; recorded before this file's checklist |

To add a run, see [Confirming a version](#confirming-a-version).

## What the build requires

What counts sets the minimum. What is listed but not counted is called only after a test of its presence, has a
fallback, or has its failure caught.

### WebAssembly

The features Rust 1.100.0 enables by default for `wasm32-unknown-unknown` (`rustc --print cfg --target
wasm32-unknown-unknown`). All count, whether or not the module was seen to use them: a browser refuses the whole
module for any instruction it lacks, and counting them all is the safe side.

| Feature | Seen in the module | Chrome | Firefox | Safari |
|---|---|---|---|---|
| mutable globals | | 74 | 61 | 13.1 |
| sign-extension operators | | 74 | 62 | 14.1 (iOS 14.5) |
| non-trapping float-to-int | | 75 | 64 | 15 |
| bulk memory | byte sequences of `memory.copy` and `memory.fill` (`0xFC 0x0A`, `0xFC 0x0B`), counted, not decoded | 75 | 79 | 15 |
| multi-value | 2 function types with several results | 85 | 78 | 13.1 |
| reference types | a table of `externref` (`wasm-bindgen`'s) | **96** | 79 | 15 |

### JavaScript and Web APIs

| Requirement | Where from | Chrome | Firefox | Safari | Counted |
|---|---|---|---|---|---|
| `<script type="module">` | `index.html` | 61 | 60 | 10.1 | yes |
| top-level `await` | `index.html` | 89 | 89 | 15 (partial: not when several modules import one that awaits; the page's one module is not that case) | yes |
| `Array.prototype.at` | eframe, `web/events.rs`, the resize observer's entries | 92 | 90 | **15.4** | yes |
| `ResizeObserverEntry.contentBoxSize`, an array | eframe, `web/events.rs`: `.at(0)` on it, an object in Firefox before 92, throws and leaves the app frozen | 84 | **92** | not needed: absent before 15.4, eframe falls back to `contentRect` | yes |
| `ResizeObserver` | eframe | 64 | 69 | 13.1 | yes |
| `IndexedDB`, `getAll` | the page's script (`platform.rs`) | 48 | 44 | 10.1 | yes |
| `navigator.languages`, `navigator.language` | `Platform::preferred_languages` (journal/D-new-localisation): the language Automatic follows, read at start | 32 | 32 | 10.1 (iOS 10.3) | yes |
| `document.documentElement` | `Platform::language_shown`: the page's `lang`, read as an `Option` | 1 | 1 | 1 | yes |
| `Element.setAttribute` | the same, its failure caught by the glue's `handleError` (an import already) | | | | no |
| WebGL2 | wgpu's GL backend, the renderer within its limits (D-002) | 56 | 51 | 15 | yes |
| `navigator.userActivation` | rfd 0.18, `backend/wasm.rs`, for every file picked (`Platform::pick_file`): without it the pick fails | 72 | **120** | **16.4** | yes, for opening files |
| WebGPU | wgpu, taken when the page has it (`navigator.gpu`, a secure context); else WebGL2 | | | | no |
| `devicePixelContentBoxSize` | eframe, tested with `in` first | | | | no |
| `OffscreenCanvas` | wgpu, its failure caught by the glue's `handleError` | | | | no |
| `FinalizationRegistry` | the glue, tested with `typeof` first | | | | no |

### CSS (`index.html`)

| Requirement | Chrome | Firefox | Safari | Counted |
|---|---|---|---|---|
| `100dvh`, after a `100vh` fallback | 108 | 101 | 15.4 | no |
| `inset`, `overscroll-behavior`, `env(safe-area-inset-*)`: the loading message's place, the page's bounce, the margins | | | | no: presentation only |

## Known gaps

* Below the minimum, the page says nothing: a check before the module loads (WebAssembly features,
  `Array.prototype.at`, `contentBoxSize`, a WebGL2 context) would name what is missing.
* The WebAssembly features are counted from the toolchain's defaults; no tool checks them on the module. A new
  default after a toolchain upgrade would raise the minimum unseen until the estimate is made again.
* The glue's imports are compared by name: a name already there, called on a new interface or with new behaviour,
  is not seen by the comparison (`contentBoxSize` was such a case: an old name whose shape changed).
* WebGPU: over HTTPS (GitHub Pages, `localhost`), a browser that has it takes it, and wgpu follows its latest
  specification. The iPad has been checked over plain HTTP, in WebGL2 (`docs/plan/roadmap.md`, after the first
  release).
* Opening files sets the "Everything" column: a stand-in for `navigator.userActivation` in `index.html` (never
  active) would let rfd show its own card instead, bringing that column to the first one's, once checked.
* `Array.prototype.at` sets Safari's first column: a polyfill of it would bring Safari to 15.0. Firefox's stays at
  92, set by `contentBoxSize`.

## Estimating again

In the change that may move the minimum (journal/D-016): a toolchain upgrade; an upgrade of a crate
that reaches the browser (one that depends on `web-sys` or `js-sys`: eframe, egui, wgpu, `wasm-bindgen`, rfd, winit,
`webbrowser`…), its changelog read for the Web APIs it starts to call; a WebAssembly target feature or flag; a
`web-sys` feature, or JavaScript added to the page or its script; CSS in `index.html`. On a fresh
`cargo xtask web`:

```sh
rustc --print cfg --target wasm32-unknown-unknown | grep target_feature
# the Web APIs the glue imports, wasm-bindgen's own left out, written over the last estimate's list
grep -oE '__wbg_[A-Za-z0-9_]+_[0-9a-f]{16}' dist/web/home3d.js | sed -E 's/^__wbg_(.*)_[0-9a-f]{16}$/\1/' \
  | grep -v '^_' | sort -u > docs/web-compatibility-imports.txt
jj diff docs/web-compatibility-imports.txt   # the names new or gone since the last estimate
# or, with git alone: git diff -- docs/web-compatibility-imports.txt
```

Each new name is looked up in the glue (`dist/web/home3d.js`): what it calls, whether a test of its presence or the
glue's `handleError` guards it, its first versions. The page's script and `index.html` are read the same way. The
tables above, the minimum, its date and build, the imports' list and the README's line follow.

## Confirming a version

Open the build, served or published, and check at the least:

1. the page gets past "Loading home3d…";
2. the sample house (File > Open the sample house): its plan and 3D views draw;
3. an edit, and its undo;
4. a project kept in the browser (File > Save), the page reloaded, the project opened again;
5. a file opened from the disk (File > Open…, a `.h3d` exported before).

Record a row under [Confirmed](#confirmed): the browser and its version; the device and its system; the backend and
the build the menu bar shows; HTTPS or plain HTTP; the date; who; what was checked, and what failed.

Older versions, to confirm near the minimum:

* Safari: Xcode's iOS simulators, with an older runtime where Xcode still offers it (Xcode > Settings >
  Components); each runs the Safari of its iOS;
* Firefox: every release at `archive.mozilla.org/pub/firefox/releases/`;
* Chrome: Chrome for Testing from version 113; older, Chromium's snapshot builds.
