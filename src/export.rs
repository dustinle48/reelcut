//! Saves the finished video.

use crate::edit::Clip;
use crate::ffmpeg::{Running, ffmpeg};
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

/// Saves the clips as one video, named after the first. It is written under a
/// temporary name first, so failing or cancelling never leaves half a video, and
/// it never replaces an existing file. The error is meant for the user.
pub fn export(
    clips: &[Clip],
    to: FileType,
    folder: &Path,
    progress: &Progress,
) -> Result<PathBuf, String> {
    let canvas = Canvas::of(clips).ok_or("There is nothing to export.")?;
    if let Some(clip) = clips.iter().find(|clip| !clip.source.path.is_file()) {
        return Err(format!(
            "“{}” can't be found any more. It may have been moved or renamed.",
            name(&clip.source.path)
        ));
    }
    let path = reserve(&clips[0].source.path, to, folder).map_err(|_| {
        format!(
            "Can't save in “{}”. Choose another folder.",
            folder.display()
        )
    })?;
    let mut partial = path.clone().into_os_string();
    partial.push(".partial");
    let partial = PathBuf::from(partial);
    let written = write(clips, &canvas, to, &partial, progress);
    let saved = written.and_then(|()| {
        fs::rename(&partial, &path).map_err(|_| "The finished video couldn't be renamed.".into())
    });
    if let Err(message) = saved {
        let _ = fs::remove_file(&partial);
        let _ = fs::remove_file(&path);
        return Err(message);
    }
    Ok(path)
}

fn name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into()
}

/// Finds a free name and creates an empty file, which keeps the name ours.
fn reserve(original: &Path, to: FileType, folder: &Path) -> io::Result<PathBuf> {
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
        match File::create_new(&path) {
            Ok(_) => return Ok(path),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => number += 1,
            Err(e) => return Err(e),
        }
    }
}

fn write(
    clips: &[Clip],
    canvas: &Canvas,
    to: FileType,
    path: &Path,
    progress: &Progress,
) -> Result<(), String> {
    const FAILED: &str = "The video couldn't be saved.";
    let mut command = ffmpeg().map_err(|_| "A part of Reelcut is missing. Run its setup again.")?;
    graph::add_inputs(&mut command, clips);
    let filters = format!(
        "{};{}",
        graph::pictures(clips, canvas),
        graph::sound(clips, canvas)
    );
    command
        .args(["-filter_complex", &filters, "-map", "[v]", "-map", "[a]"])
        .args(["-progress", "pipe:1", "-stats_period", "0.2"])
        .args(to.settings().split_whitespace())
        .arg("-y")
        .arg(path)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut running = Running(command.spawn().map_err(|_| FAILED)?);

    // Read on another thread: the program stops when nobody reads its errors.
    let mut errors = running.0.stderr.take().expect("piped");
    let errors = std::thread::spawn(move || {
        let mut text = Vec::new();
        let _ = errors.read_to_end(&mut text);
        String::from_utf8_lossy(&text).into_owned()
    });
    let total = graph::seconds(clips, canvas);
    let output = running.0.stdout.take().expect("piped");
    for line in BufReader::new(output).lines().map_while(Result::ok) {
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
    if finished {
        return Ok(());
    }
    eprintln!("{errors}");
    if errors.contains("No space left on device") {
        return Err("The drive is full. Free some space or choose another folder.".into());
    }
    Err(FAILED.into())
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
