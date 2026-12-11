//! The settings that hold across projects: the language, how the plan draws doors and windows, which keys walk,
//! whether a browser saves after every edit, whether the edit mode draws the walls see-through.

use eframe::egui;
use h3d_core::plan::Symbols;
use h3d_l10n::{Catalogue, LanguageIdentifier, t};
use serde::{Deserialize, Serialize};

/// The language the app speaks (journal/D-new-localisation). Kept as an optional language tag, none for automatic, so
/// that a pack added later is chosen without a new kind of setting, and a tag that no longer parses reads as
/// automatic rather than losing the other settings.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(from = "Option<String>", into = "Option<String>")]
pub enum Language {
    /// The platform's preferred languages, negotiated among the packs: the browser's, the system's natively.
    #[default]
    Automatic,
    /// A language chosen in the settings, whatever the platform prefers.
    Chosen(LanguageIdentifier),
}

impl From<Option<String>> for Language {
    fn from(tag: Option<String>) -> Self {
        tag.and_then(|tag| tag.parse().ok())
            .map_or(Language::Automatic, Language::Chosen)
    }
}

impl From<Language> for Option<String> {
    fn from(language: Language) -> Self {
        match language {
            Language::Automatic => None,
            Language::Chosen(language) => Some(language.to_string()),
        }
    }
}

/// The keyboard's layout, for the walk's letter keys: the same four keys under the left hand whatever the letters on
/// them (the arrow keys walk on every layout).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Keyboard {
    /// W, A, S, D.
    #[default]
    Qwerty,
    /// Z, Q, S, D: the French layout.
    Azerty,
}

impl Keyboard {
    /// Both layouts, the default first.
    pub const ALL: [Keyboard; 2] = [Keyboard::Qwerty, Keyboard::Azerty];

    /// The layout's name, as the settings list it, its walking keys with it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Keyboard::Qwerty => "QWERTY (W A S D)",
            Keyboard::Azerty => "AZERTY (Z Q S D)",
        }
    }

    /// The keys that walk ahead, back, left and right, each with its arrow.
    #[must_use]
    pub fn walking_keys(self) -> [[egui::Key; 2]; 4] {
        use egui::Key;
        let (ahead, left) = match self {
            Keyboard::Qwerty => (Key::W, Key::A),
            Keyboard::Azerty => (Key::Z, Key::Q),
        };
        [
            [Key::ArrowUp, ahead],
            [Key::ArrowDown, Key::S],
            [Key::ArrowLeft, left],
            [Key::ArrowRight, Key::D],
        ]
    }
}

/// How the plan draws the elements the user hid (journal/D-005, R11); the 3D view never draws them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HiddenInPlan {
    /// Greyed, and still selected by a tap: to find them again.
    #[default]
    Greyed,
    /// Not drawn, nor selected by a tap; the element list finds them.
    Gone,
}

impl HiddenInPlan {
    /// Both, for a choice.
    pub const ALL: [HiddenInPlan; 2] = [HiddenInPlan::Greyed, HiddenInPlan::Gone];

    /// The choice's name, for the user, in the thread's language.
    #[must_use]
    pub fn name(self) -> String {
        match self {
            Self::Greyed => t!("settings-hidden-greyed"),
            Self::Gone => t!("settings-hidden-gone"),
        }
    }
}

/// The settings that hold across projects, kept from one session to the next (journal/D-002).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// How the plan draws doors and windows (journal/D-007, R5).
    pub symbols: Symbols,
    /// Which letter keys walk.
    pub keyboard: Keyboard,
    /// How the plan draws hidden elements; absent from settings kept before it.
    pub hidden_in_plan: HiddenInPlan,
    /// Whether a browser keeps the project after every edit, rather than when the user saves it (journal/D-002); off
    /// by default, and in settings kept before it. Shown in File > In this browser, where it means something.
    pub autosave: bool,
    /// Whether the edit mode's plan draws the walls' fill see-through, their outline kept, so that the underlay under
    /// them shows (journal/D-010, R11); on by default, and in settings kept before it.
    pub walls_see_through: bool,
    /// The language the app speaks; automatic by default, and in settings kept before it.
    pub language: Language,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            symbols: Symbols::default(),
            keyboard: Keyboard::default(),
            hidden_in_plan: HiddenInPlan::default(),
            autosave: false,
            walls_see_through: true,
            language: Language::Automatic,
        }
    }
}

impl Settings {
    /// The settings panel's content: the language first, Automatic naming the language it resolves to
    /// (`automatic`), then each pack of `languages` by its own name.
    pub(crate) fn ui(
        &mut self,
        ui: &mut egui::Ui,
        languages: &Catalogue,
        automatic: &LanguageIdentifier,
    ) {
        ui.label(t!("settings-language"));
        let automatic = languages
            .languages()
            .find(|(language, _)| *language == automatic)
            .map_or_else(|| automatic.to_string(), |(_, name)| name.to_owned());
        if ui
            .radio(
                self.language == Language::Automatic,
                t!("settings-language-automatic", language = automatic),
            )
            .clicked()
        {
            self.language = Language::Automatic;
        }
        // A language kept that no pack has exactly (`fr-FR`, a pack gone) shows as the pack it is negotiated to.
        let spoken = match &self.language {
            Language::Automatic => None,
            Language::Chosen(chosen) => {
                Some(languages.negotiate(std::slice::from_ref(chosen)).clone())
            }
        };
        for (language, name) in languages.languages() {
            if ui.radio(spoken.as_ref() == Some(language), name).clicked() {
                self.language = Language::Chosen(language.clone());
            }
        }
        ui.label(t!("settings-doors-and-windows"));
        for symbols in Symbols::ALL {
            ui.radio_value(&mut self.symbols, symbols, symbols_name(symbols));
        }
        ui.label(t!("settings-keyboard"));
        for keyboard in Keyboard::ALL {
            ui.radio_value(&mut self.keyboard, keyboard, keyboard.name());
        }
        ui.label(t!("settings-hidden-in-plan"));
        for look in HiddenInPlan::ALL {
            ui.radio_value(&mut self.hidden_in_plan, look, look.name());
        }
        ui.checkbox(
            &mut self.walls_see_through,
            t!("settings-walls-see-through"),
        );
    }
}

/// A convention of door and window symbols, as the settings list it, in the thread's language.
fn symbols_name(symbols: Symbols) -> String {
    match symbols {
        Symbols::French => t!("settings-symbols-french"),
        Symbols::Lh3d => t!("settings-symbols-lh3d"),
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::Key;

    use super::{Keyboard, Language};

    #[test]
    fn a_language_is_kept_as_its_tag_and_one_that_no_longer_parses_reads_as_automatic() {
        let french = Language::Chosen("fr".parse().unwrap());
        assert_eq!(
            Option::<String>::from(french.clone()),
            Some("fr".to_owned())
        );
        assert_eq!(Language::from(Some("fr".to_owned())), french);
        assert_eq!(Option::<String>::from(Language::Automatic), None);
        assert_eq!(Language::from(None), Language::Automatic);
        assert_eq!(
            Language::from(Some("not a tag!".to_owned())),
            Language::Automatic
        );
    }

    #[test]
    fn the_walking_keys_sit_under_the_left_hand_on_either_layout() {
        let [ahead, back, left, right] = Keyboard::Azerty.walking_keys();
        assert_eq!(
            (ahead[1], back[1], left[1], right[1]),
            (Key::Z, Key::S, Key::Q, Key::D)
        );
        let [ahead, _, left, _] = Keyboard::Qwerty.walking_keys();
        assert_eq!((ahead[1], left[1]), (Key::W, Key::A));
        assert!(
            Keyboard::ALL
                .iter()
                .all(|k| k.walking_keys()[0][0] == Key::ArrowUp)
        );
    }
}
