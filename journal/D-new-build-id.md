# D-new-build-id — The build identifier (short commit hash, `-dirty`) beside the version, in the app and the command line

| | |
|---|---|
| **Identifier** | D-new-build-id |
| **Date** | 2026-12-10 ([R0](#r0)) |
| **Author** | Pascal Havé |
| **Status** | adopted |
| **Changes** | work outside a step |
| **Relations** | D-002 (one app crate, native and web; the core knows no UI); D-006 (the workspace's lints and the definition of done); D-010 (the menu bar that shows the version) |

## 1. Context

The menu bar shows `v0.1.0`, and `home3d --version` prints `home3d 0.1.0`. The version does not say **which build**
runs: every build between two versions shows the same thing. The user checks the web build on the iPad after each
step, from a server kept running (`cargo xtask serve`), and a stale page or a stale wasm cannot be told from a fresh
one. The need: beside the version, the commit's short hash, with `-dirty` when the working tree differs from that
commit.

Constraints:

* the core (`h3d-core`) is shared by every front end, and its tests must not depend on the commit being built;
* the app builds for the browser (`wasm32-unknown-unknown`): only a build script, which runs on the host, can read the
  repository;
* a build outside a git repository (an archive) must stay possible;
* the repository is a `jj` workspace colocated with git, or a second working tree (a git worktree whose `.git` is a
  file naming its directory).

## 2. Options considered

**Where the value is computed:**

* **A** — a `build.rs` in `h3d-core`, its `version()` returning the identifier too. One source, but every commit
  recompiles the core and everything built on it, and the core's tests depend on the commit.
* **B** — a `build.rs` in each end crate (`h3d-app`, `h3d-cli`), the git logic copied in each.
* **C** — B, with the logic in a small host crate, `h3d-buildinfo`, a `[build-dependencies]` of the end crates.

**How the repository is read:**

* the `git` binary (`git rev-parse`, `git status`), called by the build script: no dependency;
* `vergen-gix` (gitoxide, pure Rust): gitoxide's crates in every clean build;
* `gix` alone, its features cut to `status` and `sha1`: barely lighter, since `-dirty` needs the index read and the
  files hashed;
* our own reading of `.git` (`HEAD`, the ref, `packed-refs`, a worktree's `gitdir:`): no dependency, pure Rust, but no
  `-dirty`, which needs the index compared with the files;
* `vergen-git2` (libgit2, C code, a C compiler required);
* `built` with `gix` (writes a Rust file rather than environment variables).

## 3. Decision

**C**, reading the repository with **the `git` binary**; `h3d-buildinfo` has no dependency:

* `crates/h3d-buildinfo` (host, `std`) exposes `emit()`, called by the `build.rs` of `h3d-app` and `h3d-cli`. It sets
  `H3D_BUILD_ID` to `git rev-parse --verify --short HEAD`, suffixed `-dirty` when `git status --porcelain --untracked-files=no`
  lists a change (tracked files only, as `git describe --dirty`), and `H3D_VERSION` to the package's version followed by
  that identifier, or the version alone when the identifier is empty. The identifier is empty when the workspace has
  no `.git` of its own (an archive, even unpacked inside another repository) or when `git` cannot run. An
  `H3D_BUILD_ID` from the environment always wins.
* git runs with `--no-optional-locks`, so a build never writes the repository, and without the variables git sets for
  its hooks (`GIT_DIR`, `GIT_INDEX_FILE`… as `git rev-parse --local-env-vars` lists them), so a build from a hook
  reads the workspace's own checkout.
* `h3d-buildinfo` emits `rerun-if-changed`, inside a checkout only, on the paths that go into the binaries (the
  manifests, the toolchain, each crate's sources and page, the `assets/` library the app embeds) and on git's own
  files for a commit: `HEAD`, its log (`logs/HEAD`, appended at every commit, reset or checkout) and the current
  branch's ref when loose, their paths asked of git (`--git-path`), which knows where a worktree keeps them. Without a
  commit or without `git`, it watches `.git` itself, so the first commit or `git` installed reruns it. Never a
  directory a build writes into (`target/`, `dist/`, `assets-hd/`), or every build would retrigger the next.
* Tests, benches, `xtask`, documentation and the index are not watched: an edit to them alone, or a change only
  staged, shows as `-dirty` from the next build that reruns the script.
* `h3d-core` has no `build.rs`; `h3d_core::version()` stays the package's version.
* The app's menu bar shows `v` followed by `h3d_app::VERSION` (`v0.1.0 a1b2c3d-dirty`); `home3d --version` prints
  `home3d 0.1.0 a1b2c3d-dirty`.
* With `jj`, git's `HEAD` is the working copy's parent (`@-`): the hash is that commit's, and `-dirty` says the working
  copy holds changes on top of it.

## 4. Why

* **C rather than A.** With A, every commit would recompile the core, and its tests would depend on the commit.
* **C rather than B.** The git logic is written once.
* **The `git` binary rather than vergen-gix or `gix` alone.** Two values do not justify gitoxide's
  crates in every clean build, CI's included; a checkout of the repository has `git` at hand (CI's runners, a `jj`
  workspace colocated with git), and without it the version stands alone.
* **The `git` binary rather than our own reading of `.git`.** The hash alone would be read without git,
  but `-dirty` would be lost.
* **The `git` binary rather than vergen-git2 or `built`.** vergen-git2 needs a C compiler; `built` writes a Rust file
  rather than environment variables, and reads the repository through `git2` or `gix` too.
* **Our own rerun paths.** Cargo reruns a build script only for the paths it names: git's own files for a commit, the
  sources for an edit not staged, as most edits under `jj` are.
* **Only what goes into the binaries watched, rather than every source.** Cargo recompiles a package each time its
  build script reruns, even to the same output: watching tests or `xtask` would recompile the app at each edit of
  them. An identifier left clean by such an edit until the next rerun is the lesser cost.
* **`logs/HEAD` rather than the index or `packed-refs`.** Under `jj` nearly every command rewrites the index, which
  would recompile the end crates after any edit; `packed-refs` changes with a `git gc` while `HEAD` stays detached.
  `logs/HEAD` changes exactly when the commit does, a packed branch moved included.
* **`H3D_VERSION` built by the script rather than formatted at run time.** clap's `version` takes a `&'static str`;
  the script gives one string both end crates show as is.

## 5. What would change our mind

* The app recompiled too often while editing another crate's sources (each crate's are watched by both end
  crates): the watched paths would then follow each end crate's own dependencies.
* A build that must show the identifier where `git` is missing (a builder without it): gitoxide, through `gix`
  alone, its features cut, would then read the repository.
* A need for reproducible builds (the same wasm from two identical trees): `H3D_BUILD_ID` would then be imposed by the
  build rather than computed. The environment variable already wins.

## Revisions

<a id="r0"></a>
### R0 — 2026-12-10

The initial decision: a host crate `h3d-buildinfo` without dependencies, reading the repository with the `git`
binary, called by the build scripts of `h3d-app` and `h3d-cli`, the short hash and `-dirty` shown beside the version
in the menu bar and by `home3d --version`. vergen-gix, tried first on this line, was set aside for gitoxide's weight.
