# D-001 — Repository conventions: agent guide, plan, journal, language, version control, definition of done

| | |
|---|---|
| **Identifier** | D-001 |
| **Date** | 2026-12-07 ([R1](#r1)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Changes** | the change opening the repository; R1: the change adding `cargo xtask arch` |
| **Relations** | follows `../Alambic` journal/D-001, with the deviations listed in field 4; D-006 (the checks the definition of done gained) |

## 1. Context

The repository starts empty, to be built over many assistant sessions (Claude Code and possibly others) that share
no context. The sibling repository `../Alambic` already paid for the question "how does a session know the state,
the rules and the reasons": a slim plan, a journal of decisions, a single agent guide. The user asked to reuse those
rules, to use `jj` rather than plain git, and to write the documentation and the code in English while the
conversation stays in French.

## 2. Options considered

**Where agent instructions live:**

* one file per tool (`CLAUDE.md`, `.junie/`, …);
* `AGENTS.md` as the single source, tool files local and reduced to a pointer.

**Where the state and the reasons live:**

* a single growing `PLAN.md`;
* `PLAN.md` as an index (one line per step, pending lots only), progress files per step, decisions in `journal/`.

**Language of the repository:**

* as in Alambic: working docs (`PLAN.md`, `docs/plan/`) in French, the rest in English;
* everything in English.

**Version control:**

* plain git;
* `jj` colocated with git (`.jj/` next to `.git/`).

**The user's real project file:**

* committed under `projects/` as a test fixture;
* ignored; tests skip when it is absent; committed fixtures synthetic or anonymised.

## 3. Decision

**Documents:**

* `AGENTS.md` is the single source of truth for agents; `CLAUDE.md` is local, untracked, imports it and adds Claude
  Code notes only.
* `PLAN.md` is the entry point: a map, one short line per step, the pending lots of the step in progress.
* `docs/plan/roadmap.md` holds the steps to come and the open questions.
* `docs/plan/avancement/etape-N.md` records each step: lots done, measurements, reserves. A step's own plan
  (`docs/plan/etape-N-*.md`) lives only while the step is open.
* `journal/` holds the ADRs; its `README.md` gives the format and the index, the one list of decisions in force.

**Language:** everything tracked is in English: code, comments, commit messages, `PLAN.md`, `docs/`, `journal/`.
`docs/GLOSSARY.md` gives each term its French word, for the conversation.

**Version control:** `jj` colocated with git. The repository is an ordinary git repository on GitHub; a contributor
using git alone sees nothing of `jj`. One change per lot.

**Personal data:** `projects/` is ignored. Tests needing the real project skip when it is absent. `cargo xtask arch`
fails on any term of the user's ignored list `projects/private-terms.txt` found in a file that would be committed
or in a commit message not yet pushed ([R1](#r1)); pushed history is not scanned, since a term found there could
not be removed without rewriting it.

**Assets:** every asset modelled in Blender keeps its `.blend` source and the script that exports it, tracked next to
the export.

**Definition of done:** `cargo fmt --all -- --check`, `cargo clippy --all-targets --all-features --no-deps -- -D
warnings`, `cargo test --all-features`, `cargo xtask arch` ([R1](#r1)), and the commands each step adds, pass
locally; CI replays exactly these.

## 4. Why

* **`AGENTS.md` as the single source rather than per-tool files.** A rule kept in one tool's file is invisible to the
  others.
* **A slim `PLAN.md` rather than a growing one.** It is read first in every session; Alambic had to shrink a 51 KB
  plan (Alambic journal/D-001 R5).
* **Everything in English rather than Alambic's split.** The user asked for it; one language in the repository
  removes the question of where each document belongs, and costs a model fewer tokens.
* **`jj` colocated rather than plain git.** The user asked for it; colocation keeps GitHub and git-only contributors
  unaffected.
* **`projects/` ignored rather than committed.** The file is the user's real house (address, plans) and embeds
  content of LH3D's library that is not ours to redistribute.
* **A checked term list rather than vigilance alone** ([R1](#r1)). Ignoring `projects/` keeps the file out, not
  what a session copies from it into a fixture, a doc or a commit message.

## 5. What would change our mind

* A step that ends without a progress file, or a decision committed without its entry: simplify the convention
  rather than let it rot.
* `PLAN.md` past about 15 KB: look at what it copies.
* A contributor hampered by `jj` artefacts in the git history (e.g. empty or conflicted commits pushed): restrict
  `jj` to local use and push with git.
* The user wanting the real project in a private repository as a fixture: revisit the `projects/` rule.

## Revisions

<a id="r0"></a>
### R0 — 2026-12-07

Initial decision, taken when opening the repository: Alambic's conventions, everything in English, `jj` colocated
with git, `projects/` ignored.

<a id="r1"></a>
### R1 — 2026-12-07

`cargo xtask arch` joins the definition of done (journal/D-006): a UI-free core, `cfg(target_arch)` confined, and a
guard on personal data, an ignored term list checked against tracked files and commit messages. The guard skips
when the list is absent, as on CI.
