<div align="center">

<img src="assets/logo.png" width="96" alt="">

# Reelcut

**A simple video editor for Windows.**<br>
Cut, join, crop and rotate your videos, then save them as one new video.<br>
Your videos never leave your computer.

<a href="https://github.com/dustinle48/reelcut/releases/latest"><img src="docs/images/download.svg" width="280" alt="Download Reelcut for Windows"></a>

For 64-bit Windows 10 and 11

<img src="docs/images/reelcut.png" width="900" alt="Reelcut with three videos: the picture at the top, Brightness, Rotate and Crop beside it, and the videos on a timeline below">

</div>

## What it does

| | |
|---|---|
| **Cut** | Exactly at the picture you see, with a key, a button or by dragging. |
| **Uncut** | Brings back what you cut, at any time. |
| **Join** | Puts several videos after each other on a timeline that shows their pictures and sound. |
| **Fix the picture** | Crop, rotate and brighten, each video on its own. |
| **Export** | To MP4, MOV, MKV, WebM or AVI, at very high quality. |

**Your originals stay as they are.** The result is always a new file, and no existing file is overwritten.

## The lights go down when you press play

The window is a small cinema. While a video plays, everything around it gets darker, so that you see the video and not the buttons.

<div align="center">
<img src="docs/images/playing.png" width="440" alt="Reelcut while playing: the window around the picture is almost black">
<img src="docs/images/crop.png" width="440" alt="Cropping: a box over the picture shows what stays">
</div>

## Your videos stay with you

Nothing about your videos ever leaves your computer: not the videos, not their names, no statistics. There is no account.

Reelcut uses the internet for one thing. When it opens, and when you choose "Check for a newer version", it asks GitHub for the number of the newest version. It downloads that version only if you choose "Update".

## Install it

1. Open the [newest version](https://github.com/dustinle48/reelcut/releases/latest) and download `Reelcut-Setup.exe`, listed under "Assets".
2. Open it. It installs Reelcut for you alone and needs no administrator.

Windows may warn about an unknown publisher, because the app isn't signed.

After that, Reelcut tells you when there is a newer version, and installs it when you choose "Update".

## How to use it

1. Choose "Add videos", or drop them into the window.
2. Move to a place on the timeline, then choose "Cut before", "Split" or "Cut after".
3. If the picture needs it, use "Brightness", "Rotate" and "Crop" beside it.
4. Choose where to save and the type at the top, then "Export".

The volume next to "Play" is only for listening. The saved video stays as loud as it is.

<details>
<summary><b>All keys</b></summary>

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

</details>

The gear wheel opens the settings. There you can change these keys (except the arrow keys), choose a dark or light theme, and check for a newer version.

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

The setup script also downloads FFmpeg. More about the code is in [AGENTS.md](AGENTS.md), and about the look in [DESIGN.md](DESIGN.md).

## FFmpeg

Reelcut uses [FFmpeg](https://ffmpeg.org) to read and write videos. It is a separate program under the GNU General Public License 3, and its license is in the download.
