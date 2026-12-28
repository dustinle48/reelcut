//! Clips made with FFmpeg, and measurements of finished videos. The
//! measurements call FFmpeg directly, not through the code they check.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

pub const RED: [u8; 3] = [255, 0, 0];
pub const GREEN: [u8; 3] = [0, 255, 0];
pub const BLUE: [u8; 3] = [0, 0, 255];
pub const WHITE: [u8; 3] = [255, 255, 255];
pub const BLACK: [u8; 3] = [0, 0, 0];

pub struct Look {
    pub size: (u32, u32),
    /// In thousandths.
    pub fps: u32,
    pub sound: bool,
    /// Stored lying on its side, with a note to turn it, as phones do.
    pub turned: bool,
}

pub const PLAIN: Look = Look {
    size: (640, 360),
    fps: 30000,
    sound: true,
    turned: false,
};

pub fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

pub fn run(program: &str, args: &[&str]) -> Vec<u8> {
    let output = Command::new(root().join("ffmpeg").join(program))
        .args(args)
        .output()
        .expect("run setup.ps1 first");
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{program} {args:?}: {errors}");
    output.stdout
}

/// A new, empty folder for one test.
pub fn folder(name: &str) -> PathBuf {
    let path = root().join("target/results").join(name);
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    path
}

/// The settings for each type of file that the clips use.
fn settings(extension: &str) -> &'static [&'static str] {
    match extension {
        "webm" => &[
            "-c:v",
            "libvpx-vp9",
            "-crf",
            "20",
            "-b:v",
            "0",
            "-deadline",
            "realtime",
            "-cpu-used",
            "8",
            "-c:a",
            "libopus",
        ],
        "avi" => &["-c:v", "mpeg4", "-q:v", "2", "-c:a", "libmp3lame"],
        _ => &[
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-crf",
            "12",
            "-c:a",
            "aac",
        ],
    }
}

/// Makes a file once and keeps it. `arguments` leaves out the file itself.
pub fn make(name: &str, arguments: &[&str]) -> PathBuf {
    static MAKING: Mutex<()> = Mutex::new(());
    let _guard = MAKING.lock().unwrap_or_else(|e| e.into_inner());
    let folder = root().join("target/clips");
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join(name);
    if !path.exists() {
        // Written under another name so that a stopped run leaves no half clip.
        let partial = folder.join(format!("{}-{name}", std::process::id()));
        let mut all = vec!["-y", "-loglevel", "error"];
        all.extend(arguments);
        all.push(partial.to_str().unwrap());
        run("ffmpeg.exe", &all);
        std::fs::rename(&partial, &path).unwrap();
    }
    path
}

/// A clip whose quarters are red, green, blue and white, clockwise from the top
/// left except that blue is below red. The square in the middle is grey and
/// gets lighter every second, up to second 10: see `grey`.
pub fn clip(name: &str, look: &Look, seconds: u32) -> PathBuf {
    let (w, h) = look.size;
    let fps = look.fps;
    let picture = format!(
        "color=black:s={w}x{h}:r={fps}/1000:d={seconds},format=gbrp,\
         drawbox=0:0:iw/2:ih/2:0xff0000:fill,drawbox=iw/2:0:iw/2:ih/2:0x00ff00:fill,\
         drawbox=0:ih/2:iw/2:ih/2:0x0000ff:fill,drawbox=iw/2:ih/2:iw/2:ih/2:0xffffff:fill{}",
        (0..=10)
            .map(|s| {
                let level = grey(s);
                format!(
                    ",drawbox=iw/2-ih/8:ih/2-ih/8:ih/4:ih/4:0x{level:02x}{level:02x}{level:02x}:fill\
                     :enable='gte(t,{s})'"
                )
            })
            .collect::<String>()
    );
    let extension = name.rsplit('.').next().unwrap();
    let tone = format!("sine=440:r=48000:d={seconds}");
    let mut arguments = vec!["-f", "lavfi", "-i", &picture];
    if look.sound {
        arguments.extend(["-f", "lavfi", "-i", &tone]);
    }
    arguments.extend(["-pix_fmt", "yuv420p"]);
    arguments.extend(settings(extension));
    if !look.turned {
        return make(name, &arguments);
    }
    let lying = make(&format!("lying-{name}"), &arguments);
    let lying = lying.to_str().unwrap();
    make(
        name,
        &["-display_rotation", "90", "-i", lying, "-c", "copy"],
    )
}

/// The grey of the middle square during a second of the clip.
pub fn grey(second: u8) -> u8 {
    40 + 20 * second
}

/// The colour at a place, given as shares of the picture.
pub fn colour_at(video: &Path, seconds: f64, x: f64, y: f64) -> [u8; 3] {
    let seconds = seconds.to_string();
    let spot = format!("crop=8:8:(iw-8)*{x}:(ih-8)*{y},scale=1:1:flags=area");
    let pixel = run(
        "ffmpeg.exe",
        &[
            "-loglevel",
            "error",
            "-ss",
            &seconds,
            "-i",
            video.to_str().unwrap(),
            "-frames:v",
            "1",
            "-vf",
            &spot,
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
            "-",
        ],
    );
    pixel.try_into().expect("one pixel")
}

pub fn near(a: [u8; 3], b: [u8; 3], most: u8) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= most)
}

#[track_caller]
pub fn assert_colour(video: &Path, seconds: f64, (x, y): (f64, f64), expected: [u8; 3]) {
    let found = colour_at(video, seconds, x, y);
    assert!(
        near(found, expected, 30),
        "{} at {seconds} s, ({x}, {y}): {found:?} instead of {expected:?}",
        video.display()
    );
}

/// The colours in the four corners: top left, top right, bottom left, bottom right.
#[track_caller]
pub fn assert_corners(video: &Path, seconds: f64, corners: [[u8; 3]; 4]) {
    let places = [(0.1, 0.1), (0.9, 0.1), (0.1, 0.9), (0.9, 0.9)];
    for (place, expected) in places.into_iter().zip(corners) {
        assert_colour(video, seconds, place, expected);
    }
}

/// How long the picture and the sound are, measured by reading all of both.
pub fn lengths(video: &Path) -> (f64, f64) {
    let end = |stream: &str| -> f64 {
        let packets = run(
            "ffprobe.exe",
            &[
                "-v",
                "error",
                "-select_streams",
                stream,
                "-show_entries",
                "packet=pts_time,duration_time",
                "-of",
                "csv=p=0",
                video.to_str().unwrap(),
            ],
        );
        String::from_utf8(packets)
            .unwrap()
            .lines()
            .filter_map(|line| {
                let mut parts = line.split(',').map(|p| p.parse::<f64>());
                let start = parts.next()?.ok()?;
                Some(start + parts.next().and_then(Result::ok).unwrap_or(0.0))
            })
            .fold(0.0, f64::max)
    };
    (end("v:0"), end("a:0"))
}

pub fn size(video: &Path) -> (u32, u32) {
    let text = run(
        "ffprobe.exe",
        &[
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height",
            "-of",
            "csv=p=0",
            video.to_str().unwrap(),
        ],
    );
    let text = String::from_utf8(text).unwrap();
    let (w, h) = text.trim().trim_end_matches(',').split_once(',').unwrap();
    (w.parse().unwrap(), h.parse().unwrap())
}
