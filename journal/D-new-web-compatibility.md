# D-new-web-compatibility — Browsers claimed: a minimum estimated from the build, versions confirmed by runs

| | |
|---|---|
| **Identifier** | D-new-web-compatibility |
| **Date** | 2026-12-11 ([R0](#r0)) |
| **Author** | Pascal Havé |
| **Status** | adopted |
| **Changes** | work outside a step |
| **Relations** | D-002 (web first, Safari on iPad the reference, WebGPU else WebGL2); D-015 (the web build published on GitHub Pages); D-012 (the build identifier a confirmation names); D-006 (a rule on the repository split by hermeticity) |

## 1. Context

The web build is published on GitHub Pages (D-015): anyone may open it, in any browser. A browser too old for it
does not say so: the page stays on "Loading home3d…" when the module cannot compile, and shows a blank or frozen
canvas when a call fails once it runs.

The browsers the build needs are not chosen by us. They follow from:

* the WebAssembly features the toolchain enables by default for `wasm32-unknown-unknown` (its `generic` CPU, which
  follows LLVM and has grown with it), and those the module uses;
* the JavaScript the page, `wasm-bindgen`'s glue and the libraries call without a guard: eframe 0.38 calls
  `Array.prototype.at` on every resize, which alone raises Safari's minimum from 15.0 to 15.4; rfd 0.18 reads
  `navigator.userActivation` for every file picked, which Safari has from 16.4 and Firefox from 120, so that an
  older browser starts the app but cannot open a file from the disk;
* the CSS of `index.html`, and the graphics API, WebGL2 or WebGPU (D-002).

Any toolchain or dependency upgrade can move them, silently.

The user does not want to bind the project to a minimum. They want a reader to know where the app can be trusted to
run, as estimated, and where it was seen to run. The browsers at hand are recent: the user's iPad, the Mac's
browsers. CI has no GPU, and its minutes are counted while the repository is private (`AGENTS.md`).

## 2. Options considered

**What is claimed:**

* nothing: the reader finds out;
* a range read off for the stack in general ("browsers with WebAssembly and WebGL2");
* **two claims kept apart**: a minimum per browser, estimated from this build's own requirements; and the versions
  confirmed, each by a run recorded with its build.

**How the minimum is estimated:**

* by trying versions until one fails: needs every old version at hand, Safari's above all;
* **from the build's requirements**: each one listed with where it comes from and the first version of each browser
  that has it, read from a published table; the minimum is the highest of them.

**How a version is confirmed:**

* a browser matrix run by CI: no GPU, counted minutes, no old Safari;
* **a run by hand, recorded**: the browser, its version, the device, the backend, the build, the date, what was
  checked.

**Where the claims live:**

* in the journal: but the numbers are state, and move with every upgrade (the journal holds no measurements);
* in the README alone: the evidence is too long for it;
* **a file of its own, `docs/web-compatibility.md`, and its summary near the top of the README**.

## 3. Decision

Two claims, never mixed, in `docs/web-compatibility.md`; the README's top repeats the estimated minimum per browser
and links to the file.

**The estimate** is made on a build named by its version and build identifier (D-012), in these steps:

1. the WebAssembly features: those `rustc --print cfg --target wasm32-unknown-unknown` enables, and, in the module
   the build wrote (`dist/web/home3d_bg.wasm`), the evidence of those it uses (a table of `externref`, a function
   type with several results, prefixed opcodes);
2. the JavaScript and Web APIs: the functions `wasm-bindgen`'s glue (`dist/web/home3d.js`) imports, their names
   kept as the estimate's list (`docs/web-compatibility-imports.txt`) for the next estimate to compare with; the
   page's own script (`inline_js` in `platform.rs`); the script of `index.html`; an API called only after a test of
   its presence, or whose failure is caught, is listed and not counted;
3. the CSS of `index.html`: a property with a fallback written before it is listed and not counted;
4. the graphics: WebGL2, which the renderer keeps to (D-002); WebGPU, taken when the page has it, is listed apart:
   a browser without it falls back to WebGL2, so it does not set the minimum;
5. for each requirement counted, the first version of Chrome, Firefox and Safari that has it, from
   [webassembly.org's `features.json`](https://github.com/WebAssembly/website/blob/main/features.json) for
   WebAssembly and [MDN's browser-compat-data](https://github.com/mdn/browser-compat-data) for the rest; a partial
   implementation counts from its version when the part the build uses is in it, said in the file;
6. the minimum per browser is the highest version among them, each minimum naming the requirement that sets it;
   two minimums when a requirement serves one function only: the version from which the app starts and edits,
   and the one from which everything works, the function lost between them said; each with its release date, from
   MDN's browser-compat-data, for a reader who counts in years rather than in versions.

Edge follows Chrome's numbers; Safari's on iPadOS and iOS follow the desktop's unless the table says otherwise.

**The estimate is made again** in the change that may move it: a toolchain upgrade; an upgrade of a crate that
reaches the browser (one that depends on `web-sys` or `js-sys`), its changelog read for the Web APIs it starts to
call; a WebAssembly target feature or flag; a `web-sys` feature, or JavaScript added to the page or its script; CSS
in `index.html`. The change updates the file and the imports' list, and the README's summary when the minimum
moves, and says why.

**A confirmation** is a run of a published or served build, recorded in the file with: the browser and its version;
the device and its system; the backend the menu bar shows; how the page was served (HTTPS, or plain HTTP on the
local network); the build's version and identifier; the date; who ran it; what was checked. It checks, at the least:
the page gets past "Loading home3d…"; the sample house's plan and 3D views draw; an edit and its undo; a project
kept in the browser and opened again; a file opened from the disk. What failed is recorded too. A confirmation
holds for the build it names; an older one stays as evidence, its build shown.

**What the claims are**: above the minimum, the build is expected to run, not promised to. Below the first minimum,
it is known not to start; between the two, it starts and edits, and loses the function the second minimum names.
The minimum may rise when the project chooses to: it rises in the change that causes it, said.

## 4. Why

* **Two claims rather than nothing.** The published site fails without a word below the minimum: a reader deserves
  to know before trying.
* **This build's requirements rather than a range for the stack.** The stack's general range would have said
  Safari 15.0; eframe's unguarded `Array.prototype.at` makes it 15.4, and rfd's `navigator.userActivation` 16.4
  for opening files. Only the build's own glue shows such calls.
* **Two minimums when a function alone needs more rather than the highest only.** A browser that starts the app,
  edits and keeps projects but cannot pick a file is still of use; the reader is told what is lost.
* **The glue's imports kept as a list rather than read whole at each estimate.** Their difference shows what an
  upgrade started to call; it misses an old name whose behaviour changed, which the changelog's reading covers.
* **Estimated rather than found by trying versions.** Old Safari versions are out of reach but for old iPadOS
  simulators; the requirements and published tables are at hand on any machine, at each upgrade.
* **Confirmations apart rather than merged into the estimate.** An estimate counts features, not bugs: a GPU driver,
  a partial implementation, a WebGPU implementation older than wgpu expects. Only a run shows them; a reader weighs
  a confirmation on a recent version and an estimate on an old one differently.
* **Runs recorded by hand rather than a CI matrix.** CI has no GPU and counts its minutes; the user's browsers are
  where the app is used.
* **A file of its own with the README's summary rather than the journal or the README alone.** The numbers move
  with upgrades, as measurements do, which the journal does not hold; the README is where a reader looks first,
  the evidence too long for it.

## 5. What would change our mind

* A browser above the minimum that fails for a requirement the steps did not look at: a step added for that kind of
  requirement.
* The WebAssembly features checked on the build by a tool (`wasm-tools validate` against a set of features): step 1
  done by a command, its failure saying which feature appeared.
* A browser matrix within reach (the repository public, a hosted service, old browsers headless with a software
  GPU): confirmations made by a command, on old versions too.
* The minimum rising above the Safari of a device the user keeps: the requirement that raised it worked around, a
  polyfill, a fallback, a feature turned off.
* Readers who need a promise: the minimum held as a commitment, a rise then a revision of this entry.

## Revisions

<a id="r0"></a>
### R0 — 2026-12-11

The initial decision: two claims kept apart, a minimum per browser estimated from the build's own requirements
(WebAssembly features, JavaScript and Web APIs called unguarded, CSS without a fallback, WebGL2) against published
tables, two minimums when one function alone needs more, the glue's imports kept as a list, and the versions
confirmed by runs recorded with their build; all in `docs/web-compatibility.md`, the minimums also near the top of
the README; the estimate made again in the change that may move it.
