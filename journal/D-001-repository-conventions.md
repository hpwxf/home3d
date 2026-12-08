# D-001 — Repository conventions: agent guide, plan, journal, language, version control, definition of done

| | |
|---|---|
| **Identifier** | D-001 |
| **Date** | 2026-12-08 ([R6](#r6), [R7](#r7)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Changes** | the change opening the repository; R1: the change adding `cargo xtask arch`; R2: the change adding parallel work; R3: the change adding acceptance tests and reviews; R4: the last review fix of that series; R5: the change freeing lines from where they are worked; [R6](#r6): the change numbering ADRs on landing; [R7](#r7): the change hardening the definition of done |
| **Relations** | follows `../Alambic` journal/D-001, with the deviations listed in field 4; D-006 (the checks the definition of done gained, `cargo xtask adr`) |

## 1. Context

The repository starts empty, to be built over many assistant sessions (Claude Code and possibly others) that share
no context. The sibling repository `../Alambic` already paid for the question "how does a session know the state,
the rules and the reasons": a slim plan, a journal of decisions, a single agent guide. The user asked to reuse those
rules, to use `jj` rather than plain git, and to write the documentation and the code in English while the
conversation stays in French.

Ignoring `projects/` keeps the user's file out of the repository, not what a session copies from it into a
fixture, a doc or a commit message; the rule relied on each session's vigilance ([R1](#r1)).

Several agents now work at once, each on its own branch; two of them took the same ADR number within a minute,
and both rewrote the same file ([R2](#r2)). A branch may be worked in another working tree or on another machine,
where only what was pushed of `master` is seen ([R5](#r5)).

The record of lines on `master` went stale as soon as a line lived on another machine or with another person; it
made an experimental line announce itself by a commit on `master`, and declared by hand what the line's diff
already tells. What it protected, ADR numbers, two lines can also take through revisions of one entry
([R6](#r6)).

A lot that finds the plan, a document, an earlier claim or an earlier lot's result wrong corrects it; steps 1 and 2
said so in a "Corrected" section of their progress files, by habit, not by rule. `../slidekit`, which adopted these
rules, made it one ([R7](#r7)).

A lot's "Done when" was prose that the agent who wrote the code checked and reported; nothing replayed it, and no
one else read the lot before it closed ([R3](#r3)).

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

**Guarding personal data** ([R1](#r1)):

* `projects/` ignored, the rest left to review;
* also a check in the definition of done against an ignored list of the user's terms.

**Parallel work** ([R2](#r2)):

* one line at a time;
* parallel lines in separate working trees, coordinated only by conversation or by one tool's memory;
* parallel lines recorded on `master` (a table in `PLAN.md`), `master` first;
* parallel lines read from the repository itself (branches, pull requests, diffs), `master` first
  ([R6](#r6)).

**Naming ADRs written on parallel lines** ([R6](#r6)):

* the next number on `master`, renumbered by hand on rebase when another line took it;
* a number reserved on `master` in advance;
* dates or slugs in place of numbers;
* a provisional identifier on the line, numbered by a tool when the line lands.

**A line's revisions of one entry** ([R6](#r6)):

* one per change that touched the entry, as written;
* merged into one where they go back and forth on the same points, before the line lands; distinct points stay
  apart.

**How a lot proves it is done** ([R3](#r3)):

* its author checks the criteria and reports them;
* each criterion a test can express becomes a test written before the code; the others name their check.

**Who reads a lot before it closes** ([R3](#r3)):

* its author, then the user at the end of the step;
* someone with no part in it (a fresh agent session or a person), on every lot, with a written brief.

**What a lot does with a claim it finds wrong** ([R7](#r7)):

* corrects it in passing, the history holding the trace;
* corrects it in the same change and says so: a "Corrected" section in the progress file, or the change's message
  for work outside a step; the same for a defect found in an earlier lot's result.

**The user's real project file:**

* committed under `projects/` as a test fixture;
* ignored; tests skip when it is absent; committed fixtures synthetic or anonymised.

## 3. Decision

**Documents:**

* `AGENTS.md` is the single source of truth for agents; `CLAUDE.md` is local, untracked, imports it and adds Claude
  Code notes only.
* `PLAN.md` is the entry point: a map, one short line per step, the pending lots of the step in progress.
* `docs/plan/roadmap.md` holds the steps to come and the open questions.
* `docs/plan/avancement/etape-N.md` records each step: lots done, measurements, reserves, and what a lot found
  wrong (a claim, a document, an earlier result) and corrected ("Corrected",
  [R7](#r7)); work outside a step says it in its change's message. A step's own plan
  (`docs/plan/etape-N-*.md`) lives only while the step is open.
* `journal/` holds the ADRs; its `README.md` gives the format and the index, the one list of decisions in force.

**Language:** everything tracked is in English: code, comments, commit messages, `PLAN.md`, `docs/`, `journal/`.
`docs/GLOSSARY.md` gives each term its French word, for the conversation.

**Version control:** `jj` colocated with git. The repository is an ordinary git repository on GitHub; a contributor
using git alone sees nothing of `jj`. One change per lot.

**Parallel work** ([R2](#r2)): a parallel line is a branch from `master`, worked wherever: another working tree on
this machine, another machine ([R5](#r5)); the rules depend neither on the place nor on the tool. Open lines are
read from the repository (branches, pull requests, diffs); `master` records only which branch carries a step in
progress ([R6](#r6)). On another machine, `master` is what was last pushed: a line rebases onto
`origin/master` ([R5](#r5)). `master` has priority: a line rebases onto it before landing and adopts its rules.
On a line, a new entry is `D-new-<slug>` and a new revision of an entry on `master` is `R-new-<word>`, unique in
the tree; once rebased, the line runs `cargo xtask adr land`, which numbers them after `master`'s and rewrites
every citation, and `cargo xtask adr check` refuses them bound for `master` (journal/D-006)
([R6](#r6)). A line's revisions of one entry that go back and forth on the same points are merged into one before
it lands ([R6](#r6)). Decisions shared between agents go in the repository.

**Personal data:** `projects/` is ignored. Tests needing the real project skip when it is absent. `cargo xtask arch`
fails on any term of the user's ignored list `projects/private-terms.txt` found in a file that would be committed
or in a commit message not yet pushed ([R1](#r1)); pushed history is not scanned, since a term found there could
not be removed without rewriting it.

**Assets:** every asset modelled in Blender keeps its `.blend` source and the script that exports it, tracked next to
the export.

**Acceptance and review** ([R3](#r3)): each lot's "Done when" names, per criterion, its test or its check; the tests
are written first and seen failing. Before a lot closes, someone with no part in it reviews its diff following
`docs/plan/review.md`; findings are fixed or recorded as reserves in the progress file. Work outside a step records
its review in the message of its last change; a reserve still open also goes in `docs/plan/roadmap.md` ([R4](#r4)).

**Definition of done:** a lot is done when its acceptance tests pass, it has been reviewed ([R3](#r3)), and
the commands of `CI_STEPS` pass locally (D-006): formatting, unused dependencies, lints, tests, `cargo xtask arch`
([R1](#r1)), `cargo xtask adr check` ([R6](#r6)) and those each step adds. CI replays exactly
these commands.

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
* **Lines read from the repository rather than coordinated in conversation** ([R2](#r2),
  [R6](#r6)). A session elsewhere, or another tool, sees neither the conversation nor Claude's
  memory; it sees the repository.
* **Read from branches and pull requests rather than recorded on `master`** ([R6](#r6)). A
  record kept by hand is stale as soon as a line lives elsewhere, costs a commit on `master` for each line opened
  or closed, and makes an experimental line announce itself; branches, pull requests and diffs are always current.
* **Provisional identifiers numbered on landing rather than numbers taken early** ([R6](#r6)).
  A number taken on a line collides with another line's, for entries and for revisions of one entry alike;
  renumbering by hand misses citations, and an abandoned line leaves a gap. A token unique in the tree is
  renumbered by plain substitution, once, by the line that lands, as a Rust RFC, written `0000-<slug>.md`, is
  renamed with its number when merged.
  Dates or slugs would need no step, but lose the short identifiers the code and documents cite.
* **Numbers settled on landing rather than reserved in advance.** A reservation needs a commit on `master` for
  each entry a line may write.
* **A line's back and forth merged rather than kept** ([R6](#r6)). `## Revisions` tells what `master` held and
  why it changed; drafts of a line that `master` never saw would read as decisions taken then undone, and the
  pull request keeps them.
* **Tests written first rather than criteria reported** ([R3](#r3)). A report holds for the session that wrote it;
  a test holds for every later change. Seeing it fail first shows that it tests the lot, not that the code runs.
* **A fresh reviewer on every lot rather than the author and the user at the end of the step** ([R3](#r3)). The
  author reads what it meant to write; a defect found at the step's end has been built on for several lots. A
  written brief makes the review the same whoever does it, agent or person.
* **Corrections said rather than left to the history** ([R7](#r7)). A plan or a
  document read later says only what it says now; a lot that relied on a wrong claim, and the reader who wonders
  why a measurement or a plan changed, find the correction where they look, not in a diff.
* **A checked term list rather than vigilance alone** ([R1](#r1)). Ignoring `projects/` keeps the file out, not
  what a session copies from it into a fixture, a doc or a commit message.

## 5. What would change our mind

* A step that ends without a progress file, or a decision committed without its entry: simplify the convention
  rather than let it rot.
* `PLAN.md` past about 15 KB: look at what it copies.
* A contributor hampered by `jj` artefacts in the git history (e.g. empty or conflicted commits pushed): restrict
  `jj` to local use and push with git.
* The user wanting the real project in a private repository as a fixture: revisit the `projects/` rule.
* Renumbering or merges between lines costing more than the work they protect: one line at a time, or lines
  confined to disjoint crates.
* Two lines rewriting the same area unawares, more than once: record the lines again, as draft pull requests at
  least, with a CI that lets provisional identifiers through a draft ([R6](#r6)).
* A provisional identifier reaching `master` despite the checks (a pull request of documentation only runs no CI):
  run CI on the journal too ([R6](#r6)).
* Reviews that find nothing over several lots, or findings the author always rejects: narrow the brief, or review
  per step rather than per lot.
* Acceptance tests rewritten in most lots that follow theirs: they test the implementation, not the criterion.
* "Corrected" sections that list typos and rewordings rather than claims found wrong: keep them for what a reader
  could have relied on ([R7](#r7)).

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

<a id="r2"></a>
### R2 — 2026-12-07

Parallel work, the same with git or `jj`. A second working tree (`step-2`) took the ADR number D-006 a minute
before `master` did, coordinated by no shared record. Lines are now recorded on `master` (a table in `PLAN.md`),
`master` has priority, ADR numbers are settled on landing, and decisions shared between agents live in the
repository. `projects` is ignored also as a link, for a secondary working tree.

<a id="r3"></a>
### R3 — 2026-12-07

Acceptance tests and reviews. Each lot's "Done when" names its test or its check per criterion, the tests written
first and seen failing; before a lot closes, someone with no part in it reviews its diff with the brief of
`docs/plan/review.md`. Both join the definition of done.

<a id="r4"></a>
### R4 — 2026-12-07

After the review of the series R1 to R3 belong to: the main working tree records the open lines, since a line
cannot commit on `master`; work outside a step records its review in its last change's message, and open reserves
go in the roadmap rather than a file of their own; R1 gets its context and options.

<a id="r5"></a>
### R5 — 2026-12-07

A line is a branch, wherever it is worked: another working tree, another machine, the cloud. The table of lines in
`PLAN.md` drops its working-tree column; whoever works on `master` records the rows; a line on another machine reads and
rebases onto `origin/master`, so a row or a rule it must see is pushed first.

<a id="r6"></a>
### R6 — 2026-12-08

The table of lines in `PLAN.md` on `master` is dropped: it went stale with lines on other machines or of other people,
and made experimental lines announce themselves. Open lines are read from branches, pull requests and diffs. ADR
numbers, what the table protected, are given on landing: a line writes provisional identifiers, and
`cargo xtask adr land` numbers them and rewrites every citation; `cargo xtask adr check` joins the definition of
done (journal/D-006). A line's revisions of one entry that go back and forth on the same points are merged before it
lands.

<a id="r7"></a>
### R7 — 2026-12-08

After `../slidekit`, which adopted these rules, the habit of steps 1 and 2 becomes a rule: a lot that finds the plan,
a document, an earlier claim or an earlier lot's result wrong corrects it in the same change and says so, in a
"Corrected" section of the progress file, or in the change's message for work outside a step. Field 3 names the
definition of done by `CI_STEPS` rather than copying its commands.
