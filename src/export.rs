//! Saves the finished video.

use crate::edit::Clip;
use crate::ffmpeg::ffmpeg;
use crate::graph::{self, Canvas};
use crate::progress::Progress;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::Stdio;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum FileType {
    Mp4,
    Mov,
    Mkv,
    WebM,
    Avi,
}

impl FileType {
    pub const ALL: [FileType; 5] = [
        FileType::Mp4,
        FileType::Mov,
        FileType::Mkv,
        FileType::WebM,
        FileType::Avi,
    ];

    pub fn name(self) -> &'static str {
        match self {
            FileType::Mp4 => "MP4",
            FileType::Mov => "MOV",
            FileType::Mkv => "MKV",
            FileType::WebM => "WebM",
            FileType::Avi => "AVI",
        }
    }

    fn extension(self) -> String {
        self.name().to_lowercase()
    }

    /// The type of a video, going by its name. Types the app can't save count as MP4.
    pub fn of(path: &Path) -> FileType {
        let extension = path.extension().unwrap_or_default().to_ascii_lowercase();
        FileType::ALL
            .into_iter()
            .find(|to| extension == to.extension().as_str())
            .unwrap_or(FileType::Mp4)
    }

    /// The quality is set so high that the loss can't be seen.
    fn settings(self) -> &'static str {
        match self {
            FileType::Mp4 => {
                "-c:v libx264 -preset medium -crf 17 -c:a aac -b:a 256k -movflags +faststart -f mp4"
            }
            FileType::Mov => {
                "-c:v libx264 -preset medium -crf 17 -c:a aac -b:a 256k -movflags +faststart -f mov"
            }
            FileType::Mkv => "-c:v libx264 -preset medium -crf 17 -c:a aac -b:a 256k -f matroska",
            FileType::WebM => {
                "-c:v libvpx-vp9 -crf 18 -b:v 0 -row-mt 1 -deadline good -cpu-used 4 \
                 -c:a libopus -b:a 192k -f webm"
            }
            FileType::Avi => "-c:v mpeg4 -vtag xvid -q:v 2 -c:a libmp3lame -b:a 256k -f avi",
        }
    }
}

#[derive(Debug)]
pub struct Saved {
    pub path: PathBuf,
    /// The names of videos of which parts couldn't be read.
    pub damaged: Vec<String>,
}

/// Saves the clips as one video, named after the first. It is written under a
/// temporary name first, so failing or cancelling never leaves half a video, and
/// it never replaces an existing file. The error is meant for the user.
pub fn export(
    clips: &[Clip],
    to: FileType,
    folder: &Path,
    progress: &Progress,
) -> Result<Saved, String> {
    let canvas = Canvas::of(clips).ok_or("There is nothing to export.")?;
    if let Some(clip) = clips.iter().find(|clip| !clip.source.path.is_file()) {
        return Err(format!(
            "“{}” can't be found any more. It may have been moved or renamed.",
            name(&clip.source.path)
        ));
    }
    let (path, partial) = reserve(&clips[0].source.path, to, folder).map_err(|_| {
        format!(
            "Can't save in “{}”. Choose another folder.",
            folder.display()
        )
    })?;
    let written = write(clips, &canvas, to, &partial, progress);
    let saved = written.and_then(|damaged| {
        fs::rename(&partial, &path).map_err(|_| "The finished video couldn't be renamed.")?;
        Ok(damaged)
    });
    match saved {
        Ok(damaged) => Ok(Saved { path, damaged }),
        Err(message) => {
            let _ = fs::remove_file(&partial);
            let _ = fs::remove_file(&path);
            Err(message)
        }
    }
}

fn name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into()
}

/// Finds a free name, and one for the unfinished video. Creates empty files, which
/// keep the names ours.
fn reserve(original: &Path, to: FileType, folder: &Path) -> io::Result<(PathBuf, PathBuf)> {
    let stem = original.file_stem().unwrap_or_default().to_string_lossy();
    let extension = to.extension();
    let mut number = 1;
    loop {
        let count = if number > 1 {
            format!("_{number}")
        } else {
            String::new()
        };
        let path = folder.join(format!("{stem}_edited{count}.{extension}"));
        let partial = folder.join(format!("{stem}_edited{count}.{extension}.partial"));
        let created = File::create_new(&path).and_then(|_| {
            File::create_new(&partial).inspect_err(|_| {
                let _ = fs::remove_file(&path);
            })
        });
        match created {
            Ok(_) => return Ok((path, partial)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => number += 1,
            Err(e) => return Err(e),
        }
    }
}

/// Says which videos couldn't be read completely.
fn write(
    clips: &[Clip],
    canvas: &Canvas,
    to: FileType,
    path: &Path,
    progress: &Progress,
) -> Result<Vec<String>, String> {
    const FAILED: &str = "The video couldn't be saved.";
    const TOO_LONG: i32 = 206;
    let mut command = ffmpeg().map_err(|_| "A part of Reelcut is missing. Run its setup again.")?;
    graph::add_inputs(&mut command, clips);
    let filters = format!(
        "{};{}",
        graph::pictures(clips, canvas),
        graph::sound(clips, canvas)
    );
    command
        .args(["-map", "[v]", "-map", "[a]", "-map_chapters", "-1"])
        .args(["-progress", "pipe:1", "-stats_period", "0.2"])
        .args(to.settings().split_whitespace())
        .arg("-y")
        .arg(path)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let running = graph::start(command, &filters);
    let mut running = running.map_err(|e| match e.raw_os_error() {
        Some(TOO_LONG) => "There are too many pieces. Export half of them, then join the results.",
        _ => FAILED,
    })?;

    // Read on another thread: the program stops when nobody reads its errors.
    let mut errors = running.0.stderr.take().expect("piped");
    let errors = std::thread::spawn(move || {
        let mut text = Vec::new();
        let _ = errors.read_to_end(&mut text);
        String::from_utf8_lossy(&text).into_owned()
    });
    let total = graph::seconds(clips, canvas);
    let mut frames = 0;
    let output = running.0.stdout.take().expect("piped");
    for line in BufReader::new(output).lines().map_while(Result::ok) {
        if let Some(count) = line.strip_prefix("frame=") {
            frames = count.trim().parse().unwrap_or(0);
        }
        let done = line.strip_prefix("out_time_us=");
        let done = done
            .and_then(|time| time.parse::<f64>().ok())
            .unwrap_or(0.0)
            / 1e6;
        let share = (done / total).clamp(progress.share().into(), 1.0);
        // Returning stops the program.
        progress.report(share).map_err(|_| "Cancelled.")?;
    }
    let finished = running.0.wait().is_ok_and(|status| status.success());
    let errors = errors.join().unwrap_or_default();
    let damaged = damaged(&errors, clips);
    if finished && frames >= graph::frame_count(clips, canvas) {
        return Ok(damaged);
    }
    eprintln!("{errors}");
    if errors.contains("No space left on device") {
        return Err("The drive is full. Free some space or choose another folder.".into());
    }
    if finished && !damaged.is_empty() {
        let names = damaged.join("”, “");
        return Err(format!("“{names}” can't be read at a part that is used."));
    }
    Err(FAILED.into())
}

/// The names of the clips that errors are about. FFmpeg goes on after them, and
/// the last good picture stays on. The errors look like "[in#2/mov @ 0f] …" and
/// "[vist#2:0/h264 @ 0f] …". Others are about small flaws that don't show.
fn damaged(errors: &str, clips: &[Clip]) -> Vec<String> {
    let mut names = Vec::new();
    for line in errors.lines() {
        let number = ["[in#", "[vist#", "[aist#"]
            .into_iter()
            .find_map(|start| line.strip_prefix(start))
            .and_then(|rest| rest.split(|c: char| !c.is_ascii_digit()).next())
            .and_then(|number| number.parse::<usize>().ok());
        let clip = number.and_then(|number| clips.get(number));
        let Some(clip) = clip else { continue };
        let name = name(&clip.source.path);
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_type_of_a_file() {
        for (name, expected) in [
            ("a.MOV", FileType::Mov),
            ("a.m4v", FileType::Mp4),
            ("a.3gp", FileType::Mp4),
            ("a.webm", FileType::WebM),
            ("a.mkv", FileType::Mkv),
            ("a.b.avi", FileType::Avi),
            ("a", FileType::Mp4),
        ] {
            assert_eq!(FileType::of(Path::new(name)), expected, "{name}");
        }
    }
}
