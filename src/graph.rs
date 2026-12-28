//! Turns clips into what FFmpeg needs to show or save them. Preview and export
//! both use this, so what is seen is what is saved.

use crate::edit::Clip;
use crate::ffmpeg::Running;
use std::io::{self, Write};
use std::process::{Command, Stdio};

/// More pictures per second than this only make the file larger.
const MOST_FPS: u32 = 60_000;
const SAMPLE_RATE: u32 = 48_000;

/// The size and speed of the finished video.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Canvas {
    pub width: u32,
    pub height: u32,
    /// Pictures per second, in thousandths.
    pub fps: u32,
}

impl Canvas {
    /// The first clip decides.
    pub fn of(clips: &[Clip]) -> Option<Canvas> {
        let first = clips.first()?;
        let (_, _, width, height) = first.crop_pixels();
        Some(Canvas {
            width,
            height,
            fps: first.source.fps.min(MOST_FPS),
        })
    }

    /// The same shape, made to fit in this size and speed.
    pub fn fit(self, width: u32, height: u32, fps: u32) -> Canvas {
        let across = width as f64 / self.width as f64;
        let down = height as f64 / self.height as f64;
        let scale = across.min(down).min(1.0);
        let even = |side: u32| ((side as f64 * scale) as u32 & !1).max(2);
        Canvas {
            width: even(self.width),
            height: even(self.height),
            fps: self.fps.min(fps),
        }
    }

    /// The size of a picture that is made to fit in.
    fn size_inside(&self, width: u32, height: u32) -> (u32, u32) {
        let across = self.width as f64 / width as f64;
        let down = self.height as f64 / height as f64;
        let scale = across.min(down);
        // Sizes are even, so a picture of the same shape can miss a line or two.
        // Filling them stretches it too little to see.
        let side = |side: u32, whole: u32| {
            let side = (side as f64 * scale) as u32 & !1;
            if whole - side <= 2 {
                whole
            } else {
                side.max(2)
            }
        };
        (side(width, self.width), side(height, self.height))
    }

    fn seconds(&self, frames: u32) -> f64 {
        frames as f64 * 1000.0 / self.fps as f64
    }
}

/// How many pictures each clip gets. Borders are rounded by their place on the
/// timeline; rounding each clip's length would add up over many clips.
fn frames(clips: &[Clip], canvas: &Canvas) -> Vec<u32> {
    let frame_at = |time: f64| (time * canvas.fps as f64 / 1000.0).round() as u32;
    let mut begins = 0.0;
    let count = |clip: &Clip| {
        let ends = begins + clip.seconds();
        let count = frame_at(ends) - frame_at(begins);
        begins = ends;
        count.max(1)
    };
    clips.iter().map(count).collect()
}

/// How long the finished video is.
pub fn seconds(clips: &[Clip], canvas: &Canvas) -> f64 {
    canvas.seconds(frame_count(clips, canvas))
}

/// How many pictures the finished video has.
pub fn frame_count(clips: &[Clip], canvas: &Canvas) -> u32 {
    frames(clips, canvas).iter().sum()
}

/// What is left of the clips from a time on.
pub fn after(clips: &[Clip], time: f64) -> Vec<Clip> {
    let mut begins = 0.0;
    let rest = clips.iter().filter_map(|clip| {
        let into = (time - begins).max(0.0);
        begins += clip.seconds();
        (into < clip.seconds()).then(|| Clip {
            start: clip.start + into,
            ..clip.clone()
        })
    });
    rest.collect()
}

/// Adds the clips to a command, and says that `start` gives it the filters.
///
/// Reading begins some pictures before each clip, at times below 0, because the
/// picture that shows at the start of a clip can be much older than that.
pub fn add_inputs(command: &mut Command, clips: &[Clip]) {
    // Windows limits how long a command is. Without the folder, a few hundred
    // clips fit. Windows can't start programs in very deep folders, though.
    let folder = clips.first().and_then(|clip| clip.source.path.parent());
    let folder = folder.filter(|folder| folder.as_os_str().len() < 240);
    if let Some(folder) = folder {
        command.current_dir(folder);
    }
    for clip in clips {
        // After the start of the last picture there is none left to show.
        let last = clip.source.seconds - 1000.0 / clip.source.fps as f64;
        let start = clip.start.min(last).max(0.0);
        let path = &clip.source.path;
        let short = folder.and_then(|folder| path.strip_prefix(folder).ok());
        command
            .args(["-noaccurate_seek", "-ss", &format!("{start:.6}"), "-i"])
            .arg(short.unwrap_or(path));
    }
    command
        .args(["-/filter_complex", "pipe:0"])
        .stdin(Stdio::piped());
}

/// Starts a command made with `add_inputs`.
pub fn start(mut command: Command, filters: &str) -> io::Result<Running> {
    let mut running = Running(command.spawn()?);
    let mut input = running.0.stdin.take().expect("piped");
    input.write_all(filters.as_bytes())?;
    Ok(running)
}

/// The filters that make the picture. The result is called `[v]`.
pub fn pictures(clips: &[Clip], canvas: &Canvas) -> String {
    let Canvas { width, height, fps } = canvas;
    let parts = clips.iter().zip(frames(clips, canvas)).enumerate();
    let parts = parts.map(|(n, (clip, frames))| {
        let source = &clip.source;
        let turns = "transpose=clock,".repeat(clip.turns.into());
        let (x, y, w, h) = clip.crop_pixels();
        let (inside_w, inside_h) = canvas.size_inside(w, h);
        let brighten = brighten(clip.brightness);
        format!(
            "[{n}:{}]fps={fps}/1000:start_time=0,scale={}:{},setsar=1,{turns}crop={w}:{h}:{x}:{y},\
             scale={inside_w}:{inside_h},{brighten}\
             pad={width}:{height}:(ow-iw)/2:(oh-ih)/2,setsar=1,\
             tpad=stop=-1:stop_mode=clone,trim=end_frame={frames},setpts=PTS-STARTPTS,\
             format=yuv420p[v{n}];",
            source.picture, source.width, source.height
        )
    });
    join(parts.collect(), "v", clips.len(), "v=1:a=0")
}

/// Makes the tones between black and white lighter or darker. Black and white
/// stay as they are, so nothing turns grey or is lost.
fn brighten(brightness: i8) -> String {
    if brightness == 0 {
        return String::new();
    }
    let power = 2f64.powf(-brightness as f64 / 100.0);
    // `gammaval` takes black to be 16 and white to be 235. Many phones use 0 to 255.
    format!("scale=out_range=tv,format=yuv420p|yuv420p10le,lutyuv=y=gammaval({power:.4}),")
}

/// The filters that make the sound. The result is called `[a]`.
pub fn sound(clips: &[Clip], canvas: &Canvas) -> String {
    let parts = clips.iter().zip(frames(clips, canvas)).enumerate();
    let parts = parts.map(|(n, (clip, frames))| {
        let from = match clip.source.sound {
            Some(sound) => {
                // Otherwise it would get quieter.
                let both = if clip.source.mono {
                    "pan=stereo|c0=c0|c1=c0,"
                } else {
                    ""
                };
                format!(
                    "[{n}:{sound}]atrim=start=0,aresample={SAMPLE_RATE}:async=1:first_pts=0,\
                     {both}aformat=sample_fmts=fltp:channel_layouts=stereo,apad"
                )
            }
            None => format!("anullsrc=r={SAMPLE_RATE}:cl=stereo,aformat=sample_fmts=fltp"),
        };
        let seconds = canvas.seconds(frames);
        format!("{from},atrim=duration={seconds:.6},asetpts=PTS-STARTPTS[a{n}];")
    });
    join(parts.collect(), "a", clips.len(), "v=0:a=1")
}

fn join(mut filters: String, kind: &str, count: usize, streams: &str) -> String {
    for n in 0..count {
        filters += &format!("[{kind}{n}]");
    }
    filters + &format!("concat=n={count}:{streams}[{kind}]")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::Source;
    use std::sync::Arc;

    fn clip(width: u32, height: u32, fps: u32, start: f64, end: f64) -> Clip {
        let source = Source {
            path: "a".into(),
            width,
            height,
            fps,
            seconds: 10.0,
            picture: 0,
            sound: None,
            mono: false,
        };
        Clip {
            source: Arc::new(source),
            start,
            end,
            turns: 0,
            crop: None,
            brightness: 0,
        }
    }

    #[test]
    fn the_first_clip_sets_the_canvas() {
        let mut first = clip(1281, 720, 240_000, 0.0, 1.0);
        first.turns = 1;
        let canvas = Canvas::of(&[first, clip(100, 100, 25_000, 0.0, 1.0)]);
        let expected = Canvas {
            width: 720,
            height: 1280,
            fps: 60_000,
        };
        assert_eq!(canvas, Some(expected));
        assert_eq!(Canvas::of(&[]), None);
    }

    #[test]
    fn a_smaller_canvas_keeps_its_shape() {
        let canvas = |width, height, fps| Canvas { width, height, fps };
        let full = canvas(1920, 1080, 60_000);
        assert_eq!(full.fit(960, 960, 30_000), canvas(960, 540, 30_000));
        assert_eq!(full.fit(4000, 4000, 90_000), full);
        assert_eq!(
            canvas(1080, 1920, 25_000).fit(960, 540, 30_000),
            canvas(302, 540, 25_000)
        );
    }

    #[test]
    fn rounding_leaves_no_black_line() {
        let canvas = |width, height| Canvas {
            width,
            height,
            fps: 30_000,
        };
        assert_eq!(canvas(302, 170).size_inside(640, 360), (302, 170));
        assert_eq!(canvas(640, 360).size_inside(640, 360), (640, 360));
        assert_eq!(canvas(640, 360).size_inside(360, 640), (202, 360));
        assert_eq!(canvas(640, 360).size_inside(320, 240), (480, 360));
        assert_eq!(canvas(1920, 1080).size_inside(1920, 800), (1920, 800));
    }

    #[test]
    fn what_is_left_after_a_time() {
        let clips = [
            clip(640, 360, 30_000, 1.0, 4.0),
            clip(640, 360, 30_000, 5.0, 9.0),
        ];
        let left = after(&clips, 4.5);
        assert_eq!(left.len(), 1);
        assert_eq!((left[0].start, left[0].end), (6.5, 9.0));
        let left = after(&clips, 1.0);
        assert_eq!((left[0].start, left[0].end), (2.0, 4.0));
        assert_eq!(left.len(), 2);
        assert!(after(&clips, 7.0).is_empty());
    }
}
