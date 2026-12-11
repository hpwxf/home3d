//! home3d's text in the user's language (journal/D-new-localisation).
//!
//! A [`Catalogue`] holds the language packs, Fluent text parsed once: English and French built in, others added from
//! text, wherever it comes from. A [`Localizer`] is the catalogue negotiated against the languages asked for, English
//! always last, so that a message missing from a pack, or failing there, reads in English. The language in force is
//! the thread's ([`install`]): [`t!`] formats a message with it, on the thread that shows the text.

use std::cell::RefCell;
use std::fmt;
use std::sync::Arc;

use fluent_bundle::{FluentBundle, FluentResource};
use fluent_langneg::{NegotiationStrategy, negotiate_languages};

pub use fluent_bundle::{FluentArgs, FluentValue};
pub use unic_langid::LanguageIdentifier;

/// The packs built into every binary, English first: the fallback, and the reference the others are compared with.
const BUILT_IN: [(&str, &str); 2] = [
    (ENGLISH, include_str!("../locales/en/home3d.ftl")),
    ("fr", include_str!("../locales/fr/home3d.ftl")),
];

/// English's tag.
const ENGLISH: &str = "en";

/// The message every pack holds: its language's name in that language, as the settings list it.
const LANGUAGE_NAME: &str = "language-name";

/// Why a pack is refused: the app keeps the packs it had.
#[derive(Debug, thiserror::Error)]
pub enum PackError {
    /// The pack's tag is not a BCP 47 language tag.
    #[error("{tag:?} is not a language tag")]
    Tag {
        /// The tag as given.
        tag: String,
        /// Why it does not parse.
        #[source]
        source: unic_langid::LanguageIdentifierError,
    },
    /// The pack's text is not Fluent: `count` errors, the first one its source.
    #[error("the pack for {language} does not parse ({count} errors)")]
    Syntax {
        /// The pack's language.
        language: LanguageIdentifier,
        /// How many errors the parser found.
        count: usize,
        /// The first of them.
        #[source]
        first: fluent_syntax::parser::ParserError,
    },
    /// The pack defines a message twice.
    #[error("the pack for {language} defines {id} twice")]
    Duplicate {
        /// The pack's language.
        language: LanguageIdentifier,
        /// The message defined twice.
        id: String,
    },
    /// The pack does not name its language (`language-name`), which the settings would list.
    #[error("the pack for {language} does not name its language")]
    Unnamed {
        /// The pack's language.
        language: LanguageIdentifier,
    },
    /// English (`en`, or any of its regions: `en-US`) is built in, the fallback of every other pack: a pack of it
    /// could lose messages, or be negotiated before the built-in one.
    #[error("English is built in and cannot be replaced")]
    English,
}

/// A language's pack, parsed and checked once.
#[derive(Debug, Clone)]
struct Pack {
    language: LanguageIdentifier,
    /// The language's name, in that language.
    name: String,
    resource: Arc<FluentResource>,
}

impl Pack {
    /// Parses `text` as the pack of `tag`, refusing a pack that would format wrongly or that the settings could not
    /// list.
    fn parse(tag: &str, text: String) -> Result<Self, PackError> {
        let language: LanguageIdentifier = tag.parse().map_err(|source| PackError::Tag {
            tag: tag.to_owned(),
            source,
        })?;
        let resource = FluentResource::try_new(text).map_err(|(_, errors)| PackError::Syntax {
            language: language.clone(),
            count: errors.len(),
            first: errors
                .into_iter()
                .next()
                .expect("a parse that fails reports its errors"),
        })?;
        let mut pack = Self {
            language,
            name: String::new(),
            resource: Arc::new(resource),
        };
        let mut bundle = pack.empty_bundle();
        if let Err(errors) = bundle.add_resource(Arc::clone(&pack.resource)) {
            let id = errors
                .iter()
                .find_map(|error| match error {
                    fluent_bundle::FluentError::Overriding { id, .. } => Some(id.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            return Err(PackError::Duplicate {
                language: pack.language,
                id,
            });
        }
        let name = format(&bundle, LANGUAGE_NAME, None).ok_or_else(|| PackError::Unnamed {
            language: pack.language.clone(),
        })?;
        pack.name = name;
        Ok(pack)
    }

    /// A bundle of the pack's language without its messages: no isolation marks around a placeable, which egui would
    /// draw as boxes and which only right-to-left text needs.
    fn empty_bundle(&self) -> FluentBundle<Arc<FluentResource>> {
        let mut bundle = FluentBundle::new(vec![self.language.clone()]);
        bundle.set_use_isolating(false);
        bundle
            .add_builtins()
            .expect("Fluent's built-in functions are added to an empty bundle");
        bundle
    }

    /// The pack's messages, ready to format.
    fn bundle(&self) -> FluentBundle<Arc<FluentResource>> {
        let mut bundle = self.empty_bundle();
        bundle
            .add_resource(Arc::clone(&self.resource))
            .expect("a pack defines each message once, checked when it was parsed");
        bundle
    }
}

/// `id` formatted by `bundle`, or `None` when the bundle has no such message or formats it with errors (a variable it
/// names that the caller did not pass).
fn format(
    bundle: &FluentBundle<Arc<FluentResource>>,
    id: &str,
    args: Option<&FluentArgs<'_>>,
) -> Option<String> {
    let pattern = bundle.get_message(id)?.value()?;
    let mut errors = Vec::new();
    let text = bundle.format_pattern(pattern, args, &mut errors);
    errors.is_empty().then(|| text.into_owned())
}

/// The language packs the app may speak: English first, always there.
#[derive(Debug, Clone)]
pub struct Catalogue {
    packs: Vec<Pack>,
}

impl Catalogue {
    /// The packs built into the binary: English and French.
    ///
    /// # Panics
    ///
    /// When a built-in pack does not parse or does not name its language: a bug, which
    /// `every_built_in_pack_parses_and_matches_english` catches before any build ships.
    #[must_use]
    pub fn built_in() -> Self {
        let packs = BUILT_IN
            .into_iter()
            .map(|(tag, text)| {
                Pack::parse(tag, text.to_owned())
                    .expect("a built-in pack parses and names its language, as the tests check")
            })
            .collect();
        Self { packs }
    }

    /// Adds the pack of `tag` from its Fluent text, in place of the one the catalogue had for that language; the
    /// pack's language as parsed. English, in any region, is refused: it is built in.
    ///
    /// # Errors
    ///
    /// The pack refused, and why: the catalogue is then unchanged.
    pub fn add(&mut self, tag: &str, text: String) -> Result<LanguageIdentifier, PackError> {
        let pack = Pack::parse(tag, text)?;
        if pack.language.language == self.packs[0].language.language {
            return Err(PackError::English);
        }
        let language = pack.language.clone();
        match self.packs.iter_mut().find(|p| p.language == language) {
            Some(kept) => *kept = pack,
            None => self.packs.push(pack),
        }
        Ok(language)
    }

    /// The languages of the packs, each with its name in its own language: English first, then as they were added.
    pub fn languages(&self) -> impl Iterator<Item = (&LanguageIdentifier, &str)> {
        self.packs
            .iter()
            .map(|pack| (&pack.language, pack.name.as_str()))
    }

    /// The pack's language that best matches `requested`, in the user's order of preference (`fr-FR` takes `fr`);
    /// English when none does.
    #[must_use]
    pub fn negotiate(&self, requested: &[LanguageIdentifier]) -> &LanguageIdentifier {
        let available: Vec<&LanguageIdentifier> =
            self.languages().map(|(language, _)| language).collect();
        let english = &self.packs[0].language;
        negotiate_languages(
            requested,
            &available,
            Some(&english),
            NegotiationStrategy::Lookup,
        )
        .first()
        .map_or(english, |language| **language)
    }

    /// The messages in the language negotiated from `requested`, English behind it.
    #[must_use]
    pub fn localizer(&self, requested: &[LanguageIdentifier]) -> Localizer {
        let language = self.negotiate(requested).clone();
        let english = &self.packs[0];
        let chosen = self.packs.iter().find(|pack| pack.language == language);
        let bundles = chosen
            .into_iter()
            .chain((language != english.language).then_some(english))
            .map(Pack::bundle)
            .collect();
        Localizer { language, bundles }
    }
}

/// A catalogue's messages in one language, English behind it, message by message.
pub struct Localizer {
    language: LanguageIdentifier,
    /// The language's pack, then English's.
    bundles: Vec<FluentBundle<Arc<FluentResource>>>,
}

impl fmt::Debug for Localizer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Localizer")
            .field("language", &self.language)
            .finish_non_exhaustive()
    }
}

impl Localizer {
    /// The language negotiated.
    #[must_use]
    pub fn language(&self) -> &LanguageIdentifier {
        &self.language
    }

    /// The message `id` with `args`, in the language negotiated, else in English (a message missing from the pack, or
    /// naming a variable the caller does not pass); its identifier when English has none either, so that it shows.
    #[must_use]
    pub fn text(&self, id: &str, args: Option<&FluentArgs<'_>>) -> String {
        self.bundles
            .iter()
            .find_map(|bundle| format(bundle, id, args))
            .unwrap_or_else(|| id.to_owned())
    }
}

thread_local! {
    /// The thread's messages, English until [`install`] sets them.
    static INSTALLED: RefCell<Option<Localizer>> = const { RefCell::new(None) };
}

/// Makes `localizer` the thread's: what [`t!`] formats with from now on, on this thread only (each UI test, on its
/// own thread, keeps its own language).
pub fn install(localizer: Localizer) {
    INSTALLED.with(|installed| *installed.borrow_mut() = Some(localizer));
}

/// The thread's language: English until [`install`] sets another.
#[must_use]
pub fn language() -> LanguageIdentifier {
    with_installed(|localizer| localizer.language().clone())
}

/// The message `id` in the thread's language, as [`Localizer::text`] formats it: what [`t!`] calls, and only it,
/// so that `cargo xtask arch` sees every message used.
#[doc(hidden)]
#[must_use]
pub fn text(id: &str, args: Option<&FluentArgs<'_>>) -> String {
    with_installed(|localizer| localizer.text(id, args))
}

/// Runs `f` with the thread's localizer, English built on first use.
fn with_installed<T>(f: impl FnOnce(&Localizer) -> T) -> T {
    INSTALLED.with(|installed| {
        let mut installed = installed.borrow_mut();
        let localizer = installed.get_or_insert_with(|| Catalogue::built_in().localizer(&[]));
        f(localizer)
    })
}

/// `value` with `decimals` decimals, written with the thread's language's decimal separator (`3.50`, `3,50`): the
/// pack's `number-decimal-separator`, no grouping of thousands.
#[must_use]
pub fn number(value: f64, decimals: usize) -> String {
    localised(format!("{:.decimals$}", unsigned_zero(value, decimals)))
}

/// `value` as [`number`] writes it, its sign always shown (`+2.70`): a level mark, an offset.
#[must_use]
pub fn signed(value: f64, decimals: usize) -> String {
    localised(format!("{:+.decimals$}", unsigned_zero(value, decimals)))
}

/// `value`, or 0 when it rounds to zero at `decimals` decimals: no « -0,00 » for a value just under 0 (a level mark
/// a hair below the ground), « +0,00 » signed.
fn unsigned_zero(value: f64, decimals: usize) -> f64 {
    let written = format!("{value:.decimals$}");
    if written
        .trim_start_matches('-')
        .chars()
        .all(|c| c == '0' || c == '.')
    {
        0.0
    } else {
        value
    }
}

/// The thread's language's decimal separator (`.`, `,`): its pack's `number-decimal-separator`.
#[must_use]
pub fn decimal_separator() -> String {
    crate::t!("number-decimal-separator")
}

/// `written`, a number Rust wrote with a decimal point, with the thread's language's separator.
fn localised(written: String) -> String {
    let separator = decimal_separator();
    if separator == "." {
        written
    } else {
        written.replace('.', &separator)
    }
}

/// A number the user typed, in any language: a point or a comma as the decimal separator, whitespace ignored (a
/// space grouping thousands), the minus sign `−` read as `-`; `None` for what is not a finite number, or holds two
/// separators. A comma is always a decimal one: the app's fields never group thousands with it.
#[must_use]
pub fn parse_number(text: &str) -> Option<f64> {
    let text: String = text
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '\u{2212}' => '-',
            ',' => '.',
            other => other,
        })
        .collect();
    text.parse::<f64>().ok().filter(|value| value.is_finite())
}

/// The languages a platform prefers, as tags: a browser's (`fr-FR`), a POSIX locale (`fr_FR.UTF-8`, `de_DE@euro`);
/// those that are not languages (`C`, `POSIX`, empty) are left out.
pub fn parse_tags<'a>(tags: impl IntoIterator<Item = &'a str>) -> Vec<LanguageIdentifier> {
    tags.into_iter()
        .filter_map(|tag| {
            let tag = tag.split(['.', '@']).next().unwrap_or_default();
            if tag.eq_ignore_ascii_case("posix") {
                // A well-formed tag, but the POSIX locale names no language.
                return None;
            }
            tag.replace('_', "-").parse().ok()
        })
        .collect()
}

/// The message `id` in the thread's language, a `String`: `t!("settings-title")`, or with its arguments by name,
/// `t!("settings-language-automatic", language = name)`. The identifier is a literal, so that `cargo xtask arch` can
/// check every call against the English pack: the message exists, and takes exactly these arguments.
#[macro_export]
macro_rules! t {
    ($id:literal $(,)?) => {
        $crate::text($id, None)
    };
    ($id:literal, $($name:ident = $value:expr),+ $(,)?) => {{
        let mut args = $crate::FluentArgs::new();
        $(args.set(stringify!($name), $value);)+
        $crate::text($id, Some(&args))
    }};
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use fluent_syntax::ast;

    use super::*;

    fn tags(tags: &[&str]) -> Vec<LanguageIdentifier> {
        parse_tags(tags.iter().copied())
    }

    /// A German pack with only its name and the settings' title.
    fn with_german(extra: &str) -> Catalogue {
        let mut catalogue = Catalogue::built_in();
        catalogue
            .add(
                "de",
                format!("language-name = Deutsch\nsettings-title = Einstellungen\n{extra}"),
            )
            .unwrap();
        catalogue
    }

    #[test]
    fn a_message_reads_in_the_language_negotiated() {
        let catalogue = Catalogue::built_in();
        let french = catalogue.localizer(&tags(&["fr"]));
        assert_eq!(french.language().to_string(), "fr");
        assert_eq!(french.text("settings-title", None), "Réglages");
        let english = catalogue.localizer(&tags(&["en"]));
        assert_eq!(english.text("settings-title", None), "Settings");
        let mut args = FluentArgs::new();
        args.set("language", "Français");
        assert_eq!(
            french.text("settings-language-automatic", Some(&args)),
            "Automatique (Français)",
            "no isolation marks around the argument"
        );
    }

    #[test]
    fn french_is_chosen_for_a_browser_preferring_fr_fr() {
        let catalogue = Catalogue::built_in();
        for preferred in [
            &["fr-FR", "en-US"][..],
            &["de-DE", "fr-CA", "en"],
            &["fr_FR.UTF-8"],
        ] {
            assert_eq!(
                catalogue.negotiate(&tags(preferred)).to_string(),
                "fr",
                "{preferred:?}"
            );
        }
        assert_eq!(
            catalogue.negotiate(&tags(&["en-GB", "fr"])).to_string(),
            "en",
            "the first language that has a pack wins"
        );
    }

    #[test]
    fn an_unknown_language_reads_in_english() {
        let catalogue = Catalogue::built_in();
        assert_eq!(
            tags(&["C", "POSIX", "posix", ""]),
            Vec::<LanguageIdentifier>::new()
        );
        for preferred in [&["de-DE"][..], &[], &["C", "POSIX", ""]] {
            let localizer = catalogue.localizer(&tags(preferred));
            assert_eq!(localizer.language().to_string(), "en", "{preferred:?}");
            assert_eq!(localizer.text("settings-title", None), "Settings");
        }
    }

    #[test]
    fn a_message_missing_from_a_pack_reads_in_english() {
        let german = with_german("").localizer(&tags(&["de-AT"]));
        assert_eq!(german.language().to_string(), "de");
        assert_eq!(german.text("settings-title", None), "Einstellungen");
        assert_eq!(german.text("settings-keyboard", None), "Keyboard:");
    }

    #[test]
    fn a_message_failing_in_a_pack_reads_in_english() {
        // The pack is older than the app: the argument has been renamed since.
        let german = with_german("settings-language-automatic = Automatisch ({ $sprache })")
            .localizer(&tags(&["de"]));
        let mut args = FluentArgs::new();
        args.set("language", "Deutsch");
        assert_eq!(
            german.text("settings-language-automatic", Some(&args)),
            "Automatic (Deutsch)"
        );
    }

    #[test]
    fn a_message_missing_everywhere_reads_as_its_identifier() {
        let french = Catalogue::built_in().localizer(&tags(&["fr"]));
        assert_eq!(french.text("no-such-message", None), "no-such-message");
    }

    #[test]
    fn a_pack_that_does_not_parse_is_refused() {
        let mut catalogue = Catalogue::built_in();
        let refused = |result: Result<LanguageIdentifier, PackError>| result.unwrap_err();
        assert!(matches!(
            refused(catalogue.add("de", "language-name = Deutsch\n= nothing".to_owned())),
            PackError::Syntax { count: 1, .. }
        ));
        assert!(matches!(
            refused(catalogue.add("not a tag", "language-name = ?".to_owned())),
            PackError::Tag { .. }
        ));
        assert!(matches!(
            refused(catalogue.add("de", "settings-title = Einstellungen".to_owned())),
            PackError::Unnamed { .. }
        ));
        assert!(matches!(
            refused(catalogue.add("de", "language-name = Deutsch\nlanguage-name = Deutsch".to_owned())),
            PackError::Duplicate { id, .. } if id == "language-name"
        ));
        for english in ["en", "en-US"] {
            assert!(matches!(
                refused(catalogue.add(english, "language-name = English".to_owned())),
                PackError::English
            ));
        }
        let languages: Vec<String> = catalogue.languages().map(|(l, _)| l.to_string()).collect();
        assert_eq!(languages, ["en", "fr"], "nothing added");
    }

    #[test]
    fn a_pack_added_again_replaces_the_one_before() {
        let mut catalogue = with_german("");
        catalogue
            .add(
                "de",
                "language-name = Deutsch\nsettings-title = Optionen".to_owned(),
            )
            .unwrap();
        let names: Vec<&str> = catalogue.languages().map(|(_, name)| name).collect();
        assert_eq!(names, ["English", "Français", "Deutsch"]);
        let german = catalogue.localizer(&tags(&["de"]));
        assert_eq!(german.text("settings-title", None), "Optionen");
    }

    /// Each message of `text`, with the variables its value and attributes name, and its selects' keys (`[wall]`).
    fn messages(text: &str) -> BTreeMap<String, BTreeSet<String>> {
        let resource = FluentResource::try_new(text.to_owned()).unwrap();
        resource
            .entries()
            .filter_map(|entry| match entry {
                ast::Entry::Message(message) => {
                    let mut variables = BTreeSet::new();
                    for pattern in message
                        .value
                        .iter()
                        .chain(message.attributes.iter().map(|a| &a.value))
                    {
                        pattern_variables(pattern, &mut variables);
                    }
                    Some((message.id.name.to_owned(), variables))
                }
                _ => None,
            })
            .collect()
    }

    fn pattern_variables(pattern: &ast::Pattern<&str>, into: &mut BTreeSet<String>) {
        for element in &pattern.elements {
            if let ast::PatternElement::Placeable { expression } = element {
                expression_variables(expression, into);
            }
        }
    }

    fn expression_variables(expression: &ast::Expression<&str>, into: &mut BTreeSet<String>) {
        match expression {
            ast::Expression::Select { selector, variants } => {
                inline_variables(selector, into);
                for variant in variants {
                    // A select's keys, the code's to send, alike in every pack; a plural's categories are the
                    // language's own (CLDR), left out.
                    if let ast::VariantKey::Identifier { name } = &variant.key
                        && !matches!(*name, "zero" | "one" | "two" | "few" | "many" | "other")
                    {
                        into.insert(format!("[{name}]"));
                    }
                    pattern_variables(&variant.value, into);
                }
            }
            ast::Expression::Inline(inline) => inline_variables(inline, into),
        }
    }

    fn inline_variables(inline: &ast::InlineExpression<&str>, into: &mut BTreeSet<String>) {
        match inline {
            ast::InlineExpression::VariableReference { id } => {
                into.insert(id.name.to_owned());
            }
            ast::InlineExpression::FunctionReference { arguments, .. } => {
                for argument in &arguments.positional {
                    inline_variables(argument, into);
                }
                for argument in &arguments.named {
                    inline_variables(&argument.value, into);
                }
            }
            ast::InlineExpression::Placeable { expression } => {
                expression_variables(expression, into);
            }
            _ => {}
        }
    }

    #[test]
    fn every_built_in_pack_parses_and_matches_english() {
        let catalogue = Catalogue::built_in();
        let english = messages(BUILT_IN[0].1);
        assert!(english.contains_key(LANGUAGE_NAME));
        for (tag, text) in &BUILT_IN[1..] {
            let pack = messages(text);
            let missing: Vec<_> = english
                .keys()
                .filter(|id| !pack.contains_key(*id))
                .collect();
            let extra: Vec<_> = pack
                .keys()
                .filter(|id| !english.contains_key(*id))
                .collect();
            assert!(
                missing.is_empty() && extra.is_empty(),
                "{tag}: missing {missing:?}, extra {extra:?}"
            );
            for (id, variables) in &english {
                assert_eq!(&pack[id], variables, "{tag}: the variables of {id}");
            }
            let localizer = catalogue.localizer(&tags(&[tag]));
            assert_eq!(localizer.language().to_string(), *tag);
        }
    }

    #[test]
    fn french_counts_zero_and_one_as_singular() {
        let french = Catalogue::built_in().localizer(&tags(&["fr"]));
        let english = Catalogue::built_in().localizer(&tags(&["en"]));
        let copied = |localizer: &Localizer, count: u32| {
            let mut args = FluentArgs::new();
            args.set("count", count);
            args.set("level", "Grenier");
            localizer.text("news-copied", Some(&args))
        };
        assert_eq!(copied(&french, 0), "0 élément copié vers Grenier");
        assert_eq!(copied(&french, 1), "1 élément copié vers Grenier");
        assert_eq!(copied(&french, 2), "2 éléments copiés vers Grenier");
        assert_eq!(copied(&english, 0), "Copied 0 elements to Grenier");
        assert_eq!(copied(&english, 1), "Copied 1 element to Grenier");
    }

    #[test]
    fn a_number_reads_with_the_language_s_decimal_separator() {
        let catalogue = Catalogue::built_in();
        install(catalogue.localizer(&[]));
        assert_eq!(number(3.5, 2), "3.50");
        assert_eq!(signed(2.7, 2), "+2.70");
        assert_eq!(signed(-0.5, 1), "-0.5");
        assert_eq!(number(-0.001, 2), "0.00");
        assert_eq!(signed(-0.0, 2), "+0.00");
        install(catalogue.localizer(&tags(&["fr"])));
        assert_eq!(number(3.5, 2), "3,50");
        assert_eq!(number(12.0, 0), "12");
        assert_eq!(signed(2.7, 2), "+2,70");
        install(catalogue.localizer(&[]));
    }

    #[test]
    fn a_field_reads_a_comma_or_a_point() {
        for (text, read) in [
            ("1.5", Some(1.5)),
            ("1,5", Some(1.5)),
            (" -0,25 ", Some(-0.25)),
            ("\u{2212}2", Some(-2.0)),
            ("1 234,5", Some(1234.5)),
            ("3", Some(3.0)),
            ("", None),
            ("1,2,3", None),
            ("abc", None),
            ("inf", None),
            ("NaN", None),
        ] {
            assert_eq!(parse_number(text), read, "{text:?}");
        }
    }

    #[test]
    fn t_formats_with_the_thread_s_language() {
        let catalogue = Catalogue::built_in();
        assert_eq!(language().to_string(), "en", "English until installed");
        assert_eq!(t!("settings-title"), "Settings");
        install(catalogue.localizer(&tags(&["fr"])));
        assert_eq!(language().to_string(), "fr");
        assert_eq!(t!("settings-title"), "Réglages");
        assert_eq!(
            t!("settings-language-automatic", language = "Français"),
            "Automatique (Français)"
        );
        let elsewhere = std::thread::spawn(|| t!("settings-title")).join().unwrap();
        assert_eq!(
            elsewhere, "Settings",
            "another thread keeps its own language"
        );
    }
}
