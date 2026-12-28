//! Shows the edit before it is saved: single pictures while the playhead
//! stands still, and playback with sound.

use crate::edit::Clip;
use crate::ffmpeg::{Running, ffmpeg};
use crate::graph::{self, Canvas};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::io::{self, Read};
use std::process::{ChildStdout, Stdio};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Instant;

pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<u8>,
}

/// Asks the window to draw itself again.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// How loud playing is, from 0 to 100. Changes are heard at once.
pub type Volume = Arc<AtomicU8>;

/// Starts a program that turns clips into raw pictures.
fn start_pictures(clips: &[Clip], canvas: &Canvas) -> io::Result<Running> {
    let mut command = ffmpeg()?;
    graph::add_inputs(&mut command, clips);
    command
        .args(["-map", "[v]"])
        .args(["-f", "rawvideo", "-pix_fmt", "rgb24", "pipe:1"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    graph::start(command, &graph::pictures(clips, canvas))
}

pub(crate) fn read_frame(from: &mut impl Read, canvas: &Canvas) -> io::Result<Frame> {
    let mut rgb = vec![0; canvas.width as usize * canvas.height as usize * 3];
    from.read_exact(&mut rgb)?;
    Ok(Frame {
        width: canvas.width,
        height: canvas.height,
        rgb,
    })
}

struct Shot {
    clip: Clip,
    at: f64,
    canvas: Canvas,
}

#[derive(Default)]
struct Desk {
    asked: Option<Shot>,
    made: Option<Result<Frame, String>>,
    closed: bool,
}

/// Single pictures, made in the background. Only the newest request counts.
pub struct Stills {
    desk: Arc<(Mutex<Desk>, Condvar)>,
}

impl Stills {
    pub fn new(wake: Wake) -> Self {
        let desk = Arc::new((Mutex::new(Desk::default()), Condvar::new()));
        let shared = desk.clone();
        thread::spawn(move || {
            let (desk, changed) = &*shared;
            loop {
                let waiting = |desk: &mut Desk| desk.asked.is_none() && !desk.closed;
                let mut open = changed.wait_while(desk.lock().unwrap(), waiting).unwrap();
                if open.closed {
                    return;
                }
                let shot = open.asked.take().expect("waited for it");
                drop(open);
                let made = shoot(&shot);
                desk.lock().unwrap().made = Some(made);
                wake();
            }
        });
        Self { desk }
    }

    /// Asks for the picture at a time in the clip's source.
    pub fn ask(&self, clip: Clip, at: f64, canvas: Canvas) {
        let (desk, changed) = &*self.desk;
        desk.lock().unwrap().asked = Some(Shot { clip, at, canvas });
        changed.notify_one();
    }

    pub fn take(&self) -> Option<Result<Frame, String>> {
        self.desk.0.lock().unwrap().made.take()
    }
}

impl Drop for Stills {
    fn drop(&mut self) {
        let (desk, changed) = &*self.desk;
        desk.lock().unwrap().closed = true;
        changed.notify_one();
    }
}

fn shoot(Shot { clip, at, canvas }: &Shot) -> Result<Frame, String> {
    // At the very end, the last picture that is kept.
    let last = clip.end - 1000.0 / clip.source.fps as f64;
    let start = at.min(last).max(clip.start);
    let clip = Clip {
        start,
        ..clip.clone()
    };
    let make = || {
        let mut running = start_pictures(&[clip], canvas)?;
        read_frame(running.0.stdout.as_mut().expect("piped"), canvas)
    };
    make().map_err(|_| "This picture can't be shown. The video may have been moved.".into())
}

/// Says how far playback is. Sound is the clock while there is any, because a
/// gap in the sound is noticed sooner than a missing picture.
struct Clock {
    from: f64,
    total: f64,
    state: Mutex<Time>,
}

struct Time {
    /// Nothing moves before the first picture is there.
    ready: bool,
    /// Sound pieces per second, and how many were played. `None`: no sound device.
    sound: Option<(u32, u64)>,
    /// Where the computer's own clock took over, and when.
    since: Option<(f64, Instant)>,
}

impl Clock {
    fn new(from: f64, total: f64, rate: Option<u32>) -> Clock {
        let state = Mutex::new(Time {
            ready: false,
            sound: rate.map(|rate| (rate, 0)),
            since: None,
        });
        Clock { from, total, state }
    }

    fn ready(&self) {
        let mut time = self.state.lock().unwrap();
        if !time.ready {
            time.ready = true;
            if time.sound.is_none() {
                time.since = Some((self.from, Instant::now()));
            }
        }
    }

    fn is_ready(&self) -> bool {
        self.state.lock().unwrap().ready
    }

    fn played(&self, count: u64) {
        if let Some((_, played)) = &mut self.state.lock().unwrap().sound {
            *played += count;
        }
    }

    fn lose_sound(&self) {
        let position = self.position();
        let mut time = self.state.lock().unwrap();
        if time.sound.take().is_some() && time.ready {
            time.since = Some((position, Instant::now()));
        }
    }

    fn position(&self) -> f64 {
        let time = self.state.lock().unwrap();
        let position = match (time.sound, time.since) {
            (Some((rate, played)), _) => self.from + played as f64 / rate as f64,
            (None, Some((from, since))) => from + since.elapsed().as_secs_f64(),
            (None, None) => self.from,
        };
        position.min(self.total)
    }
}

/// Hands the sound to the speaker, piece by piece.
struct Feed {
    pairs: Receiver<Vec<[f32; 2]>>,
    now: std::vec::IntoIter<[f32; 2]>,
    clock: Arc<Clock>,
    volume: Volume,
}

impl Feed {
    fn fill(&mut self, out: &mut [f32], channels: usize) {
        out.fill(0.0);
        if !self.clock.is_ready() {
            return;
        }
        let volume = self.volume.load(Ordering::Relaxed) as f32 / 100.0;
        // Squared, because ears hear half the strength as much more than half as loud.
        let strength = volume * volume;
        let mut played = 0;
        for place in out.chunks_exact_mut(channels) {
            let pair = self.now.next().or_else(|| match self.pairs.try_recv() {
                Ok(more) => {
                    self.now = more.into_iter();
                    self.now.next()
                }
                // The end of the sound: the pictures still go on.
                Err(TryRecvError::Disconnected) => Some([0.0; 2]),
                Err(TryRecvError::Empty) => None,
            });
            let Some(pair) = pair else { break };
            let [left, right] = pair.map(|sample| sample * strength);
            match place {
                [single] => *single = (left + right) / 2.0,
                [a, b, ..] => (*a, *b) = (left, right),
                [] => {}
            }
            played += 1;
        }
        self.clock.played(played);
    }
}

struct Speaker {
    device: cpal::Device,
    config: cpal::StreamConfig,
}

impl Speaker {
    fn find() -> Option<Speaker> {
        let device = cpal::default_host().default_output_device()?;
        let config = device.default_output_config().ok()?.config();
        Some(Speaker { device, config })
    }

    /// Plays pairs of samples, left and right, as they arrive.
    fn play(self, mut feed: Feed) -> Option<cpal::Stream> {
        let channels = self.config.channels as usize;
        let lost = feed.clock.clone();
        let fill = move |out: &mut [f32], _: &cpal::OutputCallbackInfo| feed.fill(out, channels);
        let failed = move |_| lost.lose_sound();
        let stream = self
            .device
            .build_output_stream(self.config, fill, failed, None)
            .ok()?;
        stream.play().ok()?;
        Some(stream)
    }
}

/// Plays the clips. Dropping it stops everything.
pub struct Player {
    clock: Arc<Clock>,
    canvas: Canvas,
    frames: Receiver<Frame>,
    /// How many pictures have come out of `frames`.
    taken: u64,
    /// A picture that isn't due yet.
    next: Option<Frame>,
    _stream: Option<cpal::Stream>,
    _programs: Vec<Running>,
}

impl Player {
    /// Plays from a time on the timeline.
    pub fn start(
        clips: &[Clip],
        canvas: Canvas,
        from: f64,
        volume: Volume,
        wake: Wake,
    ) -> Result<Player, String> {
        Player::play(clips, canvas, from, volume, wake, Speaker::find())
    }

    fn play(
        clips: &[Clip],
        canvas: Canvas,
        from: f64,
        volume: Volume,
        wake: Wake,
        speaker: Option<Speaker>,
    ) -> Result<Player, String> {
        const FAILED: &str = "The video can't be played.";
        let rest = graph::after(clips, from);
        if rest.is_empty() {
            return Err(FAILED.into());
        }
        let total = from + graph::seconds(&rest, &canvas);
        let rate = speaker.as_ref().map(|speaker| speaker.config.sample_rate);
        let clock = Arc::new(Clock::new(from, total, rate));

        let mut pictures = start_pictures(&rest, &canvas).map_err(|_| FAILED)?;
        let output = pictures.0.stdout.take().expect("piped");
        let mut programs = vec![pictures];
        let (to_window, frames) = sync_channel(8);
        let shared = clock.clone();
        thread::spawn(move || send_frames(output, canvas, to_window, &shared, &wake));

        let mut stream = None;
        if let Some(speaker) = speaker {
            let sound = start_sound(&rest, &canvas, speaker.config.sample_rate);
            let mut sound = sound.map_err(|_| FAILED)?;
            let output = sound.0.stdout.take().expect("piped");
            programs.push(sound);
            let (to_speaker, pairs) = sync_channel(32);
            thread::spawn(move || send_sound(output, to_speaker));
            stream = speaker.play(Feed {
                pairs,
                now: Vec::new().into_iter(),
                clock: clock.clone(),
                volume,
            });
            if stream.is_none() {
                clock.lose_sound();
            }
        }
        Ok(Player {
            clock,
            canvas,
            frames,
            taken: 0,
            next: None,
            _stream: stream,
            _programs: programs,
        })
    }

    /// The time on the timeline.
    pub fn position(&self) -> f64 {
        self.clock.position()
    }

    /// The newest picture that is due, if there is a new one.
    pub fn take(&mut self) -> Option<Frame> {
        let elapsed = self.position() - self.clock.from;
        let mut newest = None;
        loop {
            if self.next.is_none() {
                self.next = self.frames.try_recv().ok();
            }
            let due = self.taken as f64 * 1000.0 / self.canvas.fps as f64;
            if self.next.is_none() || due > elapsed {
                return newest;
            }
            newest = self.next.take();
            self.taken += 1;
        }
    }

    pub fn ended(&self) -> bool {
        self.position() >= self.clock.total
    }
}

fn send_frames(
    mut from: ChildStdout,
    canvas: Canvas,
    to: SyncSender<Frame>,
    clock: &Clock,
    wake: &Wake,
) {
    while let Ok(frame) = read_frame(&mut from, &canvas) {
        if to.send(frame).is_err() {
            return;
        }
        clock.ready();
        wake();
    }
    // Also when there was no picture at all, so that playback comes to an end.
    clock.ready();
    wake();
}

fn start_sound(clips: &[Clip], canvas: &Canvas, rate: u32) -> io::Result<Running> {
    let mut command = ffmpeg()?;
    graph::add_inputs(&mut command, clips);
    command
        .args(["-map", "[a]"])
        .args(["-ar", &rate.to_string(), "-ac", "2"])
        .args(["-f", "f32le", "pipe:1"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    graph::start(command, &graph::sound(clips, canvas))
}

fn send_sound(mut from: ChildStdout, to: SyncSender<Vec<[f32; 2]>>) {
    let mut bytes = [0; 8 * 1024];
    while from.read_exact(&mut bytes).is_ok() {
        let samples = bytes.as_chunks().0.iter().map(|b| f32::from_le_bytes(*b));
        let samples: Vec<f32> = samples.collect();
        if to.send(samples.as_chunks().0.to_vec()).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::*;
    use crate::edit::Crop;
    use crate::export::{FileType, export};
    use crate::progress::Progress;
    use crate::source::Source;
    use std::path::Path;
    use std::time::Duration;

    fn part(path: &Path, start: f64, end: f64) -> Clip {
        Clip {
            source: Arc::new(Source::open(path).unwrap()),
            start,
            end,
            turns: 0,
            crop: None,
            brightness: 0,
        }
    }

    fn no_wake() -> Wake {
        Arc::new(|| {})
    }

    fn full() -> Volume {
        Arc::new(AtomicU8::new(100))
    }

    fn colour(frame: &Frame, x: f64, y: f64) -> [u8; 3] {
        let column = (x * (frame.width - 1) as f64) as usize;
        let row = (y * (frame.height - 1) as f64) as usize;
        let at = (row * frame.width as usize + column) * 3;
        frame.rgb[at..at + 3].try_into().unwrap()
    }

    fn wait<T>(mut get: impl FnMut() -> Option<T>) -> T {
        let started = Instant::now();
        loop {
            if let Some(found) = get() {
                return found;
            }
            assert!(started.elapsed() < Duration::from_secs(10), "took too long");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn still_shows_the_spot() {
        let mut clip = part(&clip("plain-10s.mp4", &PLAIN, 10), 1.0, 9.0);
        clip.turns = 1;
        clip.crop = Some(Crop {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 0.6,
        });
        let canvas = Canvas::of(std::slice::from_ref(&clip)).unwrap();
        let stills = Stills::new(no_wake());
        stills.ask(clip.clone(), 4.5, canvas);
        let frame = wait(|| stills.take()).unwrap();
        assert_eq!((frame.width, frame.height), (canvas.width, canvas.height));

        let folder = folder("still_shows_the_spot");
        let saved = export(&[clip], FileType::Mp4, &folder, &Progress::default()).unwrap();
        let saved = saved.path;
        for (x, y) in [(0.1, 0.1), (0.9, 0.1), (0.1, 0.95), (0.9, 0.95), (0.5, 0.8)] {
            let (seen, saved) = (colour(&frame, x, y), colour_at(&saved, 3.5, x, y));
            assert!(
                near(seen, saved, 12),
                "({x}, {y}): {seen:?}, saved {saved:?}"
            );
        }
        assert!(near(colour(&frame, 0.5, 0.8), [grey(4); 3], 12), "second 4");
    }

    #[test]
    fn still_at_the_end_is_the_last_one_kept() {
        let clip = part(&clip("plain-10s.mp4", &PLAIN, 10), 1.0, 4.0);
        let canvas = Canvas::of(std::slice::from_ref(&clip)).unwrap();
        let stills = Stills::new(no_wake());
        stills.ask(clip, 4.0, canvas);
        let frame = wait(|| stills.take()).unwrap();
        assert!(near(colour(&frame, 0.5, 0.5), [grey(3); 3], 12));
    }

    #[test]
    fn still_at_the_end_of_a_video_with_longer_sound() {
        let look = [
            "-f",
            "lavfi",
            "-i",
            "color=red:s=64x64:r=30:d=3",
            "-f",
            "lavfi",
            "-i",
            "sine=440:r=48000:d=7",
            "-pix_fmt",
            "yuv420p",
        ];
        let video = make("longer-sound.mkv", &look);
        let end = Source::open(&video).unwrap().seconds;
        let clip = part(&video, 0.0, end);
        let canvas = Canvas::of(std::slice::from_ref(&clip)).unwrap();
        let stills = Stills::new(no_wake());
        stills.ask(clip, end, canvas);
        let frame = wait(|| stills.take()).unwrap();
        assert!(near(colour(&frame, 0.5, 0.5), RED, 30));
    }

    #[test]
    fn plays_many_pieces() {
        let folder = folder("plays_many_pieces").join("a long name ".repeat(12).trim_end());
        std::fs::create_dir_all(&folder).unwrap();
        let video = folder.join("x.mp4");
        std::fs::copy(clip("plain-4s.mp4", &PLAIN, 4), &video).unwrap();
        let clips = vec![part(&video, 1.0, 1.1); 150];
        let canvas = Canvas::of(&clips).unwrap().fit(64, 64, 30_000);
        let mut player = Player::play(&clips, canvas, 0.0, full(), no_wake(), None).unwrap();
        wait(|| player.take());
    }

    #[test]
    fn newest_request_wins() {
        let clip = part(&clip("plain-10s.mp4", &PLAIN, 10), 0.0, 10.0);
        let canvas = Canvas::of(std::slice::from_ref(&clip)).unwrap();
        let stills = Stills::new(no_wake());
        for n in 0..20 {
            stills.ask(clip.clone(), n as f64 * 0.45, canvas);
        }
        // Longer than two stills take, and far less than twenty.
        std::thread::sleep(Duration::from_millis(1500));
        let frame = stills.take().unwrap().unwrap();
        assert!(near(colour(&frame, 0.5, 0.5), [grey(8); 3], 12));
        assert!(stills.take().is_none());
    }

    #[test]
    fn missing_video_is_reported() {
        let folder = folder("missing_video_is_reported");
        let video = folder.join("gone.mp4");
        std::fs::copy(clip("plain-4s.mp4", &PLAIN, 4), &video).unwrap();
        let clip = part(&video, 0.0, 4.0);
        std::fs::remove_file(&video).unwrap();
        let canvas = Canvas::of(std::slice::from_ref(&clip)).unwrap();
        let stills = Stills::new(no_wake());
        stills.ask(clip, 1.0, canvas);
        assert!(wait(|| stills.take()).is_err());
    }

    fn two_clips() -> [Clip; 2] {
        let video = clip("plain-10s.mp4", &PLAIN, 10);
        [part(&video, 2.0, 3.0), part(&video, 7.0, 8.0)]
    }

    #[test]
    fn plays_across_clips() {
        let clips = two_clips();
        let canvas = Canvas::of(&clips).unwrap();
        let mut player = Player::play(&clips, canvas, 0.0, full(), no_wake(), None).unwrap();
        let mut greys = Vec::new();
        let started = Instant::now();
        while !player.ended() {
            assert!(started.elapsed() < Duration::from_secs(4), "took too long");
            if let Some(frame) = player.take() {
                // The picture belongs to the time shown.
                let expected = if player.position() < 0.9 {
                    Some(2)
                } else {
                    None
                };
                let level = colour(&frame, 0.5, 0.5);
                if let Some(second) = expected {
                    assert!(near(level, [grey(second); 3], 12), "{level:?}");
                }
                greys.push(level[0]);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!((player.position() - 2.0).abs() < 0.15);
        assert!(greys.len() > 30, "only {} pictures", greys.len());
        assert!(greys.last().unwrap().abs_diff(grey(7)) <= 12);
    }

    #[test]
    fn starts_in_the_middle() {
        let clips = two_clips();
        let canvas = Canvas::of(&clips).unwrap();
        let mut player = Player::play(&clips, canvas, 1.5, full(), no_wake(), None).unwrap();
        assert!((player.position() - 1.5).abs() < 0.1);
        let frame = wait(|| player.take());
        assert!(near(colour(&frame, 0.5, 0.5), [grey(7); 3], 12));
    }

    #[test]
    fn stopping_stops_the_programs() {
        let clips = two_clips();
        let canvas = Canvas::of(&clips).unwrap();
        let player = Player::start(&clips, canvas, 0.0, full(), no_wake()).unwrap();
        let ids: Vec<u32> = player._programs.iter().map(|p| p.0.id()).collect();
        assert!(!ids.is_empty());
        drop(player);
        for id in ids {
            let list = std::process::Command::new("tasklist")
                .args(["/FI", &format!("PID eq {id}")])
                .output()
                .unwrap();
            assert!(!String::from_utf8_lossy(&list.stdout).contains("ffmpeg"));
        }
    }

    #[test]
    fn volume_changes_what_is_heard_at_once() {
        let clock = Arc::new(Clock::new(0.0, 5.0, Some(48000)));
        clock.ready();
        let (send, pairs) = sync_channel(1);
        send.send(vec![[0.8, -0.4]; 100]).unwrap();
        let volume = full();
        let mut feed = Feed {
            pairs,
            now: Vec::new().into_iter(),
            clock: clock.clone(),
            volume: volume.clone(),
        };
        let mut heard = |percent| {
            volume.store(percent, Ordering::Relaxed);
            let mut out = [9.0; 4];
            feed.fill(&mut out, 2);
            out
        };
        assert_eq!(heard(100), [0.8, -0.4, 0.8, -0.4]);
        let half = heard(50);
        assert!(half[0] > 0.0 && half[0] < 0.8, "{half:?}");
        assert_eq!(half[1], -half[0] / 2.0);
        assert!(heard(10)[0] < half[0]);
        assert_eq!(heard(0).map(f32::abs), [0.0; 4]);
        assert_eq!(
            clock.position(),
            8.0 / 48000.0,
            "silence takes its time too"
        );
    }

    #[test]
    fn goes_on_without_the_sound_device() {
        let clock = Clock::new(3.0, 5.0, Some(48000));
        clock.ready();
        clock.played(48000);
        assert_eq!(clock.position(), 4.0);
        std::thread::sleep(Duration::from_millis(30));
        assert_eq!(clock.position(), 4.0, "only sound moves it");
        clock.lose_sound();
        std::thread::sleep(Duration::from_millis(100));
        let position = clock.position();
        assert!((4.08..4.5).contains(&position), "{position}");
    }

    #[test]
    fn waits_for_the_first_picture() {
        let clock = Clock::new(0.0, 5.0, None);
        std::thread::sleep(Duration::from_millis(30));
        assert_eq!(clock.position(), 0.0);
        clock.ready();
        std::thread::sleep(Duration::from_millis(50));
        assert!(clock.position() > 0.04);
    }
}
