//! Small pictures and the loudness of each video, for the timeline.

use crate::ffmpeg::{Running, ffmpeg};
use crate::graph::Canvas;
use crate::preview::{Frame, Wake, read_frame};
use crate::source::Source;
use std::collections::{HashMap, VecDeque};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

/// The height of the pictures in pixels. They are drawn a bit smaller.
const HEIGHT: u32 = 72;
const MOST_PICTURES: usize = 40;
/// How many times per second the loudness is measured.
const PER_SECOND: usize = 20;
const SAMPLE_RATE: usize = 8000;

#[derive(Default)]
struct Strip {
    /// With their times, in the order they were made.
    pictures: Vec<(f64, Frame)>,
    /// The loudest sample of each short piece, from 0 to 1.
    peaks: Vec<f32>,
    has_all_pictures: bool,
    has_all_sound: bool,
}

enum Made {
    Picture(f64, Frame),
    Peaks(Vec<f32>),
    AllPictures,
    AllSound,
}

/// Made in the background, one video after the other.
pub struct Lanes {
    strips: HashMap<PathBuf, Strip>,
    to_make: Sender<Arc<Source>>,
    made: Receiver<(PathBuf, Made)>,
}

impl Lanes {
    pub fn new(wake: Wake) -> Self {
        let (to_make, sources) = channel::<Arc<Source>>();
        let (send, made) = channel();
        thread::spawn(move || work(&sources, &send, &wake));
        Self {
            strips: HashMap::new(),
            to_make,
            made,
        }
    }

    /// Starts on a video, unless that was done before.
    pub fn want(&mut self, source: &Arc<Source>) {
        if !self.strips.contains_key(&source.path) {
            self.strips.insert(source.path.clone(), Strip::default());
            let _ = self.to_make.send(source.clone());
        }
    }

    /// Takes in what has been made since the last time.
    pub fn collect(&mut self) {
        for (path, part) in self.made.try_iter() {
            let strip = self.strips.entry(path).or_default();
            match part {
                Made::Picture(time, frame) => strip.pictures.push((time, frame)),
                Made::Peaks(peaks) => strip.peaks.extend(peaks),
                Made::AllPictures => strip.has_all_pictures = true,
                Made::AllSound => strip.has_all_sound = true,
            }
        }
    }

    /// Whether there is nothing more to wait for, also if reading them failed.
    pub fn has_all_pictures(&self, path: &Path) -> bool {
        self.strips.get(path).is_some_and(|s| s.has_all_pictures)
    }

    pub fn has_all_sound(&self, path: &Path) -> bool {
        self.strips.get(path).is_some_and(|s| s.has_all_sound)
    }

    /// The picture nearest to a time, and its number, which never changes.
    pub fn picture(&self, path: &Path, at: f64) -> Option<(usize, &Frame)> {
        let pictures = self.strips.get(path)?.pictures.iter().enumerate();
        let away = |time: f64| (time - at).abs();
        let nearest = pictures.min_by(|(_, a), (_, b)| away(a.0).total_cmp(&away(b.0)));
        nearest.map(|(number, (_, frame))| (number, frame))
    }

    /// How loud it gets between two times, from 0 to 1. `None` if there is no
    /// sound, or if it hasn't been read yet.
    pub fn loudness(&self, path: &Path, from: f64, to: f64) -> Option<f32> {
        let peaks = &self.strips.get(path)?.peaks;
        let place = |time: f64| (time * PER_SECOND as f64) as usize;
        let last = place(to).max(place(from)).min(peaks.len().checked_sub(1)?);
        let range = peaks.get(place(from)..=last)?;
        range.iter().copied().reduce(f32::max)
    }
}

/// Pictures of all videos come first, because reading sound takes longer.
/// `None`: the window is gone.
fn work(
    sources: &Receiver<Arc<Source>>,
    made: &Sender<(PathBuf, Made)>,
    wake: &Wake,
) -> Option<()> {
    let send = |source: &Source, part| {
        let is_wanted = made.send((source.path.clone(), part)).is_ok();
        wake();
        is_wanted
    };
    let mut silent = VecDeque::new();
    loop {
        let next = if silent.is_empty() {
            Some(sources.recv().ok()?)
        } else {
            sources.try_recv().ok()
        };
        if let Some(source) = next {
            make_pictures(&source, &|part| send(&source, part))?;
            send(&source, Made::AllPictures).then_some(())?;
            silent.push_back(source);
        } else if let Some(source) = silent.pop_front() {
            make_peaks(&source, &|part| send(&source, part))?;
            send(&source, Made::AllSound).then_some(())?;
        }
    }
}

/// Every picture is looked up on its own, so large files aren't read whole.
fn make_pictures(source: &Source, send: &impl Fn(Made) -> bool) -> Option<()> {
    let canvas = Canvas {
        width: ((source.width * HEIGHT / source.height) & !1).max(2),
        height: HEIGHT,
        fps: source.fps,
    };
    let count = (source.seconds as usize).clamp(1, MOST_PICTURES);
    // From coarse to fine, so that the whole clip is soon covered.
    let order = [8, 4, 2, 1].into_iter().flat_map(|step| {
        let is_new = move |n: &usize| step == 8 || !n.is_multiple_of(step * 2);
        (0..count).step_by(step).filter(is_new)
    });
    for n in order {
        let time = (n as f64 + 0.5) * source.seconds / count as f64;
        // A picture that can't be read is left out.
        if let Ok(frame) = make_picture(source, time, &canvas)
            && !send(Made::Picture(time, frame))
        {
            return None;
        }
    }
    Some(())
}

fn make_picture(source: &Source, time: f64, canvas: &Canvas) -> io::Result<Frame> {
    let mut command = ffmpeg()?;
    // Takes the picture at the last place where decoding can start, which is quick.
    command
        .args(["-noaccurate_seek", "-ss", &format!("{time:.3}")])
        .arg("-i")
        .arg(&source.path)
        .args(["-map", &format!("0:{}", source.picture)])
        .args(["-frames:v", "1", "-vf"])
        .arg(format!("scale={}:{}", canvas.width, canvas.height))
        .args(["-f", "rawvideo", "-pix_fmt", "rgb24", "pipe:1"]);
    let mut running = start(&mut command)?;
    read_frame(running.0.stdout.as_mut().expect("piped"), canvas)
}

fn make_peaks(source: &Source, send: &impl Fn(Made) -> bool) -> Option<()> {
    let Some(sound) = source.sound else {
        return Some(());
    };
    let start = || {
        let mut command = ffmpeg()?;
        command
            .arg("-i")
            .arg(&source.path)
            .args(["-map", &format!("0:{sound}")])
            .args(["-af", "aresample=async=1:first_pts=0"])
            .args(["-ac", "1", "-ar", &SAMPLE_RATE.to_string()])
            .args(["-f", "f32le", "pipe:1"]);
        start(&mut command)
    };
    let Ok(mut running) = start() else {
        return Some(());
    };
    let output = running.0.stdout.as_mut().expect("piped");
    // Two seconds at a time.
    let mut bytes = [0; SAMPLE_RATE * 4 * 2];
    loop {
        let count = read_most(output, &mut bytes);
        let sample = |b: &[u8; 4]| f32::from_le_bytes(*b).abs();
        let peak = |piece: &[u8]| {
            let samples = piece.as_chunks().0;
            samples.iter().map(sample).fold(0.0, f32::max)
        };
        let peaks: Vec<f32> = bytes[..count]
            .chunks(SAMPLE_RATE * 4 / PER_SECOND)
            .map(peak)
            .collect();
        if peaks.is_empty() {
            return Some(());
        }
        if !send(Made::Peaks(peaks)) {
            return None;
        }
    }
}

/// Fills `bytes` unless the end comes first, and says how far it got.
fn read_most(from: &mut impl Read, bytes: &mut [u8]) -> usize {
    let mut count = 0;
    while count < bytes.len() {
        match from.read(&mut bytes[count..]) {
            Ok(0) | Err(_) => break,
            Ok(more) => count += more,
        }
    }
    count
}

fn start(command: &mut Command) -> io::Result<Running> {
    command.stdout(Stdio::piped()).stderr(Stdio::null());
    Ok(Running(command.spawn()?))
}
