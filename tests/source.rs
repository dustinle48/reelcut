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

/// Red for a time, with sound for another time.
fn red(name: &str, picture: u32, sound: u32, more: &[&str]) -> Source {
    let picture = format!("color=red:s=64x64:r=30:d={picture}");
    let sound = format!("sine=440:r=48000:d={sound}");
    let mut arguments = vec!["-f", "lavfi", "-i", &picture, "-f", "lavfi", "-i", &sound];
    arguments.extend(["-pix_fmt", "yuv420p"]);
    arguments.extend(more);
    Source::open(&make(name, &arguments)).unwrap()
}

#[test]
fn the_length_is_that_of_the_picture() {
    for name in ["longer-sound.mkv", "longer-sound.webm", "longer-sound.mp4"] {
        let source = red(name, 3, 7, &[]);
        assert!(
            (source.seconds - 3.0).abs() < 0.05,
            "{name}: {}",
            source.seconds
        );
    }
}

#[test]
fn a_length_that_is_not_written_down() {
    let source = red("live.webm", 5, 5, &["-live", "1"]);
    assert!((source.seconds - 5.0).abs() < 0.05, "{}", source.seconds);
}

#[test]
fn a_picture_that_starts_late() {
    let late = red("late.mp4", 4, 6, &["-filter:v", "setpts=PTS+1/TB"]);
    assert!((late.seconds - 5.0).abs() < 0.05, "{}", late.seconds);
}

/// FFmpeg can follow lists that point to other files and to the internet.
#[test]
fn only_videos_are_opened_and_nothing_they_point_to() {
    let folder = folder("only_videos_are_opened_and_nothing_they_point_to");
    let internet = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    internet.set_nonblocking(true).unwrap();
    let address = format!("http://{}/a.ts", internet.local_addr().unwrap());

    let video = clip("plain-4s.mp4", &PLAIN, 4);
    let piece = folder.join("piece.ts");
    let copied = reelcut::ffmpeg::ffmpeg()
        .unwrap()
        .arg("-i")
        .arg(&video)
        .args(["-c", "copy"])
        .arg(&piece)
        .status();
    assert!(copied.unwrap().success());
    assert!(Source::open(&piece).is_ok(), "a video by itself is fine");

    let hls = |piece: &str| {
        format!("#EXTM3U\n#EXT-X-TARGETDURATION:4\n#EXTINF:4,\n{piece}\n#EXT-X-ENDLIST\n")
    };
    for (name, list) in [
        ("near.mp4", hls("piece.ts")),
        ("far.mp4", hls(&address)),
        ("near.mov", "ffconcat version 1.0\nfile piece.ts\n".into()),
        ("far.mov", format!("ffconcat version 1.0\nfile {address}\n")),
    ] {
        let path = folder.join(name);
        std::fs::write(&path, list).unwrap();
        assert!(Source::open(&path).is_err(), "{name} was opened");
    }
    assert!(internet.accept().is_err(), "something was asked for");
}
