# Reelcut Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Windows app that cuts, merges, crops and rotates videos on a Premiere-style timeline and exports MP4, MOV, MKV, WebM or AVI.

**Architecture:** A library holds everything that can be tested without a window: reading a video's facts, the edit itself, and turning an edit into an FFmpeg filter graph. Export and preview both use that one graph, at different sizes, so what is seen is what is saved. The window (egui) draws the state and calls the library. FFmpeg runs as a separate program.

**Tech Stack:** Rust 2024, `stable-x86_64-pc-windows-gnu`, eframe/egui 0.38, rfd 0.18, cpal 0.18, serde_json 1, FFmpeg 9.1 essentials.

**Spec:** `docs/superpowers/specs/2026-12-28-video-editor-design.md`

## Global Constraints

- Originals are only opened for reading. No existing file is ever overwritten. Nothing is uploaded.
- An export is written to `<name>.partial`, then renamed. Failing, cancelling or closing the window leaves nothing behind.
- Words in the window are plain: no "codec", "encode", "FFmpeg", "stream" or "bitrate".
- Click targets are at least 32 points high, text contrast at least 4.5:1, light and dark. Nothing is shown by colour alone. Everything works from the keyboard, and buttons have names for screen readers.
- Export is the only coloured button.
- Pure Rust dependencies only: nothing that compiles C or C++.
- `ffmpeg.exe` and `ffprobe.exe` are never committed. Neither are user names, full paths, work email addresses or phone videos.
- Before editing window code, read impeccable's `reference/craft-floor.md`, as that skill asks.
- Commits stay local. Never push.

## Decisions

- **Shared code is copied from Reelmend, not linked:** `src/look.rs`, `src/progress.rs`, `rust-toolchain.toml`, `tools/dlltool`, and the toolchain part of `setup.ps1`. The two apps are released apart, and the copied parts are small.
- **Crop is stored as shares (0 to 1) of the picture after turning.** The box on screen then needs no conversion, and turning a clip turns the box.
- **Frame rates are whole thousandths** (29.97 is `29970`). Some phones report rates that MPEG-4 can't store.
- **Clip borders are rounded to whole frames of the export by their place on the timeline**, for picture and sound alike. Rounding each clip's own length would add up over many clips.
- **The preview plays sound as its clock** and drops late pictures. Without a sound device it uses the system clock.
- **Quality:** H.264 at CRF 17. FFmpeg's guide calls 17 to 18 "visually lossless".

## Review Focus

- A phone video filmed upright, whose direction is only a note in the file, joined to a sideways one: both upright, with black bars (task 3).
- Names with spaces, apostrophes, `%` or Vietnamese letters: the video opens and exports (task 3).
- A clip that starts inside a video's very last frame, or in one with few frames per second: the export works and has the right length (task 3).
- The video is moved, or the folder can't be written to, between adding and exporting: a plain message, and nothing left behind (task 3).
- Sound device missing or unplugged during playback: the preview goes on silently (task 4).

## Files

| File | Holds |
|---|---|
| `setup.ps1` | Toolchain as in Reelmend, plus the FFmpeg download |
| `src/ffmpeg.rs` | Finding and running FFmpeg |
| `src/source.rs` | Facts about one video |
| `src/edit.rs` | Clips and every change to them, undo |
| `src/graph.rs` | An edit as FFmpeg inputs and filters |
| `src/export.rs` | File types, naming, saving |
| `src/preview.rs` | Still pictures and playback |
| `src/lanes.rs` | Timeline pictures and waveforms |
| `src/progress.rs`, `src/look.rs` | Copied from Reelmend |
| `src/main.rs` | The window, keys, bottom bar |
| `src/timeline.rs` | Drawing and dragging on the timeline |
| `src/picture.rs` | Preview area and crop box |
| `tests/common/mod.rs` | Makes clips, measures results |

`main.rs`, `look.rs`, `timeline.rs` and `picture.rs` belong to the program; the rest to the library (`src/lib.rs`).

---

### Task 1: Project, FFmpeg, and reading a video

**Files:** Create `Cargo.toml`, `rust-toolchain.toml`, `.gitignore`, `setup.ps1`, `tools/dlltool/`, `src/lib.rs`, `src/main.rs` (empty `main`), `src/ffmpeg.rs`, `src/source.rs`, `src/progress.rs`, `tests/common/mod.rs`, `tests/source.rs`.

**Produces:**

```rust
// ffmpeg.rs
pub fn ffmpeg() -> io::Result<Command>;   // -hide_banner -nostdin -loglevel error, no console window
pub fn ffprobe() -> io::Result<Command>;
pub struct Running(/* Child */);          // dropping it stops the program and waits for it
// source.rs
pub struct Source {
    pub path: PathBuf,                    // absolute
    pub width: u32, pub height: u32,      // as shown: turned upright, square pixels
    pub fps: u32,                         // thousandths; 30000 if unknown
    pub seconds: f64,
    pub picture: usize, pub sound: Option<usize>, // stream numbers in the file
}
impl Source { pub fn open(path: &Path) -> Result<Source, String> } // the error is shown to the user
// tests/common/mod.rs
pub struct Look { pub size: (u32, u32), pub fps: u32, pub sound: bool, pub turned: bool }
pub fn clip(name: &str, look: &Look, seconds: u32) -> PathBuf; // extension picks the type; kept in target/clips
pub fn colour_at(video: &Path, seconds: f64, x: f64, y: f64) -> [u8; 3]; // x, y as shares
pub fn lengths(video: &Path) -> (f64, f64);                    // picture, sound
```

- [ ] **Step 1:** `git init`. Set `user.name` and `user.email` for this repository to those of Reelmend's last commit (`git -C ../reelmend log -1`), because the global address may be a work address. `.gitignore`: `target/`, `ffmpeg/`, `.cargo/config.toml`. Commit the spec, this plan and `PRODUCT.md`.
- [ ] **Step 2:** Copy the shared files. `Cargo.toml` takes Reelmend's eframe and rfd lines and `[profile]` sections, plus `cpal = "0.18"` and `serde_json = "1"`.
- [ ] **Step 3:** Extend `setup.ps1`: unless `ffmpeg/ffmpeg.exe` exists, download `https://github.com/GyanD/codexffmpeg/releases/download/9.1/ffmpeg-9.1-essentials_build.zip` (119,467,219 bytes) to a new temporary folder, stop unless its SHA-256 is `b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd`, and put `ffmpeg.exe`, `ffprobe.exe` and the licence file in `ffmpeg/`. **Run it only after the user has agreed to the download.**
- [ ] **Step 4:** Run `cargo build`. Expected: it links, including cpal. If cpal doesn't build with this toolchain, stop and tell the user.
- [ ] **Step 5:** Write `tests/common/mod.rs`. A clip's picture has four coloured quarters (top left red, top right green, bottom left blue, bottom right white) and a grey middle square that gets lighter every second (`40 + 20 * second`, up to 10 seconds), so tests can tell place, direction and time. Its sound is a tone. `turned` stores the picture lying down with a note to turn it (`-display_rotation`).
- [ ] **Step 6:** Write failing tests in `tests/source.rs`:

| Test | Asserts |
|---|---|
| `opens_every_type` | mp4, mov, mkv, webm, avi of 640×360, 30 fps, 4 s: size exact, `fps == 30000`, `seconds` within 0.1 of 4, sound present |
| `turned_video_is_upright` | 640×360 stored with a quarter turn: `(360, 640)` |
| `no_sound` | `sound == None` |
| `not_a_video` | a text file, and a sound-only file: `Err` naming no technical terms |
| `missing_file` | `Err` that says the file can't be found |

- [ ] **Step 7:** Implement. The programs are looked for in a folder `ffmpeg` next to the app, then next to each folder above it, which also covers `target/release` and tests. `ffprobe -of json -show_streams -show_format`. Skip pictures marked `attached_pic` (cover art). `seconds` is the picture's own length, else the file's. Use `avg_frame_rate`.
- [ ] **Step 8:** Run `cargo test`. Expected: all pass. Commit.

### Task 2: The edit

**Files:** Create `src/edit.rs`, with its unit tests inside.

**Consumes:** `Source`.

**Produces:**

```rust
pub const SHORTEST: f64 = 0.1;
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Crop { pub x: f64, pub y: f64, pub width: f64, pub height: f64 }
#[derive(Clone)]
pub struct Clip { pub source: Arc<Source>, pub start: f64, pub end: f64, pub turns: u8, pub crop: Option<Crop> }
impl Clip {
    pub fn seconds(&self) -> f64;
    pub fn turned_size(&self) -> (u32, u32);        // before cropping
    pub fn crop_pixels(&self) -> (u32, u32, u32, u32); // x, y, width, height: even, inside, at least 32 where the picture allows
}
pub struct Spot { pub clip: usize, pub at: f64 }    // `at`: seconds into the source
pub enum End { Start, Finish }
#[derive(Default)]
pub struct Edit { /* clips, past */ }
impl Edit {
    pub fn clips(&self) -> &[Clip];
    pub fn seconds(&self) -> f64;
    pub fn begins(&self, clip: usize) -> f64;       // where it begins on the timeline
    pub fn find(&self, time: f64) -> Option<Spot>;  // a border belongs to the later clip; the very end to the last
    pub fn add(&mut self, source: Arc<Source>);
    // These act on the clip at `time` and return the playhead's new place, or None if nothing changed.
    pub fn split(&mut self, time: f64) -> Option<f64>;
    pub fn cut_before(&mut self, time: f64) -> Option<f64>;
    pub fn cut_after(&mut self, time: f64) -> Option<f64>;
    pub fn uncut(&mut self, time: f64) -> Option<f64>;
    pub fn delete(&mut self, time: f64) -> Option<f64>;
    pub fn is_cut(&self, clip: usize, end: End) -> bool; // for the mark and for enabling "Uncut"
    pub fn trim(&mut self, clip: usize, start: f64, end: f64); // limited to the source and SHORTEST
    pub fn move_to(&mut self, clip: usize, place: usize);
    pub fn rotate(&mut self, clip: usize);
    pub fn crop(&mut self, clip: usize, crop: Option<Crop>);
    pub fn undo(&mut self) -> bool;
}
```

- [ ] **Step 1:** Write failing tests. Clips A and B are 10 s each from different videos unless stated.

| Test | Asserts |
|---|---|
| `finds_the_clip` | A, B: `find(10.0)` is B at 0; `find(20.0)` is B at 10; empty edit gives `None` |
| `cuts_both_sides` | A: `cut_before(4.0)` keeps 4..10 and returns 0; then `cut_after(3.0)` keeps 4..7 |
| `cut_keeps_the_picture_at_the_playhead` | after `cut_before(4.0)`, `find(returned).at == 4.0` |
| `too_short_is_refused` | `split(0.05)`, `cut_after(0.05)` return `None` and add no undo step |
| `split_then_delete_closes_the_gap` | A split at 3 and 6, middle deleted: length 7, pieces 0..3 and 6..10 |
| `uncut_fills_the_gap_and_joins` | from that: `uncut(2.9)` gives one clip 0..10; the same from `uncut(3.1)` |
| `uncut_joins_a_plain_split` | A split at 5: `uncut(4.0)` gives one clip 0..10 |
| `uncut_runs_to_the_end_of_the_video` | A kept 4..7, then B: `uncut(0.5)` gives 0..7; again near its finish gives 0..10 |
| `uncut_takes_the_nearest_cut` | A kept 4..7: near the start only the start returns; if only the finish is cut, it returns wherever the playhead is |
| `uncut_ignores_another_order` | pieces 6..10 then 0..3 of A: `uncut` near the border doesn't join them; the piece 6..10 has no cut finish |
| `uncut_keeps_different_crops_apart` | pieces 0..3 (turned) and 6..10: `uncut(2.9)` gives 0..6 (turned) and 6..10; after that the border counts as not cut |
| `uncut_keeps_the_picture_at_the_playhead` | `find(returned).at` is the same before and after |
| `nothing_to_uncut` | whole clip: `None`, `is_cut` false for both ends |
| `turning_turns_the_crop` | crop x .1 y .2 w .3 h .4, one turn: x .4 y .1 w .4 h .3 (within 1e-9); four turns: unchanged |
| `crop_pixels_are_even_and_inside` | 641×361 with full and tiny crops |
| `undo_steps_back` | every changing method: one `undo` restores the clips; `undo` on a fresh edit is `false` |

- [ ] **Step 2:** Run `cargo test edit`. Expected: fails to compile, then fails.
- [ ] **Step 3:** Implement. Undo keeps a copy of the clip list per change; clips are small. A quarter turn clockwise maps a crop to `x = 1 - y - height, y = x`, with width and height swapped. "The piece next to it" is the neighbour in the timeline with the same path that continues in the right direction (`previous.end <= start`, or `next.start >= end`). A crop covering everything is stored as `None`.
- [ ] **Step 4:** Run `cargo test edit`. Expected: all pass. Commit.

### Task 3: Exporting

**Files:** Create `src/graph.rs`, `src/export.rs`, `tests/export.rs`.

**Consumes:** `Clip`, `Source`, `ffmpeg()`, `Running`, `Progress`.

**Produces:**

```rust
// graph.rs
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Canvas { pub width: u32, pub height: u32, pub fps: u32 }
impl Canvas {
    pub fn of(clips: &[Clip]) -> Option<Canvas>;          // first clip, turned and cropped; at most 60000
    pub fn fit(self, width: u32, height: u32, fps: u32) -> Canvas; // smaller or equal, even, same shape
}
pub fn seconds(clips: &[Clip], canvas: &Canvas) -> f64;   // in whole frames
pub fn after(clips: &[Clip], time: f64) -> Vec<Clip>;     // what is left from `time` on
pub fn add_inputs(command: &mut Command, clips: &[Clip]); // -ss, -t, -i for each clip
pub fn pictures(clips: &[Clip], canvas: &Canvas) -> String; // ends in [v]
pub fn sound(clips: &[Clip], canvas: &Canvas) -> String;    // ends in [a], 48 kHz stereo
// export.rs
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum FileType { Mp4, Mov, Mkv, WebM, Avi }
impl FileType {
    pub const ALL: [FileType; 5];
    pub fn name(self) -> &'static str;                    // "MP4", "MOV", "MKV", "WebM", "AVI"
    pub fn of(path: &Path) -> FileType;                   // m4v and anything unknown: Mp4
}
pub fn export(clips: &[Clip], to: FileType, folder: &Path, progress: &Progress) -> Result<PathBuf, String>;
```

The filters, per clip `n` of `N` frames (`N = round(end * fps / 1000) - round(begin * fps / 1000)` with its begin and end on the timeline, at least 1; `D = N * 1000 / fps`):

```
[n:PICTURE] scale=W:H, setsar=1, transpose=clock (once per turn), crop=w:h:x:y,
  scale=CW:CH:force_original_aspect_ratio=decrease:force_divisible_by=2,
  pad=CW:CH:(ow-iw)/2:(oh-ih)/2, setsar=1, fps=F/1000:start_time=0,
  tpad=stop=-1:stop_mode=clone, trim=end_frame=N, setpts=PTS-STARTPTS, format=yuv420p [vn]
[n:SOUND]   aresample=48000:async=1:first_pts=0, aformat=sample_fmts=fltp:channel_layouts=stereo,
  apad, atrim=duration=D, asetpts=PTS-STARTPTS [an]
no sound:   anullsrc=r=48000:cl=stereo, atrim=duration=D [an]
then concat=n=COUNT:v=1:a=0 [v] and concat=n=COUNT:v=0:a=1 [a]
```

| Type | Settings |
|---|---|
| MP4, MOV | `-c:v libx264 -preset medium -crf 17 -c:a aac -b:a 256k -movflags +faststart`, `-f mp4` / `-f mov` |
| MKV | the same without `-movflags`, `-f matroska` |
| WebM | `-c:v libvpx-vp9 -crf 18 -b:v 0 -row-mt 1 -deadline good -cpu-used 4 -c:a libopus -b:a 192k -f webm` |
| AVI | `-c:v mpeg4 -vtag xvid -q:v 2 -c:a libmp3lame -b:a 256k -f avi` |

- [ ] **Step 1:** Write failing tests in `tests/export.rs`. "Right length" means picture and sound are each within 0.1 s of the expected length and of each other.

| Test | Asserts |
|---|---|
| `every_type_to_every_type` | 25 pairs, 2 s each, run at most 4 at a time: right length, quarters in the right colours, file extension and `ffprobe` format match |
| `cut_lands_on_the_spot` | 10 s clip kept 3.0..6.0: length 3, middle square at 0.5 s is second 3's grey, at 2.5 s second 5's (within 8) |
| `cut_is_frame_exact` | a clip whose every frame has its own grey, kept from frame 37: the first exported frame is frame 37 |
| `order_is_kept` | B before A: colours at the start and end show it |
| `rotates_clockwise` | one turn: top left is blue, top right red; size swapped |
| `crops` | right half kept: left edge green above, white below; size halved |
| `crop_then_turn` | crop to the top left quarter, then one turn: all red, size swapped |
| `mixed_clips` | 640×360 at 30, 360×640 at 25 without sound, 320×240 at 60: size 640×360, black at the sides of the second, quarters not stretched, right length |
| `many_clips_do_not_drift` | 20 clips of 0.51 s at 29.97: picture and sound are each within 0.1 s of 10.2 |
| `turned_phone_video` | a `turned` clip joined after a normal one: quarters in the right corners |
| `odd_names` | `Đám cưới 100% 'vui' - bản 1.mp4`: exports, and the new name keeps it |
| `starts_in_the_last_frame` | 5 fps clip kept from 0.1 s before its end: no error, length 0.2 s or less |
| `looks_the_same` | `testsrc2` clip exported uncut to each type: SSIM against the original at least 0.98 |
| `never_overwrites` | exported twice: `x_edited.mp4`, `x_edited_2.mp4`, first file's bytes unchanged, original's bytes unchanged |
| `cancel_leaves_nothing` | cancelled after progress starts: `Err`, folder is empty |
| `source_moved_away`, `folder_missing` | `Err` in plain words naming the file or folder; nothing left behind |

Unit tests in `src/export.rs`: `FileType::of` for `a.MOV`, `a.m4v`, `a.3gp`, `a.webm`. In `src/graph.rs`: `Canvas::of` caps 240 fps at 60, `fit` keeps the shape and even sizes, `after` in the middle of the second clip.

- [ ] **Step 2:** Run `cargo test --test export`. Expected: fails.
- [ ] **Step 3:** Implement. Reserve the name and rename as `save` in Reelmend's `src/repair.rs` does. Progress is `out_time_us` from `-progress pipe:1` divided by the length. Read errors on their own thread, or a full pipe blocks FFmpeg. If a clip would start within the last frame, start one frame earlier. If the listed filters don't give a tested result, change the filters, not the test, and note it here.
- [ ] **Step 4:** Run `cargo test`. Expected: all pass. Commit.

### Task 4: Preview

**Files:** Create `src/preview.rs`, `tests/preview.rs`.

**Consumes:** `graph`, `ffmpeg()`, `Running`.

**Produces:**

```rust
pub struct Frame { pub width: u32, pub height: u32, pub rgb: Vec<u8> }
pub type Wake = Arc<dyn Fn() + Send + Sync>;       // asks the window to redraw
/// Still pictures for a stopped playhead. Only the newest request counts.
pub struct Stills { /* worker thread */ }
impl Stills {
    pub fn new(wake: Wake) -> Self;
    pub fn ask(&self, clip: Clip, at: f64, canvas: Canvas); // the crop box asks with `crop: None`
    pub fn take(&self) -> Option<Result<Frame, String>>;
}
pub struct Player { /* two FFmpeg programs, a sound device */ }
impl Player {
    pub fn start(clips: &[Clip], canvas: Canvas, from: f64, wake: Wake) -> Result<Player, String>;
    pub fn position(&self) -> f64;             // on the timeline
    pub fn take(&mut self) -> Option<Frame>;   // the newest picture that is due
    pub fn ended(&self) -> bool;
}
```

- [ ] **Step 1:** Write failing tests:

| Test | Asserts |
|---|---|
| `still_shows_the_spot` | colours of the frame at 3.5 s of a turned and cropped clip equal the exported file's at that time (within 12) |
| `newest_request_wins` | 20 requests in a row: the last taken frame is the last one asked for |
| `plays_across_clips` | two 1 s clips without a sound device: `position` ends within 0.15 of 2, `ended` becomes true within 4 s, frames from both clips seen |
| `stopping_stops_the_programs` | dropping a player ends both programs |
| `silent_without_a_device` | a device that fails to open or reports an error: `position` keeps growing |

- [ ] **Step 2:** Implement. The picture comes as `-f rawvideo -pix_fmt rgb24 pipe:1`, the sound as `-f f32le` at the device's rate, each through a bounded channel so memory stays small. The device sits behind a small private function so tests can run without one. Rebuilding a lost device is not needed; switch to the system clock.
- [ ] **Step 3:** Run `cargo test --test preview`. Expected: all pass. Commit.

### Task 5: The window with the timeline

**Files:** Create `src/look.rs` (from Reelmend, plus the icons needed), `src/timeline.rs`, `src/picture.rs`; fill `src/main.rs`.

**Consumes:** `Edit`, `Source::open`, `Stills`, `Player`.

**Produces:**

```rust
// timeline.rs
pub struct View { pub from: f64, pub seconds: f64 }  // the part of the timeline that is visible
impl View {
    pub fn fit(total: f64) -> View;
    pub fn zoom(&mut self, factor: f32, around: f64, total: f64);
    pub fn follow(&mut self, playhead: f64, total: f64);
    pub fn x(&self, time: f64, width: f32) -> f32;
    pub fn time(&self, x: f32, width: f32) -> f64;
}
#[derive(PartialEq)] pub enum Tool { Selection, Razor }
pub enum Asked { Seek(f64), Split(f64), Trim { clip: usize, start: f64, end: f64, done: bool }, Move { clip: usize, place: usize } }
pub fn show(ui: &mut Ui, edit: &Edit, view: &mut View, tool: &Tool, playhead: f64) -> Option<Asked>;
pub fn clock(seconds: f64) -> String;                // "4:12.3", "1:02:03.4"
```

- [ ] **Step 1:** Write failing unit tests: `clock` for 0, 59.96, 252.3 and 3723.4; `x` and `time` are inverses; `zoom` keeps `around` in place, never shows less than 1 s or more than `total`; `follow` scrolls only when the playhead leaves the view.
- [ ] **Step 2:** Implement the window as the spec's "How it behaves" describes, without crop, rotate, lane pictures and export:
  - Starts at 1000×700, at least 760×560.
  - Empty: one large drop area with "Add videos". Videos are opened on a background thread and added in the order given. Failures are listed in a notice with the file name and reason, which can be closed.
  - Top bar, preview, play buttons and times, cutting buttons, tools, ruler with playhead, clips, exactly in the spec's order. Buttons that can't act now are disabled; "Uncut" uses `is_cut`.
  - Clip ends that are cut carry a small notch, explained on hover. The clip at the playhead has a thicker border and its name in semibold.
  - Dragging an end changes a copy until released, so it is one undo step. Meanwhile the preview shows the picture at that end.
  - Editing while playing pauses first.
  - Keys as in the spec's table, ignored while a menu is open. Space presses the focused button if there is one, and plays otherwise. egui moves the focus with the arrow keys; keep them for the playhead.
  - Tab reaches every clip, and focusing a clip with the keyboard moves the playhead to it.
- [ ] **Step 3:** Run `cargo test`, then start the app with three test clips and check: add by drop and by button, play across a border, drag the playhead, Q, W, U, Ctrl+K, Delete, Ctrl+Z, Razor, drag both ends, reorder by mouse and by keys, zoom to single frames on a 30-minute clip. Compare with the prototype's behaviour. Commit.

### Task 6: Rotate and crop

**Files:** Modify `src/picture.rs`, `src/main.rs`.

**Produces:**

```rust
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Grip { Middle, Left, Right, Top, Bottom, TopLeft, TopRight, BottomLeft, BottomRight }
/// `dx`, `dy` as shares of the picture; `least` is 32 pixels as shares.
pub fn drag(crop: Crop, grip: Grip, dx: f64, dy: f64, least: (f64, f64)) -> Crop;
```

- [ ] **Step 1:** Write failing unit tests for `drag`: each grip moves only its own edges; `Middle` stops at the picture's edge without shrinking; an edge can't pass the opposite one closer than `least`.
- [ ] **Step 2:** Implement. While cropping, the timeline and cutting buttons are hidden, the whole picture is shown with the outside dimmed, and only "Reset", "Cancel" and "Done" are offered. Corner grips react within 32 points. Arrows move the box by one pixel of the video, with Shift they resize it from the bottom right, Enter is Done, Esc is Cancel. "Reset" selects the whole picture.
- [ ] **Step 3:** Run `cargo test`, then check in the app: crop, rotate, crop again; undo each; crop with keys only. Commit.

### Task 7: Pictures and waveforms on the timeline

**Files:** Create `src/lanes.rs`, `tests/lanes.rs`; modify `src/timeline.rs`.

**Consumes:** `Source`, `Frame` and `Wake` (made `pub` in `src/preview.rs`), `ffmpeg()`, `Running`.

**Produces:**

```rust
pub struct Lanes { /* one entry per path, filled in the background */ }
impl Lanes {
    pub fn new(wake: Wake) -> Self;
    pub fn want(&mut self, source: &Arc<Source>);                    // does nothing if already asked for
    pub fn picture(&self, path: &Path, at: f64) -> Option<(usize, &Frame)>; // nearest one, with its number
    pub fn loudness(&self, path: &Path, from: f64, to: f64) -> Option<f32>; // 0 to 1
}
```

- [ ] **Step 1:** Write failing tests: a 10 s clip gets pictures whose middle grey matches their time; a clip with 5 s of tone and 5 s of silence has `loudness` above 0.1 and below 0.01; a clip without sound gives `None`; dropping `Lanes` stops its programs.
- [ ] **Step 2:** Implement. Up to 40 pictures per video, 54 points high, evenly spread, each from its own quick seek (`-noaccurate_seek`), so large files aren't read whole for them. Loudness is the peak per 1/20 s of the sound at 8 kHz mono, read as it arrives. One video at a time, pictures first. Until then a clip shows its plain colour and name.
- [ ] **Step 3:** Run `cargo test`, then check in the app that the window stays smooth while a 30-minute clip loads, and that turned clips show turned pictures. Commit.

### Task 8: Export bar

**Files:** Modify `src/main.rs`.

**Consumes:** `export`, `FileType`, `Progress`.

- [ ] **Step 1:** Write failing unit tests for `fn type_to_use(picked: Option<FileType>, clips: &[Clip]) -> FileType`: follows the first clip (MOV first gives MOV; after moving an MKV to the front, MKV); a picked type stays; `.m4v` and `.3gp` give MP4.
- [ ] **Step 2:** Implement the bottom bar: folder ("Next to first video" or a picked folder, remembered between starts as in Reelmend), type, "Export", and "Your originals are never changed." During an export: progress, percentage and "Cancel", with everything else disabled. Afterwards the new file's name with "Open folder", or what went wrong in plain words. Closing the window during an export cancels it and waits until nothing is left behind.
- [ ] **Step 3:** Run `cargo test`, then check in the app: export to all five types, cancel, close during an export, a folder without write access. Play each result in Windows' own player and note which it can't open. Commit.

### Task 9: Finish

**Files:** Create `AGENTS.md`, `CLAUDE.md` (`@AGENTS.md`); modify whatever the review finds.

- [ ] **Step 1:** Take pictures of the window: empty, 3 clips, 10 clips with long names, cropping, exporting, done and failed, in light and dark, at 1000×700 and 760×560.
- [ ] **Step 2:** Have `impeccable-finish-reviewer` review them against the spec's window section and `PRODUCT.md`. Fix what it finds, once, and take the pictures again.
- [ ] **Step 3:** Go through the whole window with the keyboard only, and with Narrator for button names.
- [ ] **Step 4:** Write `AGENTS.md` in the style of Reelmend's: rules that must hold, commands, build setup, a line per file, tests, where things stand.
- [ ] **Step 5:** Run `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test`. Build with `cargo build --release`, copy `reelcut.exe` and `ffmpeg/` to an empty folder and check that it starts and exports from there.
- [ ] **Step 6:** Update the spec's status and "Known limits" with what was found. Commit. Ask the user to try real phone videos.
