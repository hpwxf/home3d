# Step 12 — localisation

The plan of step 12, alive while the step is open (journal/D-001). Lots done move to
`docs/plan/avancement/etape-12.md`. Opened 2026-12-11 on the line `step-12` (`../home3d-12`).

## Goal

The app in the user's language, French first, English kept as the reference and the fallback; the language a
setting, by default the browser's (the system's, natively); the code readable, a label staying one call. Language
packs fetched on demand from the repository's site are a later step's: this one keeps the door open (a pack is text,
a missing message reads in English, the setting is a tag, not an enum). The decision is journal/D-new-localisation.

## The user's answers (2026-12-11)

* **Languages**: French first; others later, possibly as packs fetched from the GitHub repository and kept by the
  browser.
* **Readability**: the code must stay readable.
* **The setting**: a choice of language in the settings, by default the browser's.

## What exists

* About 430 distinct literals in `h3d-app` (labels, buttons, menus, windows' titles, hints, the status bar's
  sentences, `format!`s of about 190 sentences), in 30 files.
* The core's errors (`#[error(…)]`, 65 variants) shown by their `Display` in the status bar; the drawings' title
  block and marks written in English by `sheet.rs` and `section.rs` (about 30 texts); `Symbols::name` in the core,
  the app's label for a convention.
* `Settings` (`settings.rs`), kept in eframe's storage under `home3d settings`, shown in a modal window
  (`app/menus.rs`); `Platform` (`platform.rs`) for what differs between native and web.
* Lengths formatted with a decimal point (`units.rs` and the app's fields); fields parse a point only.
* The UI tests (`tests/app/`): close to a thousand lookups by an English label.

## Lines

One line, `step-12`, its lots in order. The migration lots (12b–12f) touch most of `h3d-app`: a line opened
meanwhile on the app pays the merge if it lands second (`AGENTS.md`, "Parallel work").

## Lots

| Lot | Content | Depends on | Done when |
|---|---|---|---|
| **12a** | **the layer and the setting**: journal/D-new-localisation; the crate `h3d-l10n` (`Catalogue`, `Localizer`, `install`, `t!`), English and French packs embedded, a pack added from text, the fallback message by message; `Language` in `Settings` (automatic or a tag, kept as an optional tag); `Platform::preferred_languages` (`navigator.languages`; `sys-locale` natively); the settings window and its menu item translated, the language chosen there, applied at once; `cargo xtask arch` checking each `t!` against the English pack; `h3d-l10n` in `arch`'s UI-free crates and the wasm32 clippy step (`CI_STEPS`, `ci.yml`, `AGENTS.md` together); `Symbols::name` out of the core; the wasm build's size before and after | — | `h3d-l10n` tests `a_message_reads_in_the_language_negotiated`, `french_is_chosen_for_a_browser_preferring_fr_fr`, `an_unknown_language_reads_in_english`, `a_message_missing_from_a_pack_reads_in_english`, `a_message_failing_in_a_pack_reads_in_english`, `a_message_missing_everywhere_reads_as_its_identifier`, `a_pack_that_does_not_parse_is_refused`, `every_built_in_pack_parses_and_matches_english`; `xtask` tests `a_message_used_must_exist_in_english`, `a_message_used_must_pass_exactly_its_arguments`, tree test `the_tree_s_messages_exist_in_english`; UI tests `a_browser_preferring_french_opens_in_french`, `an_unknown_browser_language_opens_in_english`, `french_chosen_in_the_settings_applies_at_once_and_is_kept`, `settings_kept_before_the_language_open_on_automatic`; the wasm size in the progress file; on the iPad, Safari in French opens the settings in French, recorded |
| **12b** | **the frame**: the menu bar and its menus, the status bar's sentences, the windows' titles, File's dialogs (saving, the question before changes are lost, the projects kept, loading), translated; `Delivery::NotSaved` carrying its failure as data, worded on the UI thread (natively on macOS the dialog's answer, which writes the file, runs on a thread of its own, journal/D-new-localisation); `cargo xtask arch` refusing a literal text in a widget's call (`label`, `button`, `checkbox`, `radio_value`, `selectable_label`, `menu_button`, `heading`, `hint_text`, `on_hover_text`, `Window::new`) in the files migrated, their list growing lot by lot | 12a | `xtask` tests `a_literal_label_is_refused_in_a_migrated_file`, `a_t_call_is_accepted`; UI tests `the_menus_read_in_french`, `the_status_bar_reads_in_french`; unit test `a_failure_says_so_in_french`; the plurals of a count in French (0 and 1 singular) by a test of the pack |
| **12c** | **the edit mode**: its panel and tools, their hints in the status bar, snapping's names, the tools' modules (`app/editing/`, `openings.rs`, `regions.rs`, `roofs.rs`, `stairs.rs`, `objects.rs`, `annotations.rs`, `splits.rs`, `split_levels.rs`, `underlays.rs`) | 12b | UI test `the_edit_mode_reads_in_french`; `arch`'s list holds these files |
| **12d** | **the side panel and the windows**: the selection's fields and actions (`side.rs`), Elements, Storeys and layers, Materials, the catalogue, Export drawing…, the diagnostics and the import's report; `Delivery::AssetsNews` carrying its news as data, worded by the app as 12b's failures are | 12b | UI tests `the_side_panel_reads_in_french`, `the_windows_read_in_french`; `arch`'s list is the whole of `h3d-app/src` |
| **12e** | **storeys named by their rank** (the user's choice, 2026-12-11: the technical name everywhere, R+1 rather than « 1er étage », whose meaning differs between countries): `Project::rank_at` in the core, the rank from the ground storey (the one nearest elevation 0); a storey without a name, a new storey (numbered where its name is taken) and the title block's level named by it, `level-storey-rank` (« R+1 », "L+1" in English) | 12d | core test `storeys_rank_from_the_ground_up_and_down`; UI test `a_new_storey_is_named_by_its_rank_in_french`; the storeys' UI tests with the new names |
| **12f** | **the core's messages**: each error variant the app shows (`EditError`, the bundle's, the importer's) given a message of the app's, by a `match` that names every variant (a new variant fails to build until it has one); the edits' names and the importer's notes routed to the roadmap's "after 12" row (a refactor of the core, the user to decide); a refusal's naming of its element (`Opened::called`, `put_kind`), a storey there named as everywhere, its name else its rank (`project::storey_name`), as the core's edits' names do (`edit/copy.rs`'s `level_name`); the library's issues on an import of assets | 12d | UI test `a_refused_edit_says_why_in_french`; unit test that every variant has a message in each pack |
| **12g** | **numbers and drawings**: lengths and areas written with the pack's decimal separator (`3,50 m`), the fields reading a point or a comma in every language; the drawings' title block, level marks and view titles through `h3d-l10n` (the core depending on it), the CLI in English; the page's `lang` set to the language in force | 12d | core tests `a_length_reads_with_a_comma_in_french`, `a_field_reads_a_comma_or_a_point`; `h3d-print` snapshot of the sample's sheet in French; UI test `a_typed_length_with_a_comma_applies` |
| **12h** | **closing the step**: `docs/ui.md` (its Storeys section: a storey named by its rank), the glossary, the French pack read through by the user against the glossary, their corrections; on the iPad, the whole app in French, the page's `lang` seen in a browser's inspector, recorded; rebased on `master`, where journal/D-016 asks the browser minimum estimated again for the web-sys features this step adds (`Navigator`, `Element`), in `docs/web-compatibility.md` | 12g | the user's reading recorded in the progress file |

## Not in this step

* The sample house's names (« Ground floor », « First floor », its rooms and materials): a project's data, built by
  the core in English, kept as they are whatever the language (the user's choice, 2026-12-11).
* A tool checking and proofreading the translations, `cargo xtask l10n` (untranslated messages, French typography,
  the glossary's terms; a report English beside French): GitHub issue #26, later.
* Packs fetched on demand (the roadmap's "later"): `Platform` fetching a pack and its manifest from the release's
  Pages site, kept by the browser, checked by its hash; journal/D-new-localisation says how they fit.
* Scripts egui's fonts lack (CJK) and right-to-left languages.
