//! Fonts, colours, icons and the buttons used all over the window.

use eframe::egui::style::{HandleShape, WidgetVisuals};
use eframe::egui::{
    Button, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin,
    Response, RichText, Role, Slider, Stroke, TextStyle, Theme, Ui, Visuals, WidgetInfo, vec2,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const HEAVY: &str = "heavy";
const ICONS: &str = "icons";
/// Buttons are at least this high.
pub const HEIGHT: f32 = 32.0;
/// The height of the main button.
pub const MAIN_HEIGHT: f32 = 36.0;

/// The colours Windows 11 itself uses, in light and dark.
pub struct Colours {
    /// Behind everything.
    pub ground: Color32,
    /// Rows, notices and menus.
    pub surface: Color32,
    pub button: Color32,
    pub button_hovered: Color32,
    pub line: Color32,
    pub text: Color32,
    pub weak: Color32,
    /// The main button, with `on_blue` on it.
    pub blue: Color32,
    pub blue_hovered: Color32,
    pub on_blue: Color32,
    /// Links and focus.
    pub blue_text: Color32,
    pub green: Color32,
    pub amber: Color32,
    pub red: Color32,
}

const LIGHT: Colours = Colours {
    ground: Color32::from_rgb(243, 243, 243),
    surface: Color32::from_rgb(255, 255, 255),
    button: Color32::from_rgb(240, 240, 240),
    button_hovered: Color32::from_rgb(229, 229, 229),
    line: Color32::from_rgb(208, 208, 208),
    text: Color32::from_rgb(27, 27, 27),
    weak: Color32::from_rgb(92, 92, 92),
    blue: Color32::from_rgb(0, 95, 184),
    blue_hovered: Color32::from_rgb(0, 82, 160),
    on_blue: Color32::from_rgb(255, 255, 255),
    blue_text: Color32::from_rgb(0, 62, 146),
    green: Color32::from_rgb(15, 123, 15),
    amber: Color32::from_rgb(157, 93, 0),
    red: Color32::from_rgb(196, 43, 28),
};

const DARK: Colours = Colours {
    ground: Color32::from_rgb(32, 32, 32),
    surface: Color32::from_rgb(43, 43, 43),
    button: Color32::from_rgb(56, 56, 56),
    button_hovered: Color32::from_rgb(68, 68, 68),
    line: Color32::from_rgb(72, 72, 72),
    text: Color32::from_rgb(255, 255, 255),
    weak: Color32::from_rgb(200, 200, 200),
    blue: Color32::from_rgb(96, 205, 255),
    blue_hovered: Color32::from_rgb(130, 216, 255),
    on_blue: Color32::from_rgb(0, 0, 0),
    blue_text: Color32::from_rgb(153, 235, 255),
    green: Color32::from_rgb(108, 203, 95),
    amber: Color32::from_rgb(252, 225, 0),
    red: Color32::from_rgb(255, 153, 164),
};

impl Colours {
    fn visuals(&self, theme: Theme) -> Visuals {
        let mut visuals = theme.default_visuals();
        let widget = |fill, line| WidgetVisuals {
            bg_fill: fill,
            weak_bg_fill: fill,
            bg_stroke: line,
            corner_radius: CornerRadius::same(5),
            fg_stroke: Stroke::new(1.0, self.text),
            expansion: 0.0,
        };
        let line = Stroke::new(1.0, self.line);
        visuals.widgets.noninteractive = widget(self.surface, line);
        visuals.widgets.inactive = widget(self.button, line);
        visuals.widgets.hovered = widget(self.button_hovered, line);
        // Also how a button looks when the keyboard is on it.
        visuals.widgets.active = widget(self.button_hovered, Stroke::new(2.0, self.blue_text));
        visuals.widgets.open = widget(self.button_hovered, line);
        visuals.selection.bg_fill = self.blue;
        visuals.selection.stroke = Stroke::new(1.0, self.on_blue);
        visuals.weak_text_color = Some(self.weak);
        visuals.hyperlink_color = self.blue_text;
        visuals.panel_fill = self.ground;
        visuals.window_fill = self.surface;
        visuals.window_stroke = line;
        visuals.extreme_bg_color = self.line;
        visuals
    }
}

pub fn colours(ui: &Ui) -> &'static Colours {
    if ui.visuals().dark_mode {
        &DARK
    } else {
        &LIGHT
    }
}

fn fonts(folder: &Path) -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let fallbacks = fonts.families[&FontFamily::Proportional].clone();
    for (family, files) in [
        (FontFamily::Proportional, vec!["segoeui.ttf"]),
        (FontFamily::Name(HEAVY.into()), vec!["seguisb.ttf"]),
        // The first came with Windows 11. Windows 10 has only the second.
        (
            FontFamily::Name(ICONS.into()),
            vec!["SegoeIcons.ttf", "segmdl2.ttf"],
        ),
    ] {
        let mut names = Vec::new();
        for file in files {
            if let Ok(data) = std::fs::read(folder.join(file)) {
                let data = Arc::new(FontData::from_owned(data));
                fonts.font_data.insert(file.into(), data);
                names.push(file.into());
            }
        }
        names.extend(fallbacks.clone());
        fonts.families.insert(family, names);
    }
    fonts
}

/// Uses the fonts that come with Windows, and the colours above.
pub fn apply(ctx: &Context) {
    let windows = std::env::var_os("WINDIR").unwrap_or("C:\\Windows".into());
    ctx.set_fonts(fonts(&PathBuf::from(windows).join("Fonts")));

    ctx.set_visuals_of(Theme::Light, LIGHT.visuals(Theme::Light));
    ctx.set_visuals_of(Theme::Dark, DARK.visuals(Theme::Dark));
    ctx.all_styles_mut(|style| {
        for (text, size) in [
            (TextStyle::Small, 12.0),
            (TextStyle::Body, 14.0),
            (TextStyle::Button, 14.0),
            (TextStyle::Heading, 20.0),
        ] {
            style.text_styles.insert(text, FontId::proportional(size));
        }
        style.spacing.item_spacing = vec2(8.0, 4.0);
        style.spacing.button_padding = vec2(12.0, 5.0);
        style.spacing.interact_size.y = HEIGHT;
        style.spacing.menu_margin = Margin::same(6);
    });
}

/// Icons from the fonts that Windows draws its own with.
#[derive(Clone, Copy, Debug)]
pub enum Icon {
    Add,
    Crop,
    Done,
    Down,
    Error,
    Next,
    Pause,
    Play,
    Previous,
    Razor,
    Remove,
    Rotate,
    Selection,
    Settings,
    SoundOff,
    SoundOn,
    Undo,
    Video,
    Warning,
    ZoomIn,
    ZoomOut,
}

impl Icon {
    pub fn text(self, size: f32) -> RichText {
        let glyph = match self {
            Icon::Add => "\u{E710}",
            Icon::Crop => "\u{E7A8}",
            Icon::Done => "\u{E930}",
            Icon::Down => "\u{E70D}",
            Icon::Error => "\u{E783}",
            Icon::Next => "\u{E76C}",
            Icon::Pause => "\u{E769}",
            Icon::Play => "\u{E768}",
            Icon::Previous => "\u{E76B}",
            Icon::Razor => "\u{E8C6}",
            Icon::Remove => "\u{E711}",
            Icon::Rotate => "\u{E7AD}",
            Icon::Selection => "\u{E8B0}",
            Icon::Settings => "\u{E713}",
            Icon::SoundOff => "\u{E74F}",
            Icon::SoundOn => "\u{E767}",
            Icon::Undo => "\u{E7A7}",
            Icon::Video => "\u{E714}",
            Icon::Warning => "\u{E7BA}",
            Icon::ZoomIn => "\u{E8A3}",
            Icon::ZoomOut => "\u{E71F}",
        };
        RichText::new(glyph)
            .family(FontFamily::Name(ICONS.into()))
            .size(size)
    }
}

pub fn heavy(text: impl Into<String>) -> RichText {
    RichText::new(text).family(FontFamily::Name(HEAVY.into()))
}

/// The one coloured button, for the next step.
pub fn primary_button(ui: &mut Ui, text: &str) -> Response {
    let c = colours(ui);
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;
        widgets.inactive.weak_bg_fill = c.blue;
        widgets.hovered.weak_bg_fill = c.blue_hovered;
        widgets.active.weak_bg_fill = c.blue_hovered;
        widgets.active.bg_stroke.color = c.text;
        let text = heavy(text).color(c.on_blue);
        ui.add(Button::new(text).min_size(vec2(132.0, MAIN_HEIGHT)))
    })
    .inner
}

/// A button without words. `name` says what it does, on hover and to screen readers.
pub fn icon_button(ui: &mut Ui, icon: Icon, name: &str) -> Response {
    let button = Button::new(icon.text(14.0))
        .frame_when_inactive(false)
        .min_size(vec2(HEIGHT, HEIGHT));
    let response = ui.scope(|ui| {
        // The usual padding would make it wider than high.
        ui.spacing_mut().button_padding.x = 0.0;
        ui.add(button)
    });
    named(response.inner, name).on_hover_text(name)
}

/// One of several tools, of which one is chosen.
pub fn tool_button(ui: &mut Ui, icon: Icon, name: &str, chosen: bool) -> Response {
    let c = colours(ui);
    let mut button = Button::new(icon.text(14.0))
        .frame_when_inactive(chosen)
        .min_size(vec2(HEIGHT, HEIGHT));
    if chosen {
        button = button
            .fill(c.button_hovered)
            .stroke(Stroke::new(2.0, c.text));
    }
    let response = ui.scope(|ui| {
        ui.spacing_mut().button_padding.x = 0.0;
        ui.add(button)
    });
    let response = response.inner.on_hover_text(name);
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, chosen, name));
    response
}

/// One of several choices with words.
pub fn radio(ui: &mut Ui, chosen: bool, text: &str) -> Response {
    let c = colours(ui);
    let response = ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;
        for widget in [&mut widgets.inactive, &mut widgets.hovered] {
            widget.bg_stroke.color = c.weak;
        }
        ui.radio(chosen, text)
    });
    response.inner
}

/// A slider with a thin line and a round handle, as high as a button.
pub fn slider(ui: &mut Ui, slider: Slider) -> Response {
    let c = colours(ui);
    let response = ui.scope(|ui| {
        ui.spacing_mut().slider_rail_height = 4.0;
        let widgets = &mut ui.visuals_mut().widgets;
        // The line has the colour of `inactive` too.
        widgets.inactive.bg_fill = c.weak;
        widgets.hovered.bg_fill = c.text;
        widgets.active.bg_fill = c.surface;
        widgets.active.fg_stroke = Stroke::new(3.0, c.blue_text);
        // egui makes the handle nearly as high as the slider.
        widgets.inactive.expansion = -5.5;
        widgets.hovered.expansion = -4.5;
        widgets.active.expansion = -3.5;
        ui.add(slider.handle_shape(HandleShape::Circle).show_value(false))
    });
    response.inner
}

/// Gives a button that shows an icon a name that can be read aloud.
pub fn named(response: Response, name: &str) -> Response {
    let enabled = response.enabled();
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, name));
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Contrast as the accessibility guidelines (WCAG) define it.
    fn contrast(a: Color32, b: Color32) -> f32 {
        let light = |c: Color32| {
            let part = |v: u8| {
                let v = v as f32 / 255.0;
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * part(c.r()) + 0.7152 * part(c.g()) + 0.0722 * part(c.b())
        };
        let (a, b) = (light(a), light(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    const ALL: [Icon; 21] = [
        Icon::Add,
        Icon::Crop,
        Icon::Done,
        Icon::Down,
        Icon::Error,
        Icon::Next,
        Icon::Pause,
        Icon::Play,
        Icon::Previous,
        Icon::Razor,
        Icon::Remove,
        Icon::Rotate,
        Icon::Selection,
        Icon::Settings,
        Icon::SoundOff,
        Icon::SoundOn,
        Icon::Undo,
        Icon::Video,
        Icon::Warning,
        Icon::ZoomIn,
        Icon::ZoomOut,
    ];

    /// Windows 10 has only the older of the two icon fonts.
    #[test]
    fn icons_are_there_on_windows_10_and_11() {
        for file in ["segmdl2.ttf", "SegoeIcons.ttf"] {
            let folder = crate::common::folder(&format!("icons_{file}"));
            let font = Path::new("C:\\Windows\\Fonts").join(file);
            std::fs::copy(font, folder.join(file)).unwrap();
            let mut fonts = fonts(&folder);
            // Without the fonts for text, which have a sign for some of these too.
            let icons = fonts.families.get_mut(&FontFamily::Name(ICONS.into()));
            icons.unwrap().retain(|name| name == file);
            let ctx = Context::default();
            ctx.set_fonts(fonts);
            let mut output = ctx.run_ui(Default::default(), |ui| {
                for icon in ALL {
                    let sign = icon.text(14.0);
                    let id = FontId::new(14.0, FontFamily::Name(ICONS.into()));
                    let is_there = ui.fonts_mut(|f| f.has_glyphs(&id, sign.text()));
                    assert!(is_there, "{file}: {icon:?}");
                }
            });
            output.textures_delta.clear();
        }
    }

    #[test]
    fn everything_is_readable() {
        for (theme, c) in [("light", LIGHT), ("dark", DARK)] {
            let mut pairs = vec![
                ("text on button", c.text, c.button),
                ("text on hovered button", c.text, c.button_hovered),
                ("main button", c.on_blue, c.blue),
                ("main button, hovered", c.on_blue, c.blue_hovered),
            ];
            for (ground, behind) in [("ground", c.ground), ("surface", c.surface)] {
                pairs.extend([
                    (ground, c.text, behind),
                    (ground, c.weak, behind),
                    (ground, c.blue_text, behind),
                    (ground, c.green, behind),
                    (ground, c.amber, behind),
                    (ground, c.red, behind),
                ]);
            }
            for (name, front, behind) in pairs {
                let contrast = contrast(front, behind);
                assert!(contrast >= 4.5, "{theme}, {name}, {front:?}: {contrast:.1}");
            }
        }
    }
}
