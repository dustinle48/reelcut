//! Fonts, colours, icons and the buttons used all over the window.

use eframe::egui::epaint::Mesh;
use eframe::egui::style::{HandleShape, WidgetVisuals};
use eframe::egui::{
    Button, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame,
    Id, Margin, Rect, Response, RichText, Role, Slider, Stroke, TextStyle, Theme, Ui, Visuals,
    WidgetInfo, pos2, vec2,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const HEAVY: &str = "heavy";
const ICONS: &str = "icons";
/// Buttons are at least this high.
pub const HEIGHT: f32 = 32.0;
/// The height of the main button.
pub const MAIN_HEIGHT: f32 = 36.0;
/// Between the window's edge and what is in it.
pub const MARGIN: i8 = 16;

#[derive(Clone, Copy)]
/// The window is a small cinema: velvet, ivory and brass. DESIGN.md says more.
pub struct Colours {
    /// Behind everything.
    pub ground: Color32,
    /// Notices and menus.
    pub surface: Color32,
    /// Beside the picture.
    pub panel: Color32,
    /// A clip, behind its name and its sound.
    pub clip: Color32,
    pub button: Color32,
    pub button_hovered: Color32,
    pub line: Color32,
    pub text: Color32,
    pub weak: Color32,
    /// The main button, with `on_main` on it.
    pub main: Color32,
    pub main_hovered: Color32,
    pub on_main: Color32,
    /// The playhead, the current clip and focus.
    pub mark: Color32,
    pub green: Color32,
    pub amber: Color32,
    pub red: Color32,
}

/// The bar across the top, which is dark in both themes.
const BAR: Color32 = Color32::from_rgb(59, 15, 25);
/// Around the picture, without a tint that would change how its colours look.
pub const SCREEN: Color32 = Color32::from_rgb(6, 6, 6);
/// What everything around the picture fades to while playing.
const LIGHTS_DOWN: Color32 = Color32::from_rgb(8, 5, 5);

const LIGHT: Colours = Colours {
    ground: Color32::from_rgb(240, 226, 223),
    surface: Color32::from_rgb(253, 247, 245),
    panel: Color32::from_rgb(250, 240, 237),
    clip: Color32::from_rgb(253, 247, 245),
    button: Color32::from_rgb(253, 247, 245),
    button_hovered: Color32::from_rgb(244, 220, 216),
    line: Color32::from_rgb(205, 168, 168),
    text: Color32::from_rgb(42, 10, 17),
    weak: Color32::from_rgb(106, 62, 69),
    main: Color32::from_rgb(138, 31, 53),
    main_hovered: Color32::from_rgb(112, 22, 41),
    on_main: Color32::from_rgb(255, 255, 255),
    mark: Color32::from_rgb(138, 31, 53),
    green: Color32::from_rgb(20, 104, 44),
    amber: Color32::from_rgb(134, 74, 0),
    red: Color32::from_rgb(180, 28, 28),
};

const DARK: Colours = Colours {
    ground: Color32::from_rgb(31, 8, 13),
    surface: Color32::from_rgb(52, 15, 24),
    panel: Color32::from_rgb(47, 12, 20),
    clip: Color32::from_rgb(74, 20, 32),
    button: Color32::from_rgb(82, 24, 37),
    button_hovered: Color32::from_rgb(105, 34, 50),
    line: Color32::from_rgb(118, 46, 61),
    text: Color32::from_rgb(248, 234, 216),
    weak: Color32::from_rgb(214, 175, 166),
    main: Color32::from_rgb(227, 171, 69),
    main_hovered: Color32::from_rgb(240, 192, 102),
    on_main: Color32::from_rgb(36, 19, 10),
    mark: Color32::from_rgb(227, 171, 69),
    green: Color32::from_rgb(138, 214, 128),
    amber: Color32::from_rgb(255, 214, 90),
    red: Color32::from_rgb(255, 160, 150),
};

impl Colours {
    fn visuals(&self, theme: Theme) -> Visuals {
        let mut visuals = theme.default_visuals();
        let widget = |fill, line| WidgetVisuals {
            bg_fill: fill,
            weak_bg_fill: fill,
            bg_stroke: line,
            corner_radius: CornerRadius::same(8),
            fg_stroke: Stroke::new(1.0, self.text),
            expansion: 0.0,
        };
        let line = Stroke::new(1.0, self.line);
        visuals.widgets.noninteractive = widget(self.surface, line);
        visuals.widgets.inactive = widget(self.button, line);
        visuals.widgets.hovered = widget(self.button_hovered, line);
        // Also how a button looks when the keyboard is on it.
        visuals.widgets.active = widget(self.button_hovered, Stroke::new(2.0, self.mark));
        visuals.widgets.open = widget(self.button_hovered, line);
        visuals.selection.bg_fill = self.main;
        visuals.selection.stroke = Stroke::new(1.0, self.on_main);
        visuals.weak_text_color = Some(self.weak);
        visuals.hyperlink_color = self.mark;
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

/// How far the lights are down, from 0 to 1. They go down while playing, but only
/// in the dark theme: dark text couldn't be read on a dark ground.
pub fn lights(ui: &Ui, is_playing: bool) -> f32 {
    let is_down = is_playing && ui.visuals().dark_mode;
    let id = Id::unique("lights");
    ui.ctx().animate_bool_with_time(id, is_down, 0.4)
}

fn dim(colour: Color32, lights: f32) -> Color32 {
    colour.lerp_to_gamma(LIGHTS_DOWN, 0.7 * lights)
}

/// The colours of the timeline, whose text and marks stay as bright as they are.
pub fn dim_colours(ui: &Ui, lights: f32) -> Colours {
    let c = *colours(ui);
    Colours {
        ground: dim(c.ground, lights),
        clip: dim(c.clip, lights),
        line: dim(c.line, lights),
        ..c
    }
}

/// What the small pictures and the sound are multiplied with.
pub fn dim_light(lights: f32) -> Color32 {
    Color32::from_gray((255.0 * (1.0 - 0.5 * lights)) as u8)
}

pub fn ground(ui: &Ui, lights: f32) -> Frame {
    Frame::new().fill(dim(colours(ui).ground, lights))
}

/// The panel beside the picture.
pub fn panel(ui: &Ui, lights: f32) -> Frame {
    let panel = Frame::new().fill(dim(colours(ui).panel, lights));
    panel.corner_radius(8).inner_margin(12)
}

/// Dims the buttons.
pub fn dim_buttons(ui: &mut Ui, lights: f32) {
    let widgets = &mut ui.visuals_mut().widgets;
    for widget in [&mut widgets.inactive, &mut widgets.noninteractive] {
        widget.weak_bg_fill = dim(widget.weak_bg_fill, lights);
        widget.bg_stroke.color = dim(widget.bg_stroke.color, lights);
    }
}

/// Uses the dark colours in the light theme too.
pub fn darken(ui: &mut Ui) {
    *ui.visuals_mut() = DARK.visuals(Theme::Dark);
}

/// The bar across the top, over the whole width.
pub fn bar(ui: &mut Ui, lights: f32, contents: impl FnOnce(&mut Ui)) {
    let frame = Frame::new().fill(dim(BAR, lights));
    let frame = frame.inner_margin(Margin::symmetric(MARGIN, 10));
    frame.show(ui, |ui| {
        darken(ui);
        dim_buttons(ui, lights);
        ui.horizontal(|ui| {
            ui.set_min_height(MAIN_HEIGHT);
            contents(ui);
        });
    });
}

/// A closed curtain on both sides, and the screen between them.
pub fn curtain(ui: &Ui, area: Rect) -> Rect {
    const FOLD: f32 = 26.0;
    let (deep, lit) = (Color32::from_rgb(38, 7, 14), Color32::from_rgb(122, 29, 48));
    let painter = ui.painter().with_clip_rect(area);
    painter.rect_filled(area, 0.0, SCREEN);
    let folds = (area.width() * 0.16 / FOLD).round();
    let mut mesh = Mesh::default();
    for side in [area.left(), area.right() - folds * FOLD] {
        // Each fold is lit near its left edge.
        for n in 0..folds as usize {
            let left = side + n as f32 * FOLD;
            let first = mesh.vertices.len() as u32;
            for (share, colour) in [(0.0, deep), (0.35, lit), (1.0, deep)] {
                let x = left + share * FOLD;
                mesh.colored_vertex(pos2(x, area.top()), colour);
                mesh.colored_vertex(pos2(x, area.bottom()), colour);
            }
            for part in [0, 2] {
                let [a, b, c, d] = [0, 1, 2, 3].map(|corner| first + part + corner);
                mesh.add_triangle(a, b, c);
                mesh.add_triangle(b, c, d);
            }
        }
    }
    painter.add(mesh);
    area.shrink2(vec2(folds * FOLD, 0.0))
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
        widgets.inactive.weak_bg_fill = c.main;
        widgets.hovered.weak_bg_fill = c.main_hovered;
        widgets.active.weak_bg_fill = c.main_hovered;
        widgets.active.bg_stroke.color = c.text;
        let text = heavy(text).color(c.on_main);
        ui.add(Button::new(text).min_size(vec2(100.0, MAIN_HEIGHT)))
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
    let button = Button::new(icon.text(14.0))
        .frame_when_inactive(chosen)
        .min_size(vec2(HEIGHT, HEIGHT));
    let response = ui.scope(|ui| {
        if chosen {
            // Not on the button itself, or the focus wouldn't show.
            let widgets = &mut ui.visuals_mut().widgets;
            for widget in [&mut widgets.inactive, &mut widgets.hovered] {
                widget.weak_bg_fill = c.button_hovered;
                widget.bg_stroke = Stroke::new(2.0, c.text);
            }
            // Also thicker, as the colour alone would hardly show.
            widgets.active.bg_stroke.width = 4.0;
        }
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
        widgets.active.fg_stroke = Stroke::new(3.0, c.mark);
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

    const ALL: [Icon; 20] = [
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
                ("main button", c.on_main, c.main),
                ("main button, hovered", c.on_main, c.main_hovered),
            ];
            let mut behind = vec![
                ("ground", c.ground),
                ("surface", c.surface),
                ("panel", c.panel),
                ("clip", c.clip),
            ];
            if theme == "dark" {
                behind.push(("bar", BAR));
                behind.push(("screen", SCREEN));
                // Also with the lights down, and on the way there.
                for lights in [0.5, 1.0] {
                    behind.push(("dim ground", dim(c.ground, lights)));
                    behind.push(("dim panel", dim(c.panel, lights)));
                    behind.push(("dim bar", dim(BAR, lights)));
                    behind.push(("dim button", dim(c.button, lights)));
                    behind.push(("dim clip", dim(c.clip, lights)));
                }
            }
            for (ground, behind) in behind {
                pairs.extend([
                    (ground, c.text, behind),
                    (ground, c.weak, behind),
                    (ground, c.mark, behind),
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
