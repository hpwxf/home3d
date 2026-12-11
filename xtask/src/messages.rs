//! `cargo xtask arch`'s check of the app's messages (journal/D-new-localisation): every `t!` in the crates names a
//! message of the English pack and passes exactly the variables that message uses. Pure functions on text, tested
//! below; `arch::run` gathers the files.

use std::collections::{BTreeMap, BTreeSet};

/// The English pack, the reference: every other pack is compared with it by `h3d-l10n`'s tests.
pub(crate) const ENGLISH_PACK: &str = "crates/h3d-l10n/locales/en/home3d.ftl";

/// The sources scanned for `t!` calls: the crates' Rust files (`xtask`'s own tests quote calls in strings).
pub(crate) fn is_scanned(path: &str) -> bool {
    path.starts_with("crates/")
        && std::path::Path::new(path)
            .extension()
            .is_some_and(|extension| extension == "rs")
}

/// Each message of a Fluent pack, with the variables (`$name`) its value names. A message starts at the beginning of
/// a line with its identifier and `=`; its value continues on the indented lines below, blank lines within it
/// included, up to its attributes (`.name =`), which `t!` does not format. Terms (`-name`) and comments are skipped.
/// Good enough for the packs we write, which the real parser checks in `h3d-l10n`'s tests; it does not see what a
/// message takes through another it references (`{ other }`), and reads any `$word` as a variable.
pub(crate) fn pack_messages(pack: &str) -> BTreeMap<String, BTreeSet<String>> {
    let mut messages = BTreeMap::new();
    let mut current: Option<&mut BTreeSet<String>> = None;
    for line in pack.lines() {
        if line.trim().is_empty() {
            continue;
        }
        if line.starts_with([' ', '\t']) {
            if line.trim_start().starts_with('.') {
                current = None;
            } else if let Some(variables) = current.as_deref_mut() {
                variables.extend(variables_in(line));
            }
            continue;
        }
        current = None;
        let Some((id, value)) = line.split_once('=') else {
            continue;
        };
        let id = id.trim_end();
        if is_identifier(id) {
            let variables = messages.entry(id.to_owned()).or_insert_with(BTreeSet::new);
            variables.extend(variables_in(value));
            current = Some(variables);
        }
    }
    messages
}

/// Whether `id` is a message's identifier: a letter, then letters, digits, `-` or `_`.
fn is_identifier(id: &str) -> bool {
    let mut chars = id.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// The variables (`$name`) of a line of a pack.
fn variables_in(line: &str) -> impl Iterator<Item = String> + '_ {
    line.split('$').skip(1).filter_map(|rest| {
        let name: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        (!name.is_empty()).then_some(name)
    })
}

/// A `t!` call found in a source: the message it names and the arguments it passes, by name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Call {
    /// The line, from 1.
    pub(crate) line: usize,
    pub(crate) id: String,
    pub(crate) arguments: BTreeSet<String>,
}

/// The sources whose widgets read their text through `t!` only (step 12): a literal text there is a breach. The whole
/// app, its tests apart.
pub(crate) const MIGRATED: &str = "crates/h3d-app/src/";

/// The one source that builds the app's number fields, each reading a comma or a point (`typing::number`).
const NUMBER_FIELDS: &str = "crates/h3d-app/src/app/typing.rs";

/// The number fields a migrated `source` builds itself (`DragValue::new`, `DragValue::from_get_set`, `Slider::new`)
/// rather than through [`NUMBER_FIELDS`]: egui's own parser reads no decimal comma, which a French user types. A
/// line's comment is left out; a block comment or a string holding one of them would be refused too, none does.
pub(crate) fn number_field_breaches(path: &str, source: &str) -> Vec<String> {
    if path == NUMBER_FIELDS {
        return Vec::new();
    }
    source
        .lines()
        .enumerate()
        .filter(|(_, line)| {
            let code = line.split("//").next().unwrap_or_default();
            ["DragValue::new(", "DragValue::from_get_set(", "Slider::new("]
                .iter()
                .any(|built| code.contains(built))
        })
        .map(|(index, _)| {
            format!(
                "{path}:{}: a number field built with DragValue::new: use crate::app::typing::number, which reads a \
                 decimal comma",
                index + 1
            )
        })
        .collect()
}

/// Whether `path` is one of [`MIGRATED`]'s Rust sources.
pub(crate) fn is_migrated(path: &str) -> bool {
    path.starts_with(MIGRATED) && is_scanned(path)
}

/// The calls that put text on screen: egui's widgets and their hints, after a `.` or a `::`.
const WIDGET_CALLS: &[&str] = &[
    "label",
    "button",
    "heading",
    "strong",
    "weak",
    "small",
    "checkbox",
    "radio",
    "radio_value",
    "selectable_label",
    "selectable_value",
    "colored_label",
    "menu_button",
    "small_button",
    "collapsing",
    "selected_text",
    "text",
    "hint_text",
    "on_hover_text",
    "on_disabled_hover_text",
    "Window::new",
    "Button::new",
    "Checkbox::new",
    "Label::new",
    "RichText::new",
    "SubMenuButton::new",
    "CollapsingHeader::new",
    "ComboBox::from_label",
];

/// What marks a literal kept as it is, on its line or the line before: a name that is no text (`home3d`).
const AS_IS: &str = "l10n: as is";

/// The literal texts a migrated `source` gives a widget: each string literal holding a letter (outside a format
/// string's `{…}` and its escapes) among a widget call's arguments, outside a `t!`, on a line that is not a comment
/// and not marked [`AS_IS`]. It does not see text held in a variable or an array before the call, a message put in
/// `self.error` or `self.saving.notice`, text handed to a helper of ours (`cut_short`), nor text painted
/// (`painter.text`): those are migrated by reading, and checked by the UI tests in French.
pub(crate) fn literal_breaches(path: &str, source: &str) -> Vec<String> {
    let lines: Vec<&str> = source.lines().collect();
    let mut breaches = Vec::new();
    for call in WIDGET_CALLS {
        let pattern = format!("{call}(");
        let mut from = 0;
        while let Some(found) = source[from..].find(&pattern) {
            let start = from + found;
            from = start + pattern.len();
            let before = source[..start].chars().next_back();
            if !matches!(before, Some('.' | ':')) {
                continue;
            }
            let line = source[..start].matches('\n').count();
            let marked = |index: usize| lines.get(index).is_some_and(|l| l.contains(AS_IS));
            if lines[line].trim_start().starts_with("//")
                || marked(line)
                || (line > 0 && marked(line - 1))
            {
                continue;
            }
            for literal in literals_outside_t(&source[from..]) {
                if has_text(&literal) {
                    breaches.push(format!(
                        "{path}:{}: {call}(\"{literal}\") shows a literal text: write it in the packs, read it with t!",
                        line + 1
                    ));
                }
            }
        }
    }
    breaches
}

/// The string literals among a call's arguments, up to its closing parenthesis, those within a `t!(…)` left out.
fn literals_outside_t(after: &str) -> Vec<String> {
    let bytes = after.as_bytes();
    let mut literals = Vec::new();
    let (mut depth, mut t_depth) = (0_usize, None);
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            // A character literal (`')'`, `'"'`, `'\\''`), not a lifetime: skipped whole.
            b'\'' if bytes.get(at + 2) == Some(&b'\'') && bytes[at + 1] != b'\\' => {
                at += 3;
                continue;
            }
            b'\'' if bytes.get(at + 1) == Some(&b'\\') && bytes.get(at + 3) == Some(&b'\'') => {
                at += 4;
                continue;
            }
            b'"' => {
                let mut end = at + 1;
                while end < bytes.len() && bytes[end] != b'"' {
                    end += if bytes[end] == b'\\' { 2 } else { 1 };
                }
                if t_depth.is_none() {
                    literals.push(after[at + 1..end.min(bytes.len())].to_owned());
                }
                at = end + 1;
                continue;
            }
            b'(' | b'[' | b'{' => {
                // `t!(`, not `format!(`: no identifier's character before the `t`.
                let t_call = at >= 2
                    && &bytes[at - 2..at] == b"t!"
                    && (at == 2
                        || !(bytes[at - 3].is_ascii_alphanumeric() || bytes[at - 3] == b'_'));
                if bytes[at] == b'(' && t_call && t_depth.is_none() {
                    t_depth = Some(depth);
                }
                depth += 1;
            }
            b')' | b']' | b'}' => {
                if depth == 0 {
                    break;
                }
                depth -= 1;
                if t_depth == Some(depth) {
                    t_depth = None;
                }
            }
            _ => {}
        }
        at += 1;
    }
    literals
}

/// Whether a literal reads as text: a letter outside a format string's `{…}` and its escapes (`\n`).
fn has_text(literal: &str) -> bool {
    let mut braces = 0_usize;
    let mut chars = literal.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '{' => braces += 1,
            '}' => braces = braces.saturating_sub(1),
            _ if braces == 0 && c.is_alphabetic() => return true,
            _ => {}
        }
    }
    false
}

/// The `t!` calls of a Rust source whose message is a string literal (the macro takes nothing else): `t!("id")`,
/// `t!("id", name = value, …)`. Comments and strings are read too, so a doc example must name a real message; a raw
/// string (`t!(r"id")`), which the macro accepts, is not seen: write plain literals.
pub(crate) fn calls(source: &str) -> Vec<Call> {
    let mut calls = Vec::new();
    let bytes = source.as_bytes();
    let mut from = 0;
    while let Some(found) = source[from..].find("t!(") {
        let start = from + found;
        from = start + 3;
        let preceded = start
            .checked_sub(1)
            .is_some_and(|before| bytes[before].is_ascii_alphanumeric() || bytes[before] == b'_');
        if preceded {
            continue;
        }
        let rest = &source[from..];
        let Some(literal) = rest.trim_start().strip_prefix('"') else {
            continue;
        };
        let Some(end) = literal.find('"') else {
            continue;
        };
        let id = literal[..end].to_owned();
        let arguments = arguments(&literal[end + 1..]);
        let line = source[..start].matches('\n').count() + 1;
        calls.push(Call {
            line,
            id,
            arguments,
        });
    }
    calls
}

/// The names of the arguments after a call's message, up to its closing parenthesis: each `name =` at the call's own
/// depth, after a comma.
fn arguments(after: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut depth = 0_usize;
    let mut in_string = false;
    let mut escaped = false;
    for (at, c) in after.char_indices() {
        if in_string {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => in_string = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => {
                if depth == 0 {
                    break;
                }
                depth -= 1;
            }
            ',' if depth == 0 => {
                let next = after[at + 1..].trim_start();
                let name: String = next
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                let assigned = next[name.len()..].trim_start();
                if !name.is_empty() && assigned.starts_with('=') && !assigned.starts_with("==") {
                    names.insert(name);
                }
            }
            _ => {}
        }
    }
    names
}

/// The calls of `sources` (path, text) that name no message of `english`, or pass other arguments than its variables.
pub(crate) fn message_breaches(english: &str, sources: &[(String, String)]) -> Vec<String> {
    let messages = pack_messages(english);
    let mut breaches = Vec::new();
    for (path, text) in sources {
        for call in calls(text) {
            let Some(variables) = messages.get(&call.id) else {
                breaches.push(format!(
                    "{path}:{}: t!(\"{}\") names no message of {ENGLISH_PACK}",
                    call.line, call.id
                ));
                continue;
            };
            if *variables != call.arguments {
                breaches.push(format!(
                    "{path}:{}: t!(\"{}\") passes {:?}, the message takes {:?}",
                    call.line, call.id, call.arguments, variables
                ));
            }
        }
    }
    breaches
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{
        ENGLISH_PACK, calls, is_migrated, is_scanned, literal_breaches, message_breaches,
        number_field_breaches, pack_messages,
    };
    use crate::repo::{in_git_work_tree, tracked_files};
    use crate::workspace_root;

    const PACK: &str = "\
# A comment = not a message
language-name = English
-brand = home3d
settings-title = Settings
count-walls = { $count ->
    [one] one wall on { $level }

   *[other] { $count } walls
}
    .hint = on { $storey }
";

    fn source(text: &str) -> Vec<(String, String)> {
        vec![("crates/x/src/a.rs".to_owned(), text.to_owned())]
    }

    #[test]
    fn a_pack_s_messages_and_their_variables_are_read() {
        let messages = pack_messages(PACK);
        assert_eq!(
            messages.keys().collect::<Vec<_>>(),
            ["count-walls", "language-name", "settings-title"]
        );
        assert_eq!(
            messages["count-walls"].iter().collect::<Vec<_>>(),
            ["count", "level"]
        );
        assert!(messages["settings-title"].is_empty());
    }

    #[test]
    fn a_message_used_must_exist_in_english() {
        let text = "ui.label(t!(\"settings-title\"));\nui.label(t!(\"settings-titel\"));";
        assert_eq!(
            message_breaches(PACK, &source(text)),
            [format!(
                "crates/x/src/a.rs:2: t!(\"settings-titel\") names no message of {ENGLISH_PACK}"
            )]
        );
    }

    #[test]
    fn a_message_used_must_pass_exactly_its_arguments() {
        let good = "t!(\"count-walls\", count = walls.len(), level = name(f(a, b)))";
        assert_eq!(message_breaches(PACK, &source(good)), Vec::<String>::new());
        for bad in [
            "t!(\"count-walls\", count = 3)",
            "t!(\"count-walls\", count = 3, level = l, extra = 1)",
            "t!(\"settings-title\", count = 3)",
        ] {
            assert_eq!(message_breaches(PACK, &source(bad)).len(), 1, "{bad}");
        }
    }

    #[test]
    fn a_call_is_told_from_what_merely_ends_like_one() {
        let text = "assert!(\"x\"); format!(\"{a}\", a = 1); t!( \"settings-title\" ); let t = t!(\"a\", \
                    n = if a == b { 1 } else { 2 }, s = \"x, y = z\");";
        let found = calls(text);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].id, "settings-title");
        assert_eq!(found[1].arguments.iter().collect::<Vec<_>>(), ["n", "s"]);
    }

    #[test]
    fn a_literal_label_is_refused_in_a_migrated_file() {
        for text in [
            "ui.label(\"Keyboard:\");",
            "ui.add(egui::Button::new(\"Save\").small());",
            "ui.checkbox(&mut on, \"Autosave\")",
            "x.on_hover_text(format!(\"Undo: {name}\"))",
            "ui.button(if a { \"Delete projects\" } else { t!(\"x\") })",
            "ui.add(egui::Slider::new(&mut v, 0.0..=1.0).text(\"Opacity\"))",
            "egui::ComboBox::from_label(\"Level\")",
            "ui.label(if c == '\"' { \"quote\" } else { b })",
        ] {
            assert_eq!(literal_breaches("a.rs", text).len(), 1, "{text}");
        }
    }

    #[test]
    fn a_t_call_is_accepted() {
        for text in [
            "ui.label(t!(\"settings-keyboard\"));",
            "ui.button(t!(\"kept-delete-button\", count = names.len()))",
            "ui.label(format!(\"{seconds:.1}\"));",
            "ui.label(name);",
            "// ui.label(\"commented\")",
            "// l10n: as is, the app's name.\negui::RichText::new(\"home3d\")",
            "Id::unique(\"settings\"); my_label(\"x\")",
            "ui.label(format!(\"{a}\\n{b}\"))",
            "ui.label(if c == ')' { a } else { b })",
        ] {
            assert_eq!(
                literal_breaches("a.rs", text),
                Vec::<String>::new(),
                "{text}"
            );
        }
    }

    #[test]
    fn a_number_field_is_built_by_typing_only() {
        let field = "ui.add(egui::DragValue::new(&mut x));";
        assert_eq!(
            number_field_breaches("crates/h3d-app/src/app/side.rs", field).len(),
            1
        );
        assert_eq!(
            number_field_breaches("crates/h3d-app/src/app/typing.rs", field),
            Vec::<String>::new()
        );
        assert_eq!(
            number_field_breaches(
                "crates/h3d-app/src/app/side.rs",
                "// DragValue::new(&mut x)"
            ),
            Vec::<String>::new()
        );
    }

    #[test]
    fn the_app_s_rust_sources_are_migrated_its_tests_apart() {
        assert!(is_migrated("crates/h3d-app/src/app/side.rs"));
        assert!(is_migrated("crates/h3d-app/src/main.rs"));
        assert!(!is_migrated("crates/h3d-app/tests/app/main.rs"));
        assert!(!is_migrated("crates/h3d-core/src/model.rs"));
        assert!(!is_migrated("crates/h3d-app/src/web/index.html"));
    }

    /// The migrated files of the tree show no literal text.
    #[test]
    fn the_tree_s_migrated_files_show_no_literal_text() {
        let root = workspace_root();
        if !in_git_work_tree(&root) {
            return;
        }
        let breaches: Vec<String> = tracked_files(&root)
            .unwrap()
            .into_iter()
            .filter(|path| is_migrated(path))
            .flat_map(|path| {
                let text = fs::read_to_string(root.join(&path)).unwrap();
                let mut breaches = literal_breaches(&path, &text);
                breaches.extend(number_field_breaches(&path, &text));
                breaches
            })
            .collect();
        assert_eq!(breaches, Vec::<String>::new());
    }

    /// The check on the tree itself, so that `cargo test` alone sees a call the English pack lacks.
    #[test]
    fn the_tree_s_messages_exist_in_english() {
        let root = workspace_root();
        if !in_git_work_tree(&root) {
            return;
        }
        let english = fs::read_to_string(root.join(ENGLISH_PACK)).unwrap();
        let sources: Vec<(String, String)> = tracked_files(&root)
            .unwrap()
            .into_iter()
            .filter(|path| is_scanned(path))
            .map(|path| {
                let text = fs::read_to_string(root.join(&path)).unwrap();
                (path, text)
            })
            .collect();
        assert!(
            sources.iter().any(|(_, text)| !calls(text).is_empty()),
            "the app calls t!"
        );
        assert_eq!(message_breaches(&english, &sources), Vec::<String>::new());
    }
}
