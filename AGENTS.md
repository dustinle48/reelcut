# Reelcut

A simple Windows desktop video editor in Rust: cut, merge, crop, rotate, then export to MP4, MOV, MKV, WebM or AVI. A sibling of Reelmend.

The reasons behind the behaviour are in [the design document](docs/superpowers/specs/2026-12-28-video-editor-design.md), who it is for is in [PRODUCT.md](PRODUCT.md), and how it looks is in [DESIGN.md](DESIGN.md). Read them before changing what the app does, and update them when you do.

## Rules that must hold

- Originals are only ever opened for reading.
- Never overwrite an existing file. All saving goes through `export` in `src/export.rs`: it finds a free name, writes to `.partial`, then renames, and leaves nothing behind when it fails or is cancelled.
- Cuts are exact to the picture. Exports are always made anew at very high quality.
- The preview and the export use the same filters, from `src/graph.rs`. Never build a second set.
- What is being exported stays what is shown: nothing can be changed or added meanwhile.
- Every change can be undone, and what was cut can be brought back.
- Nothing about the user or their videos leaves the computer: not the videos, not their names, no statistics. Only `src/update.rs` may use the internet, and only for what it does now. Every file goes through `ffprobe()` in `src/ffmpeg.rs` first, which refuses everything but videos. The user calls this essential.
- It runs on Windows 10 and 11. Fonts and icons come from Windows, so check that both have them: `SegoeIcons.ttf` is only in 11.
- Text in the window is plain language, with no words like "codec", "encode", "stream" or "FFmpeg".
- Everything works from the keyboard and has a name for screen readers. Click targets are at least 32 points high, nothing is shown by colour alone, and "Export" is the only coloured button.
- Nothing tinted touches the picture: around it is only black, because a colour beside it changes how its own colours look.

## Commands

On a new computer, run the setup script first (see "Build setup"). Run these in the project folder; `rust-toolchain.toml` picks the toolchain.

```
powershell -ExecutionPolicy Bypass -File setup.ps1
cargo run --release              start the app (file paths can follow --)
cargo build --release            target/release/reelcut.exe
cargo test                       all tests
cargo test --bin reelcut crop    window tests with "crop" in the name
cargo clippy --all-targets
cargo fmt
```

Run all tests before calling a change done. Clippy gives no warnings; keep it that way.

To publish a version, set it in `Cargo.toml`, commit, then push a tag such as `v0.3.0`. `.github/workflows/release.yml` makes the installers with `installer.iss`, tests them on GitHub and publishes them. Installed apps then offer the update. Its files must keep their names, because installed apps look for them. When changing the version of FFmpeg, change it in `setup.ps1` and `src/update.rs`. Never upload an exe built on someone's computer: it contains their user name.

## Build setup

The project builds without Microsoft's C++ build tools, as Reelmend does: toolchain `stable-x86_64-pc-windows-gnu` with Rust's own linker and a small replacement for `dlltool`.

- `setup.ps1` installs the toolchain, builds `tools/dlltool`, writes `.cargo/config.toml` and downloads FFmpeg to `ffmpeg`. Neither of the last two is in git. Run it again after moving or renaming the project folder.
- Libraries that compile C or C++ won't build. Choose pure Rust ones.
- FFmpeg is a separate program that the app starts. It is GPL: keep its `LICENSE` next to it, and never link it in.

## Code

`main.rs`, `settings.rs`, `keys.rs`, `look.rs`, `timeline.rs` and `picture.rs` are the program; the rest is a library that works without a window.

| File | What it does |
|---|---|
| `src/main.rs` | The window: keys, buttons, playing, cropping and exporting |
| `src/timeline.rs` | Draws the timeline, and says what the user wants changed on it |
| `src/picture.rs` | The preview and the crop box |
| `src/settings.rs` | The settings page |
| `src/keys.rs` | The hot keys, and which ones can be used |
| `src/look.rs` | Fonts, colours, icons and shared buttons |
| `src/edit.rs` | The clips, every change to them, and undo |
| `src/graph.rs` | An edit as FFmpeg inputs and filters |
| `src/export.rs` | File types, names and saving |
| `src/preview.rs` | Single pictures, and playing with sound |
| `src/lanes.rs` | Small pictures and loudness for the timeline |
| `src/source.rs` | The facts about one video |
| `src/ffmpeg.rs` | Finds and starts FFmpeg |
| `src/update.rs` | Finds, downloads and starts updates |
| `src/progress.rs` | Progress and cancelling |
| `assets/logo.ps1` | Draws the logo. Change it here, then run it |
| `build.rs` | Puts the logo into the exe |

Words used in the code:

- **Source:** a video file. **Clip:** a part of a source on the timeline.
- **Spot:** a clip and a time in its source, for a time on the timeline.
- **Canvas:** the size and speed of the finished video, or of its preview.
- **Lane:** the pictures or the sound of a clip on the timeline.

## Tests

- `tests/common/mod.rs` makes clips with FFmpeg and measures results. Clips are kept in `target/clips`; delete them after changing how they are made.
- `tests/export.rs` exports for real and checks lengths, colours, sound and likeness to the original.
- `src/tests.rs` uses the window as a person would, with keys and mouse, without showing it. Add a case here for every bug in the window, and see it fail before fixing it.
- `tests/update.rs` installs the app and uses the internet, so it only runs on GitHub.
- How it looks isn't tested: start it and look, in light and dark.

## Where things stand

- Tested only on generated clips. No real phone video has been tried yet.
- HDR videos aren't handled, and the preview shows at most 30 pictures per second.
- Don't commit or push unless asked.

## Keep private things out of git

- No Windows user names, full paths from someone's computer, work email addresses, or phone videos, not even in examples and tests. Search the staged changes for them before committing.
- Commit with the owner's GitHub no-reply address, the one in `git log`. The email in the global git settings may be a work address.
