# D-new-releases — Releases by a version tag on `master`, the web build attached and published on GitHub Pages

| | |
|---|---|
| **Identifier** | D-new-releases |
| **Date** | 2026-12-11 ([R0](#r0)) |
| **Author** | Pascal Havé |
| **Status** | adopted |
| **Changes** | work outside a step |
| **Relations** | D-002 (web first, the published app a static site over HTTPS on GitHub Pages, [R2](D-002-platform-and-rendering-stack.md#r2)); D-006 (the definition of done, replayed by `ci.yml`); D-012 (the build identifier beside the version) |

## 1. Context

D-002 publishes the app as a static site over HTTPS, on GitHub Pages, but says neither when a build reaches it nor
what a release is. Until now the user checks each step's web build on the iPad from `cargo xtask serve`, on the local
network. The project is about to make its first release, and the browser build must reach Pages without a hand
upload.

Constraints:

* Pages on a private repository needs a paid GitHub plan, and the site it publishes is public anyway;
* the site's origin, `hpwxf.github.io`, is shared with the user's other Pages sites, some of them eframe apps too:
  they share its `localStorage` (eframe's keys, and ours, such as `assets_directory`) and its `IndexedDB`;
* CI's minutes are counted while the repository is private (`AGENTS.md`);
* `cargo xtask web` needs the `wasm-bindgen` CLI at exactly the version `Cargo.lock` gives the crate;
* the workspace has one version (`[workspace.package]`), which the app and `home3d --version` show beside the build
  identifier (D-012);
* `ci.yml` is held to a plain form, read by `xtask`'s tests (D-006, R2, R4): what a release adds must not go there.

## 2. Options considered

**What triggers a publication on Pages:**

* **A** — each push on `master`: the site always shows the latest merge, but a step half done, or a merge that later
  proves wrong, reaches whoever opens it; and minutes are spent at every merge.
* **B** — a tag `vX.Y.Z` pushed on a commit of `master`: the site shows the last release only.
* **C** — a manual run of a workflow: no version attached to what is published.

**What a release holds:**

* the web bundle only, zipped;
* the web bundle plus native builds of the app and `home3d` for Linux, macOS and Windows: Windows never built yet,
  and macOS minutes count ten times while the repository is private.

**Where the release's checks live:**

* the release workflow replays the definition of done: twice the minutes for a commit `ci.yml` already checked;
* the release workflow checks that its tag names the workspace's version and lies on `master`, and that `ci.yml`
  passed on that commit.

## 3. Decision

**B**, the web bundle only, in a workflow of its own, `.github/workflows/release.yml`:

* A release is a tag `vX.Y.Z` pushed on a commit of `master` whose CI has passed, `X.Y.Z` being the workspace's
  version in the root `Cargo.toml`. The version is raised in a change of its own on `master` before tagging.
* The workflow refuses a tag that differs from `v` and the workspace's version, whose commit is not on `master`, or
  on whose commit `ci.yml` has no successful run (`gh run list`). It does not replay the definition of done. A
  documentation-only commit, which `ci.yml` skips, is released once CI has been run on it by hand.
* It installs the `wasm-bindgen` CLI at the version read from `Cargo.lock`, runs `cargo xtask web`, attaches
  `dist/web/` zipped (`home3d-web-vX.Y.Z.zip`) to a GitHub release named after the tag with notes generated from the
  merged pull requests, then deploys `dist/web/` to Pages.
* Once, by hand: the repository's Pages deploy from GitHub Actions (Settings > Pages > Source), and the
  `github-pages` environment, which admits only the default branch by default, admits the tags `v*` too
  (Settings > Environments > github-pages > Deployment branches and tags). Without the latter, a release would be
  created and its deployment refused.
* The site shares its origin with the user's other Pages sites; the storage keys that may collide are left as they
  are until a custom domain or keys of our own (`docs/plan/roadmap.md`).
* The build identifier is computed as anywhere else (D-012): the tag's commit, clean.
* `ci.yml` is untouched; `release.yml` is not read by `xtask`.

## 4. Why

* **B rather than A.** The site is what an iPad, or anyone, opens: it should be a version, not whatever merged last.
  The local server stays for checking work in progress.
* **B rather than C.** A tag names what was published, and the release keeps its bundle.
* **The web bundle only rather than native builds.** The web is the reference target (D-002); native builds would add
  an untested platform and the costliest minutes for no user asking for them.
* **CI's result checked rather than the definition of done replayed.** `ci.yml` already ran it on the commits of
  `master` it does not skip; a tag off `master`, on a commit CI did not pass, or naming another version than the app
  shows, is what the release alone can catch.
* **A workflow of its own rather than jobs in `ci.yml`.** `ci.yml`'s plain form is what lets `xtask` hold it to the
  definition of done; a release's steps (other commands, permissions, conditions) would break it.

## 5. What would change our mind

* Users who need the app outside a browser: native builds would join the release, Windows checked first.
* A step half done that must be shown on Pages before it lands: a manual dispatch from a tag or a branch.
* A tag pushed while `ci.yml` still runs on its commit, refused too often: the release would then wait for the run.
* Settings or projects lost to another site of the same origin: a custom domain, or storage keys of our own.
* The repository public, or Pages content needing a preview per pull request.

## Revisions

<a id="r0"></a>
### R0 — 2026-12-11

The initial decision: a tag `vX.Y.Z` on `master`, equal to the workspace's version, builds the web bundle, attaches
it zipped to a GitHub release and deploys it to GitHub Pages; no native builds; the definition of done not replayed,
CI's success on the commit checked instead.
