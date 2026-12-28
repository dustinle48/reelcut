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
        brightness: 0,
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
    save(clips, FileType::Mp4, &folder(test))
}

/// Exports videos that nothing is wrong with.
#[track_caller]
fn save(clips: &[Clip], to: FileType, folder: &Path) -> PathBuf {
    let saved = export(clips, to, folder, &Progress::default()).unwrap();
    assert_eq!(saved.damaged, Vec::<String>::new());
    saved.path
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
        let saved = save(&clips, to, &folder);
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
    let saved = save(&clips, FileType::Mkv, &folder);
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
        let saved = save(&[whole(&original)], to, &folder);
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
    let first = save(&clips, FileType::Mp4, &folder);
    let bytes = std::fs::read(&first).unwrap();
    let second = save(&clips, FileType::Mp4, &folder);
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

#[test]
fn many_pieces_with_long_names() {
    let folder = folder("many_pieces").join("a long name ".repeat(12).trim_end());
    std::fs::create_dir_all(&folder).unwrap();
    let video = folder.join("x.mp4");
    std::fs::copy(clip("plain-4s.mp4", &PLAIN, 4), &video).unwrap();
    let saved = save(&vec![part(&video, 1.0, 1.1); 150], FileType::Mp4, &folder);
    assert_lasts(&saved, 15.0);
}

/// Red until 2 s, then one green picture until 6 s, then blue. Like a recording
/// of a screen on which nothing moves for a while.
fn uneven(name: &str) -> PathBuf {
    let colour = |colour: &str, seconds: f64| format!("color={colour}:s=160x90:r=10:d={seconds}");
    make(
        name,
        &[
            "-f",
            "lavfi",
            "-i",
            &colour("red", 2.0),
            "-f",
            "lavfi",
            "-i",
            &colour("lime", 0.1),
            "-f",
            "lavfi",
            "-i",
            &colour("blue", 2.0),
            "-filter_complex",
            "[0]settb=1/1000[a];[1]settb=1/1000,setpts=PTS+2/TB[b];\
             [2]settb=1/1000,setpts=PTS+6/TB[c];[a][b][c]interleave=n=3[v]",
            "-map",
            "[v]",
            "-fps_mode",
            "vfr",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
        ],
    )
}

#[test]
fn a_cut_keeps_the_picture_that_was_showing() {
    let clips = [part(&uneven("uneven.mp4"), 3.0, 7.0)];
    let saved = mp4("a_cut_keeps_the_picture_that_was_showing", &clips);
    for (seconds, colour) in [(0.0, GREEN), (2.7, GREEN), (3.3, BLUE), (3.8, BLUE)] {
        assert_colour(&saved, seconds, (0.5, 0.5), colour);
    }
}

/// The first channel, 48000 times per second.
fn sound_of(video: &Path) -> Vec<f32> {
    let bytes = run(
        "ffmpeg.exe",
        &[
            "-loglevel",
            "error",
            "-i",
            video.to_str().unwrap(),
            "-map",
            "0:a",
            "-af",
            "pan=mono|c0=c0",
            "-ar",
            "48000",
            "-f",
            "f32le",
            "-",
        ],
    );
    let samples = bytes.as_chunks().0.iter();
    samples.map(|b| f32::from_le_bytes(*b)).collect()
}

#[test]
fn a_cut_keeps_sound_and_picture_together() {
    for extension in ["mp4", "mkv", "webm", "avi"] {
        // Silent until 3.5 s.
        let video = make(
            &format!("late-tone.{extension}"),
            &[
                "-f",
                "lavfi",
                "-i",
                "color=red:s=64x64:r=30:d=6",
                "-f",
                "lavfi",
                "-i",
                "sine=440:r=48000:d=6,volume=0:enable='lt(t,3.5)'",
                "-pix_fmt",
                "yuv420p",
            ],
        );
        let clips = [part(&video, 1.0, 2.0), part(&video, 3.0, 5.0)];
        let saved = mp4(&format!("a_cut_keeps_sound_{extension}"), &clips);
        let begins = |video: &Path| {
            let sound = sound_of(video);
            sound.iter().position(|s| s.abs() > 0.05).unwrap() as f64 / 48000.0
        };
        let (before, after) = (begins(&video), begins(&saved));
        assert!(
            (before - 2.0 - after).abs() < 0.01,
            "{extension}: {before} to {after}"
        );
    }
}

#[test]
fn mono_sound_stays_as_loud() {
    let tone = |name: &str, channels: &str| {
        make(
            name,
            &[
                "-f",
                "lavfi",
                "-i",
                "color=red:s=64x64:r=30:d=2",
                "-f",
                "lavfi",
                "-i",
                "sine=440:r=48000:d=2",
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "aac",
                "-ac",
                channels,
            ],
        )
    };
    let loudest = |video: &Path| sound_of(video).into_iter().fold(0.0, f32::max);
    for (name, channels) in [("mono.mp4", "1"), ("stereo.mp4", "2")] {
        let video = tone(name, channels);
        let saved = mp4(&format!("as_loud_{name}"), &[whole(&video)]);
        let (before, after) = (loudest(&video), loudest(&saved));
        assert!(
            (after / before - 1.0).abs() < 0.1,
            "{name}: {before} to {after}"
        );
    }
}

#[test]
fn chapters_are_left_out() {
    let folder = folder("chapters_are_left_out");
    let notes = folder.join("chapters.txt");
    let chapter = |from: u32| {
        format!(
            "[CHAPTER]\nTIMEBASE=1/1\nSTART={from}\nEND={}\ntitle=x\n",
            from + 1
        )
    };
    let text = format!(";FFMETADATA1\n{}{}", chapter(0), chapter(2));
    std::fs::write(&notes, text).unwrap();
    let video = folder.join("x.mkv");
    let plain = clip("plain-4s.mp4", &PLAIN, 4);
    let [plain, notes, path] = [&plain, &notes, &video].map(|path| path.to_str().unwrap());
    let copy = [
        "-loglevel",
        "error",
        "-i",
        plain,
        "-i",
        notes,
        "-map_chapters",
        "1",
        "-c",
        "copy",
    ];
    run("ffmpeg.exe", &[&copy[..], &[path]].concat());
    let chapters = |video: &Path| {
        let video = video.to_str().unwrap();
        run(
            "ffprobe.exe",
            &["-v", "error", "-show_chapters", "-of", "csv", video],
        )
        .len()
    };
    assert!(chapters(&video) > 0);
    for to in [FileType::Mp4, FileType::Mkv] {
        assert_eq!(chapters(&save(&[part(&video, 0.0, 1.0)], to, &folder)), 0);
    }
}

/// A video of 20 seconds of which only the first half is there.
fn half(folder: &Path) -> PathBuf {
    let whole = make(
        "to-halve.mp4",
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=640x360:r=30:d=20",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-pix_fmt",
            "yuv420p",
            "-movflags",
            "+faststart",
        ],
    );
    let bytes = std::fs::read(whole).unwrap();
    let half = folder.join("half.mp4");
    std::fs::write(&half, &bytes[..bytes.len() / 2]).unwrap();
    half
}

#[test]
fn missing_footage_is_reported() {
    let folder = folder("missing_footage_is_reported");
    let half = half(&folder);
    let good = clip("plain-4s.mp4", &PLAIN, 4);
    let clips = [whole(&good), part(&half, 5.0, 20.0), part(&half, 1.0, 3.0)];
    let saved = export(&clips, FileType::Mp4, &folder, &Progress::default()).unwrap();
    assert_eq!(saved.damaged, ["half.mp4"]);
    assert_lasts(&saved.path, 21.0);

    // Without a single picture, the rest would no longer fit its sound.
    let clips = [part(&half, 15.0, 18.0), whole(&good)];
    let before = files(&folder);
    let result = export(&clips, FileType::Mp4, &folder, &Progress::default());
    let message = result.expect_err("nothing is saved");
    assert!(message.contains("half.mp4"), "{message}");
    assert_eq!(files(&folder), before);
}

#[test]
fn unfinished_files_of_others_are_kept() {
    let folder = folder("unfinished_files_of_others_are_kept");
    let video = folder.join("x.mp4");
    std::fs::copy(clip("plain-4s.mp4", &PLAIN, 4), &video).unwrap();
    let other = folder.join("x_edited.mp4.partial");
    std::fs::write(&other, "mine").unwrap();
    let saved = save(&[part(&video, 0.0, 1.0)], FileType::Mp4, &folder);
    assert_eq!(saved, folder.join("x_edited_2.mp4"));
    assert_eq!(std::fs::read(&other).unwrap(), b"mine");
    assert_eq!(files(&folder).len(), 3);
}

/// In MKV and WebM, only the length of the longest part is written down.
#[test]
fn clips_at_the_end_of_a_video_with_longer_sound() {
    let video = make(
        "longer-sound.mkv",
        &[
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
        ],
    );
    let end = whole(&video).end;
    let clips = [
        part(&video, end - 1.0, end),
        whole(&clip("plain-4s.mp4", &PLAIN, 4)),
    ];
    let saved = mp4("clips_at_the_end", &clips);
    assert_lasts(&saved, 5.0);
    assert_colour(&saved, 0.9, (0.5, 0.5), RED);
}

#[test]
fn too_many_pieces_are_explained() {
    let folder = folder("too_many_pieces_are_explained");
    let clips = vec![part(&clip("plain-4s.mp4", &PLAIN, 4), 1.0, 1.1); 2000];
    let result = export(&clips, FileType::Mp4, &folder, &Progress::default());
    let message = result.unwrap_err();
    assert!(message.contains("too many pieces"), "{message}");
    assert_eq!(files(&folder), Vec::<PathBuf>::new());
}

/// Makes a video with four upright bars: black, dark grey, light grey and white.
fn bars(name: &str, format: &str) -> PathBuf {
    let bar = |grey: &str| format!("color=0x{}:s=160x360:r=30:d=2", grey.repeat(3));
    let bars = ["00", "40", "A0", "FF"].map(bar);
    let mut arguments = Vec::new();
    for bar in &bars {
        arguments.extend(["-f", "lavfi", "-i", bar]);
    }
    let filters = format!("hstack=4,scale={format}");
    arguments.extend(["-filter_complex", &filters]);
    arguments.extend(["-c:v", "libx264", "-crf", "10"]);
    make(name, &arguments)
}

#[test]
fn brightness_keeps_black_and_white() {
    let kinds = [
        ("usual", "out_range=tv,format=yuv420p"),
        // As many phones record.
        ("full", "out_range=pc,format=yuvj420p"),
        ("fine", "out_range=tv,format=yuv420p10le"),
    ];
    for (kind, format) in kinds {
        let mut clip = whole(&bars(&format!("bars-{kind}.mp4"), format));
        let mut levels = |brightness| {
            clip.brightness = brightness;
            let saved = mp4(&format!("brightness_{kind}_{brightness}"), &[clip.clone()]);
            [0.1, 0.37, 0.63, 0.9].map(|x| colour_at(&saved, 1.0, x, 0.5)[0])
        };
        let (dark, usual, bright) = (levels(-50), levels(0), levels(50));
        println!("{kind}: {dark:?} {usual:?} {bright:?}");
        for changed in [dark, bright] {
            assert!(
                changed[0].abs_diff(usual[0]) <= 2,
                "{kind}: black {changed:?}"
            );
            assert!(
                changed[3].abs_diff(usual[3]) <= 2,
                "{kind}: white {changed:?}"
            );
        }
        for grey in [1, 2] {
            assert!(
                bright[grey] > usual[grey] + 12,
                "{kind}: {usual:?} {bright:?}"
            );
            assert!(dark[grey] + 12 < usual[grey], "{kind}: {usual:?} {dark:?}");
        }
    }
}

#[test]
fn brightness_is_only_for_its_own_clip() {
    for (kind, format) in [
        ("usual", "out_range=tv,format=yuv420p"),
        ("full", "out_range=pc,format=yuvj420p"),
    ] {
        let clip = whole(&bars(&format!("bars-{kind}.mp4"), format));
        let mut bright = clip.clone();
        bright.brightness = 50;
        let clips = [clip.clone(), bright, clip];
        let saved = mp4(&format!("brightness_mixed_{kind}"), &clips);
        let levels = |time| [0.1, 0.37, 0.9].map(|x| colour_at(&saved, time, x, 0.5)[0]);
        let (before, during, after) = (levels(1.0), levels(3.0), levels(5.0));
        println!("{kind}: {before:?} {during:?} {after:?}");
        assert!(near(before, [0, 64, 255], 3), "{kind}: {before:?}");
        assert!(near(during, [0, 95, 255], 3), "{kind}: {during:?}");
        assert!(near(after, before, 1), "{kind}: {after:?}");
    }
}
