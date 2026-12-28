//! The timeline: a ruler with the playhead, and the clips under it.

use crate::look::{self, Colours};
use eframe::egui::{
    CursorIcon, FontId, Id, Key, Painter, Pos2, Rect, Response, Role, Sense, Shape, Stroke,
    StrokeKind, TextStyle, TextWrapMode, Ui, UiBuilder, WidgetInfo, WidgetText, pos2, vec2,
};
use reelcut::edit::{Clip, Edit, End};

const RULER: f32 = 32.0;
const NAME: f32 = 24.0;
const PICTURES: f32 = 48.0;
const SOUND: f32 = 32.0;
const SCROLL_BAR: f32 = 10.0;
const GAP: f32 = 4.0;
/// From the top of the timeline to its clips.
pub const CLIPS: f32 = RULER + GAP;
pub const HEIGHT: f32 = CLIPS + NAME + PICTURES + SOUND + GAP + SCROLL_BAR;
/// How wide the part of a clip is that trims it.
const GRIP: f32 = 12.0;

/// The part of the timeline that is visible, in seconds.
#[derive(Clone, Copy)]
pub struct View {
    pub from: f64,
    pub seconds: f64,
}

impl View {
    pub fn fit(total: f64) -> View {
        View {
            from: 0.0,
            seconds: total,
        }
    }

    /// Shows more or less, and keeps what is at `around` where it is.
    pub fn zoom(&mut self, factor: f32, around: f64, total: f64) {
        let seconds = (self.seconds / factor as f64).clamp(total.min(1.0), total);
        self.from = around - (around - self.from) * seconds / self.seconds;
        self.seconds = seconds;
        self.keep_inside(total);
    }

    /// Scrolls if the playhead has left the view.
    pub fn follow(&mut self, playhead: f64, total: f64) {
        self.keep_inside(total);
        if playhead > self.from + self.seconds {
            self.from = playhead - self.seconds * 0.1;
        } else if playhead < self.from {
            self.from = playhead - self.seconds * 0.9;
        }
        self.keep_inside(total);
    }

    fn keep_inside(&mut self, total: f64) {
        self.seconds = self.seconds.min(total);
        self.from = self.from.clamp(0.0, total - self.seconds);
    }

    pub fn x(&self, time: f64, width: f32) -> f32 {
        ((time - self.from) / self.seconds * width as f64) as f32
    }

    pub fn time(&self, x: f32, width: f32) -> f64 {
        self.from + x as f64 / width as f64 * self.seconds
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tool {
    Selection,
    Razor,
}

/// What the user wants to change on the timeline.
pub enum Asked {
    Seek(f64),
    Split(f64),
    /// `done` is false while an end is still being dragged.
    Trim {
        clip: usize,
        end: End,
        /// Seconds into the source.
        to: f64,
        done: bool,
    },
    Move {
        clip: usize,
        place: usize,
    },
}

/// Hours, minutes, seconds and tenths, like 1:02:03.4.
pub fn clock(seconds: f64) -> String {
    let tenths = (seconds * 10.0).round() as u64;
    let (minutes, seconds) = (tenths / 600, tenths % 600);
    let (hours, minutes) = (minutes / 60, minutes % 60);
    let seconds = format!("{:02}.{}", seconds / 10, seconds % 10);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds}")
    } else {
        format!("{minutes}:{seconds}")
    }
}

/// A round number of seconds that is at least this many.
fn mark_every(least: f64) -> f64 {
    const HOUR: f64 = 3600.0;
    let round = [
        0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0, 900.0, 1800.0,
    ];
    let found = round.into_iter().find(|every| *every >= least);
    found.unwrap_or((least / HOUR).ceil() * HOUR)
}

/// Clips are known by their place, so the keyboard stays there when they change.
pub fn clip_id(clip: usize) -> Id {
    Id::unique(("clip", clip))
}

pub fn file_name(clip: &Clip) -> String {
    let name = clip.source.path.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

/// The clip end that is being dragged, and where it was before.
#[derive(Clone, Copy)]
struct Grip {
    clip: usize,
    end: End,
    from: f64,
}

struct Lanes<'a> {
    edit: &'a Edit,
    view: View,
    tool: Tool,
    area: Rect,
    /// The part of `area` that the clips are in.
    clips: Rect,
    /// Where the razor would cut.
    razor: Option<f32>,
    asked: Option<Asked>,
}

/// Draws the timeline. The edit must have clips.
pub fn show(ui: &mut Ui, edit: &Edit, view: &mut View, tool: Tool, playhead: f64) -> Option<Asked> {
    let (_, area) = ui.allocate_space(vec2(ui.available_width(), HEIGHT));
    let mut ui = ui.new_child(UiBuilder::new().max_rect(area));
    // Half of the playhead can be outside.
    let around = ui.painter_at(area.expand2(vec2(8.0, 0.0)));
    ui.shrink_clip_rect(area);
    let total = edit.seconds();
    let c = look::colours(&ui);
    let trimming = Id::unique("trimming");
    let grip: Option<Grip> = ui.data(|data| data.get_temp(trimming));
    // While an end is dragged the timeline gets longer and shorter, but its scale stays.
    if grip.is_none() && ui.rect_contains_pointer(area) {
        let (zoom, scroll) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta()));
        if zoom != 1.0 {
            view.zoom(zoom, playhead, total);
        }
        view.from -= (scroll.x + scroll.y) as f64 / area.width() as f64 * view.seconds;
        view.keep_inside(total);
    }

    let mut drawn = *view;
    if let Some(grip) = grip
        && grip.end == End::Start
    {
        // The end that is dragged follows the pointer, though the clip stays where it is.
        drawn.from -= edit.clips()[grip.clip].start - grip.from;
    }
    let top = area.top() + CLIPS;
    let bottom = top + NAME + PICTURES + SOUND;
    let mut lanes = Lanes {
        edit,
        view: drawn,
        tool,
        area,
        clips: Rect::from_x_y_ranges(area.x_range(), top..=bottom),
        razor: None,
        asked: None,
    };
    lanes.ruler(&mut ui, view);
    lanes.clips(&mut ui, playhead);
    if tool == Tool::Selection {
        for clip in 0..edit.clips().len() {
            lanes.ends(&mut ui, clip, trimming);
        }
    }
    lanes.playhead(&around, c, playhead);
    let asked = lanes.asked;
    if view.seconds < total {
        scroll_bar(&mut ui, area, view, total);
    }
    asked
}

impl Lanes<'_> {
    fn x(&self, time: f64) -> f32 {
        self.area.left() + self.view.x(time, self.area.width())
    }

    fn time(&self, at: Pos2) -> f64 {
        self.view
            .time(at.x - self.area.left(), self.area.width())
            .clamp(0.0, self.edit.seconds())
    }

    fn rect(&self, clip: usize) -> Rect {
        let begins = self.edit.begins(clip);
        let ends = begins + self.edit.clips()[clip].seconds();
        Rect::from_x_y_ranges(self.x(begins)..=self.x(ends), self.clips.y_range())
    }

    fn ruler(&mut self, ui: &mut Ui, view: &mut View) {
        let c = look::colours(ui);
        let (area, width) = (self.area, self.area.width());
        let ruler = area.with_max_y(area.top() + RULER);
        // The keyboard moves the playhead with the arrow keys instead.
        let response = ui.interact(ruler, Id::unique("ruler"), Sense::CLICK | Sense::DRAG);
        if response.is_pointer_button_down_on()
            && let Some(at) = response.interact_pointer_pos()
        {
            // Dragging past an edge scrolls.
            let beyond = (at.x - at.x.clamp(area.left(), area.right())) as f64;
            if beyond != 0.0 {
                let step = (beyond / width as f64).clamp(-0.02, 0.02) * view.seconds;
                view.from += step;
                view.keep_inside(self.edit.seconds());
                self.view = *view;
                ui.request_repaint();
            }
            let at = at.clamp(area.left_top(), area.right_bottom());
            self.asked = Some(Asked::Seek(self.edit.snap(self.time(at))));
        }
        let every = mark_every(72.0 / width as f64 * self.view.seconds);
        let first = (self.view.from / every).ceil() as u64;
        for mark in first.. {
            let time = mark as f64 * every;
            let x = self.x(time);
            if x > area.right() || time > self.edit.seconds() {
                break;
            }
            let line = Stroke::new(1.0, c.weak);
            ui.painter()
                .vline(x, ruler.bottom() - 6.0..=ruler.bottom(), line);
            let time = clock(time);
            let time = if every < 1.0 {
                &time
            } else {
                time.trim_end_matches(".0")
            };
            let place = pos2(x + 4.0, ruler.bottom() - 2.0);
            let font = TextStyle::Small.resolve(ui.style());
            let text = ui.painter().layout_no_wrap(time.into(), font, c.weak);
            if place.x + text.size().x <= area.right() {
                let place = place - vec2(0.0, text.size().y);
                ui.painter().galley(place, text, c.weak);
            }
        }
        let line = Stroke::new(1.0, c.line);
        ui.painter().hline(area.x_range(), ruler.bottom(), line);
    }

    fn clips(&mut self, ui: &mut Ui, playhead: f64) {
        let current = self.edit.find(playhead).map(|spot| spot.clip);
        let count = self.edit.clips().len();
        let mut moving = None;
        for n in 0..count {
            let clip = &self.edit.clips()[n];
            let rect = self.rect(n);
            let response = ui.interact(rect, clip_id(n), Sense::click_and_drag());
            let label = format!(
                "{}, clip {} of {count}, {} long",
                file_name(clip),
                n + 1,
                clock(clip.seconds())
            );
            let is_current = current == Some(n);
            response.widget_info(|| {
                WidgetInfo::selected(Role::Button, true, is_current, label.clone())
            });
            self.act(ui, &response, n, is_current);
            if (response.dragged() || response.drag_stopped()) && self.tool == Tool::Selection {
                moving = response.interact_pointer_pos().map(|at| (n, at, response));
            }
            if rect.intersects(self.area) {
                self.clip(ui, n, rect, is_current);
            }
            if ui.memory(|memory| memory.has_focus(clip_id(n))) {
                let stroke = Stroke::new(2.0, look::colours(ui).blue_text);
                let inner = rect.shrink(4.0);
                ui.painter()
                    .rect_stroke(inner, 3.0, stroke, StrokeKind::Inside);
            }
        }
        if let Some(x) = self.razor {
            let line = Stroke::new(1.0, look::colours(ui).text);
            ui.painter().vline(x, self.clips.y_range(), line);
        }
        if let Some((clip, at, response)) = moving {
            self.moving(ui, clip, at, &response);
        }
    }

    fn act(&mut self, ui: &Ui, response: &Response, clip: usize, is_current: bool) {
        let pointer = response.interact_pointer_pos();
        if response.clicked_by(eframe::egui::PointerButton::Primary)
            && let Some(at) = pointer
        {
            let time = self.edit.snap(self.time(at));
            self.asked = Some(match self.tool {
                Tool::Selection => Asked::Seek(time),
                Tool::Razor => Asked::Split(time),
            });
            return;
        }
        // Space plays, also when the keyboard is on a clip.
        let chosen = response.clicked() && !ui.input(|i| i.key_pressed(Key::Space));
        if chosen || response.gained_focus() && !is_current {
            self.asked = Some(Asked::Seek(self.edit.begins(clip)));
        }
        if self.tool == Tool::Razor
            && let Some(at) = response.hover_pos()
        {
            ui.set_cursor_icon(CursorIcon::Crosshair);
            self.razor = Some(self.x(self.edit.snap(self.time(at))));
        }
    }

    fn clip(&self, ui: &Ui, n: usize, rect: Rect, is_current: bool) {
        let clip = &self.edit.clips()[n];
        let c = look::colours(ui);
        let painter = ui.painter();
        painter.rect_filled(rect, 4.0, c.surface);
        let lanes = rect.with_min_y(rect.top() + NAME);
        painter.rect_filled(lanes, 0.0, c.button);
        let line = Stroke::new(1.0, c.line);
        painter.hline(rect.x_range(), lanes.top() + PICTURES, line);

        // The name stays readable when the clip begins outside of the view.
        let left = rect.left().max(self.area.left()) + GRIP;
        let width = rect.right().min(self.area.right()) - GRIP - left;
        if width > 16.0 {
            let name = file_name(clip);
            let name = if is_current {
                look::heavy(name)
            } else {
                name.into()
            };
            let name = WidgetText::from(name.size(12.0));
            let wrap = Some(TextWrapMode::Truncate);
            let name = name.into_galley(ui, wrap, width, TextStyle::Small);
            let top = rect.top() + (NAME - name.size().y) / 2.0;
            painter.galley(pos2(left, top), name, c.text);
        }
        for (end, edge, inwards) in [
            (End::Start, rect.left(), 1.0),
            (End::Finish, rect.right(), -1.0),
        ] {
            if self.edit.is_cut(n, end) {
                // An arrow that points at what is missing.
                let tip = pos2(edge + 3.0 * inwards, rect.top() + NAME / 2.0);
                let back = tip.x + 6.0 * inwards;
                let corners = vec![tip, pos2(back, tip.y - 5.0), pos2(back, tip.y + 5.0)];
                painter.add(Shape::convex_polygon(corners, c.blue_text, Stroke::NONE));
            }
        }
        let border = if is_current {
            Stroke::new(2.0, c.text)
        } else {
            line
        };
        painter.rect_stroke(rect, 4.0, border, StrokeKind::Inside);
    }

    /// Shows where a dragged clip would go, and asks for it when it is let go.
    fn moving(&mut self, ui: &Ui, clip: usize, at: Pos2, response: &Response) {
        let time = self.time(at);
        let others = (0..self.edit.clips().len()).filter(|n| *n != clip);
        let middle = |n: usize| self.edit.begins(n) + self.edit.clips()[n].seconds() / 2.0;
        let place = others.filter(|n| middle(*n) < time).count();
        if response.drag_stopped() {
            if place != clip {
                self.asked = Some(Asked::Move { clip, place });
            }
            return;
        }
        ui.set_cursor_icon(CursorIcon::Grabbing);
        let c = look::colours(ui);
        let painter = ui.painter();
        painter.rect_filled(self.rect(clip), 4.0, c.ground.gamma_multiply(0.6));
        if place != clip {
            let there = self.rect(place);
            let x = if place < clip {
                there.left()
            } else {
                there.right()
            };
            painter.vline(x, self.clips.y_range(), Stroke::new(4.0, c.blue_text));
        }
        let name = file_name(&self.edit.clips()[clip]);
        let font = FontId::proportional(12.0);
        let name = painter.layout_no_wrap(name, font, c.text);
        let tag = Rect::from_min_size(at + vec2(14.0, 8.0), name.size() + vec2(16.0, 8.0));
        let line = Stroke::new(1.0, c.line);
        painter.rect(tag, 4.0, c.surface, line, StrokeKind::Inside);
        painter.galley(tag.min + vec2(8.0, 4.0), name, c.text);
    }

    /// The ends of a clip, which trim it.
    fn ends(&mut self, ui: &mut Ui, n: usize, trimming: Id) {
        let clip = &self.edit.clips()[n];
        let rect = self.rect(n);
        let width = GRIP.min(rect.width() / 3.0);
        if width < 3.0 || !rect.intersects(self.area) {
            return;
        }
        let c = look::colours(ui);
        for end in [End::Start, End::Finish] {
            let (grip, edge, inwards) = match end {
                End::Start => (rect.with_max_x(rect.left() + width), rect.left(), 1.0),
                End::Finish => (rect.with_min_x(rect.right() - width), rect.right(), -1.0),
            };
            let id = Id::unique(("end", n, end == End::Start));
            let response = ui.interact(grip, id, Sense::DRAG);
            if response.hovered() || response.dragged() {
                ui.set_cursor_icon(CursorIcon::ResizeHorizontal);
                let x = edge + 2.0 * inwards;
                let line = Stroke::new(4.0, c.text);
                ui.painter().vline(x, rect.y_range().shrink(4.0), line);
            }
            let is_cut = self.edit.is_cut(n, end);
            let now = match end {
                End::Start => clip.start,
                End::Finish => clip.end,
            };
            if response.drag_started() {
                let grip = Grip {
                    clip: n,
                    end,
                    from: now,
                };
                ui.data_mut(|data| data.insert_temp(trimming, grip));
            }
            let trim = |to, done| Asked::Trim {
                clip: n,
                end,
                to,
                done,
            };
            if response.drag_stopped() {
                ui.data_mut(|data| data.remove::<Grip>(trimming));
                self.asked = Some(trim(now, true));
            } else if response.dragged()
                && let Some(grip) = ui.data(|data| data.get_temp::<Grip>(trimming))
                && let Some(moved) = ui.input(|i| i.pointer.total_drag_delta())
                && moved.x != 0.0
            {
                let by = moved.x as f64 / self.area.width() as f64 * self.view.seconds;
                let to = clip.source.nearest_picture(grip.from + by);
                self.asked = Some(trim(to, false));
            }
            if is_cut {
                response.on_hover_text(
                    "Something was cut here. Drag the end outwards to bring it back, or press U.",
                );
            }
        }
    }

    fn playhead(&self, painter: &Painter, c: &Colours, playhead: f64) {
        let x = self.x(playhead);
        let ruler = self.area.top() + RULER;
        let head = [
            (-7.0, 12.0),
            (7.0, 12.0),
            (7.0, 22.0),
            (0.0, 31.0),
            (-7.0, 22.0),
        ];
        let head = head.map(|(right, down)| pos2(x + right, self.area.top() + down));
        let edge = Stroke::new(1.0, c.ground);
        let line = (ruler - 2.0)..=self.clips.bottom();
        painter.vline(x, line.clone(), Stroke::new(4.0, c.ground));
        painter.vline(x, line, Stroke::new(2.0, c.blue_text));
        painter.add(Shape::convex_polygon(head.to_vec(), c.blue_text, edge));
    }
}

fn scroll_bar(ui: &mut Ui, area: Rect, view: &mut View, total: f64) {
    let c = look::colours(ui);
    let track = area.with_min_y(area.bottom() - SCROLL_BAR);
    let x = |time: f64| track.left() + (time / total * track.width() as f64) as f32;
    let left = x(view.from);
    let right = x(view.from + view.seconds).max(left + 24.0);
    let thumb = Rect::from_x_y_ranges(left..=right, track.y_range());
    let response = ui.interact(track, Id::unique("scroll bar"), Sense::DRAG);
    if response.dragged() {
        view.from += response.drag_delta().x as f64 / track.width() as f64 * total;
        view.keep_inside(total);
    }
    let colour = if response.hovered() || response.dragged() {
        c.text
    } else {
        c.weak
    };
    ui.painter()
        .rect_filled(track.shrink2(vec2(0.0, 3.0)), 2.0, c.line);
    ui.painter()
        .rect_filled(thumb.shrink2(vec2(0.0, 2.0)), 3.0, colour);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_shows_tenths() {
        for (seconds, expected) in [
            (0.0, "0:00.0"),
            (59.96, "1:00.0"),
            (252.3, "4:12.3"),
            (3723.4, "1:02:03.4"),
        ] {
            assert_eq!(clock(seconds), expected);
        }
    }

    #[test]
    fn places_and_times_match() {
        let view = View {
            from: 40.0,
            seconds: 20.0,
        };
        assert_eq!(view.x(40.0, 500.0), 0.0);
        assert_eq!(view.x(50.0, 500.0), 250.0);
        for time in [35.0, 40.0, 47.5, 60.0] {
            assert!((view.time(view.x(time, 500.0), 500.0) - time).abs() < 1e-4);
        }
    }

    #[test]
    fn zooming_keeps_the_place() {
        let mut view = View::fit(1800.0);
        assert_eq!((view.from, view.seconds), (0.0, 1800.0));
        view.zoom(2.0, 900.0, 1800.0);
        assert_eq!((view.from, view.seconds), (450.0, 900.0));
        let before = view.x(600.0, 1000.0);
        view.zoom(3.0, 600.0, 1800.0);
        assert!((view.x(600.0, 1000.0) - before).abs() < 0.01);
    }

    #[test]
    fn zooming_has_limits() {
        let mut view = View::fit(1800.0);
        view.zoom(1e6, 1799.9, 1800.0);
        assert_eq!(view.seconds, 1.0);
        assert!(view.from + view.seconds <= 1800.0);
        view.zoom(1e-6, 1799.9, 1800.0);
        assert_eq!((view.from, view.seconds), (0.0, 1800.0));
        let mut short = View::fit(0.4);
        short.zoom(2.0, 0.2, 0.4);
        assert_eq!((short.from, short.seconds), (0.0, 0.4));
    }

    #[test]
    fn follows_only_when_needed() {
        let view = |from| View {
            from,
            seconds: 10.0,
        };
        for (from, playhead, expected) in [
            (20.0, 20.0, 20.0),
            (20.0, 29.9, 20.0),
            // Once it leaves, there is room to go on in the same direction.
            (20.0, 30.1, 29.1),
            (20.0, 19.0, 10.0),
            (20.0, 100.0, 90.0),
            (20.0, 0.0, 0.0),
        ] {
            let mut view = view(from);
            view.follow(playhead, 100.0);
            assert!(
                (view.from - expected).abs() < 1e-9,
                "{playhead}: {}",
                view.from
            );
        }
        // The timeline got shorter.
        let mut view = view(20.0);
        view.follow(5.0, 6.0);
        assert_eq!((view.from, view.seconds), (0.0, 6.0));
    }

    #[test]
    fn marks_are_round_and_apart() {
        assert_eq!(mark_every(0.09), 0.1);
        assert_eq!(mark_every(3.0), 5.0);
        assert_eq!(mark_every(130.0), 300.0);
        assert_eq!(mark_every(9000.0), 10800.0);
    }
}
