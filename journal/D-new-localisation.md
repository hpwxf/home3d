# D-new-localisation — The app's text in the user's language: Fluent messages over a thin layer of our own

| | |
|---|---|
| **Identifier** | D-new-localisation |
| **Date** | 2026-12-11 ([R0](#r0)) |
| **Author** | Pascal Havé |
| **Status** | adopted |
| **Changes** | step 12, lots 12a to 12g |
| **Relations** | D-001 (everything in the repository in English, the glossary's French column); D-002 (the `Platform` trait, the settings in eframe's storage, WebGL2 and the wasm build's size); D-006 (rules on the repository split by hermeticity, `cargo xtask arch`); D-010 (the settings window); D-014 (the drawings' text); D-016 (the browser minimum, estimated again for the web-sys features this decision adds) |

## 1. Context

The app speaks English only. The user wants it in French first, other languages later, the code staying readable.
The language is a setting, chosen by the user, by default the browser's (the system's, natively). Later, language
packs may be fetched on demand from the repository (its GitHub Pages site) and kept by the browser: the decision must
not close that door.

Constraints:

* the app is one crate for native and web (D-002): what differs (the languages a browser prefers, the system's) goes
  through `Platform`;
* the UI tests find widgets by their text (`AGENTS.md`): close to a thousand lookups by an English label;
* the core, the importer and the drawings are UI-free (D-002), yet some of their text reaches the user (a
  drawing's title block, an edit's refusal);
* the wasm build's size matters (D-002), and egui's default fonts cover Latin scripts, not CJK; egui lays out no
  right-to-left text;
* about 430 distinct literals in the app, 65 error messages in the core, 30 texts in the drawings.

## 2. Options considered

**The message format:**

* **A** — Project Fluent (`fluent-bundle`): messages with arguments, plurals by CLDR's rules and selectors written
  in the translation, not in the code; parsed at run time from text, so a pack fetched later is text like any other;
  Mozilla's, pure Rust, builds for wasm32.
* **B** — `rust-i18n` (YAML, a `t!` macro): simple, but plurals limited to a few forms and no selectors; the
  grammar of a language leaks into the code (`if n > 1`).
* **C** — gettext (`.po`, the English text as the key): the most readable call site, but a C library (`gettext-rs`)
  or a partial port, and plurals by a C expression in the header.
* **D** — ICU4X's MessageFormat 2: the coming standard, but its Rust implementation not settled, and ICU4X's data
  heavy for the wasm build.

**The layer over the format:**

* **A1** — `i18n-embed` and its `fl!` macro: identifiers and arguments checked at compile time against the English
  file only, a configuration file (`i18n.toml`) read by the macro, packs read through its own asset trait, a
  dependency tree of its own (`rust-embed`, a proc macro).
* **A2** — a thin crate of our own over `fluent-bundle`: packs from any text (embedded, kept, fetched), a fallback
  message by message, a `t!` macro; the check of identifiers and arguments done by `cargo xtask arch` on the
  tree.

**The key of a message:**

* readable identifiers (`settings-keyboard`), the English text in `locales/en/home3d.ftl`;
* the English text as the key: readable at the call site, but a typo fixed in English orphans every translation.

**Where the language in force lives:**

* passed down as a value (`&Localizer`) to every function that writes text: explicit, but every UI function gains a
  parameter;
* a process-wide global: the UI tests, which run in parallel threads of one process, could not each have their own;
* per thread: the UI thread formats what it shows; each test, on its own thread, its own language.

## 3. Decision

**A with A2**, readable identifiers, the language per thread:

* A crate **`h3d-l10n`**, UI-free (in `cargo xtask arch`'s list), on `fluent-bundle`, `fluent-langneg` and
  `unic-langid`. Its packs are `locales/<language>/home3d.ftl` in the crate, English and French embedded with
  `include_str!`.
* A **`Catalogue`** holds the packs available, each parsed once; a pack is added from text, refused when it does not
  parse. A **`Localizer`** is the catalogue negotiated against the languages asked for (`fluent-langneg`, the best
  one), English always last: a message missing from the chosen pack, or failing there (an argument the pack names
  differently), reads in English; one missing from English too reads as its identifier.
* The language in force is **the thread's**: `h3d_l10n::install` sets it, `t!("id")` and `t!("id", name = value)`
  format a message with it. Text is formatted on the thread that shows it, the UI's; a value handed between threads
  carries data, never text to show. English until installed.
* A pack's own data is in the pack, never in a `match` on the language: its name in its own language
  (`language-name`), and later what formats its numbers. Unicode isolation marks are off: egui draws them as boxes,
  and the app lays out left-to-right text only.
* The **setting** is `Language::Automatic` or `Language::Chosen(tag)`, kept as an optional BCP 47 tag (none for
  automatic); a tag that no longer parses reads as automatic, and settings kept before it open on automatic.
  Automatic negotiates the languages `Platform::preferred_languages` gives: `navigator.languages` in a browser, the
  system's (`sys-locale`) natively. The settings window lists the packs by their own name, automatic first, naming
  the language it resolves to; a change applies at once, without a restart.
* **Checks**: `h3d-l10n`'s tests parse every embedded pack and compare each with English, message by message and
  variable by variable; `cargo xtask arch` checks that every `t!` in the tree names a message of the English pack,
  with exactly the arguments it uses (also a test on the tree). The UI tests run in English, the fake platform
  preferring none, so that their English labels hold; tests of their own run in French.
* Text from the UI-free crates: an error keeps its English `Display` (logs, the command line); the app shows its own
  message for each variant. The drawings' text, once translated, reads through `h3d-l10n`, a UI-free dependency of
  the core.
* **Numbers** are written with the pack's decimal separator (`number-decimal-separator`; `h3d_l10n::number`,
  `signed`): the app's messages, its number fields (egui's `Style::number_formatter`, installed with the language),
  and the core's drawings (a room's area, a dimension, a level mark), the command line and the tests reading English.
  A number typed is read with a point or a comma whatever the language (`h3d_l10n::parse_number`): every number
  field is built by one function of the app, which sets that parser, and `cargo xtask arch` refuses one built
  otherwise, egui's colour picker's fields apart (its own formatting, a point). Thousands are not grouped.
* **Names the app gives the model** (a new project's, a storey's or a layer's added, a plain colour's material, a
  picture's material without a name, a new free text's content) are written in the language of the session that
  makes them, and stay so: they are the user's data from then on, as names typed are. Uniqueness is checked
  against the names stored, so names in two languages never collide.
* **Packs fetched on demand** (later, not in this step): the same `Catalogue::add` from text fetched by `Platform`
  from the site the release deploys, under a manifest per release, kept by the browser; the per-message fallback
  covers a pack older than the app.

## 4. Why

* **Fluent rather than `rust-i18n`.** Plurals and agreements belong to the language: French counts 0 and 1 as
  singular, Polish has three forms; with Fluent the translator writes them, the code passes a number.
* **Fluent rather than gettext.** No C library in the wasm build, and plurals in the language's own terms rather than a
  C expression.
* **Fluent rather than MessageFormat 2.** Its Rust implementation is not settled, and ICU4X's data would weigh on the
  wasm build for no need of ours today.
* **Our layer rather than `i18n-embed`.** A pack from text of any source, and a fallback message by message, are what
  packs fetched later need, in a few hundred lines we read; `i18n-embed` would add its asset trait, a configuration file
  and a proc macro for a compile-time check that covers English only. Ours, on the tree, covers identifiers and
  arguments, and the tests compare every pack with English.
* **Readable identifiers rather than the English text as key.** Fixing an English sentence does not orphan its
  translations, and the English file reads as a whole.
* **The thread's language rather than a value passed down.** A label stays `ui.label(t!("settings-keyboard"))`, no
  parameter threaded through every UI function; rather than a process-wide global, because each UI test, on its own
  thread, keeps its own language. A Fluent bundle is not `Send` anyway.
* **A tag kept as text rather than an enum of languages.** A pack added later is chosen without a new release; an
  enum would need one per language.

## 5. What would change our mind

* Text formatted off the UI thread for the user (a worker writing a report): the language would then be handed to
  it, or a global installed beside the thread's. One such case exists: natively on macOS, the file dialog's answer
  runs on a thread of its own, which writes the file and words its failure (`Delivery::NotSaved`); lot 12b, which
  translates File's messages, makes that delivery carry the failure as data, worded on the UI thread.
* A language whose script egui's fonts lack (CJK) or that reads right to left: a font to fetch with its pack, and
  egui's layout to look at, beyond this decision.
* MessageFormat 2 settled in Rust and light enough for the wasm build.
* The check on the tree missing misuses in practice (a message built from a variable identifier): a compile-time
  check would then be worth a macro of its own.

## Revisions

<a id="r0"></a>
### R0 — 2026-12-11

The initial decision: Fluent messages in a UI-free crate `h3d-l10n`, packs from text with English last, message by
message; the thread's language, set by the app from the setting (automatic: the platform's preferred languages);
identifiers and arguments checked on the tree by `cargo xtask arch`, packs compared with English by tests; packs
fetched on demand left to a later step. Made whole over the step's lots before it landed: the core's errors and
problems said by the app, each variant by a `match` (12f); the names the app gives the model stored in the session's
language (12d); numbers written with the language's decimal separator and read with a point or a comma (12g).
