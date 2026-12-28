//! What the app needs to know about a video.

use crate::ffmpeg::ffprobe;
use serde_json::Value;
use std::path::{Path, PathBuf};

pub struct Source {
    pub path: PathBuf,
    /// The size as shown: upright, with square pixels.
    pub width: u32,
    pub height: u32,
    /// Pictures per second, in thousandths.
    pub fps: u32,
    pub seconds: f64,
    /// The numbers of the picture and the sound inside the file.
    pub picture: usize,
    pub sound: Option<usize>,
    /// Whether the sound has only one channel.
    pub mono: bool,
}

const NOT_A_VIDEO: &str = "This isn't a video the app can open.";

impl Source {
    /// The time of the picture nearest to a time.
    pub fn nearest_picture(&self, time: f64) -> f64 {
        let fps = self.fps as f64 / 1000.0;
        (time * fps).round() / fps
    }

    /// The error is meant for the user.
    pub fn open(path: &Path) -> Result<Source, String> {
        // An absolute path can't be mistaken for an option.
        let path = std::path::absolute(path).map_err(|_| NOT_A_VIDEO)?;
        if !path.is_file() {
            return Err("This file can't be found.".into());
        }
        let output = ffprobe()
            .and_then(|mut command| {
                command
                    .args(["-show_streams", "-show_format", "-of", "json"])
                    .arg(&path)
                    .output()
            })
            .map_err(|_| "A part of Reelcut is missing. Run its setup again.")?;
        let facts = serde_json::from_slice(&output.stdout).map_err(|_| NOT_A_VIDEO)?;
        Source::read(path, &facts).ok_or(NOT_A_VIDEO.into())
    }

    fn read(path: PathBuf, facts: &Value) -> Option<Source> {
        let streams = facts["streams"].as_array()?;
        let first = |kind: &str| {
            streams.iter().position(|stream| {
                let is_cover = stream["disposition"]["attached_pic"] == 1;
                stream["codec_type"] == kind && !is_cover
            })
        };
        let picture = first("video")?;
        let video = &streams[picture];

        let (mut width, height) = (number(&video["width"])?, number(&video["height"])?);
        width *= ratio(&video["sample_aspect_ratio"], ':').unwrap_or(1.0);
        let turn = video["side_data_list"]
            .as_array()
            .and_then(|notes| notes.iter().find_map(|note| note["rotation"].as_f64()));
        let on_its_side = turn.is_some_and(|degrees| (degrees / 90.0).round() as i32 % 2 != 0);
        let (width, height) = if on_its_side {
            (height, width)
        } else {
            (width, height)
        };

        let fps = ratio(&video["avg_frame_rate"], '/').unwrap_or(30.0);
        // The time starts with whatever comes first in the file.
        let begin = number(&facts["format"]["start_time"]).unwrap_or(0.0);
        let end = match number(&video["duration"]) {
            Some(length) => number(&video["start_time"]).unwrap_or(0.0) + length,
            None => {
                let whole = number(&facts["format"]["duration"]).unwrap_or(0.0);
                last_picture_ends(&path, picture, begin + whole, 1.0 / fps)?
            }
        };
        let seconds = Some(end - begin).filter(|seconds| *seconds > 0.0)?;
        let sound = first("audio");
        Some(Source {
            path,
            width: width.round() as u32,
            height: height.round() as u32,
            fps: (fps * 1000.0).round() as u32,
            seconds,
            picture,
            sound,
            mono: sound.is_some_and(|sound| streams[sound]["channels"] == 1),
        })
    }
}

/// Finds the end of the picture by looking near the end of the file. MKV and WebM
/// only note how long the longest part is, or nothing at all.
fn last_picture_ends(path: &Path, picture: usize, end: f64, usual: f64) -> Option<f64> {
    let look = |from: f64| {
        let mut command = ffprobe().ok()?;
        command.args(["-select_streams", &picture.to_string()]);
        if from > 0.0 {
            // From the last place before this where reading can start.
            command.args(["-read_intervals", &format!("{from:.3}%")]);
        }
        command
            .args(["-show_entries", "packet=pts_time,duration_time"])
            .args(["-of", "json"])
            .arg(path);
        let facts: Value = serde_json::from_slice(&command.output().ok()?.stdout).ok()?;
        let packets = facts["packets"].as_array()?.iter();
        let ends = packets.filter_map(|packet| {
            let length = number(&packet["duration_time"]).unwrap_or(usual);
            Some(number(&packet["pts_time"])? + length)
        });
        ends.reduce(f64::max)
    };
    // About once in a hundred times, ffprobe 9.1 finds nothing after a jump.
    look(end - 1.0).or_else(|| look(0.0))
}

/// Some numbers are given as text.
fn number(value: &Value) -> Option<f64> {
    value.as_f64().or_else(|| value.as_str()?.parse().ok())
}

/// A ratio such as "30000/1001". Unknown ones are given as "0/0" or "0:1".
fn ratio(value: &Value, separator: char) -> Option<f64> {
    let (a, b) = value.as_str()?.split_once(separator)?;
    let ratio = a.parse::<f64>().ok()? / b.parse::<f64>().ok()?;
    (ratio.is_finite() && ratio > 0.0).then_some(ratio)
}
