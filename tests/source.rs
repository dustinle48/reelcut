mod common;

use common::*;
use reelcut::source::Source;

/// Words the window must not use.
fn is_plain(message: &str) -> bool {
    let message = message.to_lowercase();
    ["stream", "codec", "ffmpeg", "ffprobe", "os error", "json"]
        .iter()
        .all(|word| !message.contains(word))
}

#[test]
fn opens_every_type() {
    for extension in ["mp4", "mov", "mkv", "webm", "avi"] {
        let path = clip(&format!("plain-4s.{extension}"), &PLAIN, 4);
        let source = Source::open(&path).unwrap();
        assert_eq!((source.width, source.height), (640, 360), "{extension}");
        assert_eq!(source.fps, 30000, "{extension}");
        assert!(
            (source.seconds - 4.0).abs() < 0.1,
            "{extension}: {}",
            source.seconds
        );
        assert!(source.sound.is_some(), "{extension}");
        assert!(source.path.is_absolute());
    }
}

#[test]
fn turned_video_is_upright() {
    let look = Look {
        turned: true,
        ..PLAIN
    };
    let source = Source::open(&clip("turned-4s.mp4", &look, 4)).unwrap();
    assert_eq!((source.width, source.height), (360, 640));
}

#[test]
fn stretched_pixels_are_counted() {
    let plain = clip("plain-4s.mp4", &PLAIN, 4);
    let wide = make(
        "wide-pixels.mp4",
        &[
            "-i",
            plain.to_str().unwrap(),
            "-vf",
            "setsar=2",
            "-c:v",
            "libx264",
            "-c:a",
            "copy",
        ],
    );
    let source = Source::open(&wide).unwrap();
    assert_eq!((source.width, source.height), (1280, 360));
}

#[test]
fn no_sound() {
    let look = Look {
        sound: false,
        ..PLAIN
    };
    let source = Source::open(&clip("silent-4s.mp4", &look, 4)).unwrap();
    assert_eq!(source.sound, None);
}

#[test]
fn cover_art_is_not_the_video() {
    let plain = clip("plain-4s.mp4", &PLAIN, 4);
    let plain = plain.to_str().unwrap();
    let art = make(
        "art.png",
        &["-f", "lavfi", "-i", "color=red:s=100x100", "-frames:v", "1"],
    );
    let with_art = make(
        "with-art.mp4",
        &[
            "-i",
            art.to_str().unwrap(),
            "-i",
            plain,
            "-map",
            "0",
            "-map",
            "1",
            "-c",
            "copy",
            "-disposition:v:0",
            "attached_pic",
        ],
    );
    let source = Source::open(&with_art).unwrap();
    assert_eq!((source.width, source.height), (640, 360));
}

#[test]
fn not_a_video() {
    let text = folder("not_a_video").join("notes.mp4");
    std::fs::write(&text, "only text").unwrap();
    let sound = make(
        "only-sound.mp4",
        &["-f", "lavfi", "-i", "sine=440:d=1", "-c:a", "aac"],
    );
    for path in [text, sound] {
        let message = Source::open(&path).err().expect("not a video");
        assert!(is_plain(&message), "{message}");
    }
}

#[test]
fn missing_file() {
    let message = Source::open(&folder("missing_file").join("gone.mp4"))
        .err()
        .unwrap();
    assert!(message.contains("found") && is_plain(&message), "{message}");
}
