//! The settings that hold across projects: how the plan draws doors and windows, which keys walk.

use eframe::egui;
use h3d_core::plan::Symbols;
use serde::{Deserialize, Serialize};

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

/// The settings that hold across projects, kept from one session to the next (journal/D-002).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// How the plan draws doors and windows (journal/D-007, R5).
    pub symbols: Symbols,
    /// Which letter keys walk.
    pub keyboard: Keyboard,
}

impl Settings {
    /// The settings panel's content.
    pub(crate) fn ui(&mut self, ui: &mut egui::Ui) {
        ui.label("Doors and windows:");
        for symbols in Symbols::ALL {
            ui.radio_value(&mut self.symbols, symbols, symbols.name());
        }
        ui.label("Keyboard:");
        for keyboard in Keyboard::ALL {
            ui.radio_value(&mut self.keyboard, keyboard, keyboard.name());
        }
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::Key;

    use super::Keyboard;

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
