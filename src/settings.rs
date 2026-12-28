//! The settings, which are shown in place of everything else.

use super::*;
use crate::keys::{is_free, is_modifier};
use eframe::egui::{EventFilter, KeyboardShortcut, ThemePreference};

const KEY: Vec2 = vec2(136.0, look::HEIGHT);

#[derive(Default)]
pub struct Settings {
    /// Gets the next key that is pressed.
    waiting: Option<Action>,
    /// What came of the last key.
    told: String,
}

impl App {
    pub fn show_settings(&mut self, ui: &mut Ui) {
        let Some(mut settings) = self.settings.take() else {
            return;
        };
        // Then Esc only leaves the key as it is.
        let was_waiting = settings.waiting.is_some();
        let mut is_done = false;
        ui.spacing_mut().item_spacing.y = 0.0;
        look::bar(ui, 0.0, |ui| {
            ui.label(look::heavy("Settings").size(20.0));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let done = ui.button(look::heavy("Done")).on_hover_text("Esc");
                is_done = done.clicked();
            });
        });
        let inside = egui::Frame::new().inner_margin(look::MARGIN);
        inside.show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            self.show_problems(ui);
            let area = egui::ScrollArea::vertical().auto_shrink(false);
            area.show(ui, |ui| {
                theme(ui);
                self.hot_keys(ui, &mut settings);
                self.version(ui);
            });
        });
        is_done |= !was_waiting && ui.input(|i| i.key_pressed(Key::Escape));
        if !is_done {
            self.settings = Some(settings);
        }
    }

    fn version(&mut self, ui: &mut Ui) {
        title(ui, "Version");
        ui.horizontal(|ui| {
            ui.label(concat!("Reelcut ", env!("CARGO_PKG_VERSION")));
            ui.add_space(8.0);
            let can = self.is_installed && self.looking.is_none() && self.updating.is_none();
            let button = ui.add_enabled(can, Button::new("Check for a newer version"));
            if !self.is_installed {
                button.on_disabled_hover_text(
                    "This copy wasn't installed, so it can't be updated. Use Reelcut-Setup.exe.",
                );
            } else if button.clicked() {
                self.look_for_update();
            }
            match self.looking {
                Some(_) => ui.weak("Checking…"),
                None => ui.label(&self.looked),
            };
        });
        self.show_update(ui);
    }

    fn hot_keys(&mut self, ui: &mut Ui, settings: &mut Settings) {
        title(ui, "Hot keys");
        if settings.told.is_empty() {
            ui.weak(
                "Choose a key to change it. The arrow keys, Enter and Esc always stay the same.",
            );
        } else {
            ui.label(&settings.told);
        }
        ui.add_space(4.0);
        // Two actions in each row, apart from each other.
        let name = |ui: &mut Ui, n: usize, name: &str| {
            ui.horizontal(|ui| {
                ui.add_space(if n % 2 == 1 { 24.0 } else { 0.0 });
                ui.label(name);
            });
        };
        let grid = egui::Grid::new("hot keys").num_columns(4);
        grid.spacing([16.0, 6.0]).show(ui, |ui| {
            for (n, action) in Action::ALL.into_iter().enumerate() {
                name(ui, n, action.name());
                self.hot_key(ui, settings, action);
                if n % 2 == 1 {
                    ui.end_row();
                }
            }
            name(ui, Action::ALL.len(), "");
            let button = Button::new("Original keys").min_size(KEY);
            let can = self.keys != Keys::default();
            if ui.add_enabled(can, button).clicked() {
                self.keys = Keys::default();
                *settings = Settings::default();
            }
        });
    }

    fn hot_key(&mut self, ui: &mut Ui, settings: &mut Settings, action: Action) {
        let is_waiting = settings.waiting == Some(action);
        let key = self.keys.text(action);
        let text = if is_waiting { "Press a key…" } else { &key };
        let button = ui.add(Button::new(text).min_size(KEY));
        let name = format!("{}: {key}", action.name());
        let button = look::named(button, if is_waiting { text } else { &name });
        if !is_waiting {
            if button.clicked() {
                button.request_focus();
                settings.waiting = Some(action);
                settings.told.clear();
            }
            return;
        }
        if !button.has_focus() {
            settings.waiting = None;
            return;
        }
        // Or Tab and the arrow keys would move on to another button.
        let everything = EventFilter {
            tab: true,
            horizontal_arrows: true,
            vertical_arrows: true,
            escape: true,
        };
        ui.memory_mut(|memory| memory.set_focus_lock_filter(button.id, everything));
        let Some(key) = ui.input(|i| i.events.iter().find_map(pressed)) else {
            return;
        };
        if key.logical_key == Key::Escape {
            settings.waiting = None;
            settings.told.clear();
        } else if is_free(key) {
            settings.waiting = None;
            settings.told = match self.keys.set(action, key) {
                Some(other) => {
                    format!("“{}” now has {}.", other.name(), self.keys.text(other))
                }
                None => String::new(),
            };
        } else {
            settings.told = "Reelcut can't use that key. Press another one.".into();
        }
    }
}

fn title(ui: &mut Ui, text: &str) {
    ui.add_space(16.0);
    ui.label(look::heavy(text).size(16.0));
}

fn theme(ui: &mut Ui) {
    title(ui, "Theme");
    // egui keeps it for the next time.
    let mut theme = ui.ctx().options(|options| options.theme_preference);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 20.0;
        for (choice, name) in [
            (ThemePreference::System, "Same as Windows"),
            (ThemePreference::Light, "Light"),
            (ThemePreference::Dark, "Dark"),
        ] {
            if look::radio(ui, theme == choice, name).clicked() {
                theme = choice;
                ui.ctx().set_theme(choice);
            }
        }
    });
}

fn pressed(event: &Event) -> Option<KeyboardShortcut> {
    let (modifiers, key) = match event {
        Event::Key {
            key,
            pressed: true,
            repeat: false,
            modifiers,
            ..
        } if !is_modifier(*key) => (*modifiers, *key),
        // What arrives instead of keys such as Ctrl+C.
        Event::Copy => (Modifiers::CTRL, Key::C),
        Event::Cut => (Modifiers::CTRL, Key::X),
        Event::Paste(_) => (Modifiers::CTRL, Key::V),
        _ => return None,
    };
    let modifiers = Modifiers {
        alt: modifiers.alt,
        ctrl: modifiers.ctrl,
        shift: modifiers.shift,
        ..Modifiers::NONE
    };
    Some(KeyboardShortcut::new(modifiers, key))
}
