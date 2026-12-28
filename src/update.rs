//! Finds a newer version of the app on GitHub, and installs it.
//!
//! This is the only code that uses the internet. It asks for two things at
//! fixed addresses, the facts about the newest version and its installer, and
//! says nothing about the user or their videos. Keep it that way.

use crate::ffmpeg::{CREATE_NO_WINDOW, Running};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const PROJECT: &str = "dustinle48/reelcut";
/// The version of FFmpeg that setup.ps1 downloads and the app is installed with.
const FFMPEG: &str = "9.1";

/// A newer version that can be installed.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Update {
    pub version: String,
    /// The name of its installer.
    file: String,
    /// What the installer has to be, byte for byte.
    sha256: String,
}

/// Whether the app was installed. Otherwise there is nothing to update.
pub fn is_installed() -> bool {
    let app = std::env::current_exe().unwrap_or_default();
    app.with_file_name("unins000.exe").is_file()
}

/// Asks GitHub for a version newer than `current`.
pub fn check(current: &str) -> Result<Option<Update>, String> {
    // Left over from the last update.
    let _ = std::fs::remove_dir_all(downloads());
    let address = format!("https://api.github.com/repos/{PROJECT}/releases/latest");
    let output = curl().args(["--max-time", "20", &address]).output();
    let found = output.ok().and_then(|o| newer(&o.stdout, current));
    found.ok_or_else(|| "GitHub couldn't be reached. Try again later.".into())
}

/// `None` if the answer makes no sense.
fn newer(facts: &[u8], current: &str) -> Option<Option<Update>> {
    let facts: Value = serde_json::from_slice(facts).ok()?;
    let version = numbers(facts["tag_name"].as_str()?.strip_prefix('v')?)?;
    if version <= numbers(current)? {
        return Some(None);
    }
    let files = facts["assets"].as_array()?;
    // FFmpeg is most of the size, so there is an installer without it.
    let small = format!("Reelcut-Update-FFmpeg-{FFMPEG}.exe");
    [small, "Reelcut-Setup.exe".into()]
        .into_iter()
        .find_map(|name| {
            let file = files.iter().find(|file| file["name"] == name.as_str())?;
            let sha256 = file["digest"].as_str()?.strip_prefix("sha256:")?;
            Some(Some(Update {
                version: version.map(|number| number.to_string()).join("."),
                file: name,
                sha256: sha256.into(),
            }))
        })
}

fn numbers(version: &str) -> Option<[u32; 3]> {
    let numbers: Option<Vec<u32>> = version.split('.').map(|part| part.parse().ok()).collect();
    numbers?.try_into().ok()
}

impl Update {
    /// Downloads the installer. Gives it back only if it is the right one.
    pub fn download(&self) -> Result<PathBuf, String> {
        let make = || {
            std::fs::create_dir_all(downloads())?;
            let path = downloads().join(&self.file);
            let mut curl = curl();
            curl.args(["--speed-limit", "1000", "--speed-time", "30", "--output"])
                .arg(&path)
                .arg(self.address());
            let done = Running(curl.spawn()?).0.wait()?;
            io::Result::Ok((done.success() && self.is(&path)?).then_some(path))
        };
        let path = make().ok().flatten();
        path.ok_or_else(|| "The update couldn't be downloaded. Try again later.".into())
    }

    fn address(&self) -> String {
        let Update { version, file, .. } = self;
        format!("https://github.com/{PROJECT}/releases/download/v{version}/{file}")
    }

    fn is(&self, path: &Path) -> io::Result<bool> {
        let sum = Sha256::digest(std::fs::read(path)?);
        let sum: String = sum.iter().map(|byte| format!("{byte:02x}")).collect();
        Ok(sum == self.sha256)
    }
}

/// Starts the installer, which waits until the app is closed and then opens it
/// again.
pub fn install(installer: &Path) -> io::Result<()> {
    Command::new(installer)
        .args(["/SILENT", "/NORESTART", "/NOCANCEL"])
        .spawn()?;
    Ok(())
}

fn downloads() -> PathBuf {
    std::env::temp_dir().join("Reelcut update")
}

/// The download program that comes with Windows.
fn curl() -> Command {
    let windows = std::env::var_os("WINDIR").unwrap_or("C:\\Windows".into());
    let mut command = Command::new(PathBuf::from(windows).join("System32\\curl.exe"));
    command
        // Without the user's own settings for it, which has to come first.
        .arg("--disable")
        .args(["--silent", "--fail", "--location"])
        .args(["--proto", "=https", "--tlsv1.2", "--connect-timeout", "20"])
        .args(["--user-agent", "Reelcut"])
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);
    command
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::*;

    const SUM: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    fn facts(version: &str, files: &[&str]) -> Vec<u8> {
        let files = files.iter().map(|name| {
            serde_json::json!({
                "name": name,
                "digest": format!("sha256:{SUM}"),
                "browser_download_url": "https://example.com/elsewhere.exe",
            })
        });
        let files: Vec<_> = files.collect();
        serde_json::json!({ "tag_name": version, "assets": files })
            .to_string()
            .into_bytes()
    }

    const BOTH: [&str; 2] = ["Reelcut-Setup.exe", "Reelcut-Update-FFmpeg-9.1.exe"];

    #[test]
    fn finds_a_newer_version() {
        for (current, newest, is_newer) in [
            ("0.3.0", "v0.4.0", true),
            ("0.3.0", "v0.3.1", true),
            ("0.9.0", "v0.10.0", true),
            ("0.9.9", "v1.0.0", true),
            ("0.3.0", "v0.3.0", false),
            ("0.10.0", "v0.9.0", false),
            ("1.0.0", "v0.9.9", false),
        ] {
            let found = newer(&facts(newest, &BOTH), current).unwrap();
            assert_eq!(found.is_some(), is_newer, "{current} to {newest}");
        }
        let found = newer(&facts("v0.4.0", &BOTH), "0.3.0").unwrap().unwrap();
        assert_eq!(found.version, "0.4.0");
        assert_eq!(found.sha256, SUM);
    }

    #[test]
    fn takes_the_small_installer_if_ffmpeg_stays_the_same() {
        let address = |files: &[&str]| {
            let found = newer(&facts("v0.4.0", files), "0.3.0");
            found.map(|update| update.unwrap().address())
        };
        let at = |file| {
            Some(format!(
                "https://github.com/dustinle48/reelcut/releases/download/v0.4.0/{file}"
            ))
        };
        assert_eq!(address(&BOTH), at("Reelcut-Update-FFmpeg-9.1.exe"));
        let other = ["Reelcut-Update-FFmpeg-10.0.exe", "Reelcut-Setup.exe"];
        assert_eq!(address(&other), at("Reelcut-Setup.exe"));
        assert_eq!(address(&["Reelcut-v0.4.0-windows.zip"]), None);
        assert_eq!(address(&[]), None);
    }

    #[test]
    fn strange_answers_are_not_the_newest_version() {
        for facts in [
            &b""[..],
            b"<html>Sign in to this Wi-Fi</html>",
            b"{\"message\": \"API rate limit exceeded\"}",
            b"{\"tag_name\": \"v9.0.0\", \"assets\": [{\"name\": \"Reelcut-Setup.exe\"}]}",
            &facts("v9.0", &BOTH),
            &facts("v9.0.0-beta", &BOTH),
            &facts("v9.0.0/../../evil", &BOTH),
            &facts("newest", &BOTH),
        ] {
            assert_eq!(newer(facts, "0.3.0"), None);
        }
    }

    #[test]
    fn only_the_right_file_is_accepted() {
        let folder = folder("only_the_right_file_is_accepted");
        let update = Update {
            version: "0.4.0".into(),
            file: String::new(),
            sha256: SUM.into(),
        };
        let file = folder.join("a");
        std::fs::write(&file, "abc").unwrap();
        assert!(update.is(&file).unwrap());
        std::fs::write(&file, "abd").unwrap();
        assert!(!update.is(&file).unwrap());
        assert!(update.is(&folder.join("missing")).is_err());
    }

    #[test]
    fn knows_the_version_of_ffmpeg() {
        let setup = std::fs::read_to_string(root().join("setup.ps1")).unwrap();
        assert!(setup.contains(&format!("'ffmpeg-{FFMPEG}-essentials_build'")));
    }

    /// Nothing about the user may go out, so everything that is said is fixed.
    #[test]
    fn says_nothing_about_the_user() {
        let command = curl();
        let said: Vec<_> = command.get_args().map(|a| a.to_str().unwrap()).collect();
        let said = said.join(" ");
        assert_eq!(
            said,
            "--disable --silent --fail --location --proto =https --tlsv1.2 \
             --connect-timeout 20 --user-agent Reelcut"
        );
    }
}
