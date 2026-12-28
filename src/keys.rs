//! The hot keys, which can be changed in the settings.

use eframe::Storage;
use eframe::egui::{Key, KeyboardShortcut, Modifiers};

/// What has a hot key. The arrow keys, Enter and Esc always do the same.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    AddVideos,
    Undo,
    Play,
    CutBefore,
    Split,
    CutAfter,
    Uncut,
    Delete,
    Rotate,
    Selection,
    Razor,
}

impl Action {
    /// In the order of the enum.
    pub const ALL: [Action; 11] = [
        Action::AddVideos,
        Action::Undo,
        Action::Play,
        Action::CutBefore,
        Action::Split,
        Action::CutAfter,
        Action::Uncut,
        Action::Delete,
        Action::Rotate,
        Action::Selection,
        Action::Razor,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Action::AddVideos => "Add videos",
            Action::Undo => "Undo",
            Action::Play => "Play or pause",
            Action::CutBefore => "Cut before",
            Action::Split => "Split",
            Action::CutAfter => "Cut after",
            Action::Uncut => "Uncut",
            Action::Delete => "Delete",
            Action::Rotate => "Rotate",
            Action::Selection => "Select, move and trim",
            Action::Razor => "Razor",
        }
    }

    /// Where its key is stored. Never change these.
    fn stored(self) -> String {
        format!("key {self:?}")
    }
}

/// The key of every action. No two have the same.
#[derive(Clone, PartialEq, Debug)]
pub struct Keys([KeyboardShortcut; Action::ALL.len()]);

impl Default for Keys {
    fn default() -> Self {
        Self(Action::ALL.map(|action| {
            let (modifiers, key) = match action {
                Action::AddVideos => (Modifiers::CTRL, Key::O),
                Action::Undo => (Modifiers::CTRL, Key::Z),
                Action::Play => (Modifiers::NONE, Key::Space),
                Action::CutBefore => (Modifiers::NONE, Key::Q),
                Action::Split => (Modifiers::CTRL, Key::K),
                Action::CutAfter => (Modifiers::NONE, Key::W),
                Action::Uncut => (Modifiers::NONE, Key::U),
                Action::Delete => (Modifiers::NONE, Key::Delete),
                Action::Rotate => (Modifiers::NONE, Key::R),
                Action::Selection => (Modifiers::NONE, Key::V),
                Action::Razor => (Modifiers::NONE, Key::C),
            };
            KeyboardShortcut::new(modifiers, key)
        }))
    }
}

impl Keys {
    pub fn of(&self, action: Action) -> KeyboardShortcut {
        self.0[action as usize]
    }

    /// Such as "Ctrl+K".
    pub fn text(&self, action: Action) -> String {
        let KeyboardShortcut {
            modifiers,
            logical_key,
        } = self.of(action);
        let ctrl = if modifiers.ctrl { "Ctrl+" } else { "" };
        let shift = if modifiers.shift { "Shift+" } else { "" };
        format!("{ctrl}{shift}{}", logical_key.name())
    }

    /// Gives an action another key. If a different action has it, the two swap,
    /// so that none is left without one. Says which it swapped with.
    pub fn set(&mut self, action: Action, key: KeyboardShortcut) -> Option<Action> {
        let had = self.of(action);
        let other = Action::ALL
            .into_iter()
            .find(|other| *other != action && self.of(*other) == key);
        if let Some(other) = other {
            self.0[other as usize] = had;
        }
        self.0[action as usize] = key;
        other
    }

    pub fn load(storage: &dyn Storage) -> Self {
        let mut keys = Self::default();
        for action in Action::ALL {
            let stored = storage.get_string(&action.stored());
            if let Some(key) = stored.and_then(|text| read(&text)) {
                keys.set(action, key);
            }
        }
        keys
    }

    pub fn save(&self, storage: &mut dyn Storage) {
        for action in Action::ALL {
            storage.set_string(&action.stored(), self.text(action));
        }
    }
}

/// The opposite of `Keys::text`.
fn read(text: &str) -> Option<KeyboardShortcut> {
    let mut parts: Vec<_> = text.split('+').collect();
    let key = Key::from_name(parts.pop()?)?;
    let mut modifiers = Modifiers::NONE;
    for part in parts {
        match part {
            "Ctrl" => modifiers.ctrl = true,
            "Shift" => modifiers.shift = true,
            _ => return None,
        }
    }
    Some(KeyboardShortcut::new(modifiers, key)).filter(|key| is_free(*key))
}

pub fn is_modifier(key: Key) -> bool {
    use Key::*;
    matches!(
        key,
        ShiftLeft
            | ShiftRight
            | ControlLeft
            | ControlRight
            | AltLeft
            | AltRight
            | SuperLeft
            | SuperRight
    )
}

/// Whether it can be a hot key. The others already do something else.
pub fn is_free(key: KeyboardShortcut) -> bool {
    use Key::*;
    let Modifiers {
        alt, ctrl, shift, ..
    } = key.modifiers;
    let is_taken = match key.logical_key {
        ArrowLeft | ArrowRight | ArrowUp | ArrowDown => true,
        Tab | Enter | Escape => true,
        // Windows uses these to copy, cut and paste.
        Copy | Cut | Paste => true,
        C | X | V => ctrl && !shift,
        Insert => ctrl || shift,
        Delete => shift,
        // These change the size of everything in the window.
        Plus | Equals | Minus | Num0 => ctrl,
        key => is_modifier(key),
    };
    // Alt opens the menus of Windows, and types signs on many keyboards.
    !is_taken && !alt
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Stored(HashMap<String, String>);

    impl Storage for Stored {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }
        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.into(), value);
        }
        fn remove_string(&mut self, key: &str) {
            self.0.remove(key);
        }
        fn flush(&mut self) {}
    }

    fn key(modifiers: Modifiers, key: Key) -> KeyboardShortcut {
        KeyboardShortcut::new(modifiers, key)
    }

    #[test]
    fn a_key_that_is_taken_is_swapped() {
        let mut keys = Keys::default();
        let swapped = keys.set(Action::CutBefore, key(Modifiers::NONE, Key::W));
        assert_eq!(swapped, Some(Action::CutAfter));
        assert_eq!(keys.text(Action::CutBefore), "W");
        assert_eq!(keys.text(Action::CutAfter), "Q");
        let its_own = keys.set(Action::CutBefore, key(Modifiers::NONE, Key::W));
        assert_eq!(its_own, None);
        let new = keys.set(
            Action::Split,
            key(Modifiers::CTRL | Modifiers::SHIFT, Key::F5),
        );
        assert_eq!(new, None);
        assert_eq!(keys.text(Action::Split), "Ctrl+Shift+F5");
    }

    #[test]
    fn all_keys_are_kept_for_the_next_time() {
        let mut stored = Stored::default();
        assert_eq!(Keys::load(&stored), Keys::default());
        let mut keys = Keys::default();
        for (n, new) in Key::ALL.iter().enumerate() {
            let new = key([Modifiers::NONE, Modifiers::CTRL][n % 2], *new);
            if !is_free(new) {
                continue;
            }
            keys.set(Action::ALL[n % Action::ALL.len()], new);
            keys.save(&mut stored);
            assert_eq!(Keys::load(&stored), keys, "{new:?}");
        }
        assert_ne!(keys, Keys::default());
    }

    #[test]
    fn damaged_settings_leave_every_action_its_own_key() {
        let mut stored = Stored::default();
        Keys::default().save(&mut stored);
        for (action, text) in [
            (Action::Split, "Q"),
            (Action::Razor, "Q"),
            (Action::Undo, "Tab"),
            (Action::Play, "Ctrl+"),
            (Action::Rotate, "nonsense"),
        ] {
            stored.set_string(&action.stored(), text.into());
        }
        let keys = Keys::load(&stored);
        assert_eq!(keys.text(Action::Razor), "Q");
        assert_eq!(keys.text(Action::Undo), "Ctrl+Z");
        assert_eq!(keys.text(Action::Rotate), "R");
        for one in Action::ALL {
            let same = Action::ALL
                .iter()
                .filter(|other| keys.of(**other) == keys.of(one));
            assert_eq!(same.count(), 1, "{one:?}");
        }
    }

    #[test]
    fn keys_with_another_use_are_not_free() {
        for action in Action::ALL {
            assert!(is_free(Keys::default().of(action)), "{action:?}");
        }
        let (none, ctrl) = (Modifiers::NONE, Modifiers::CTRL);
        for (modifiers, taken) in [
            (none, Key::ArrowLeft),
            (ctrl, Key::ArrowRight),
            (none, Key::Tab),
            (none, Key::Enter),
            (none, Key::Escape),
            // The size of everything in the window.
            (ctrl, Key::Plus),
            (ctrl, Key::Minus),
            (ctrl, Key::Num0),
            // Windows makes them "copy" and "cut".
            (ctrl, Key::C),
            (Modifiers::SHIFT, Key::Delete),
            // The menus of Windows, and AltGr.
            (Modifiers::ALT, Key::Space),
            (ctrl | Modifiers::ALT, Key::E),
        ] {
            assert!(!is_free(key(modifiers, taken)), "{modifiers:?} {taken:?}");
        }
    }
}
