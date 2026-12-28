//! Tests that install things or use the internet. They are only run on GitHub,
//! by .github/workflows/release.yml.

use reelcut::update;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

const SMALL: &str = "Reelcut-Update-FFmpeg-9.1.exe";

fn installers() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("target/installer")
}

fn wait(what: &str, mut done: impl FnMut() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < Duration::from_secs(60), "{what}");
        std::thread::sleep(Duration::from_millis(200));
    }
}

fn close_app() {
    let stop = Command::new("taskkill")
        .args(["/F", "/IM", "reelcut.exe"])
        .output();
    stop.unwrap();
}

#[test]
#[ignore = "installs the app on this computer"]
fn installs_updates_and_uninstalls() {
    let from = |name: &str| PathBuf::from(std::env::var_os(name).unwrap());
    let folder = from("LOCALAPPDATA").join("Programs/Reelcut");
    assert!(!folder.exists(), "Reelcut is already installed here");
    let app = folder.join("reelcut.exe");
    let link = from("APPDATA").join("Microsoft/Windows/Start Menu/Programs/Reelcut.lnk");
    let built = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/release/reelcut.exe");
    let built = std::fs::read(built).unwrap();
    let is_new = || std::fs::read(&app).is_ok_and(|now| now == built);

    // The small installer alone would leave an app that can't do anything.
    let small = Command::new(installers().join(SMALL))
        .args(["/VERYSILENT", "/SUPPRESSMSGBOXES"])
        .status();
    assert!(!small.unwrap().success());
    assert!(!app.exists());

    let whole = Command::new(installers().join("Reelcut-Setup.exe"))
        .args(["/VERYSILENT", "/SUPPRESSMSGBOXES"])
        .status();
    assert!(whole.unwrap().success());
    assert!(is_new());
    for file in [
        "ffmpeg/ffmpeg.exe",
        "ffmpeg/ffprobe.exe",
        "ffmpeg/LICENSE",
        "unins000.exe",
    ] {
        assert!(folder.join(file).is_file(), "{file}");
    }
    assert!(link.is_file());

    // An old version that takes a few seconds to close.
    wait("the app can't be closed", || {
        close_app();
        std::fs::copy("C:\\Windows\\System32\\PING.EXE", &app).is_ok()
    });
    let mut old = Command::new(&app)
        .args(["-n", "6", "127.0.0.1"])
        .spawn()
        .unwrap();
    update::install(&installers().join(SMALL)).unwrap();
    std::thread::sleep(Duration::from_secs(2));
    assert!(old.try_wait().unwrap().is_none(), "it was closed by force");
    assert!(!is_new());
    wait("it wasn't updated", is_new);
    assert!(folder.join("ffmpeg/ffmpeg.exe").is_file());

    wait("it wasn't uninstalled", || {
        close_app();
        let _ = Command::new(folder.join("unins000.exe"))
            .args(["/VERYSILENT", "/SUPPRESSMSGBOXES"])
            .status();
        std::thread::sleep(Duration::from_secs(2));
        !app.exists()
    });
    assert!(!link.exists());
}

#[test]
#[ignore = "uses the internet"]
fn the_newest_version_can_be_downloaded() {
    let mut found = None;
    wait("no update was found", || {
        found = update::check("0.0.1").ok().flatten();
        found.is_some() || {
            std::thread::sleep(Duration::from_secs(10));
            false
        }
    });
    let found = found.unwrap();
    assert_eq!(found.version, env!("CARGO_PKG_VERSION"));
    assert_eq!(update::check(env!("CARGO_PKG_VERSION")), Ok(None));
    let file = found.download().unwrap();
    assert_eq!(file.file_name().unwrap(), SMALL);
    let built = std::fs::read(installers().join(SMALL)).unwrap();
    assert!(std::fs::read(file).unwrap() == built);
}
