//! Finds and runs FFmpeg, which does all reading and writing of videos.

use std::io;
use std::os::windows::process::CommandExt;
use std::process::{Child, Command};

/// Keeps Windows from opening a console window for the program.
pub(crate) const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn ffmpeg() -> io::Result<Command> {
    let mut command = tool("ffmpeg.exe")?;
    command.args(["-hide_banner", "-nostdin", "-loglevel", "error"]);
    Ok(command)
}

/// Every file is looked at with this before anything else is done with it, so
/// this is where files that aren't videos are kept out. Some are lists that
/// point to other files or to the internet, and FFmpeg would follow them.
pub fn ffprobe() -> io::Result<Command> {
    const VIDEOS: &str = "mov,matroska,avi,mpegts,mpeg,flv,asf,ogg";
    let mut command = tool("ffprobe.exe")?;
    command
        .args(["-hide_banner", "-loglevel", "error"])
        .args(["-format_whitelist", VIDEOS])
        .args(["-protocol_whitelist", "file"]);
    Ok(command)
}

/// The programs are in a folder `ffmpeg` next to the app. While developing, the
/// app is somewhere under `target`, so the folders above it are searched too.
fn tool(name: &str) -> io::Result<Command> {
    let app = std::env::current_exe()?;
    let path = app
        .ancestors()
        .skip(1)
        .map(|folder| folder.join("ffmpeg").join(name))
        .find(|path| path.is_file())
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("{name} is missing")))?;
    let mut command = Command::new(path);
    command.creation_flags(CREATE_NO_WINDOW);
    Ok(command)
}

/// A program that is stopped when this is dropped.
pub struct Running(pub Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
