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

    use super::{ENGLISH_PACK, calls, is_scanned, message_breaches, pack_messages};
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
