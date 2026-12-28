//! The clips on the timeline, and every change that can be made to them.

use crate::source::Source;
use std::sync::Arc;

/// The shortest a clip can be, in seconds.
pub const SHORTEST: f64 = 0.1;
/// Times closer together than this are the same.
const SAME: f64 = 1e-6;
/// How far before the end of a clip the playhead stays to still be on it.
pub const INSIDE: f64 = 0.001;
/// The smallest side of a crop, in pixels.
pub const SMALLEST: u32 = 32;

/// What is kept of a picture, as shares of the picture after turning.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Crop {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone)]
pub struct Clip {
    pub source: Arc<Source>,
    /// The part of the source that is kept, in seconds.
    pub start: f64,
    pub end: f64,
    /// Quarter turns clockwise.
    pub turns: u8,
    pub crop: Option<Crop>,
    /// From -100 to 100. 0 leaves the picture as it is.
    pub brightness: i8,
}

pub struct Spot {
    pub clip: usize,
    /// Seconds into the source.
    pub at: f64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum End {
    Start,
    Finish,
}

#[derive(Clone, Default)]
pub struct Edit {
    clips: Vec<Clip>,
    past: Vec<Vec<Clip>>,
}

impl Clip {
    pub fn seconds(&self) -> f64 {
        self.end - self.start
    }

    /// The size of the picture after turning and before cropping.
    pub fn turned_size(&self) -> (u32, u32) {
        let (width, height) = (self.source.width, self.source.height);
        if self.turns % 2 == 0 {
            (width, height)
        } else {
            (height, width)
        }
    }

    /// What is kept of the turned picture: x, y, width and height. Videos can
    /// only be stored with even sizes.
    pub fn crop_pixels(&self) -> (u32, u32, u32, u32) {
        let (width, height) = self.turned_size();
        let crop = self.crop.unwrap_or(Crop {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 1.0,
        });
        let side = |from: f64, share: f64, whole: u32| {
            let even = |share: f64| (share * whole as f64).round() as u32 & !1;
            let most = whole & !1;
            let length = even(share).clamp(SMALLEST.min(most), most);
            (even(from).min(most - length), length)
        };
        let (x, width) = side(crop.x, crop.width, width);
        let (y, height) = side(crop.y, crop.height, height);
        (x, y, width, height)
    }

    fn looks_like(&self, other: &Clip) -> bool {
        self.turns == other.turns && self.crop == other.crop && self.brightness == other.brightness
    }
}

impl Edit {
    pub fn clips(&self) -> &[Clip] {
        &self.clips
    }

    pub fn seconds(&self) -> f64 {
        self.begins(self.clips.len())
    }

    /// Where a clip begins on the timeline.
    pub fn begins(&self, clip: usize) -> f64 {
        self.clips[..clip].iter().map(Clip::seconds).sum()
    }

    /// What is at a time on the timeline. A border belongs to the later clip.
    pub fn find(&self, time: f64) -> Option<Spot> {
        let mut begins = 0.0;
        for (n, clip) in self.clips.iter().enumerate() {
            let into = (time - begins).max(0.0);
            if into < clip.seconds() - SAME || n + 1 == self.clips.len() {
                let at = (clip.start + into).min(clip.end);
                return Some(Spot { clip: n, at });
            }
            begins += clip.seconds();
        }
        None
    }

    /// The nearest place on the timeline where a picture begins.
    pub fn snap(&self, time: f64) -> f64 {
        let Some(Spot { clip: n, at }) = self.find(time) else {
            return 0.0;
        };
        let clip = &self.clips[n];
        let at = clip.source.nearest_picture(at).clamp(clip.start, clip.end);
        self.begins(n) + at - clip.start
    }

    /// The place of the picture before or after the one at a time.
    pub fn step(&self, time: f64, forward: bool) -> f64 {
        let Some(Spot { clip: n, at }) = self.find(time) else {
            return 0.0;
        };
        let clip = &self.clips[n];
        let fps = clip.source.fps as f64 / 1000.0;
        // The small part makes up for rounding: 2.9999 is picture 3.
        let picture = (at.min(clip.end - INSIDE) * fps + 0.01).floor();
        let at = (picture + if forward { 1.0 } else { -1.0 }) / fps;
        let begins = self.begins(n);
        if at > clip.start - SAME {
            return begins + at.min(clip.end) - clip.start;
        }
        match n.checked_sub(1) {
            Some(before) => {
                let fps = self.clips[before].source.fps as f64 / 1000.0;
                (begins - 1.0 / fps).max(self.begins(before))
            }
            None => 0.0,
        }
    }

    /// Whether a change at a time would do anything.
    pub fn can(&self, change: fn(&mut Edit, f64) -> Option<f64>, time: f64) -> bool {
        let mut copy = Edit {
            clips: self.clips.clone(),
            past: Vec::new(),
        };
        change(&mut copy, time).is_some()
    }

    fn remember(&mut self) {
        self.past.push(self.clips.clone());
    }

    pub fn undo(&mut self) -> bool {
        let Some(clips) = self.past.pop() else {
            return false;
        };
        self.clips = clips;
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn add(&mut self, source: Arc<Source>) {
        self.remember();
        self.clips.push(Clip {
            start: 0.0,
            end: source.seconds,
            source,
            turns: 0,
            crop: None,
            brightness: 0,
        });
    }

    // The changes from here to `delete` are made at a time on the timeline. They
    // give the playhead's new place, or `None` if there was nothing to change.

    pub fn split(&mut self, time: f64) -> Option<f64> {
        let Spot { clip: n, at } = self.find(time)?;
        let clip = &self.clips[n];
        if at - clip.start < SHORTEST || clip.end - at < SHORTEST {
            return None;
        }
        self.remember();
        let mut second = self.clips[n].clone();
        second.start = at;
        self.clips[n].end = at;
        self.clips.insert(n + 1, second);
        Some(time)
    }

    /// Drops what comes before `time` in the clip there.
    pub fn cut_before(&mut self, time: f64) -> Option<f64> {
        let Spot { clip: n, at } = self.find(time)?;
        let clip = &self.clips[n];
        if at - clip.start < SAME || clip.end - at < SHORTEST {
            return None;
        }
        self.remember();
        self.clips[n].start = at;
        Some(self.begins(n))
    }

    /// Drops what comes after `time` in the clip there.
    pub fn cut_after(&mut self, time: f64) -> Option<f64> {
        let Spot { clip: n, at } = self.find(time)?;
        let clip = &self.clips[n];
        if clip.end - at < SAME || at - clip.start < SHORTEST {
            return None;
        }
        self.remember();
        self.clips[n].end = at;
        Some(self.begins(n) + self.clips[n].seconds() - INSIDE)
    }

    /// Takes back the cut nearest to `time` in the clip there.
    pub fn uncut(&mut self, time: f64) -> Option<f64> {
        let Spot { clip: mut n, at } = self.find(time)?;
        let clip = &self.clips[n];
        let start_is_nearer = at - clip.start <= clip.end - at;
        let ends = if start_is_nearer {
            [End::Start, End::Finish]
        } else {
            [End::Finish, End::Start]
        };
        let end = ends.into_iter().find(|end| self.is_cut(n, *end))?;
        let (reach, joined) = self.reach(n, end);
        self.remember();
        match end {
            End::Start => self.clips[n].start = reach,
            End::Finish => self.clips[n].end = reach,
        }
        if let Some(other) = joined {
            let other = self.clips.remove(other);
            match end {
                End::Start => {
                    n -= 1;
                    self.clips[n].start = other.start;
                }
                End::Finish => self.clips[n].end = other.end,
            }
        }
        Some(self.begins(n) + at - self.clips[n].start)
    }

    /// Whether something was cut at this end of a clip that `uncut` can bring back.
    pub fn is_cut(&self, clip: usize, end: End) -> bool {
        let (reach, joined) = self.reach(clip, end);
        let now = match end {
            End::Start => self.clips[clip].start,
            End::Finish => self.clips[clip].end,
        };
        joined.is_some() || (reach - now).abs() > SAME
    }

    /// How far a clip can be extended: to the next piece of the same video, if
    /// that comes next on the timeline, or else to the end of the video. Also
    /// gives that piece if the two can become one.
    fn reach(&self, clip: usize, end: End) -> (f64, Option<usize>) {
        let this = &self.clips[clip];
        let (neighbour, limit) = match end {
            End::Start => (clip.checked_sub(1), 0.0),
            End::Finish => (Some(clip + 1), this.source.seconds),
        };
        let piece = neighbour.and_then(|n| Some((n, self.clips.get(n)?)));
        let Some((n, piece)) = piece.filter(|(_, p)| p.source.path == this.source.path) else {
            return (limit, None);
        };
        let border = match end {
            End::Start if piece.end <= this.start + SAME => piece.end,
            End::Finish if piece.start >= this.end - SAME => piece.start,
            _ => return (limit, None),
        };
        (border, piece.looks_like(this).then_some(n))
    }

    pub fn delete(&mut self, time: f64) -> Option<f64> {
        let n = self.find(time)?.clip;
        self.remember();
        self.clips.remove(n);
        Some(self.begins(n))
    }

    /// Moves one end of a clip, or both. Neither leaves the video, and an end
    /// can't come closer to the other than `SHORTEST`.
    pub fn trim(&mut self, clip: usize, start: f64, end: f64) {
        let now = &self.clips[clip];
        let (mut start, mut end) = (start.max(0.0), end.min(now.source.seconds));
        if end - start < SHORTEST {
            if start == now.start {
                end = start + SHORTEST;
            } else {
                start = end - SHORTEST;
            }
        }
        if (start, end) != (now.start, now.end) {
            self.remember();
            self.clips[clip].start = start;
            self.clips[clip].end = end;
        }
    }

    /// Moves a clip to a place counted without the clip itself.
    pub fn move_to(&mut self, clip: usize, place: usize) {
        if clip != place && place < self.clips.len() {
            self.remember();
            let moved = self.clips.remove(clip);
            self.clips.insert(place, moved);
        }
    }

    /// Turns a clip a quarter clockwise, and its crop with it.
    pub fn rotate(&mut self, clip: usize) {
        self.remember();
        let clip = &mut self.clips[clip];
        clip.turns = (clip.turns + 1) % 4;
        clip.crop = clip.crop.map(|crop| Crop {
            x: 1.0 - crop.y - crop.height,
            y: crop.x,
            width: crop.height,
            height: crop.width,
        });
    }

    /// `goes_on` is for a slider that is still being dragged: all of it is one
    /// change to undo.
    pub fn brighten(&mut self, clip: usize, brightness: i8, goes_on: bool) {
        if self.clips[clip].brightness != brightness {
            if !goes_on {
                self.remember();
            }
            self.clips[clip].brightness = brightness;
        }
    }

    pub fn crop(&mut self, clip: usize, crop: Option<Crop>) {
        let crop = crop.filter(|crop| crop.width < 1.0 || crop.height < 1.0);
        if self.clips[clip].crop != crop {
            self.remember();
            self.clips[clip].crop = crop;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn video(name: &str, width: u32, height: u32) -> Arc<Source> {
        Arc::new(Source {
            path: name.into(),
            width,
            height,
            fps: 30000,
            seconds: 10.0,
            picture: 0,
            sound: Some(1),
            mono: false,
        })
    }

    /// An edit with whole videos of 10 seconds, named by the letters.
    fn edit(names: &str) -> Edit {
        let mut edit = Edit::default();
        for name in names.chars() {
            edit.add(video(&name.to_string(), 640, 360));
        }
        edit
    }

    /// The clips as text, such as "a0-10 b2-5".
    fn text(edit: &Edit) -> String {
        let clips = edit.clips().iter().map(|clip| {
            let round = |time: f64| (time * 1000.0).round() / 1000.0;
            let turned = "'".repeat(clip.turns.into());
            let name = clip.source.path.display();
            format!("{name}{turned}{}-{}", round(clip.start), round(clip.end))
        });
        clips.collect::<Vec<_>>().join(" ")
    }

    fn at(edit: &Edit, time: f64) -> (usize, f64) {
        let spot = edit.find(time).unwrap();
        (spot.clip, spot.at)
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 0.002
    }

    /// "a" without 3 to 6.
    fn gap() -> Edit {
        let mut edit = edit("a");
        edit.split(3.0);
        edit.split(6.0);
        edit.delete(4.0);
        edit
    }

    #[test]
    fn finds_the_clip() {
        let edit = edit("ab");
        assert_eq!(at(&edit, 4.0), (0, 4.0));
        assert_eq!(at(&edit, 10.0), (1, 0.0));
        assert_eq!(at(&edit, 20.0), (1, 10.0));
        assert_eq!(at(&edit, 99.0), (1, 10.0));
        assert_eq!(edit.begins(1), 10.0);
        assert_eq!(edit.seconds(), 20.0);
        assert!(Edit::default().find(0.0).is_none());
    }

    #[test]
    fn cuts_both_sides() {
        let mut edit = edit("a");
        assert_eq!(edit.cut_before(4.0), Some(0.0));
        assert_eq!(text(&edit), "a4-10");
        let playhead = edit.cut_after(3.0).unwrap();
        assert_eq!(text(&edit), "a4-7");
        assert!(close(playhead, 3.0));
    }

    #[test]
    fn cut_keeps_the_picture_at_the_playhead() {
        let mut edit = edit("ab");
        let playhead = edit.cut_before(14.0).unwrap();
        assert_eq!(at(&edit, playhead), (1, 4.0));
        // Not the clip after it.
        let playhead = edit.cut_after(5.0).unwrap();
        assert_eq!(at(&edit, playhead).0, 0);
    }

    #[test]
    fn too_short_is_refused() {
        let mut edit = edit("a");
        assert_eq!(edit.split(0.05), None);
        assert_eq!(edit.split(9.95), None);
        assert_eq!(edit.cut_after(0.05), None);
        assert_eq!(edit.cut_before(9.95), None);
        assert_eq!(edit.cut_before(0.0), None);
        assert_eq!(edit.cut_after(10.0), None);
        assert_eq!(text(&edit), "a0-10");
        edit.undo();
        assert_eq!(text(&edit), "", "only adding was a step");
    }

    /// Adding up lengths rounds them, which must not leave the playhead on the
    /// earlier piece: "Delete" would then remove the wrong one.
    #[test]
    fn a_split_leaves_the_playhead_on_the_later_piece() {
        for first in 1..60 {
            for second in 4..200 {
                let mut edit = edit("ab");
                edit.cut_before(first as f64 / 30.0);
                let time = second as f64 / 30.0;
                let Some(time) = edit.split(time) else {
                    continue;
                };
                assert_eq!(edit.find(time).unwrap().clip, 1, "{first}, {second}");
                let time = edit.begins(2);
                assert_eq!(edit.find(time).unwrap().clip, 2, "{first}, {second}");
            }
        }
    }

    #[test]
    fn split_then_delete_closes_the_gap() {
        let edit = gap();
        assert_eq!(text(&edit), "a0-3 a6-10");
        assert_eq!(edit.seconds(), 7.0);
    }

    #[test]
    fn delete_keeps_the_playhead_on_the_timeline() {
        let mut edit = edit("ab");
        assert_eq!(edit.delete(15.0), Some(10.0));
        assert_eq!(at(&edit, 10.0), (0, 10.0));
        assert_eq!(edit.delete(3.0), Some(0.0));
        assert_eq!(text(&edit), "");
        assert_eq!(edit.delete(0.0), None);
    }

    #[test]
    fn uncut_fills_the_gap_and_joins() {
        for time in [2.9, 3.1] {
            let mut edit = gap();
            edit.uncut(time);
            assert_eq!(text(&edit), "a0-10", "from {time}");
        }
    }

    #[test]
    fn uncut_joins_a_plain_split() {
        let mut edit = edit("a");
        edit.split(5.0);
        edit.uncut(4.0);
        assert_eq!(text(&edit), "a0-10");
    }

    #[test]
    fn uncut_runs_to_the_end_of_the_video() {
        let mut edit = edit("ab");
        edit.cut_before(4.0);
        edit.cut_after(3.0);
        assert_eq!(text(&edit), "a4-7 b0-10");
        edit.uncut(0.5);
        assert_eq!(text(&edit), "a0-7 b0-10");
        edit.uncut(6.5);
        assert_eq!(text(&edit), "a0-10 b0-10");
    }

    #[test]
    fn uncut_takes_the_nearest_cut() {
        let mut edit = edit("a");
        edit.cut_after(7.0);
        edit.uncut(0.5);
        assert_eq!(text(&edit), "a0-10", "the only cut, though far away");
    }

    #[test]
    fn uncut_ignores_another_order() {
        let mut edit = gap();
        edit.move_to(1, 0);
        assert_eq!(text(&edit), "a6-10 a0-3");
        assert!(!edit.is_cut(0, End::Finish));
        assert!(!edit.is_cut(1, End::Start));
        edit.uncut(3.9);
        assert_eq!(text(&edit), "a0-10 a0-3");
    }

    #[test]
    fn uncut_keeps_different_crops_apart() {
        let mut edit = gap();
        edit.rotate(0);
        edit.uncut(2.9);
        assert_eq!(text(&edit), "a'0-6 a6-10");
        assert!(!edit.is_cut(0, End::Finish));
        assert!(!edit.is_cut(1, End::Start));
    }

    #[test]
    fn uncut_keeps_the_picture_at_the_playhead() {
        for time in [1.0, 2.9, 3.5, 6.5] {
            let mut edit = gap();
            let before = at(&edit, time).1;
            let playhead = edit.uncut(time).unwrap();
            assert!(close(at(&edit, playhead).1, before), "from {time}");
        }
    }

    #[test]
    fn nothing_to_uncut() {
        let mut edit = edit("aa");
        assert!(!edit.is_cut(0, End::Start) && !edit.is_cut(0, End::Finish));
        assert_eq!(edit.uncut(5.0), None);
        assert_eq!(
            text(&edit),
            "a0-10 a0-10",
            "the same video twice is not a cut"
        );
    }

    #[test]
    fn trim_stays_inside_the_video() {
        let mut edit = edit("a");
        edit.trim(0, -5.0, 50.0);
        assert_eq!(text(&edit), "a0-10");
        edit.trim(0, 2.0, 5.0);
        assert_eq!(text(&edit), "a2-5");
        // The end that moved gives way.
        edit.trim(0, 7.0, 5.0);
        assert_eq!(text(&edit), "a4.9-5");
        edit.trim(0, 4.9, 1.0);
        assert_eq!(text(&edit), "a4.9-5");
    }

    #[test]
    fn moves_a_clip() {
        let mut edit = edit("abc");
        edit.move_to(0, 2);
        assert_eq!(text(&edit), "b0-10 c0-10 a0-10");
        edit.move_to(1, 1);
        edit.undo();
        assert_eq!(text(&edit), "a0-10 b0-10 c0-10");
    }

    #[test]
    fn turning_turns_the_crop() {
        let crop = |x, y, width, height| Crop {
            x,
            y,
            width,
            height,
        };
        let start = crop(0.1, 0.2, 0.3, 0.4);
        let mut edit = edit("a");
        edit.crop(0, Some(start));
        let same = |a: Crop, b: Crop| {
            [a.x - b.x, a.y - b.y, a.width - b.width, a.height - b.height]
                .iter()
                .all(|d| d.abs() < 1e-9)
        };
        edit.rotate(0);
        assert!(same(
            edit.clips()[0].crop.unwrap(),
            crop(0.4, 0.1, 0.4, 0.3)
        ));
        for _ in 0..3 {
            edit.rotate(0);
        }
        assert!(same(edit.clips()[0].crop.unwrap(), start));
        assert_eq!(edit.clips()[0].turns, 0);
    }

    #[test]
    fn brightness_is_one_change_however_long_it_is_dragged() {
        let mut edit = Edit::default();
        edit.add(video("a", 640, 360));
        for (n, brightness) in [5, 20, 35].into_iter().enumerate() {
            edit.brighten(0, brightness, n > 0);
        }
        assert_eq!(edit.clips()[0].brightness, 35);
        edit.brighten(0, 35, false);
        edit.undo();
        assert_eq!(edit.clips()[0].brightness, 0);
        assert_eq!(edit.clips().len(), 1);
    }

    #[test]
    fn pieces_keep_their_brightness() {
        let mut edit = Edit::default();
        edit.add(video("a", 640, 360));
        edit.brighten(0, 30, false);
        edit.split(5.0);
        assert_eq!(edit.clips()[1].brightness, 30);
        // Pieces that look different don't become one again.
        edit.brighten(1, 60, false);
        assert!(!edit.is_cut(0, End::Finish));
        edit.undo();
        assert!(edit.is_cut(0, End::Finish));
    }

    #[test]
    fn crop_pixels_are_even_and_inside() {
        let mut edit = Edit::default();
        edit.add(video("a", 641, 361));
        assert_eq!(edit.clips()[0].crop_pixels(), (0, 0, 640, 360));
        let mut pixels = |x, y, width, height| {
            edit.crop(
                0,
                Some(Crop {
                    x,
                    y,
                    width,
                    height,
                }),
            );
            edit.clips()[0].crop_pixels()
        };
        assert_eq!(pixels(0.5, 0.0, 0.5, 1.0), (320, 0, 320, 360));
        assert_eq!(pixels(0.999, 0.999, 0.001, 0.001), (608, 328, 32, 32));
        edit.crop(0, None);
        edit.rotate(0);
        assert_eq!(edit.clips()[0].turned_size(), (361, 641));
    }

    #[test]
    fn a_crop_of_everything_is_no_crop() {
        let mut edit = edit("a");
        let all = Crop {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 1.0,
        };
        edit.crop(0, Some(all));
        assert_eq!(edit.clips()[0].crop, None);
        edit.undo();
        assert_eq!(text(&edit), "", "it wasn't a step");
    }

    #[test]
    fn undo_steps_back() {
        let half = Crop {
            x: 0.0,
            y: 0.0,
            width: 0.5,
            height: 1.0,
        };
        type Change = Box<dyn Fn(&mut Edit)>;
        let changes: Vec<Change> = vec![
            Box::new(|e| e.add(video("c", 640, 360))),
            Box::new(|e| {
                e.split(5.0);
            }),
            Box::new(|e| {
                e.cut_before(5.0);
            }),
            Box::new(|e| {
                e.cut_after(5.0);
            }),
            Box::new(|e| {
                e.uncut(2.0);
            }),
            Box::new(|e| {
                e.delete(5.0);
            }),
            Box::new(|e| e.trim(0, 1.0, 5.0)),
            Box::new(|e| e.move_to(0, 1)),
            Box::new(|e| e.rotate(0)),
            Box::new(move |e| e.crop(0, Some(half))),
        ];
        for (n, change) in changes.iter().enumerate() {
            let mut edit = gap();
            let state = |e: &Edit| (text(e), e.clips()[0].crop);
            let before = state(&edit);
            change(&mut edit);
            assert_ne!(state(&edit), before, "change {n}");
            assert!(edit.undo());
            assert_eq!(state(&edit), before, "change {n}");
        }
        assert!(!Edit::default().undo());
    }

    #[test]
    fn snaps_to_pictures() {
        // 0 to 3 and 6 to 10 of "a": 90 and 120 pictures.
        let edit = gap();
        assert!((edit.snap(1.01) - 1.0).abs() < 1e-9);
        assert!((edit.snap(1.02) - 31.0 / 30.0).abs() < 1e-9);
        assert!((edit.snap(2.99) - 3.0).abs() < 1e-9);
        assert_eq!(edit.snap(-1.0), 0.0);
        assert!((edit.snap(99.0) - 7.0).abs() < 1e-9);
        assert_eq!(Edit::default().snap(1.0), 0.0);
    }

    #[test]
    fn steps_through_every_picture() {
        let edit = gap();
        let mut time = 0.0;
        for picture in 1..=210 {
            time = edit.step(time, true);
            let expected = picture as f64 / 30.0;
            assert!((time - expected).abs() < 1e-6, "{picture}: {time}");
        }
        assert!(
            (edit.step(time, true) - 7.0).abs() < 1e-6,
            "stays at the end"
        );
        // The picture at the end is the last one, 209.
        for picture in (0..=208).rev() {
            time = edit.step(time, false);
            let expected = picture as f64 / 30.0;
            assert!((time - expected).abs() < 1e-6, "{picture}: {time}");
        }
        assert_eq!(edit.step(0.0, false), 0.0);
    }

    #[test]
    fn steps_on_after_a_cut() {
        let mut edit = edit("ab");
        let playhead = edit.cut_after(5.0).unwrap();
        assert!((edit.step(playhead, true) - 5.0).abs() < 1e-6);
        assert!((edit.step(playhead, false) - 148.0 / 30.0).abs() < 1e-6);
    }

    #[test]
    fn says_what_can_be_done() {
        let edit = edit("a");
        assert!(edit.can(Edit::split, 5.0));
        assert!(!edit.can(Edit::split, 0.0));
        assert!(!edit.can(Edit::uncut, 5.0));
        assert_eq!(text(&edit), "a0-10");
    }
}
