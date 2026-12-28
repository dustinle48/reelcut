//! Uses the window as a person would, without showing it.

use super::*;
use crate::common::{Look, PLAIN, clip as make_clip, folder};
use eframe::egui::accesskit::{NodeId, Role, Toggled};
use eframe::egui::{PointerButton, Pos2, Rect, pos2};
use std::time::Instant;

struct User {
    ctx: egui::Context,
    app: App,
    /// The name, place and state of everything a screen reader can find.
    things: Vec<Thing>,
    size: Vec2,
    /// Whether the app has asked to be closed.
    is_closing: bool,
}

struct Thing {
    id: NodeId,
    name: String,
    role: Role,
    place: Rect,
    enabled: bool,
    chosen: bool,
}

fn source(name: &str, seconds: f64) -> Source {
    Source {
        path: name.into(),
        width: 640,
        height: 360,
        fps: 30000,
        seconds,
        picture: 0,
        sound: None,
        mono: false,
    }
}

impl User {
    /// Opens the window with videos of 10 seconds, which don't exist as files.
    fn with(names: &[&str]) -> User {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let app = App::new(&ctx);
        let mut user = User {
            ctx,
            app,
            things: Vec::new(),
            size: vec2(1000.0, 700.0),
            is_closing: false,
        };
        for name in names {
            user.app.change(|edit| {
                edit.add(Arc::new(source(name, 10.0)));
                None
            });
        }
        user.wait();
        user
    }

    fn does(&mut self, events: Vec<Event>) {
        self.gets(RawInput {
            events,
            ..Default::default()
        });
    }

    fn gets(&mut self, mut input: RawInput) {
        input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, self.size));
        let ctx = self.ctx.clone();
        self.app.take_arrows(&ctx, &mut input);
        // What eframe does before the window is drawn.
        ctx.input_mut(|i| i.raw = input.clone());
        self.app.update(&ctx);
        let mut output = ctx.run_ui(input, |ui| self.app.window(ui));
        output.textures_delta.clear();
        let commands = output.viewport_output.values().flat_map(|v| &v.commands);
        self.is_closing |= commands
            .into_iter()
            .any(|command| *command == egui::ViewportCommand::Close);
        let Some(update) = output.platform_output.accesskit_update else {
            return;
        };
        let things = update.nodes.iter().filter_map(|(id, node)| {
            let b = node.bounds()?;
            Some(Thing {
                id: *id,
                name: node.label().or(node.value())?.to_string(),
                role: node.role(),
                place: Rect::from_min_max(
                    pos2(b.x0 as f32, b.y0 as f32),
                    pos2(b.x1 as f32, b.y1 as f32),
                ),
                enabled: !node.is_disabled(),
                chosen: node.toggled() == Some(Toggled::True) || node.is_selected() == Some(true),
            })
        });
        self.things = things.collect();
    }

    /// Lets the window draw what has changed.
    fn wait(&mut self) {
        self.does(vec![]);
        self.does(vec![]);
    }

    fn key(&mut self, modifiers: Modifiers, key: Key) {
        self.does(vec![Event::ModifiersChanged(modifiers)]);
        let event = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        };
        self.does(vec![event(true)]);
        self.does(vec![event(false)]);
        self.does(vec![Event::ModifiersChanged(Modifiers::NONE)]);
        self.wait();
    }

    fn press(&mut self, key: Key) {
        self.key(Modifiers::NONE, key);
    }

    #[track_caller]
    fn find(&self, name: &str) -> &Thing {
        let mut found = self
            .things
            .iter()
            .filter(|thing| thing.name.starts_with(name));
        // What can be used comes before the text that says the same.
        let control = found.clone().find(|thing| thing.role != Role::Label);
        control
            .or_else(|| found.next())
            .unwrap_or_else(|| panic!("there is no “{name}”"))
    }

    fn button(&mut self, at: Pos2, pressed: bool) {
        self.does(vec![Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }]);
    }

    fn click_at(&mut self, at: Pos2) {
        self.does(vec![Event::PointerMoved(at)]);
        self.button(at, true);
        self.button(at, false);
        self.wait();
    }

    #[track_caller]
    fn click(&mut self, name: &str) {
        let at = self.find(name).place.center();
        self.click_at(at);
    }

    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.hold(from, to);
        self.button(to, false);
        self.wait();
    }

    /// Drags without letting go.
    fn hold(&mut self, from: Pos2, to: Pos2) {
        self.does(vec![Event::PointerMoved(from)]);
        self.button(from, true);
        for step in 1..=4 {
            let at = from + (to - from) * step as f32 / 4.0;
            self.does(vec![Event::PointerMoved(at)]);
        }
        self.wait();
    }

    /// Where a time is on the timeline, halfway down the clips.
    fn at(&self, time: f64) -> Pos2 {
        let first = self.find_clip(0).place;
        let second = first.width() as f64 / self.app.edit.clips()[0].seconds();
        pos2(first.left() + (time * second) as f32, first.center().y)
    }

    fn find_clip(&self, clip: usize) -> &Thing {
        let id = timeline::clip_id(clip).accesskit_id();
        self.things.iter().find(|thing| thing.id == id).unwrap()
    }

    /// The clips as text, such as "a0-10 b2-5".
    fn clips(&self) -> String {
        let clips = self.app.edit.clips().iter().map(|clip| {
            let round = |time: f64| (time * 10.0).round() / 10.0;
            let name = timeline::file_name(clip);
            format!("{name}{}-{}", round(clip.start), round(clip.end))
        });
        clips.collect::<Vec<_>>().join(" ")
    }

    #[track_caller]
    fn assert_playhead(&self, expected: f64) {
        let playhead = self.app.playhead;
        assert!(
            (playhead - expected).abs() < 0.02,
            "{playhead}, not {expected}"
        );
    }
}

#[test]
fn cuts_with_the_keyboard() {
    let mut user = User::with(&["a", "b"]);
    user.app.seek(14.0);
    user.press(Key::Q);
    assert_eq!(user.clips(), "a0-10 b4-10");
    user.assert_playhead(10.0);
    user.app.seek(13.0);
    user.press(Key::W);
    assert_eq!(user.clips(), "a0-10 b4-7");
    user.press(Key::U);
    assert_eq!(user.clips(), "a0-10 b4-10");
    user.key(Modifiers::CTRL, Key::K);
    assert_eq!(user.clips(), "a0-10 b4-7 b7-10");
    user.press(Key::Delete);
    // The playhead was just before the split, so the piece before it is gone.
    assert_eq!(user.app.edit.clips().len(), 2);
    for expected in ["a0-10 b4-7 b7-10", "a0-10 b4-10", "a0-10 b4-7"] {
        user.key(Modifiers::CTRL, Key::Z);
        assert_eq!(user.clips(), expected);
    }
}

#[test]
fn holding_a_key_cuts_once() {
    let mut user = User::with(&["a", "b", "c"]);
    let event = Event::Key {
        key: Key::Delete,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    for _ in 0..3 {
        user.does(vec![event.clone()]);
    }
    assert_eq!(user.clips(), "b0-10 c0-10");
}

#[test]
fn arrows_move_the_playhead_and_clips() {
    let mut user = User::with(&["a", "b", "c"]);
    user.click("Undo");
    user.click("Undo");
    user.app.change(|edit| {
        edit.add(Arc::new(source("b", 10.0)));
        None
    });
    user.wait();
    user.press(Key::ArrowRight);
    user.assert_playhead(1.0 / 30.0);
    user.key(Modifiers::SHIFT, Key::ArrowRight);
    user.assert_playhead(31.0 / 30.0);
    user.press(Key::ArrowLeft);
    user.assert_playhead(1.0);
    user.key(Modifiers::CTRL, Key::ArrowRight);
    assert_eq!(user.clips(), "b0-10 a0-10");
    user.assert_playhead(11.0);
    user.key(Modifiers::CTRL, Key::ArrowRight);
    user.key(Modifiers::CTRL, Key::ArrowLeft);
    assert_eq!(user.clips(), "a0-10 b0-10");
}

#[test]
fn arrows_leave_the_focus_alone() {
    let mut user = User::with(&["a"]);
    user.press(Key::Tab);
    user.press(Key::Tab);
    let focused = user.ctx.memory(|memory| memory.focused());
    assert!(focused.is_some());
    user.press(Key::ArrowRight);
    assert_eq!(user.ctx.memory(|memory| memory.focused()), focused);
    user.assert_playhead(1.0 / 30.0);
}

#[test]
fn tab_goes_through_the_clips() {
    let mut user = User::with(&["a", "b", "c"]);
    let mut seen = Vec::new();
    for _ in 0..30 {
        user.press(Key::Tab);
        let focused = user.ctx.memory(|memory| memory.focused());
        if let Some(clip) = (0..3).find(|n| focused == Some(timeline::clip_id(*n))) {
            seen.push(clip);
            user.assert_playhead(clip as f64 * 10.0);
        }
    }
    assert_eq!(seen[..3], [0, 1, 2]);
}

fn volume(user: &User) -> u8 {
    user.app.volume.load(Ordering::Relaxed)
}

#[test]
fn changes_the_volume_with_the_mouse() {
    let mut user = User::with(&["a"]);
    user.size = vec2(760.0, 560.0);
    user.wait();
    assert_eq!(volume(&user), 100);
    let slider = user.find("Volume").place;
    assert!(
        slider.height() >= 32.0 && slider.right() <= 744.0,
        "{slider}"
    );
    user.drag(slider.right_center(), slider.center());
    assert_eq!(volume(&user), 50);
    user.click("Mute");
    assert_eq!(volume(&user), 0);
    user.click("Sound on");
    assert_eq!(volume(&user), 50, "as loud as before");
    // Dragging to the left end is the same as muting.
    user.drag(slider.center(), slider.left_center());
    assert_eq!(volume(&user), 0);
    user.click("Sound on");
    assert!(volume(&user) > 0);
}

#[test]
fn changes_the_volume_with_the_keyboard() {
    let mut user = User::with(&["a"]);
    let slider = user.find("Volume").id;
    for _ in 0..30 {
        user.press(Key::Tab);
        let focused = user.ctx.memory(|memory| memory.focused());
        if focused.map(|id| id.accesskit_id()) == Some(slider) {
            break;
        }
    }
    user.press(Key::ArrowLeft);
    user.press(Key::ArrowLeft);
    assert_eq!(volume(&user), 90);
    user.press(Key::ArrowRight);
    assert_eq!(volume(&user), 95);
    user.assert_playhead(0.0);
    // Past the brightness, which also uses the arrows.
    user.press(Key::Tab);
    user.press(Key::Tab);
    user.press(Key::ArrowRight);
    assert_eq!(volume(&user), 95);
    user.assert_playhead(1.0 / 30.0);
}

fn brightness(user: &User) -> Vec<i8> {
    let clips = user.app.edit.clips().iter();
    clips.map(|clip| clip.brightness).collect()
}

#[test]
fn brightens_the_clip_at_the_playhead() {
    let mut user = User::with(&["a", "b"]);
    user.size = vec2(760.0, 560.0);
    user.app.seek(12.0);
    user.wait();
    let slider = user.find("Brightness").place;
    let undo = user.find("Undo").place;
    assert!(slider.height() >= 32.0 && slider.top() > undo.bottom() + 80.0);
    user.app.is_stale = false;
    user.drag(slider.center(), slider.right_center());
    assert_eq!(brightness(&user), [0, 100]);
    user.assert_playhead(12.0);
    // However long the drag was, it is one change.
    user.click("Undo");
    assert_eq!(brightness(&user), [0, 0]);
    assert_eq!(user.clips(), "a0-10 b0-10");

    user.drag(slider.center(), slider.left_center());
    user.drag(slider.left_center(), slider.right_center());
    assert_eq!(brightness(&user), [0, 100]);
    user.key(Modifiers::CTRL, Key::Z);
    assert_eq!(brightness(&user), [0, -100], "two drags are two changes");
    user.app.seek(2.0);
    user.wait();
    user.drag(slider.center(), slider.right_center());
    assert_eq!(brightness(&user), [100, -100]);
}

#[test]
fn brightens_with_the_keyboard() {
    let mut user = User::with(&["a"]);
    let slider = user.find("Brightness").id;
    for _ in 0..30 {
        user.press(Key::Tab);
        let focused = user.ctx.memory(|memory| memory.focused());
        if focused.map(|id| id.accesskit_id()) == Some(slider) {
            break;
        }
    }
    user.press(Key::ArrowRight);
    user.press(Key::ArrowRight);
    assert_eq!(brightness(&user), [10]);
    user.assert_playhead(0.0);
    user.key(Modifiers::CTRL, Key::Z);
    assert_eq!(brightness(&user), [0]);
    // What follows an undo can be undone too.
    user.press(Key::ArrowLeft);
    user.key(Modifiers::CTRL, Key::Z);
    assert_eq!(brightness(&user), [0]);
    assert_eq!(user.clips(), "a0-10");
}

#[test]
fn focus_follows_a_moved_clip() {
    let mut user = User::with(&["a", "b"]);
    user.ctx
        .memory_mut(|m| m.request_focus(timeline::clip_id(0)));
    user.key(Modifiers::CTRL, Key::ArrowRight);
    let focused = user.ctx.memory(|memory| memory.focused());
    assert_eq!(focused, Some(timeline::clip_id(1)));
    assert_eq!(user.clips(), "b0-10 a0-10");
}

#[test]
fn space_plays_unless_a_button_is_chosen() {
    let silent = Look {
        sound: false,
        ..PLAIN
    };
    let video = make_clip("silent-4s.mp4", &silent, 4);
    let mut user = User::with(&[]);
    user.app.add([video]);
    let started = Instant::now();
    while user.app.edit.clips().is_empty() {
        assert!(started.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(10));
        user.wait();
    }
    user.wait();
    user.press(Key::Space);
    assert!(user.app.player.is_some());
    while user.app.playhead < 0.3 {
        assert!(started.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(10));
        user.wait();
    }
    user.press(Key::Space);
    assert!(user.app.player.is_none());

    // Clicking a button with the mouse must not make Space press it again.
    user.click("Split");
    assert_eq!(user.app.edit.clips().len(), 2);
    user.press(Key::Space);
    assert!(user.app.player.is_some());
    user.press(Key::Space);

    // Focus "Undo", which is after "Add videos".
    user.ctx.memory_mut(|memory| memory.stop_text_input());
    user.press(Key::Tab);
    user.press(Key::Tab);
    user.press(Key::Space);
    assert!(user.app.player.is_none());
    assert_eq!(user.app.edit.clips().len(), 1);
}

#[test]
fn clicking_moves_the_playhead_and_the_razor_splits() {
    let mut user = User::with(&["a", "b"]);
    user.click_at(user.at(13.0));
    user.assert_playhead(13.0);
    user.press(Key::C);
    assert!(user.find("Razor").chosen);
    user.click_at(user.at(4.0));
    assert_eq!(user.clips(), "a0-4 a4-10 b0-10");
    user.assert_playhead(4.0);
    user.press(Key::V);
    user.click_at(user.at(2.0));
    assert_eq!(user.app.edit.clips().len(), 3);
}

#[test]
fn dragging_an_end_is_one_step() {
    let mut user = User::with(&["a", "b"]);
    let (end, to) = (
        user.at(10.0) - vec2(3.0, 0.0),
        user.at(6.0) - vec2(3.0, 0.0),
    );
    user.hold(end, to);
    assert_eq!(
        user.clips(),
        "a0-10 b0-10",
        "not changed before it is let go"
    );
    user.assert_playhead(6.0);
    let shown = user.app.draft.as_ref().unwrap();
    assert!((shown.clips()[0].end - 6.0).abs() < 0.05);
    user.button(to, false);
    user.wait();
    assert_eq!(user.clips(), "a0-6 b0-10");
    // Back out again, further than the video goes.
    let end = user.at(6.0) - vec2(3.0, 0.0);
    user.drag(end, end + vec2(900.0, 0.0));
    assert_eq!(user.clips(), "a0-10 b0-10");
    user.key(Modifiers::CTRL, Key::Z);
    assert_eq!(user.clips(), "a0-6 b0-10");
    user.key(Modifiers::CTRL, Key::Z);
    assert_eq!(user.clips(), "a0-10 b0-10");
}

#[test]
fn dragging_the_start_follows_the_pointer() {
    let mut user = User::with(&["a", "b"]);
    let start = user.at(10.0) + vec2(3.0, 0.0);
    let to = user.at(14.0) + vec2(3.0, 0.0);
    user.hold(start, to);
    let shown = user.find_clip(1).place.left();
    assert!(
        (shown - to.x).abs() < 6.0,
        "{shown}, the pointer is at {}",
        to.x
    );
    user.button(to, false);
    user.wait();
    assert_eq!(user.clips(), "a0-10 b4-10");
    user.assert_playhead(10.0);
}

#[test]
fn clicking_an_end_changes_nothing() {
    let mut user = User::with(&["a"]);
    user.click_at(user.at(0.0) + vec2(3.0, 0.0));
    assert_eq!(user.clips(), "a0-10");
    user.key(Modifiers::CTRL, Key::Z);
    assert_eq!(user.clips(), "", "only adding it is left to undo");
}

#[test]
fn dragging_a_clip_moves_it() {
    let mut user = User::with(&["a", "b", "c"]);
    user.drag(user.at(3.0), user.at(27.0));
    assert_eq!(user.clips(), "b0-10 c0-10 a0-10");
    user.drag(user.at(25.0), user.at(12.0));
    assert_eq!(user.clips(), "b0-10 a0-10 c0-10");
    user.drag(user.at(5.0), user.at(8.0));
    assert_eq!(user.clips(), "b0-10 a0-10 c0-10");
}

#[test]
fn dragging_the_ruler_moves_the_playhead() {
    let mut user = User::with(&["a", "b"]);
    let ruler =
        |time: f64, user: &User| pos2(user.at(time).x, user.find_clip(0).place.top() - 20.0);
    user.drag(ruler(2.0, &user), ruler(15.0, &user));
    user.assert_playhead(15.0);
}

#[test]
fn buttons_do_what_they_say() {
    let mut user = User::with(&["a", "b"]);
    assert!(!user.find("Uncut").enabled);
    assert!(!user.find("Cut before").enabled);
    user.app.seek(4.0);
    user.wait();
    user.click("Cut before");
    assert_eq!(user.clips(), "a4-10 b0-10");
    assert!(user.find("Uncut").enabled);
    user.click("Uncut");
    assert_eq!(user.clips(), "a0-10 b0-10");
    user.click("Delete");
    assert_eq!(user.clips(), "b0-10");
    user.click("Undo");
    assert_eq!(user.clips(), "a0-10 b0-10");
    let clip = user.find("b, clip 2 of 2");
    assert_eq!(clip.role, Role::Button);
}

#[test]
fn everything_deleted_can_come_back() {
    let mut user = User::with(&["a"]);
    user.click("Delete");
    assert_eq!(user.clips(), "");
    user.find("Choose videos");
    user.click("Undo");
    assert_eq!(user.clips(), "a0-10");
}

#[test]
fn zoom_buttons_keep_the_playhead_in_view() {
    let mut user = User::with(&["a", "b"]);
    user.app.seek(18.0);
    user.wait();
    for _ in 0..8 {
        user.click("Zoom in");
    }
    assert_eq!(user.app.view.seconds, 1.0);
    let view = user.app.view;
    assert!(view.from <= 18.0 && view.from + view.seconds >= 18.0);
    user.click("Fit");
    assert_eq!(user.app.view.seconds, 20.0);
}

#[test]
fn a_file_that_cannot_be_opened_is_named() {
    let folder = folder("a_file_that_cannot_be_opened_is_named");
    let text = folder.join("letter.mp4");
    std::fs::write(&text, "Dear reader").unwrap();
    let first = make_clip("plain-4s.mp4", &PLAIN, 4);
    let second = make_clip("plain-10s.mp4", &PLAIN, 10);
    let mut user = User::with(&[]);
    user.app.add([first, text, second]);
    let started = Instant::now();
    while user.app.opening > 0 {
        assert!(started.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(10));
        user.wait();
    }
    assert_eq!(user.clips(), "plain-4s.mp40-4 plain-10s.mp40-10");
    user.wait();
    user.find("“letter.mp4”");
    user.click("Close");
    assert!(user.app.problems.is_empty());
}

#[test]
fn rotates_with_button_and_key() {
    let mut user = User::with(&["a", "b"]);
    user.app.seek(15.0);
    user.wait();
    user.click("Rotate");
    user.press(Key::R);
    let turns = |user: &User| [0, 1].map(|n| user.app.edit.clips()[n].turns);
    assert_eq!(turns(&user), [0, 2]);
    user.assert_playhead(15.0);
    user.click("Undo");
    assert_eq!(turns(&user), [0, 1]);
}

fn crop_of(user: &User, clip: usize) -> Option<[f64; 4]> {
    let crop = user.app.edit.clips()[clip].crop?;
    let shares = [crop.x, crop.y, crop.width, crop.height];
    Some(shares.map(|share| (share * 100.0).round() / 100.0))
}

#[test]
fn crops_with_the_mouse() {
    let mut user = User::with(&["a", "b"]);
    user.app.seek(15.0);
    user.wait();
    user.click("Crop");
    for hidden in ["Play", "Delete", "Undo", "Add videos", "a, clip"] {
        let found = user
            .things
            .iter()
            .any(|thing| thing.name.starts_with(hidden));
        assert!(!found, "{hidden}");
    }
    let whole = user.find("Crop box").place;
    let at = |x: f32, y: f32| whole.min + whole.size() * vec2(x, y);
    // The left edge, and then a corner from a little outside of the box.
    user.drag(at(0.0, 0.5), at(0.5, 0.7));
    user.drag(
        at(1.0, 1.0) + vec2(10.0, 10.0),
        at(0.9, 0.8) + vec2(10.0, 10.0),
    );
    user.drag(at(0.7, 0.4), at(0.6, 0.5));
    assert_eq!(crop_of(&user, 1), None, "not changed before Done");
    user.click("Done");
    assert_eq!(crop_of(&user, 1), Some([0.4, 0.1, 0.4, 0.8]));
    assert_eq!(crop_of(&user, 0), None);
    user.assert_playhead(15.0);

    user.click("Crop");
    user.click("Reset");
    user.click("Cancel");
    assert_eq!(crop_of(&user, 1), Some([0.4, 0.1, 0.4, 0.8]));
    user.click("Crop");
    user.click("Reset");
    user.click("Done");
    assert_eq!(crop_of(&user, 1), None);
    user.click("Undo");
    assert_eq!(crop_of(&user, 1), Some([0.4, 0.1, 0.4, 0.8]));
    user.click("Undo");
    assert_eq!(crop_of(&user, 1), None);
}

#[test]
fn crops_with_the_keyboard() {
    let mut user = User::with(&["a"]);
    user.click("Crop");
    // The video has 640 by 360 pixels.
    for _ in 0..64 {
        user.key(Modifiers::SHIFT, Key::ArrowLeft);
    }
    for _ in 0..36 {
        user.key(Modifiers::SHIFT, Key::ArrowUp);
    }
    for _ in 0..32 {
        user.press(Key::ArrowRight);
    }
    for _ in 0..18 {
        user.press(Key::ArrowDown);
    }
    user.press(Key::Enter);
    assert_eq!(crop_of(&user, 0), Some([0.05, 0.05, 0.9, 0.9]));
    user.assert_playhead(0.0);

    user.click("Crop");
    user.press(Key::ArrowLeft);
    user.press(Key::Delete);
    user.press(Key::Escape);
    assert_eq!(crop_of(&user, 0), Some([0.05, 0.05, 0.9, 0.9]));
    assert_eq!(user.clips(), "a0-10");
    user.find("Play");
}

#[test]
fn enter_on_a_button_presses_only_that() {
    let mut user = User::with(&["a"]);
    user.click("Crop");
    user.key(Modifiers::SHIFT, Key::ArrowLeft);
    while !{
        let focused = user.ctx.memory(|memory| memory.focused());
        focused.is_some_and(|id| id.accesskit_id() == user.find("Cancel").id)
    } {
        user.press(Key::Tab);
    }
    user.press(Key::Enter);
    assert_eq!(crop_of(&user, 0), None);
    user.find("Play");
}

#[test]
fn the_type_follows_the_first_video() {
    let clips = |names: &[&str]| User::with(names).app.edit.clips().to_vec();
    let mut edit = Edit::default();
    for name in ["a.mov", "b.mkv"] {
        edit.add(Arc::new(source(name, 10.0)));
    }
    assert_eq!(type_to_use(None, edit.clips()), FileType::Mov);
    edit.move_to(1, 0);
    assert_eq!(type_to_use(None, edit.clips()), FileType::Mkv);
    let picked = Some(FileType::WebM);
    assert_eq!(type_to_use(picked, edit.clips()), FileType::WebM);
    for name in ["a.m4v", "a.3gp"] {
        assert_eq!(type_to_use(None, &clips(&[name])), FileType::Mp4);
    }
}

/// Opens the window with one real video, in a folder of its own.
fn with_video(test: &str, name: &str, seconds: u32) -> (User, PathBuf) {
    let folder = folder(test);
    let video = folder.join(name);
    let made = make_clip(&format!("plain-{seconds}s.mp4"), &PLAIN, seconds);
    std::fs::copy(made, &video).unwrap();
    let mut user = User::with(&[]);
    user.app.add([video]);
    user.wait_until(|user| !user.app.edit.clips().is_empty());
    user.wait();
    (user, folder)
}

impl User {
    #[track_caller]
    fn wait_until(&mut self, done: impl Fn(&User) -> bool) {
        let started = Instant::now();
        while !done(self) {
            assert!(started.elapsed() < Duration::from_secs(20), "took too long");
            std::thread::sleep(Duration::from_millis(5));
            self.wait();
        }
    }

    fn has(&self, name: &str) -> bool {
        self.things.iter().any(|thing| thing.name.starts_with(name))
    }
}

fn names(folder: &std::path::Path) -> Vec<String> {
    let files = std::fs::read_dir(folder).unwrap();
    let names = files.map(|file| file.unwrap().file_name().into_string().unwrap());
    let mut names: Vec<_> = names.collect();
    names.sort();
    names
}

#[test]
fn exports_next_to_the_first_video() {
    let (mut user, folder) = with_video("exports_next_to_the_first_video", "x.mp4", 4);
    user.click("Type: MP4");
    user.click("MKV");
    assert!(user.has("Type: MKV"));
    user.click("Export");
    user.wait_until(|user| user.has("Saved"));
    user.find("Saved “x_edited.mkv”");
    user.find("Open folder");
    assert_eq!(names(&folder), ["x.mp4", "x_edited.mkv"]);
    // The message belongs to what was exported, not to what comes after.
    user.press(Key::R);
    assert!(!user.has("Saved"));
}

#[test]
fn exports_to_a_chosen_folder() {
    let (mut user, folder) = with_video("exports_to_a_chosen_folder", "x.mp4", 4);
    let other = common::folder("exports_to_a_chosen_folder_2");
    user.app.folder = Some(other.clone());
    user.wait();
    user.click("Save to: C");
    user.click("Next to first video");
    assert_eq!(user.app.folder, None);
    user.app.folder = Some(other.clone());
    user.wait();
    user.click("Export");
    user.wait_until(|user| user.has("Saved"));
    assert_eq!(names(&folder), ["x.mp4"]);
    assert_eq!(names(&other), ["x_edited.mp4"]);

    user.app.folder = Some(other.join("gone"));
    user.wait();
    user.click("Export");
    user.wait_until(|user| user.has("Can't save in"));
}

#[test]
fn nothing_can_be_changed_during_an_export() {
    let (mut user, folder) = with_video("nothing_can_be_changed", "x.webm", 10);
    let before = user.clips();
    user.app.seek(5.0);
    user.wait();
    user.click("Export");
    assert!(user.has("Exporting"));
    for locked in ["Split", "Rotate", "Delete", "Add videos", "Play"] {
        assert!(!user.find(locked).enabled, "{locked}");
    }
    for key in [Key::Q, Key::Delete, Key::R] {
        user.press(key);
    }
    user.click("Split");
    user.click("Cancel");
    user.wait_until(|user| !user.has("Exporting"));
    assert!(user.has("Export was cancelled"));
    assert_eq!(user.clips(), before);
    assert_eq!(names(&folder), ["x.webm"]);
    assert!(user.find("Split").enabled);
}

#[test]
fn closing_during_an_export_leaves_nothing() {
    let (mut user, folder) = with_video("closing_during_an_export", "x.webm", 10);
    user.click("Export");
    user.wait_until(|_| names(&folder).len() > 1);
    user.app.close();
    assert_eq!(names(&folder), ["x.webm"]);
}

#[derive(Debug)]
struct Dropped(PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        unreachable!("the app opens the file itself")
    }
}

#[test]
fn no_video_is_added_during_an_export() {
    let (mut user, folder) = with_video("no_video_is_added_during_an_export", "x.webm", 10);
    let other = make_clip("plain-4s.mp4", &PLAIN, 4);
    let drop = || RawInput {
        dropped_files: vec![Arc::new(Dropped(other.clone()))],
        ..Default::default()
    };
    // One is still being opened when the export starts, one comes later.
    user.app.add([other.clone()]);
    user.app.start_export();
    user.gets(drop());
    std::thread::sleep(Duration::from_millis(500));
    user.wait();
    assert!(user.has("Exporting"));
    assert_eq!(user.clips(), "x.webm0-10");
    user.click("Cancel");
    user.wait_until(|user| !user.has("Exporting"));
    user.wait_until(|user| user.app.opening == 0);
    assert_eq!(user.clips(), "x.webm0-10 plain-4s.mp40-4");
    user.find("Export was cancelled");
    assert_eq!(names(&folder), ["x.webm"]);

    user.gets(drop());
    user.wait_until(|user| user.app.edit.clips().len() == 3);
}

/// A download that ends with this.
fn loading(result: Result<PathBuf, String>) -> Option<Updating> {
    let thread = std::thread::spawn(move || result);
    while !thread.is_finished() {
        std::thread::sleep(Duration::from_millis(5));
    }
    Some(Updating::Loading(Update::default(), thread))
}

/// A program that does nothing, in place of the installer.
fn installer() -> PathBuf {
    "C:\\Windows\\System32\\rundll32.exe".into()
}

#[test]
fn an_update_is_offered_and_can_wait() {
    let mut user = User::with(&[]);
    user.app.updating = Some(Updating::Offered(Update::default()));
    user.wait();
    assert!(user.has("Version") && user.find("Update").enabled);
    user.click("Not now");
    assert!(!user.has("Version") && !user.is_closing);
}

#[test]
fn an_update_is_installed_after_the_download() {
    let mut user = User::with(&[]);
    user.app.updating = loading(Ok(installer()));
    user.wait();
    assert!(user.is_closing);
}

#[test]
fn an_update_never_loses_an_edit_without_asking() {
    let mut user = User::with(&["a"]);
    user.app.updating = loading(Ok(installer()));
    user.wait();
    assert!(!user.is_closing);
    assert!(user.has("Reelcut closes to install") && user.has("Not now"));
    user.click("Install now");
    assert!(user.is_closing);
}

#[test]
fn a_failed_update_is_reported_and_can_be_tried_again() {
    let mut user = User::with(&[]);
    user.app.updating = loading(Err("The update couldn't be downloaded.".into()));
    user.wait();
    assert!(user.has("The update couldn't") && user.has("Update"));
    let missing = folder("a_failed_update").join("missing.exe");
    user.app.updating = loading(Ok(missing));
    user.wait();
    assert!(!user.is_closing);
    assert!(user.app.problems[1].contains("couldn't be installed"));
}

#[test]
fn many_problems_leave_room_for_the_rest() {
    let mut user = User::with(&["a", "b"]);
    user.size = vec2(760.0, 560.0);
    user.wait();
    let before = user.find("Preview").place.height();
    let name = "A very long name of a file from a phone ".repeat(5);
    let problem = format!("“{name}.mp4”: This isn't a video the app can open.");
    user.app.problems = vec![problem; 6];
    user.wait();
    let after = user.find("Preview").place.height();
    assert!(before - after < 64.0, "{before} to {after}");
    assert!(user.find("Export").place.bottom() < 560.0);
    user.click("Close");
    assert!(user.app.problems.is_empty());
}

#[test]
fn clips_say_what_they_are() {
    let mut user = User::with(&["a", "b"]);
    assert_eq!(user.find_clip(1).name, "b, clip 2 of 2, 0:10.0 long");
    user.app.seek(13.0);
    user.press(Key::Q);
    let cut = "b, clip 2 of 2, 0:07.0 long, cut at the start";
    assert_eq!(user.find_clip(1).name, cut);
    user.app.seek(15.0);
    user.press(Key::W);
    let cut = "b, clip 2 of 2, 0:05.0 long, cut at the start, cut at the end";
    assert_eq!(user.find_clip(1).name, cut);

    // Names are shortened on narrow clips, so pointing at one shows all of it.
    let at = user.find_clip(0).place.center_top() + vec2(0.0, 10.0);
    user.does(vec![Event::PointerMoved(at)]);
    let started = Instant::now();
    while !user.has("a\n0:10.0 long") {
        assert!(started.elapsed() < Duration::from_secs(5), "no hint");
        std::thread::sleep(Duration::from_millis(50));
        user.wait();
    }
}

#[test]
fn the_scroll_bar_is_easy_to_hit() {
    let mut user = User::with(&["a", "b", "c", "d"]);
    user.app.view.seconds = 10.0;
    user.wait();
    let clips = user.find_clip(0).place;
    let at = |share: f32, down: f32| pos2(clips.left() + share * 968.0, clips.bottom() + down);
    for down in [1.0, 31.0] {
        user.app.view.from = 0.0;
        user.wait();
        // A click brings its place to the middle, and dragging goes on from there.
        user.click_at(at(0.5, down));
        let from = user.app.view.from;
        assert!((from - 15.0).abs() < 1.0, "{down}: {from}");
        user.drag(at(0.5, down), at(0.25, down));
        let from = user.app.view.from;
        assert!((from - 5.0).abs() < 1.0, "{down}: {from}");
    }
    assert!(clips.bottom() + 32.0 <= user.size.y);
}

#[test]
fn crop_edges_are_easy_to_hit() {
    let mut user = User::with(&["a"]);
    user.click("Crop");
    let whole = user.find("Crop box").place;
    let at = |x: f32, y: f32| whole.min + whole.size() * vec2(x, y);
    // From 15 points outside and inside.
    let away = vec2(0.0, 15.0);
    user.drag(at(0.5, 0.0) - away, at(0.5, 0.2) - away);
    user.drag(at(0.5, 1.0) - away, at(0.5, 0.8) - away);
    user.click("Done");
    assert_eq!(crop_of(&user, 0), Some([0.0, 0.2, 1.0, 0.6]));
}

#[test]
fn everything_can_be_reached_with_tab() {
    let mut user = User::with(&["a.mov", "b.mov"]);
    user.app.seek(13.0);
    user.press(Key::Q);
    user.app.seek(15.0);
    user.click("Zoom in");
    let mut reached = Vec::new();
    for _ in 0..40 {
        user.press(Key::Tab);
        let focused = user.ctx.memory(|memory| memory.focused());
        let id = focused.expect("something has the focus").accesskit_id();
        let thing = user.things.iter().find(|thing| thing.id == id);
        reached.push(thing.expect("it has a name").name.clone());
    }
    for name in [
        "Add videos",
        "Undo",
        "Settings",
        "Brightness",
        "Rotate",
        "Crop",
        "Back one picture",
        "Play",
        "Forward one picture",
        "Mute",
        "Volume",
        "Cut before",
        "Split",
        "Cut after",
        "Uncut",
        "Delete",
        "Zoom in",
        "Zoom out",
        "Fit",
        "Select",
        "Razor",
        "a.mov",
        "b.mov",
        "Save to",
        "Type",
        "Export",
    ] {
        let is_reached = reached.iter().any(|thing| thing.starts_with(name));
        assert!(is_reached, "{name}: {reached:#?}");
    }
}

/// In every state, and also in the smallest window.
#[test]
fn everything_has_its_own_place() {
    let name = "a video from the summer holidays with a long name.mov";
    type State = (&'static str, fn(&mut App));
    let states: [State; 6] = [
        ("editing", |_| {}),
        ("opening", |app| app.opening = 12),
        ("saved", |app| {
            app.ended = Some(Ended::Saved("a video from the summer_edited.mov".into()));
        }),
        ("failed", |app| {
            app.ended = Some(Ended::Failed("There isn't enough room. ".repeat(4)));
        }),
        ("problem", |app| {
            app.problems.push("“b”: it can't be read".into())
        }),
        ("folder", |app| {
            app.folder = Some("C:\\Videos\\Family\\Summer holidays in the mountains".into());
        }),
    ];
    for size in [
        vec2(760.0, 560.0),
        vec2(1000.0, 700.0),
        vec2(1920.0, 1040.0),
    ] {
        for (state, set) in &states {
            let mut user = User::with(&[name, "b", "c"]);
            user.size = size;
            user.app.edit.brighten(0, 100, false);
            set(&mut user.app);
            user.wait();
            let window = Rect::from_min_size(Pos2::ZERO, size);
            // Nothing in the panel is cut off at its bottom.
            let panel = user.find("Delete").place.top() - 24.0;
            for name in ["Rotate", "Crop"] {
                let bottom = user.find(name).place.bottom();
                assert!(bottom <= panel, "{state}, {size}: {name} {bottom} {panel}");
            }
            let is_clip = |thing: &Thing| thing.name.contains(", clip ");
            let controls = user.things.iter().filter(|thing| {
                matches!(thing.role, Role::Button | Role::Slider | Role::RadioButton)
                    && !is_clip(thing)
            });
            let controls: Vec<_> = controls.collect();
            assert!(controls.len() > 15, "{state}, {size}: {}", controls.len());
            for (n, one) in controls.iter().enumerate() {
                let name = &one.name;
                assert!(window.contains_rect(one.place), "{state}, {size}: {name}");
                assert!(one.place.height() >= 31.9, "{state}, {size}: {name}");
                for other in &controls[n + 1..] {
                    let both = one.place.intersect(other.place);
                    let is_apart = both.width() <= 0.5 || both.height() <= 0.5;
                    assert!(is_apart, "{state}, {size}: {name} and {}", other.name);
                }
            }
        }
    }
}

#[test]
fn hints_on_clips_stay_out_of_the_way() {
    let mut user = User::with(&["a", "b"]);
    let clip = user.find_clip(1).place;
    let mut hint_at = |down: f32| {
        user.does(vec![Event::PointerMoved(
            clip.center_top() + vec2(0.0, down),
        )]);
        for _ in 0..60 {
            user.wait();
        }
        user.things
            .iter()
            .any(|t| t.name.contains("Drag it to move"))
    };
    assert!(hint_at(10.0), "on its name");
    assert!(!hint_at(50.0), "on its pictures");
}

#[test]
fn the_picture_gets_most_of_the_room() {
    for (size, least) in [(vec2(760.0, 560.0), 190.0), (vec2(1000.0, 700.0), 320.0)] {
        let mut user = User::with(&["a"]);
        user.size = size;
        user.wait();
        let height = user.find("Preview").place.height();
        assert!(height >= least, "{size}: {height}");
    }
}

#[test]
fn the_settings_open_and_close() {
    for close in ["Done", "Esc"] {
        let mut user = User::with(&["a"]);
        user.click("Settings");
        assert!(user.has("Theme") && !user.has("Export"));
        // The hot keys are off here.
        user.press(Key::Delete);
        assert_eq!(user.clips(), "a0-10");
        match close {
            "Done" => user.click("Done"),
            _ => user.press(Key::Escape),
        }
        assert!(!user.has("Theme") && user.has("Export"), "{close}");
    }
    let mut user = User::with(&[]);
    user.click("Settings");
    assert!(user.has("Theme"));
}

#[test]
fn the_theme_can_be_chosen() {
    use egui::ThemePreference as Theme;
    let mut user = User::with(&[]);
    user.click("Settings");
    assert!(user.find("Same as Windows").chosen);
    for (name, theme) in [
        ("Dark", Theme::Dark),
        ("Light", Theme::Light),
        ("Same as Windows", Theme::System),
    ] {
        user.click(name);
        assert!(user.find(name).chosen);
        assert_eq!(user.ctx.options(|o| o.theme_preference), theme);
    }
}

#[test]
fn a_hot_key_can_be_changed() {
    let mut user = User::with(&["a"]);
    user.click("Settings");
    user.click("Split: Ctrl+K");
    assert!(user.has("Press a key"));
    user.press(Key::S);
    assert!(user.has("Split: S") && !user.has("Press a key"));
    user.click("Done");
    user.app.seek(5.0);
    user.key(Modifiers::CTRL, Key::K);
    assert_eq!(user.clips(), "a0-10");
    user.press(Key::S);
    assert_eq!(user.clips(), "a0-5 a5-10");
    user.click("Settings");
    user.click("Original keys");
    assert!(user.has("Split: Ctrl+K"));
}

#[test]
fn a_hot_key_that_is_taken_is_swapped() {
    let mut user = User::with(&["a"]);
    user.click("Settings");
    user.click("Cut before: Q");
    user.press(Key::W);
    assert!(user.has("Cut before: W") && user.has("Cut after: Q"));
    assert!(user.has("“Cut after” now has Q"));
    // Also in the smallest window, everything can be seen.
    user.size = vec2(760.0, 560.0);
    user.wait();
    assert!(user.find("Original keys").place.bottom() <= 544.0);
}

#[test]
fn a_hot_key_can_be_changed_with_the_keyboard() {
    let mut user = User::with(&["a"]);
    user.click("Settings");
    let razor = user.find("Razor: C").id;
    user.ctx.memory_mut(|m| m.request_focus(egui::Id::NULL));
    for _ in 0..40 {
        user.press(Key::Tab);
        let focused = user.ctx.memory(|memory| memory.focused());
        if focused.map(|id| id.accesskit_id()) == Some(razor) {
            break;
        }
    }
    // The key that starts it isn't the answer, and some can't be used.
    user.press(Key::Enter);
    for key in [Key::Tab, Key::ArrowDown, Key::Enter] {
        user.press(key);
        assert!(user.has("Press a key"), "{key:?}");
        assert!(user.has("Reelcut can't use"), "{key:?}");
    }
    // Pressed on the way to Ctrl+Shift+R.
    user.press(Key::ControlLeft);
    user.key(Modifiers::CTRL | Modifiers::SHIFT, Key::R);
    assert!(user.has("Razor: Ctrl+Shift+R") && !user.has("Reelcut can't use"));
    // Space would press the button again.
    user.press(Key::Enter);
    user.press(Key::Space);
    assert!(user.has("Razor: Space") && !user.has("Press a key"));
    // Esc leaves the key as it is, and the settings open.
    user.press(Key::Enter);
    user.press(Key::Escape);
    assert!(user.has("Razor: Space") && !user.has("Press a key"));
}

#[test]
fn a_hot_key_needs_exactly_its_keys() {
    let mut user = User::with(&["a"]);
    user.app.seek(5.0);
    for modifiers in [Modifiers::SHIFT, Modifiers::CTRL, Modifiers::ALT] {
        user.key(modifiers, Key::Q);
        assert_eq!(user.clips(), "a0-10", "{modifiers:?}");
    }
}

#[test]
fn looks_for_a_newer_version_when_asked() {
    let looked = |result: Result<Option<Update>, String>| {
        let mut user = User::with(&[]);
        user.app.is_installed = true;
        user.click("Settings");
        assert!(user.has(concat!("Reelcut ", env!("CARGO_PKG_VERSION"))));
        assert!(user.find("Check for a newer").enabled);
        let thread = std::thread::spawn(move || result);
        while !thread.is_finished() {
            std::thread::sleep(Duration::from_millis(5));
        }
        user.app.looking = Some(thread);
        user.wait();
        user
    };
    assert!(looked(Ok(None)).has("You have the newest version."));
    assert!(looked(Err("GitHub couldn't be reached.".into())).has("GitHub couldn't"));
    let mut user = looked(Ok(Some(Update::default())));
    assert!(user.has("Version") && user.find("Update").enabled);
    assert!(!user.find("Check for a newer").enabled);
    user.click("Not now");
    assert!(user.find("Check for a newer").enabled);

    // A copy that wasn't installed can't be updated.
    let mut user = User::with(&[]);
    user.click("Settings");
    assert!(!user.find("Check for a newer").enabled);
}

#[test]
fn picks_the_type_with_the_keyboard() {
    let mut user = User::with(&["a.mov"]);
    let focused = |user: &User| {
        let id = user.ctx.memory(|memory| memory.focused())?.accesskit_id();
        let thing = user.things.iter().find(|thing| thing.id == id)?;
        Some(thing.name.clone())
    };
    for (key, name) in [(Key::Enter, "Type: "), (Key::Space, "WebM")] {
        for _ in 0..40 {
            if focused(&user).is_some_and(|now| now.starts_with(name)) {
                break;
            }
            user.press(Key::Tab);
        }
        assert!(
            focused(&user).is_some_and(|now| now.starts_with(name)),
            "{name}"
        );
        user.press(key);
    }
    user.find("Type: WebM");
    assert!(!user.has("AVI"), "the menu is closed");
}

#[test]
fn keys_wait_while_an_end_is_dragged() {
    for (key, modifiers) in [(Key::Z, Modifiers::CTRL), (Key::Delete, Modifiers::NONE)] {
        let mut user = User::with(&["a", "b"]);
        user.app.seek(15.0);
        user.wait();
        let (from, to) = (user.at(19.95), user.at(18.0));
        user.hold(from, to);
        user.key(modifiers, key);
        user.does(vec![Event::PointerMoved(user.at(17.0))]);
        user.does(vec![Event::PointerMoved(user.at(16.0))]);
        user.button(user.at(16.0), false);
        user.wait();
        assert!(user.clips().starts_with("a0-10 b0-6"), "{}", user.clips());
        user.press(Key::Delete);
        assert_eq!(user.app.edit.clips().len(), 1);
    }
}

#[test]
fn a_video_that_arrives_during_a_drag_is_kept() {
    let mut user = User::with(&["a", "b"]);
    let to = user.at(18.0);
    user.hold(user.at(19.95), to);
    user.app.add([make_clip("plain-4s.mp4", &PLAIN, 4)]);
    std::thread::sleep(Duration::from_millis(500));
    user.button(to, false);
    user.wait_until(|user| user.app.opening == 0);
    assert_eq!(user.app.edit.clips().len(), 3);
}

/// That is "redo" elsewhere, so it must not take back even more.
#[test]
fn shift_does_not_undo() {
    let mut user = User::with(&["a", "b"]);
    user.key(Modifiers::CTRL | Modifiers::SHIFT, Key::Z);
    assert_eq!(user.clips(), "a0-10 b0-10");
    user.key(Modifiers::CTRL, Key::Z);
    assert_eq!(user.clips(), "a0-10");
}

#[test]
fn says_when_a_video_was_damaged() {
    let (mut user, _) = with_video("says_when_a_video_was_damaged", "x.mp4", 4);
    let video = user.app.edit.clips()[0].source.path.clone();
    let bytes = std::fs::read(&video).unwrap();
    // The index of these files is at their end, so damage the middle.
    let mut damaged = bytes.clone();
    let third = bytes.len() / 3;
    damaged[third..2 * third].fill(0);
    std::fs::write(&video, damaged).unwrap();
    user.click("Export");
    user.wait_until(|user| user.has("Saved"));
    user.find("Parts of “x.mp4” couldn't be read");
}
