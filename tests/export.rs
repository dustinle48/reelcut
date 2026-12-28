mod common;

use common::*;
use reelcut::edit::{Clip, Crop};
use reelcut::export::{FileType, export};
use reelcut::progress::Progress;
use reelcut::source::Source;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const PLAIN_CORNERS: [[u8; 3]; 4] = [RED, GREEN, BLUE, WHITE];

fn whole(path: &Path) -> Clip {
    let source = Arc::new(Source::open(path).unwrap());
    Clip {
        start: 0.0,
        end: source.seconds,
        source,
        turns: 0,
        crop: None,
    }
}

fn part(path: &Path, start: f64, end: f64) -> Clip {
    Clip {
        start,
        end,
        ..whole(path)
    }
}

/// Exports to MP4 in a new folder.
fn mp4(test: &str, clips: &[Clip]) -> PathBuf {
    export(clips, FileType::Mp4, &folder(test), &Progress::default()).unwrap()
}

#[track_caller]
fn assert_lasts(video: &Path, seconds: f64) {
    let (picture, sound) = lengths(video);
    let right = |length: f64| (length - seconds).abs() <= 0.1;
    assert!(
        right(picture) && right(sound) && (picture - sound).abs() <= 0.1,
        "{}: picture {picture}, sound {sound}, expected {seconds}",
        video.display()
    );
}

fn from_every_type(to: FileType, extension: &str, format: &str) {
    let folder = folder(&format!("every_type_to_{extension}"));
    for from in ["mp4", "mov", "mkv", "webm", "avi"] {
        let video = clip(&format!("plain-4s.{from}"), &PLAIN, 4);
        let clips = [part(&video, 1.0, 3.0)];
        let saved = export(&clips, to, &folder, &Progress::default()).unwrap();
        assert_eq!(saved.extension().unwrap(), extension);
        let found = run(
            "ffprobe.exe",
            &[
                "-v",
                "error",
                "-show_entries",
                "format=format_name",
                "-of",
                "csv=p=0",
                saved.to_str().unwrap(),
            ],
        );
        let found = String::from_utf8(found).unwrap();
        assert!(found.contains(format), "{found}");
        assert_eq!(size(&saved), (640, 360));
        assert_lasts(&saved, 2.0);
        assert_corners(&saved, 1.0, PLAIN_CORNERS);
    }
}

#[test]
fn every_type_to_mp4() {
    from_every_type(FileType::Mp4, "mp4", "mp4");
}

#[test]
fn every_type_to_mov() {
    from_every_type(FileType::Mov, "mov", "mov");
}

#[test]
fn every_type_to_mkv() {
    from_every_type(FileType::Mkv, "mkv", "matroska");
}

#[test]
fn every_type_to_webm() {
    from_every_type(FileType::WebM, "webm", "webm");
}

#[test]
fn every_type_to_avi() {
    from_every_type(FileType::Avi, "avi", "avi");
}

#[track_caller]
fn assert_second(video: &Path, seconds: f64, second: u8) {
    let found = colour_at(video, seconds, 0.5, 0.5);
    assert!(
        near(found, [grey(second); 3], 8),
        "{found:?} at {seconds} s is not second {second}"
    );
}

#[test]
fn cut_lands_on_the_spot() {
    let video = clip("plain-10s.mp4", &PLAIN, 10);
    let saved = mp4("cut_lands_on_the_spot", &[part(&video, 3.0, 6.0)]);
    assert_lasts(&saved, 3.0);
    assert_second(&saved, 0.1, 3);
    assert_second(&saved, 0.9, 3);
    assert_second(&saved, 2.1, 5);
    assert_second(&saved, 2.9, 5);
}

/// A clip in which every picture has its own grey.
fn counting() -> PathBuf {
    make(
        "counting.mp4",
        &[
            "-f",
            "lavfi",
            "-i",
            "color=black:s=160x90:r=30:d=1.6,geq=lum='16+4*N':cb=128:cr=128",
            "-c:v",
            "libx264",
            "-crf",
            "5",
            "-pix_fmt",
            "yuv420p",
        ],
    )
}

#[test]
fn cut_is_frame_exact() {
    let saved = mp4(
        "cut_is_frame_exact",
        &[part(&counting(), 37.0 / 30.0, 45.0 / 30.0)],
    );
    let level = |picture: f64| colour_at(&saved, picture / 30.0, 0.5, 0.5)[0];
    let expected = |picture: f64| (picture * 4.0 * 255.0 / 219.0) as u8;
    assert!(level(0.0).abs_diff(expected(37.0)) <= 2, "{}", level(0.0));
    assert!(level(7.0).abs_diff(expected(44.0)) <= 2, "{}", level(7.0));
    let (picture, _) = lengths(&saved);
    assert!((picture - 8.0 / 30.0).abs() < 0.001, "{picture}");
}

#[test]
fn order_is_kept() {
    let video = clip("plain-10s.mp4", &PLAIN, 10);
    let clips = [part(&video, 7.0, 8.0), part(&video, 2.0, 3.0)];
    let saved = mp4("order_is_kept", &clips);
    assert_lasts(&saved, 2.0);
    assert_second(&saved, 0.5, 7);
    assert_second(&saved, 1.5, 2);
}

#[test]
fn rotates_clockwise() {
    let mut turned = whole(&clip("plain-4s.mp4", &PLAIN, 4));
    turned.turns = 1;
    let saved = mp4("rotates_clockwise", &[turned]);
    assert_eq!(size(&saved), (360, 640));
    assert_corners(&saved, 1.0, [BLUE, RED, WHITE, GREEN]);
}

#[test]
fn crops() {
    let mut cropped = whole(&clip("plain-4s.mp4", &PLAIN, 4));
    cropped.crop = Some(Crop {
        x: 0.5,
        y: 0.0,
        width: 0.5,
        height: 1.0,
    });
    let saved = mp4("crops", &[cropped]);
    assert_eq!(size(&saved), (320, 360));
    assert_corners(&saved, 1.0, [GREEN, GREEN, WHITE, WHITE]);
}

#[test]
fn crop_is_made_after_turning() {
    let mut clip = whole(&clip("plain-4s.mp4", &PLAIN, 4));
    clip.turns = 1;
    // The top left of the turned picture, which is blue.
    clip.crop = Some(Crop {
        x: 0.0,
        y: 0.0,
        width: 0.3,
        height: 0.3,
    });
    let saved = mp4("crop_is_made_after_turning", &[clip]);
    assert_eq!(size(&saved), (108, 192));
    assert_corners(&saved, 1.0, [BLUE; 4]);
}

#[test]
fn mixed_clips() {
    let upright = Look {
        size: (360, 640),
        fps: 25000,
        sound: false,
        turned: false,
    };
    let small = Look {
        size: (320, 240),
        fps: 60000,
        ..PLAIN
    };
    let clips = [
        whole(&clip("plain-4s.mp4", &PLAIN, 4)),
        whole(&clip("upright-4s.mp4", &upright, 4)),
        whole(&clip("small-4s.mov", &small, 4)),
    ];
    let saved = mp4("mixed_clips", &clips);
    assert_eq!(size(&saved), (640, 360));
    assert_lasts(&saved, 12.0);
    assert_corners(&saved, 2.0, PLAIN_CORNERS);
    let inside = |seconds: f64, left: f64, corners: [[u8; 3]; 4]| {
        let right = 1.0 - left;
        for (place, colour) in [(left, 0.1), (right, 0.1), (left, 0.9), (right, 0.9)]
            .into_iter()
            .zip(corners)
        {
            assert_colour(&saved, seconds, place, colour);
        }
    };
    // 202 pixels wide in the middle, and then 480.
    inside(6.0, 0.1, [BLACK; 4]);
    inside(6.0, 0.3, [BLACK; 4]);
    inside(6.0, 0.37, PLAIN_CORNERS);
    inside(10.0, 0.08, [BLACK; 4]);
    inside(10.0, 0.16, PLAIN_CORNERS);
}

#[test]
fn many_clips_do_not_drift() {
    let look = Look {
        fps: 29970,
        ..PLAIN
    };
    let video = clip("ntsc-4s.mp4", &look, 4);
    let clips = vec![part(&video, 1.0, 1.51); 20];
    let saved = mp4("many_clips_do_not_drift", &clips);
    assert_lasts(&saved, 10.2);
}

#[test]
fn turned_phone_video() {
    let look = Look {
        turned: true,
        ..PLAIN
    };
    let clips = [
        whole(&clip("plain-4s.mp4", &PLAIN, 4)),
        whole(&clip("turned-4s.mp4", &look, 4)),
    ];
    let saved = mp4("turned_phone_video", &clips);
    assert_eq!(size(&saved), (640, 360));
    let places = [(0.37, 0.1), (0.63, 0.1), (0.37, 0.9), (0.63, 0.9)];
    // Turned a quarter counterclockwise by the note in the file.
    for (place, colour) in places.into_iter().zip([GREEN, WHITE, RED, BLUE]) {
        assert_colour(&saved, 6.0, place, colour);
    }
    assert_colour(&saved, 6.0, (0.1, 0.5), BLACK);
}

#[test]
fn odd_names() {
    let folder = folder("odd_names");
    let name = "Đám cưới 100% 'vui' - bản 1";
    let video = folder.join(format!("{name}.mp4"));
    std::fs::copy(clip("plain-4s.mp4", &PLAIN, 4), &video).unwrap();
    let clips = [part(&video, 0.0, 1.0)];
    let saved = export(&clips, FileType::Mkv, &folder, &Progress::default()).unwrap();
    assert_eq!(saved, folder.join(format!("{name}_edited.mkv")));
    assert_lasts(&saved, 1.0);
}

#[test]
fn starts_in_the_last_frame() {
    let look = Look { fps: 5000, ..PLAIN };
    let video = clip("slow-4s.mp4", &look, 4);
    let end = whole(&video).end;
    let saved = mp4("starts_in_the_last_frame", &[part(&video, end - 0.1, end)]);
    let (picture, _) = lengths(&saved);
    assert!(picture > 0.0 && picture <= 0.201, "{picture}");
    assert_corners(&saved, 0.0, PLAIN_CORNERS);
}

/// Compares picture 1 with picture 1 and so on. Going by time would pair the
/// wrong ones, because MKV and WebM round times to milliseconds.
const PAIRED: &str =
    "[0:v]settb=1/30,setpts=N[a];[1:v]settb=1/30,setpts=N[b];[a][b]ssim=stats_file=-";

#[test]
fn looks_the_same() {
    let original = make(
        "detailed.mp4",
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=640x360:r=30:d=2",
            "-c:v",
            "libx264",
            "-crf",
            "5",
            "-pix_fmt",
            "yuv420p",
        ],
    );
    let folder = folder("looks_the_same");
    for to in FileType::ALL {
        let saved = export(&[whole(&original)], to, &folder, &Progress::default()).unwrap();
        let likeness = run(
            "ffmpeg.exe",
            &[
                "-loglevel",
                "error",
                "-i",
                saved.to_str().unwrap(),
                "-i",
                original.to_str().unwrap(),
                "-lavfi",
                PAIRED,
                "-f",
                "null",
                "-",
            ],
        );
        let likeness = String::from_utf8(likeness).unwrap();
        let values: Vec<f64> = likeness
            .lines()
            .map(|line| {
                let all = line.split("All:").nth(1).unwrap();
                all.split(' ').next().unwrap().parse().unwrap()
            })
            .collect();
        let average = values.iter().sum::<f64>() / values.len() as f64;
        println!("{to:?}: {average:.4}");
        assert_eq!(values.len(), 60, "{to:?}");
        assert!(average >= 0.98, "{to:?}: {average}");
    }
}

#[test]
fn never_overwrites() {
    let folder = folder("never_overwrites");
    let video = folder.join("x.mp4");
    std::fs::copy(clip("plain-4s.mp4", &PLAIN, 4), &video).unwrap();
    let original = std::fs::read(&video).unwrap();
    let clips = [part(&video, 0.0, 1.0)];
    let first = export(&clips, FileType::Mp4, &folder, &Progress::default()).unwrap();
    let bytes = std::fs::read(&first).unwrap();
    let second = export(&clips, FileType::Mp4, &folder, &Progress::default()).unwrap();
    assert_eq!(first, folder.join("x_edited.mp4"));
    assert_eq!(second, folder.join("x_edited_2.mp4"));
    assert_eq!(std::fs::read(&first).unwrap(), bytes);
    assert_eq!(std::fs::read(&video).unwrap(), original);
    assert_eq!(files(&folder).len(), 3);
}

fn files(folder: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(folder).unwrap();
    entries.map(|entry| entry.unwrap().path()).collect()
}

#[test]
fn cancel_leaves_nothing() {
    let video = make(
        "big.mp4",
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=1280x720:r=30:d=20",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-pix_fmt",
            "yuv420p",
        ],
    );
    let folder = folder("cancel_leaves_nothing");
    let progress = Progress::default();
    let result = std::thread::scope(|scope| {
        let job = scope.spawn(|| export(&[whole(&video)], FileType::WebM, &folder, &progress));
        while progress.share() == 0.0 && !job.is_finished() {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(!files(&folder).is_empty(), "it had started to write");
        progress.cancel();
        job.join().unwrap()
    });
    assert!(result.is_err());
    assert_eq!(files(&folder), Vec::<PathBuf>::new());
}

#[test]
fn source_moved_away() {
    let folder = folder("source_moved_away");
    let video = folder.join("holiday.mp4");
    std::fs::copy(clip("plain-4s.mp4", &PLAIN, 4), &video).unwrap();
    let clips = [whole(&video)];
    std::fs::remove_file(&video).unwrap();
    let message = export(&clips, FileType::Mp4, &folder, &Progress::default()).unwrap_err();
    assert!(message.contains("holiday.mp4"), "{message}");
    assert_eq!(files(&folder), Vec::<PathBuf>::new());
}

#[test]
fn folder_missing() {
    let folder = folder("folder_missing").join("gone");
    let clips = [whole(&clip("plain-4s.mp4", &PLAIN, 4))];
    let message = export(&clips, FileType::Mp4, &folder, &Progress::default()).unwrap_err();
    assert!(message.contains("gone"), "{message}");
}

/// A frame rate like 30000/1001 is only known in thousandths, so after half an
/// hour a time that means a picture can lie some milliseconds after it.
#[test]
fn a_start_just_after_a_picture_keeps_it() {
    let clips = [part(&counting(), 37.0 / 30.0 + 0.003, 45.0 / 30.0)];
    let saved = mp4("a_start_just_after_a_picture_keeps_it", &clips);
    let level = colour_at(&saved, 0.0, 0.5, 0.5)[0];
    assert!(
        level.abs_diff((37.0 * 4.0 * 255.0 / 219.0) as u8) <= 2,
        "{level}"
    );
}
