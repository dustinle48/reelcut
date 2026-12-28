# Reelcut

A simple video editor for Windows. Cut, join, crop and rotate your videos, then save them as one new video. Your videos never leave your computer.

## [Download the newest version](https://github.com/dustinle48/reelcut/releases/latest)

For 64-bit Windows 10 and 11.

1. Open the link above and download `Reelcut-Setup.exe`, listed under "Assets".
2. Open it. It installs Reelcut for you alone and needs no administrator.

Windows may warn about an unknown publisher, because the app isn't signed.

After that, Reelcut tells you when there is a newer version. It is only installed when you choose "Update".

## What it does

- **Cut** exactly at the picture you see, and **uncut** to bring back what you removed.
- **Join** several videos on a timeline that shows their pictures and sound.
- **Crop, rotate and brighten** to fix the picture.
- **Export** to MP4, MOV, MKV, WebM or AVI at very high quality.
- **Your originals stay as they are.** The result is always a new file, and no existing file is overwritten.

## How to use it

1. Choose "Add videos", or drop them into the window.
2. Move to a place on the timeline, then choose "Cut before", "Split" or "Cut after".
3. Choose "Crop" or "Rotate", or move "Brightness", if the picture needs it.
4. The volume next to "Play" is only for listening. The saved video stays as loud as it is.
5. Choose where to save and the type, then "Export".

| Key | What it does |
|---|---|
| Space | Play or pause |
| Left, Right | One picture back or forward; with Shift, one second |
| Q, W | Cut before, cut after |
| Ctrl+K | Split |
| U | Uncut |
| R | Rotate |
| Delete | Delete the clip |
| V, C | Selection tool, razor tool |
| Ctrl+Left, Ctrl+Right | Move the clip |
| Ctrl+Z | Undo |
| Ctrl+O | Add videos |

The gear wheel opens the settings. There you can change these keys (except the arrow keys), choose a light or dark theme, and check for a newer version.

## Your videos stay with you

Nothing about your videos ever leaves your computer: not the videos, not their names, no statistics. There is no account.

Reelcut uses the internet for one thing. When it opens, and when you choose "Check for a newer version", it asks GitHub for the number of the newest version, and it downloads that version if you choose "Update".

## Good to know

- This is an early version, so check the new video before you delete the old one.
- HDR videos, which newer phones can record, may look different after export.
- Only the first sound track of a video is used.

## Build it yourself

You need Windows and [Rust](https://rustup.rs). In the project folder:

```powershell
powershell -ExecutionPolicy Bypass -File setup.ps1
cargo run --release
```

The setup script also downloads FFmpeg. More about the code is in [AGENTS.md](AGENTS.md).

## FFmpeg

Reelcut uses [FFmpeg](https://ffmpeg.org) to read and write videos. It is a separate program under the GNU General Public License 3, and its license is in the download.
