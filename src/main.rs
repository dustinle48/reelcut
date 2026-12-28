#![cfg_attr(not(test), windows_subsystem = "windows")]

mod keys;
mod look;
mod picture;
mod settings;
mod timeline;

use eframe::egui::containers::menu::MenuButton;
use eframe::egui::{
    self, Align, Button, Event, Id, Key, Layout, Margin, Modifiers, Popup, RawInput, Slider, Ui,
    Vec2, WidgetInfo, vec2,
};
use keys::{Action, Keys};
use look::Icon;
use picture::{Grip, Picture};
use reelcut::edit::{Clip, Crop, Edit, End, INSIDE, SMALLEST};
use reelcut::export::{FileType, Saved, export};
use reelcut::graph::Canvas;
use reelcut::preview::{Player, Stills, Volume, Wake};
use reelcut::progress::Progress;
use reelcut::source::Source;
use reelcut::update::{self, Update};
use settings::Settings;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::Duration;
use timeline::{Asked, Contents, Tool, View, clock};

const NAME: &str = "Reelcut";
const FOLDER_KEY: &str = "folder";
/// Stored once the theme is the one the user wants.
const THEME_KEY: &str = "theme";

fn main() -> eframe::Result {
    let logo = eframe::icon_data::from_png_bytes(include_bytes!("../assets/logo.png"));
    let logo = logo.expect("the logo is a picture");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1000.0, 700.0])
            .with_min_inner_size([760.0, 560.0])
            .with_icon(logo),
        ..Default::default()
    };
    eframe::run_native(
        NAME,
        options,
        Box::new(|cc| {
            let mut app = App::new(&cc.egui_ctx);
            let folder = cc.storage.and_then(|s| s.get_string(FOLDER_KEY));
            app.folder = folder.filter(|f| !f.is_empty()).map(PathBuf::from);
            app.keys = cc.storage.map(Keys::load).unwrap_or_default();
            // Dark at first, because dark surroundings suit videos best.
            if cc.storage.is_none_or(|s| s.get_string(THEME_KEY).is_none()) {
                cc.egui_ctx.set_theme(egui::Theme::Dark);
            }
            app.add(std::env::args_os().skip(1).map(PathBuf::from));
            if app.is_installed {
                app.look_for_update();
            }
            Ok(Box::new(app))
        }),
    )
}

/// What is kept if nothing is cropped.
const WHOLE: Crop = Crop {
    x: 0.0,
    y: 0.0,
    width: 1.0,
    height: 1.0,
};

/// The clip that is being cropped, and the box so far.
struct Cropping {
    clip: usize,
    crop: Crop,
}

struct Export {
    progress: Arc<Progress>,
    thread: JoinHandle<Result<Saved, String>>,
}

/// How the last export ended.
enum Ended {
    Saved(PathBuf),
    Cancelled,
    Failed(String),
}

enum Updating {
    Offered(Update),
    Loading(Update, JoinHandle<Result<PathBuf, String>>),
    /// Downloaded, but there is something that closing the app would lose.
    Ready(Update, PathBuf),
}

type Opened = (PathBuf, Result<Source, String>);

struct App {
    edit: Edit,
    /// The edit as it would be if the clip end that is being dragged were let go.
    draft: Option<Edit>,
    cropping: Option<Cropping>,
    /// The clip whose brightness is being changed, until the slider is left.
    brightening: Option<usize>,
    tool: Tool,
    view: View,
    /// Seconds on the timeline.
    playhead: f64,

    contents: Contents,
    picture: Picture,
    stills: Stills,
    /// The picture shown isn't the one at the playhead any more.
    is_stale: bool,
    /// How the picture shown was made.
    canvas: Option<Canvas>,
    player: Option<Player>,
    /// How loud playing is. Exports keep the sound as it is.
    volume: Volume,
    /// The volume to go back to after muting.
    loud: u8,
    /// The sliders, once they were drawn.
    volume_id: Option<Id>,
    brightness_id: Option<Id>,
    wake: Wake,

    /// Where exports go. `None`: next to the first video.
    folder: Option<PathBuf>,
    /// `None`: the type of the first video.
    file_type: Option<FileType>,
    export: Option<Export>,
    ended: Option<Ended>,

    /// Videos are opened one after the other, so they are added in this order.
    to_open: Sender<PathBuf>,
    opened: Receiver<Opened>,
    opening: usize,
    problems: Vec<String>,
    is_installed: bool,
    looking: Option<JoinHandle<Result<Option<Update>, String>>>,
    /// What came of looking, unless there is an update.
    looked: String,
    updating: Option<Updating>,
    /// How far the lights are down.
    lights: f32,
    keys: Keys,
    /// While the settings are shown.
    settings: Option<Settings>,
    /// Arrow keys that were pressed since the window was last drawn.
    arrows: Vec<(Key, Modifiers)>,
}

impl App {
    fn new(ctx: &egui::Context) -> Self {
        look::apply(ctx);
        let wake: Wake = {
            let ctx = ctx.clone();
            Arc::new(move || ctx.request_repaint())
        };
        let (to_open, paths) = channel::<PathBuf>();
        let (send, opened) = channel();
        let opener_wake = wake.clone();
        std::thread::spawn(move || {
            for path in paths {
                let source = Source::open(&path);
                if send.send((path, source)).is_err() {
                    return;
                }
                opener_wake();
            }
        });
        Self {
            edit: Edit::default(),
            draft: None,
            cropping: None,
            brightening: None,
            tool: Tool::Selection,
            view: View::fit(0.0),
            playhead: 0.0,
            contents: Contents::new(wake.clone()),
            picture: Picture::default(),
            stills: Stills::new(wake.clone()),
            is_stale: false,
            canvas: None,
            player: None,
            volume: Arc::new(AtomicU8::new(100)),
            loud: 100,
            volume_id: None,
            brightness_id: None,
            wake,
            folder: None,
            file_type: None,
            export: None,
            ended: None,
            to_open,
            opened,
            opening: 0,
            problems: Vec::new(),
            is_installed: update::is_installed(),
            looking: None,
            looked: String::new(),
            updating: None,
            lights: 0.0,
            keys: Keys::default(),
            settings: None,
            arrows: Vec::new(),
        }
    }

    fn add(&mut self, paths: impl IntoIterator<Item = PathBuf>) {
        for path in paths {
            self.opening += 1;
            self.to_open.send(path).expect("the opener waits for more");
        }
    }

    fn pick_videos(&mut self) {
        let videos = rfd::FileDialog::new()
            .add_filter("Videos", &["mp4", "m4v", "mov", "mkv", "webm", "avi"])
            .add_filter("All files", &["*"])
            .pick_files();
        self.add(videos.unwrap_or_default());
    }

    /// Adds the videos that have been opened.
    fn collect(&mut self) {
        // Videos that arrive after an export don't hide how it ended.
        let ended = self.ended.take();
        while let Ok((path, source)) = self.opened.try_recv() {
            self.opening -= 1;
            match source {
                Ok(source) => {
                    let source = Arc::new(source);
                    self.contents.lanes.want(&source);
                    self.change(|edit| {
                        edit.add(source);
                        None
                    });
                }
                Err(reason) => {
                    let name = path.file_name().unwrap_or(path.as_os_str());
                    let name = name.to_string_lossy();
                    self.problems.push(format!("“{name}”: {reason}"));
                }
            }
        }
        self.ended = ended;
    }

    /// Changes the edit. `change` can say where the playhead goes.
    fn change(&mut self, change: impl FnOnce(&mut Edit) -> Option<f64>) {
        self.player = None;
        self.ended = None;
        self.brightening = None;
        let shows_all = self.view.seconds >= self.edit.seconds();
        let playhead = change(&mut self.edit);
        if shows_all {
            self.view = View::fit(self.edit.seconds());
        }
        self.seek(playhead.unwrap_or(self.playhead));
    }

    fn seek(&mut self, time: f64) {
        self.player = None;
        let total = self.edit.seconds();
        self.playhead = time.clamp(0.0, total);
        self.view.follow(self.playhead, total);
        self.is_stale = true;
    }

    /// Moves a clip. The playhead goes with it, and stays on the same picture if
    /// it was on the clip.
    fn move_clip(&mut self, clip: usize, place: usize) {
        let playhead = self.playhead;
        self.change(|edit| {
            let begins = edit.begins(clip);
            let into = match edit.find(playhead) {
                Some(spot) if spot.clip == clip => playhead - begins,
                _ => 0.0,
            };
            edit.move_to(clip, place);
            Some(edit.begins(place) + into)
        });
    }

    fn undo(&mut self) {
        self.change(|edit| {
            edit.undo();
            None
        });
    }

    fn play_or_pause(&mut self) {
        if self.player.is_some() {
            self.seek(self.playhead);
            return;
        }
        let Some(canvas) = self.canvas else { return };
        // From the start again if there is nothing left to play.
        let total = self.edit.seconds();
        let is_at_end = self.edit.step(self.playhead, true) >= total;
        let from = if is_at_end { 0.0 } else { self.playhead };
        let volume = self.volume.clone();
        match Player::start(self.edit.clips(), canvas, from, volume, self.wake.clone()) {
            Ok(player) => self.player = Some(player),
            Err(problem) => self.problems.push(problem),
        }
    }

    fn rotate(&mut self) {
        if let Some(spot) = self.edit.find(self.playhead) {
            self.change(|edit| {
                edit.rotate(spot.clip);
                None
            });
        }
    }

    fn brightness(&mut self, ui: &mut Ui) {
        let Some(clip) = self.edit.find(self.playhead).map(|spot| spot.clip) else {
            return;
        };
        let mut brightness = self.edit.clips()[clip].brightness;
        ui.label(match brightness {
            0 => "Brightness".into(),
            _ => format!("Brightness {brightness:+}"),
        });
        ui.spacing_mut().slider_width = ui.available_width();
        let slider = Slider::new(&mut brightness, -100..=100).step_by(5.0);
        let slider = look::slider(ui, slider);
        slider.widget_info(|| WidgetInfo::slider(ui.is_enabled(), brightness as f64, "Brightness"));
        self.brightness_id = Some(slider.id);
        if slider.changed() {
            let goes_on = self.brightening == Some(clip);
            self.change(|edit| {
                edit.brighten(clip, brightness, goes_on);
                None
            });
            self.brightening = Some(clip);
        }
        if !slider.dragged() && !slider.has_focus() {
            self.brightening = None;
        }
        slider.on_hover_text("Makes this clip lighter or darker, also in the saved video");
    }

    fn start_cropping(&mut self) {
        if let Some(spot) = self.edit.find(self.playhead) {
            let crop = self.edit.clips()[spot.clip].crop.unwrap_or(WHOLE);
            let clip = spot.clip;
            self.cropping = Some(Cropping { clip, crop });
            // Pauses, and asks for the whole picture.
            self.seek(self.playhead);
        }
    }

    fn stop_cropping(&mut self, keep: bool) {
        let Some(Cropping { clip, crop }) = self.cropping.take() else {
            return;
        };
        self.change(|edit| {
            if keep {
                edit.crop(clip, Some(crop));
            }
            None
        });
    }

    /// The smallest box, as shares of the picture.
    fn least_crop(&self, clip: usize) -> (f64, f64) {
        let (width, height) = self.edit.clips()[clip].turned_size();
        let least = |side: u32| (SMALLEST as f64 / side as f64).min(1.0);
        (least(width), least(height))
    }

    /// Shows what has been made since the last time.
    fn show_new_pictures(&mut self, ctx: &egui::Context) {
        let still = self.stills.take();
        let Some(player) = &mut self.player else {
            if let Some(still) = still {
                self.picture.set(ctx, still);
            }
            return;
        };
        if let Some(frame) = player.take() {
            self.picture.set(ctx, Ok(frame));
        }
        let total = self.edit.seconds();
        if player.ended() {
            self.seek(total);
        } else {
            self.playhead = player.position().min(total);
            self.view.follow(self.playhead, total);
            ctx.request_repaint_after(Duration::from_millis(30));
        }
    }

    fn keys(&mut self, ui: &Ui) {
        let arrows = std::mem::take(&mut self.arrows);
        if Popup::is_any_open(ui.ctx()) || self.export.is_some() {
            return;
        }
        // Holding a key must not cut more than once.
        let pressed = |modifiers: Modifiers, wanted: Key| {
            ui.input(|i| {
                i.events.iter().any(|event| {
                    matches!(event, Event::Key { key, pressed: true, repeat: false, modifiers: m, .. }
                        if *key == wanted && m.matches_exact(modifiers))
                })
            })
        };
        // The end that is being dragged belongs to the clips as they are now.
        if self.draft.is_some() {
            return;
        }
        let focused = ui.memory(|memory| memory.focused());
        if let Some(Cropping { clip, crop }) = &self.cropping {
            let (clip, mut crop) = (*clip, *crop);
            let (width, height) = self.edit.clips()[clip].turned_size();
            let (width, height) = (1.0 / width as f64, 1.0 / height as f64);
            for (key, modifiers) in arrows {
                let (dx, dy) = match key {
                    Key::ArrowLeft => (-width, 0.0),
                    Key::ArrowRight => (width, 0.0),
                    Key::ArrowUp => (0.0, -height),
                    _ => (0.0, height),
                };
                let grip = if modifiers.shift {
                    Grip::BottomRight
                } else {
                    Grip::Middle
                };
                crop = picture::drag(crop, grip, dx, dy, self.least_crop(clip));
            }
            self.cropping = Some(Cropping { clip, crop });
            if pressed(Modifiers::NONE, Key::Escape) {
                self.stop_cropping(false);
            } else if pressed(Modifiers::NONE, Key::Enter) && focused.is_none() {
                self.stop_cropping(true);
            }
            return;
        }
        let is_on_clip =
            (0..self.edit.clips().len()).any(|n| focused == Some(timeline::clip_id(n)));
        for action in Action::ALL {
            let key = self.keys.of(action);
            // On a button, it presses the button.
            let is_for_button = key.logical_key == Key::Space && focused.is_some() && !is_on_clip;
            if pressed(key.modifiers, key.logical_key) && !is_for_button {
                self.act(action);
            }
        }
        let Some(spot) = self.edit.find(self.playhead) else {
            return;
        };
        let clip_id = timeline::clip_id(spot.clip);
        for (key, modifiers) in arrows {
            let forward = key == Key::ArrowRight;
            if modifiers.ctrl {
                let place = spot.clip.checked_add_signed(if forward { 1 } else { -1 });
                if let Some(place) = place.filter(|place| *place < self.edit.clips().len()) {
                    self.move_clip(spot.clip, place);
                    if focused == Some(clip_id) {
                        ui.memory_mut(|memory| memory.request_focus(timeline::clip_id(place)));
                    }
                }
            } else if modifiers.shift {
                let by = if forward { 1.0 } else { -1.0 };
                self.seek(self.edit.snap(self.playhead + by));
            } else {
                self.seek(self.edit.step(self.playhead, forward));
            }
        }
    }

    fn act(&mut self, action: Action) {
        match action {
            Action::AddVideos => self.pick_videos(),
            Action::Undo => self.undo(),
            // The rest is for videos.
            _ if self.edit.clips().is_empty() => {}
            Action::Play => self.play_or_pause(),
            Action::CutBefore => self.at_playhead(Edit::cut_before),
            Action::Split => self.at_playhead(Edit::split),
            Action::CutAfter => self.at_playhead(Edit::cut_after),
            Action::Uncut => self.at_playhead(Edit::uncut),
            Action::Delete => self.at_playhead(Edit::delete),
            Action::Rotate => self.rotate(),
            Action::Selection => self.tool = Tool::Selection,
            Action::Razor => self.tool = Tool::Razor,
        }
    }

    fn at_playhead(&mut self, change: Change) {
        let playhead = self.playhead;
        if self.edit.can(change, playhead) {
            self.change(|edit| change(edit, playhead));
        }
    }

    fn window(&mut self, ui: &mut Ui) {
        let window = ui.max_rect();
        self.lights = look::lights(ui, self.player.is_some());
        egui::CentralPanel::default()
            .frame(look::ground(ui, self.lights))
            .show(ui, |ui| {
                look::dim_buttons(ui, self.lights);
                self.show(ui);
            });
        if self.export.is_none() && ui.input(|i| !i.raw.hovered_files.is_empty()) {
            show_drop(ui, window);
        }
        // A click can change something already drawn above it.
        if ui.input(|i| !i.events.is_empty()) {
            ui.ctx().request_repaint();
        }
    }

    fn show(&mut self, ui: &mut Ui) {
        if self.settings.is_some() {
            self.show_settings(ui);
            return;
        }
        self.keys(ui);
        ui.spacing_mut().item_spacing.y = 0.0;
        if self.cropping.is_some() {
            self.crop_bar(ui);
            // Room around the picture for dragging its edges.
            let around = egui::Frame::new().fill(look::SCREEN);
            around.inner_margin(look::MARGIN).show(ui, |ui| {
                let room = ui.available_size();
                self.preview(ui, room);
            });
            return;
        }
        look::bar(ui, self.lights, |ui| self.top(ui));
        if self.edit.clips().is_empty() {
            self.drop_area(ui);
            return;
        }
        let inside = egui::Frame::new().inner_margin(look::MARGIN);
        inside.show(ui, |ui| self.editor(ui));
    }

    fn editor(&mut self, ui: &mut Ui) {
        const PANEL: f32 = 204.0;
        const GAP: f32 = 12.0;
        let is_free = self.export.is_none();
        ui.spacing_mut().item_spacing.y = GAP;
        if self.updating.is_some() {
            ui.add_enabled_ui(is_free, |ui| self.show_update(ui));
        }
        self.show_problems(ui);
        self.show_ended(ui);
        let below = look::HEIGHT + timeline::HEIGHT + timeline::BELOW + 2.0 * GAP;
        let height = ui.available_height() - below;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            let width = ui.available_width() - PANEL - GAP;
            ui.allocate_ui(vec2(width, height), |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    let room = vec2(width, height - look::HEIGHT - 8.0);
                    self.preview(ui, room);
                    ui.add_enabled_ui(is_free, |ui| self.transport(ui));
                });
            });
            let panel = look::panel(ui, self.lights);
            panel.show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
                let inside = vec2(PANEL, height) - panel.inner_margin.sum();
                ui.set_min_size(inside);
                ui.set_max_size(inside);
                let area = egui::ScrollArea::vertical().auto_shrink(false);
                area.show(ui, |ui| ui.vertical(|ui| self.beside(ui)));
            });
        });
        ui.add_enabled_ui(is_free, |ui| {
            ui.spacing_mut().item_spacing.y = GAP;
            self.cutting(ui);
            self.timeline(ui);
        });
    }

    /// What is in the bar: adding on the left, exporting on the right.
    fn top(&mut self, ui: &mut Ui) {
        let is_wide = ui.available_width() > 860.0;
        if is_wide {
            ui.label(look::heavy("Reelcut").size(20.0));
            ui.add_space(12.0);
        }
        let is_free = self.export.is_none();
        ui.add_enabled_ui(is_free, |ui| {
            let button = Button::new((Icon::Add.text(12.0), "Add videos"));
            let button = look::named(ui.add(button), "Add videos");
            let hint = format!("{}, or drop them here", self.keys.text(Action::AddVideos));
            if button.on_hover_text(hint).clicked() {
                self.pick_videos();
            }
            let button = Button::new((Icon::Undo.text(12.0), "Undo"));
            let button = look::named(ui.add_enabled(self.edit.can_undo(), button), "Undo");
            if button.on_hover_text(self.keys.text(Action::Undo)).clicked() {
                self.undo();
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if self.export.is_some() {
                self.exporting(ui);
                return;
            }
            if look::icon_button(ui, Icon::Settings, "Settings").clicked() {
                // Pauses.
                self.seek(self.playhead);
                self.settings = Some(Settings::default());
            }
            if self.edit.clips().is_empty() {
                return;
            }
            if look::primary_button(ui, "Export").clicked() {
                self.start_export();
            }
            self.choose_type(ui);
            self.save_to(ui, if is_wide { 24 } else { 12 });
        });
    }

    fn exporting(&mut self, ui: &mut Ui) {
        let Some(export) = &self.export else { return };
        let share = export.progress.share();
        if ui.button("Cancel").clicked() {
            export.progress.cancel();
        }
        let width = (ui.available_width() - 120.0).min(320.0);
        let bar = egui::ProgressBar::new(share).fill(look::colours(ui).main);
        ui.add(bar.desired_width(width).desired_height(8.0));
        ui.label(format!("Exporting… {} %", (share * 100.0) as u32));
    }

    /// The panel beside the picture: what can be done to its clip.
    fn beside(&mut self, ui: &mut Ui) {
        let spot = self.edit.find(self.playhead);
        let clip = spot.map(|spot| &self.edit.clips()[spot.clip]);
        let title = vec2(ui.available_width(), 22.0);
        ui.allocate_ui_with_layout(title, Layout::left_to_right(Align::Center), |ui| {
            ui.label(look::heavy("This clip").size(16.0));
            if let Some(clip) = clip {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.weak(format!("{} long", clock(clip.seconds())));
                });
            }
        });
        if let Some(clip) = clip {
            ui.add(egui::Label::new(timeline::file_name(clip)).truncate());
        }
        ui.add_space(6.0);
        ui.add_enabled_ui(self.export.is_none(), |ui| {
            self.brightness(ui);
            ui.columns(2, |columns| {
                let whole = |ui: &Ui| vec2(ui.available_width(), look::HEIGHT);
                let ui = &mut columns[0];
                let button = Button::new((Icon::Rotate.text(12.0), "Rotate"));
                let button = look::named(ui.add(button.min_size(whole(ui))), "Rotate");
                let hint = format!(
                    "A quarter turn clockwise ({})",
                    self.keys.text(Action::Rotate)
                );
                if button.on_hover_text(hint).clicked() {
                    self.rotate();
                }
                let ui = &mut columns[1];
                let button = Button::new((Icon::Crop.text(12.0), "Crop"));
                let button = look::named(ui.add(button.min_size(whole(ui))), "Crop");
                let button = button.on_hover_text("Keeps only a part of the picture");
                if button.clicked() {
                    self.start_cropping();
                }
            });
        });
        ui.add_space(8.0);
        if self.opening > 0 {
            ui.label(self.opening_text());
        } else {
            ui.weak("Your originals are never changed.");
        }
    }

    /// How exporting went.
    fn show_ended(&mut self, ui: &mut Ui) {
        let c = look::colours(ui);
        let (icon, colour, text) = match &self.ended {
            None => return,
            Some(Ended::Saved(path)) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                (Icon::Done, c.green, format!("Saved “{name}”"))
            }
            Some(Ended::Failed(reason)) => (Icon::Error, c.red, reason.clone()),
            Some(Ended::Cancelled) => (
                Icon::Warning,
                c.weak,
                "Export was cancelled. Nothing was saved.".into(),
            ),
        };
        let folder = |ui: &mut Ui| {
            if let Some(Ended::Saved(path)) = &self.ended
                && ui.button("Open folder").clicked()
            {
                show_in_folder(path);
            }
        };
        if message(ui, (icon, colour), &text, folder) {
            self.ended = None;
        }
    }

    fn opening_text(&self) -> String {
        let videos = if self.opening == 1 { "video" } else { "videos" };
        format!("Opening {} {videos}…", self.opening)
    }

    /// Replaces everything else while a clip is cropped.
    fn crop_bar(&mut self, ui: &mut Ui) {
        let Some(Cropping { clip, crop }) = &mut self.cropping else {
            return;
        };
        let mut clip = self.edit.clips()[*clip].clone();
        clip.crop = Some(*crop);
        let (_, _, width, height) = clip.crop_pixels();
        let mut keep = None;
        look::bar(ui, self.lights, |ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let done = ui.button(look::heavy("Done")).on_hover_text("Enter");
                let cancel = ui.button("Cancel").on_hover_text("Esc");
                let reset = ui.button("Reset").on_hover_text("Keeps the whole picture");
                if reset.clicked() {
                    *crop = WHOLE;
                }
                if done.clicked() || cancel.clicked() {
                    keep = Some(done.clicked());
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.label("Drag the corners or edges to frame what you want to keep.")
                        .on_hover_text(
                            "The arrow keys move the box. With Shift, they change its size.",
                        );
                    ui.weak(format!("{width} × {height}"));
                });
            });
        });
        if let Some(keep) = keep {
            self.stop_cropping(keep);
        }
    }

    fn look_for_update(&mut self) {
        self.looked.clear();
        let wake = self.wake.clone();
        self.looking = Some(std::thread::spawn(move || {
            let found = update::check(env!("CARGO_PKG_VERSION"));
            wake();
            found
        }));
    }

    fn load_update(&mut self, update: Update) {
        let (wake, wanted) = (self.wake.clone(), update.clone());
        let thread = std::thread::spawn(move || {
            let result = wanted.download();
            wake();
            result
        });
        self.updating = Some(Updating::Loading(update, thread));
    }

    fn follow_update(&mut self, ctx: &egui::Context) {
        if let Some(thread) = self.looking.take_if(|thread| thread.is_finished()) {
            match thread.join().expect("looking doesn't panic") {
                Ok(Some(update)) => self.updating = Some(Updating::Offered(update)),
                Ok(None) => self.looked = "You have the newest version.".into(),
                Err(problem) => self.looked = problem,
            }
        }
        let is_loaded = |updating: &mut Updating| matches!(updating, Updating::Loading(_, t) if t.is_finished());
        if let Some(Updating::Loading(update, thread)) = self.updating.take_if(is_loaded) {
            match thread.join().expect("downloading doesn't panic") {
                Ok(installer) => {
                    let nothing_is_lost = self.edit.clips().is_empty() && self.opening == 0;
                    if nothing_is_lost && self.export.is_none() {
                        self.install(ctx, &installer);
                    } else {
                        self.updating = Some(Updating::Ready(update, installer));
                    }
                }
                Err(problem) => {
                    self.problems.push(problem);
                    self.updating = Some(Updating::Offered(update));
                }
            }
        }
    }

    fn install(&mut self, ctx: &egui::Context, installer: &Path) {
        match update::install(installer) {
            Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Err(_) => {
                let problem = "The update couldn't be installed. Try again later.";
                self.problems.push(problem.into());
            }
        }
    }

    fn show_update(&mut self, ui: &mut Ui) {
        let (text, button, hint) = match &self.updating {
            None => return,
            Some(Updating::Offered(update)) => (
                format!("Version {} of Reelcut is ready.", update.version),
                Some("Update"),
                "Downloads and installs it, and opens Reelcut again",
            ),
            Some(Updating::Loading(update, _)) => {
                (format!("Downloading version {}…", update.version), None, "")
            }
            Some(Updating::Ready(update, _)) => (
                format!(
                    "Reelcut closes to install version {}, and this edit will be lost. \
                     Export it first if you need it.",
                    update.version
                ),
                Some("Install now"),
                "Installs it, and opens Reelcut again",
            ),
        };
        let c = look::colours(ui);
        let frame = notice(ui, c.line);
        frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(button) = button {
                        let is_closed = look::icon_button(ui, Icon::Remove, "Not now").clicked();
                        let is_wanted = ui.button(button).on_hover_text(hint).clicked();
                        if is_closed || is_wanted {
                            let updating = self.updating.take();
                            match updating.filter(|_| is_wanted) {
                                Some(Updating::Offered(update)) => self.load_update(update),
                                Some(Updating::Ready(_, installer)) => {
                                    self.install(ui.ctx(), &installer);
                                }
                                _ => {}
                            }
                        }
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add(egui::Label::new(text).wrap());
                    });
                });
            });
        });
    }

    fn show_problems(&mut self, ui: &mut Ui) {
        if self.problems.is_empty() {
            return;
        }
        let amber = look::colours(ui).amber;
        let text = self.problems.join("\n");
        if message(ui, (Icon::Warning, amber), &text, |_| {}) {
            self.problems.clear();
        }
    }

    /// Shown until there are videos.
    fn drop_area(&mut self, ui: &mut Ui) {
        let screen = look::curtain(ui, ui.available_rect_before_wrap());
        let inside = egui::UiBuilder::new().max_rect(screen.shrink(16.0));
        ui.scope_builder(inside, |ui| {
            look::darken(ui);
            self.show_update(ui);
            self.show_problems(ui);
            ui.vertical_centered(|ui| {
                const HEIGHT: f32 = 172.0;
                ui.add_space(((ui.available_height() - HEIGHT) / 2.0).max(0.0));
                let title = match self.opening {
                    0 => "Drop your videos here".into(),
                    _ => self.opening_text(),
                };
                ui.label(look::heavy(title).size(24.0));
                ui.add_space(4.0);
                ui.weak("MP4, MOV, MKV, WebM and AVI. They play one after the other.");
                ui.add_space(20.0);
                let button = Button::new(look::heavy("Choose videos"));
                if ui
                    .add(button.min_size(vec2(132.0, look::MAIN_HEIGHT)))
                    .clicked()
                {
                    self.pick_videos();
                }
                ui.add_space(20.0);
                ui.weak("Your originals are never changed, and nothing is uploaded.");
            });
        });
    }

    fn preview(&mut self, ui: &mut Ui, room: Vec2) {
        let edit = self.draft.as_ref().unwrap_or(&self.edit);
        let Some(spot) = edit.find(self.playhead) else {
            return;
        };
        let mut clip = edit.clips()[spot.clip].clone();
        let finished = if self.cropping.is_some() {
            clip.crop = None;
            Canvas::of(std::slice::from_ref(&clip))
        } else {
            Canvas::of(edit.clips())
        };
        let finished = finished.expect("there is a clip");
        let canvas = picture::canvas(finished, room, ui.pixels_per_point());
        if self.player.is_none() && (self.is_stale || self.canvas != Some(canvas)) {
            self.stills.ask(clip, spot.at, canvas);
            self.canvas = Some(canvas);
            self.is_stale = false;
        }
        let place = self.picture.show(ui, room, canvas);
        if let Some(clip) = self.cropping.as_ref().map(|cropping| cropping.clip) {
            let least = self.least_crop(clip);
            if let Some(cropping) = &mut self.cropping {
                picture::crop_box(ui, place, &mut cropping.crop, least);
            }
        }
    }

    fn transport(&mut self, ui: &mut Ui) {
        const TIME: f32 = 84.0;
        const PLAY: f32 = 96.0;
        const VOLUME: f32 = 140.0;
        let gap = ui.spacing().item_spacing.x;
        let width = 2.0 * TIME + PLAY + 2.0 * look::HEIGHT + 4.0 * gap;
        ui.horizontal(|ui| {
            let room = ui.available_width() - width;
            ui.add_space((room / 2.0).min(room - gap - VOLUME).max(0.0));
            let time = |ui: &mut Ui, layout: Layout, text: egui::RichText| {
                ui.allocate_ui_with_layout(vec2(TIME, look::HEIGHT), layout, |ui| {
                    ui.set_min_width(TIME);
                    ui.label(text)
                });
            };
            let right = Layout::right_to_left(Align::Center);
            time(ui, right, look::heavy(clock(self.playhead)).size(18.0));
            if look::icon_button(
                ui,
                Icon::Previous,
                "Back one picture (Left), or one second (Shift+Left)",
            )
            .clicked()
            {
                self.seek(self.edit.step(self.playhead, false));
            }
            let (icon, text) = match self.player {
                Some(_) => (Icon::Pause, "Pause"),
                None => (Icon::Play, "Play"),
            };
            let button = Button::new((icon.text(12.0), text)).min_size(vec2(PLAY, look::HEIGHT));
            let button = look::named(ui.add(button), text);
            if button.on_hover_text(self.keys.text(Action::Play)).clicked() {
                self.play_or_pause();
            }
            if look::icon_button(
                ui,
                Icon::Next,
                "Forward one picture (Right), or one second (Shift+Right)",
            )
            .clicked()
            {
                self.seek(self.edit.step(self.playhead, true));
            }
            let total = egui::RichText::new(clock(self.edit.seconds()));
            let total = total.color(look::colours(ui).weak);
            time(ui, Layout::left_to_right(Align::Center), total);
            self.volume(ui);
        });
    }

    fn volume(&mut self, ui: &mut Ui) {
        let mut volume = self.volume.load(Ordering::Relaxed);
        let (icon, name) = match volume {
            0 => (Icon::SoundOff, "Sound on"),
            _ => (Icon::SoundOn, "Mute"),
        };
        if look::icon_button(ui, icon, name).clicked() {
            volume = if volume == 0 { self.loud } else { 0 };
        }
        let slider = Slider::new(&mut volume, 0..=100).step_by(5.0);
        let slider = look::slider(ui, slider);
        slider.widget_info(|| WidgetInfo::slider(ui.is_enabled(), volume as f64, "Volume"));
        self.volume_id = Some(slider.id);
        slider.on_hover_text(format!(
            "Volume {volume} %, only while playing here. The saved video stays as loud as it is."
        ));
        if volume > 0 {
            self.loud = volume;
        }
        self.volume.store(volume, Ordering::Relaxed);
    }

    fn cutting(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            self.tools(ui);
            ui.add_space(8.0);
            for (action, change, hint) in [
                (
                    Action::CutBefore,
                    Edit::cut_before as Change,
                    "Drops the part of this clip before the playhead",
                ),
                (Action::Split, Edit::split, "Makes two clips of this one"),
                (
                    Action::CutAfter,
                    Edit::cut_after,
                    "Drops the part of this clip after the playhead",
                ),
                (
                    Action::Uncut,
                    Edit::uncut,
                    "Brings back what was cut at the nearest end of this clip",
                ),
                (Action::Delete, Edit::delete, "Takes this clip out"),
            ] {
                if action == Action::Delete {
                    // Apart, so that it isn't hit by accident.
                    ui.add_space(12.0);
                }
                let can = self.edit.can(change, self.playhead);
                let button = ui.add_enabled(can, Button::new(action.name()));
                let hint = format!("{hint} ({})", self.keys.text(action));
                let button = button.on_hover_text(&hint).on_disabled_hover_text(hint);
                if button.clicked() {
                    self.act(action);
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let total = self.edit.seconds();
                let zoomed = self.view.seconds < total;
                let fit = ui.add_enabled(zoomed, Button::new("Fit"));
                if fit.on_hover_text("Shows the whole timeline").clicked() {
                    self.view = View::fit(total);
                }
                let mut zoom = |factor| {
                    self.view.zoom(factor, self.playhead, total);
                    self.view.follow(self.playhead, total);
                };
                let hint = "(Ctrl and the mouse wheel)";
                if look::icon_button(ui, Icon::ZoomIn, &format!("Zoom in {hint}")).clicked() {
                    zoom(2.0);
                }
                if look::icon_button(ui, Icon::ZoomOut, &format!("Zoom out {hint}")).clicked() {
                    zoom(0.5);
                }
            });
        });
    }

    fn tools(&mut self, ui: &mut Ui) {
        for (tool, icon, action, name) in [
            (
                Tool::Selection,
                Icon::Selection,
                Action::Selection,
                "Select, move and trim",
            ),
            (
                Tool::Razor,
                Icon::Razor,
                Action::Razor,
                "Razor: split where you click",
            ),
        ] {
            let name = format!("{name} ({})", self.keys.text(action));
            if look::tool_button(ui, icon, &name, self.tool == tool).clicked() {
                self.tool = tool;
            }
        }
    }

    fn timeline(&mut self, ui: &mut Ui) {
        let edit = self.draft.as_ref().unwrap_or(&self.edit);
        let asked = timeline::show(
            ui,
            edit,
            &mut self.contents,
            &mut self.view,
            self.tool,
            self.playhead,
            self.lights,
        );
        let Some(asked) = asked else { return };
        match asked {
            Asked::Seek(time) => self.seek(time),
            Asked::Split(time) => {
                if self.edit.can(Edit::split, time) {
                    self.change(|edit| edit.split(time));
                }
            }
            Asked::Move { clip, place } => self.move_clip(clip, place),
            Asked::Trim {
                clip,
                end,
                to,
                done,
            } => self.trim(clip, end, to, done),
        }
    }

    /// `longest` is how many letters of the folder's name are shown.
    fn save_to(&mut self, ui: &mut Ui, longest: usize) {
        const BESIDE: &str = "Next to first video";
        let folder = self.folder.as_deref();
        let place = folder.map_or(BESIDE.into(), |folder| short_path(folder, longest));
        let (button, _) = MenuButton::from_button(menu_button(&place)).ui(ui, |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            // Without `close`, the menu only goes away after a mouse click.
            if ui.button(BESIDE).clicked() {
                ui.close();
                self.folder = None;
            }
            if ui.button("Choose a folder…").clicked() {
                ui.close();
                if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                    self.folder = Some(folder);
                }
            }
        });
        let button = look::named(button, &format!("Save to: {place}"));
        if let Some(folder) = &self.folder {
            button.on_hover_text(folder.display().to_string());
        }
        ui.label("Save to:");
    }

    fn choose_type(&mut self, ui: &mut Ui) {
        let now = type_to_use(self.file_type, self.edit.clips()).name();
        let (button, _) = MenuButton::from_button(menu_button(now)).ui(ui, |ui| {
            for to in FileType::ALL {
                let mut button = ui.button(to.name());
                if to == FileType::WebM {
                    button = button.on_hover_text("Takes much longer than the others");
                }
                if button.clicked() {
                    ui.close();
                    self.file_type = Some(to);
                }
            }
        });
        look::named(button, &format!("Type: {now}"));
        ui.label("Type:");
    }

    fn start_export(&mut self) {
        // Pauses.
        self.seek(self.playhead);
        self.ended = None;
        let clips = self.edit.clips().to_vec();
        let to = type_to_use(self.file_type, &clips);
        let beside = clips[0].source.path.parent().map(Path::to_path_buf);
        let folder = self.folder.clone().or(beside).unwrap_or_default();
        let progress = Arc::new(Progress::default());
        let (shared, wake) = (progress.clone(), self.wake.clone());
        let thread = std::thread::spawn(move || {
            let saved = export(&clips, to, &folder, &shared);
            wake();
            saved
        });
        self.export = Some(Export { progress, thread });
    }

    fn follow_export(&mut self, ctx: &egui::Context) {
        let Some(export) = self.export.take_if(|export| export.thread.is_finished()) else {
            if self.export.is_some() {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
            return;
        };
        self.ended = Some(match export.thread.join() {
            Ok(Ok(saved)) => {
                for name in saved.damaged {
                    self.problems.push(format!(
                        "Parts of “{name}” couldn't be read, so the picture may stand still \
                         there. Check the new video before you delete the old one."
                    ));
                }
                Ended::Saved(saved.path)
            }
            Ok(Err(_)) if export.progress.is_cancelled() => Ended::Cancelled,
            Ok(Err(reason)) => Ended::Failed(reason),
            Err(_) => Ended::Failed("Something went wrong while exporting.".into()),
        });
    }

    /// Lets a running export clean up its unfinished file.
    fn close(&mut self) {
        if let Some(export) = self.export.take() {
            export.progress.cancel();
            let _ = export.thread.join();
        }
    }

    fn trim(&mut self, clip: usize, end: End, to: f64, done: bool) {
        if done {
            if let Some(draft) = self.draft.take() {
                self.change(|edit| {
                    *edit = draft;
                    None
                });
            }
            return;
        }
        let now = &self.edit.clips()[clip];
        let (start, finish) = match end {
            End::Start => (to, now.end),
            End::Finish => (now.start, to),
        };
        let mut draft = self.edit.clone();
        draft.trim(clip, start, finish);
        // Shows the picture at the end that is being dragged.
        self.playhead = match end {
            End::Start => draft.begins(clip),
            End::Finish => draft.begins(clip + 1) - INSIDE,
        };
        self.player = None;
        self.is_stale = true;
        self.draft = Some(draft);
    }

    /// egui moves the focus with the arrow keys. Here they move the playhead,
    /// except in menus, on the sliders and in the settings.
    fn take_arrows(&mut self, ctx: &egui::Context, input: &mut RawInput) {
        if self.settings.is_some() {
            return;
        }
        let focused = ctx.memory(|memory| memory.focused());
        let is_on_slider =
            focused.is_some() && [self.volume_id, self.brightness_id].contains(&focused);
        if Popup::is_any_open(ctx) || is_on_slider {
            return;
        }
        let is_cropping = self.cropping.is_some();
        input.events.retain(|event| match event {
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } if matches!(key, Key::ArrowLeft | Key::ArrowRight)
                || is_cropping && matches!(key, Key::ArrowUp | Key::ArrowDown) =>
            {
                self.arrows.push((*key, *modifiers));
                false
            }
            _ => true,
        });
    }

    fn update(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|i| {
            let files = i.raw.dropped_files.iter();
            files.map(|f| f.path().to_path_buf()).collect::<Vec<_>>()
        });
        self.follow_export(ctx);
        self.follow_update(ctx);
        // What is being exported stays what is shown.
        if self.export.is_none() {
            self.add(dropped);
        }
        if self.export.is_none() && self.draft.is_none() {
            self.collect();
        }
        self.contents.lanes.collect();
        self.show_new_pictures(ctx);
    }
}

type Change = fn(&mut Edit, f64) -> Option<f64>;

impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut RawInput) {
        self.take_arrows(ctx, input);
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.update(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.window(ui);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let folder = self.folder.as_ref().map(|f| f.display().to_string());
        storage.set_string(FOLDER_KEY, folder.unwrap_or_default());
        self.keys.save(storage);
        storage.set_string(THEME_KEY, "chosen".into());
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.close();
    }
}

/// The box around a message at the top.
fn notice(ui: &Ui, line: egui::Color32) -> egui::Frame {
    egui::Frame::new()
        .fill(look::colours(ui).surface)
        .stroke(egui::Stroke::new(1.0, line))
        .corner_radius(6)
        .inner_margin(Margin::symmetric(12, 6))
}

/// A message that can be closed, with what `more` adds. Says if it was closed.
fn message(
    ui: &mut Ui,
    (icon, colour): (Icon, egui::Color32),
    text: &str,
    more: impl FnOnce(&mut Ui),
) -> bool {
    // About two lines, so that the preview keeps its room.
    const HEIGHT: f32 = 36.0;
    let frame = notice(ui, colour).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.set_min_height(HEIGHT);
            ui.label(icon.text(16.0).color(colour));
            let layout = Layout::right_to_left(Align::Center);
            let is_closed = ui.with_layout(layout, |ui| {
                let is_closed = look::icon_button(ui, Icon::Remove, "Close").clicked();
                more(ui);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let area = egui::ScrollArea::vertical().max_height(HEIGHT);
                    let area = area.min_scrolled_height(HEIGHT);
                    area.show(ui, |ui| ui.add(egui::Label::new(text).wrap()));
                });
                is_closed
            });
            is_closed.inner
        })
    });
    frame.inner.inner
}

/// The type of the first video, until the user picks one.
fn type_to_use(picked: Option<FileType>, clips: &[Clip]) -> FileType {
    let of_first = || clips.first().map(|clip| FileType::of(&clip.source.path));
    picked.or_else(of_first).unwrap_or(FileType::Mp4)
}

/// A button that opens a menu.
fn menu_button(text: &str) -> Button<'_> {
    Button::new((text, Icon::Down.text(10.0))).min_size(vec2(0.0, look::HEIGHT))
}

fn show_in_folder(path: &Path) {
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new("explorer")
        .raw_arg(format!("/select,\"{}\"", path.display()))
        .spawn();
}

/// Leaves out the middle of a long path.
fn short_path(path: &Path, longest: usize) -> String {
    let parts: Vec<_> = path.components().collect();
    match (path.ancestors().last(), path.file_name()) {
        (Some(drive), Some(name)) => {
            let mut name = name.to_string_lossy().into_owned();
            if name.chars().count() > longest {
                name = name.chars().take(longest - 1).collect::<String>() + "…";
            }
            let between = if parts.len() > 3 { "…\\" } else { "" };
            format!("{}{between}{name}", drive.display())
        }
        _ => path.display().to_string(),
    }
}

/// Says that files dragged over the window can be dropped.
fn show_drop(ui: &Ui, window: egui::Rect) {
    let c = look::colours(ui);
    let layer = egui::LayerId::new(egui::Order::Foreground, Id::unique("drop"));
    let painter = ui.ctx().layer_painter(layer);
    painter.rect(
        window.shrink(8.0),
        8.0,
        c.surface.gamma_multiply(0.9),
        egui::Stroke::new(3.0, c.main),
        egui::StrokeKind::Inside,
    );
    let font = egui::FontId::proportional(24.0);
    let center = egui::Align2::CENTER_CENTER;
    painter.text(window.center(), center, "Drop to add", font, c.text);
}

#[cfg(test)]
#[path = "../tests/common/mod.rs"]
mod common;

#[cfg(test)]
mod tests;
