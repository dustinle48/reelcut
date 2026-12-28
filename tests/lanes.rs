mod common;

use common::*;
use reelcut::lanes::Lanes;
use reelcut::preview::Wake;
use reelcut::source::Source;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn lanes(videos: &[&Path]) -> Lanes {
    let mut lanes = Lanes::new(Arc::new(|| {}));
    for video in videos {
        lanes.want(&Arc::new(Source::open(video).unwrap()));
    }
    lanes
}

#[track_caller]
fn wait(lanes: &mut Lanes, done: impl Fn(&Lanes) -> bool) {
    let started = Instant::now();
    while !done(lanes) {
        assert!(started.elapsed() < Duration::from_secs(20), "took too long");
        std::thread::sleep(Duration::from_millis(10));
        lanes.collect();
    }
}

#[test]
fn pictures_match_their_time() {
    // Phones begin a new group of pictures every second too.
    let look = "color=black:s=640x360:r=30:d=10,geq=lum='40+20*floor(T)':cb=128:cr=128";
    let video = make(
        "stairs.mp4",
        &[
            "-f", "lavfi", "-i", look, "-c:v", "libx264", "-g", "30", "-pix_fmt", "yuv420p",
        ],
    );
    let mut lanes = lanes(&[&video]);
    let at = |n: usize| n as f64 + 0.5;
    wait(&mut lanes, |lanes| {
        let mut numbers: Vec<_> = (0..10)
            .filter_map(|n| Some(lanes.picture(&video, at(n))?.0))
            .collect();
        numbers.sort();
        numbers.dedup();
        numbers.len() == 10
    });
    let mut before = 0;
    for n in 0..10 {
        let (_, frame) = lanes.picture(&video, at(n)).unwrap();
        assert_eq!(frame.width, frame.height * 16 / 9);
        let middle = (frame.height / 2 * frame.width + frame.width / 2) as usize * 3;
        let level = frame.rgb[middle];
        let expected = ((40.0 + 20.0 * n as f64 - 16.0) * 255.0 / 219.0) as u8;
        assert!(
            level.abs_diff(expected) <= 4,
            "{n}: {level}, not {expected}"
        );
        assert!(n == 0 || level > before);
        before = level;
    }
}

#[test]
fn loudness_follows_the_sound() {
    let sound = "sine=f=440:d=10,volume='if(lt(t,5),1,0)':eval=frame";
    let video = make(
        "half-silent.mp4",
        &[
            "-f",
            "lavfi",
            "-i",
            "color=s=64x64:r=10:d=10",
            "-f",
            "lavfi",
            "-i",
            sound,
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
        ],
    );
    let mut lanes = lanes(&[&video]);
    wait(&mut lanes, |lanes| {
        lanes.loudness(&video, 9.0, 9.1).is_some()
    });
    for second in 0..4 {
        let loudness = lanes.loudness(&video, second as f64 + 0.2, second as f64 + 0.8);
        assert!(loudness.unwrap() > 0.1, "{second}: {loudness:?}");
    }
    for second in 6..9 {
        let loudness = lanes.loudness(&video, second as f64, second as f64 + 0.01);
        assert!(loudness.unwrap() < 0.01, "{second}: {loudness:?}");
    }
    assert!(lanes.loudness(&video, 4.0, 6.0).unwrap() > 0.1);
}

#[test]
fn no_sound_has_no_loudness() {
    let silent = Look {
        sound: false,
        ..PLAIN
    };
    let first = clip("silent-4s.mp4", &silent, 4);
    let second = clip("plain-4s.mp4", &PLAIN, 4);
    let mut lanes = lanes(&[&first, &second]);
    wait(&mut lanes, |lanes| {
        lanes.loudness(&second, 1.0, 2.0).is_some()
    });
    assert!(lanes.picture(&first, 1.0).is_some());
    assert_eq!(lanes.loudness(&first, 1.0, 2.0), None);
}

#[test]
fn a_missing_video_does_not_stop_the_others() {
    let folder = folder("a_missing_video_does_not_stop_the_others");
    let gone = folder.join("gone.mp4");
    let video = clip("plain-4s.mp4", &PLAIN, 4);
    std::fs::copy(&video, &gone).unwrap();
    let mut lanes = Lanes::new(Arc::new(|| {}));
    let source = Arc::new(Source::open(&gone).unwrap());
    std::fs::remove_file(&gone).unwrap();
    lanes.want(&source);
    lanes.want(&Arc::new(Source::open(&video).unwrap()));
    wait(&mut lanes, |lanes| {
        lanes.loudness(&video, 1.0, 2.0).is_some()
    });
    assert!(lanes.picture(&gone, 1.0).is_none());
}

#[test]
fn dropping_stops_the_work() {
    let wake: Wake = Arc::new(|| {});
    let mut lanes = Lanes::new(wake.clone());
    let video = clip("plain-60s.mp4", &PLAIN, 60);
    lanes.want(&Arc::new(Source::open(&video).unwrap()));
    wait(&mut lanes, |lanes| lanes.picture(&video, 1.0).is_some());
    drop(lanes);
    // The thread that runs the programs holds the other copy.
    let started = Instant::now();
    while Arc::strong_count(&wake) > 1 {
        assert!(started.elapsed() < Duration::from_secs(3), "still working");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn pictures_come_before_any_sound() {
    let long = make(
        "long-sound.mp4",
        &[
            "-f",
            "lavfi",
            "-i",
            "color=s=64x64:r=1:d=600",
            "-f",
            "lavfi",
            "-i",
            "sine=d=600",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
        ],
    );
    let short = clip("plain-4s.mp4", &PLAIN, 4);
    let mut lanes = lanes(&[&long, &short]);
    wait(&mut lanes, |lanes| {
        lanes.loudness(&long, 0.0, 1.0).is_some()
    });
    assert!(lanes.picture(&short, 1.0).is_some());
    wait(&mut lanes, |lanes| {
        lanes.loudness(&short, 1.0, 2.0).is_some()
    });
}

#[test]
fn says_when_nothing_more_comes() {
    let video = clip("plain-4s.mp4", &PLAIN, 4);
    let mut lanes = Lanes::new(Arc::new(|| {}));
    lanes.want(&Arc::new(Source::open(&video).unwrap()));
    assert!(!lanes.has_all_pictures(&video) && !lanes.has_all_sound(&video));
    wait(&mut lanes, |lanes| lanes.has_all_sound(&video));
    assert!(lanes.has_all_pictures(&video));
    assert!(lanes.loudness(&video, 0.0, 1.0).is_some());

    // Also when they can't be read.
    let gone = PathBuf::from("gone.mp4");
    let mut source = Source::open(&video).unwrap();
    source.path = gone.clone();
    lanes.want(&Arc::new(source));
    wait(&mut lanes, |lanes| lanes.has_all_sound(&gone));
    assert!(lanes.has_all_pictures(&gone));
    assert!(lanes.picture(&gone, 0.0).is_none());
    assert!(lanes.loudness(&gone, 0.0, 1.0).is_none());
}
