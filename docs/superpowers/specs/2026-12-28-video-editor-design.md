# Reelcut: design

Status: approved by the user on 2026-12-28, apart from the details of "Uncut", which the user asked for afterwards. Built, and tested on generated clips only.

Items marked **(my call)** were proposed by Claude and weren't discussed. Change any of them.

"Reelcut" is a working name **(my call)**.

## Why

The user wants a simple editor: cut, merge, crop and rotate videos, then export to a file type they choose.

Claude's reading, which the user has not confirmed: it is partly for finishing what [Reelmend](../../../../reelmend/docs/superpowers/specs/2026-12-27-video-repair-design.md) starts. Reelmend sometimes saves one video as several parts, or the wrong way up, and leaves the user to sort that out.

## Goals

- Open MP4, MOV, MKV, WebM and AVI, and export to any of the five.
- Cut, merge, crop and rotate in one window, with a preview that shows what will be exported.

## Not in this version

- Titles, music, filters, transitions.
- Saving a half-finished edit for later.
- Choosing quality, size or frame rate **(my call)**.
- Exporting without making the picture again. Every export re-encodes at a quality where the loss can't be seen, as Premiere does. The user chose this over copying footage unchanged, which can't crop and may start a cut seconds early.
- Translations, macOS or Linux **(my call)**.

## What would make it a failure

- It changes, moves or overwrites an original or any other existing file.
- The exported video differs from the preview: another order, crop, direction or cut.
- Sound and picture drift apart.

## Approaches

The user left the technology to Claude.

| | Trade-off |
|---|---|
| **1. Rust window that runs FFmpeg (picked)** | Same window library, look and build setup as Reelmend. FFmpeg reads and writes all five types. Adds two large programs next to the app. |
| 2. Web technology (Electron or Tauri) with FFmpeg | Easier to style, but the built-in player can't play every type, so the preview would need FFmpeg anyway. A second technology next to Reelmend's. |
| 3. Only what Windows and Reelmend already have | Smallest. Reelmend's code never re-encodes, so it can't crop, and it handles neither MKV, WebM nor AVI. |

It is a separate app because Reelmend promises never to re-encode, and cropping can't avoid it.

## How it behaves

The user mostly shortens videos and fixes the picture, with 2 to 10 videos of 5 to 30 minutes in one edit. The window follows from that. Its layout was designed with impeccable. The user then asked for editing to work like Adobe Premiere, so the timeline follows Premiere's.

```
┌ Reelcut ──────────────────────────────────────────────────────┐
│ Reelcut [+ Add videos] [Undo]   Save to: [v] Type: [v] [Export] [*] │
├───────────────────────────────────────────────────────────────┤
│ ┌──────────────────────────────────────┐  This clip           │
│ │                                      │  beach 1.mp4         │
│ │               preview                │  Brightness  ---o--- │
│ │                                      │  [Rotate] [Crop]     │
│ └──────────────────────────────────────┘                      │
│          4:12.3  [<][ Play ][>]  21:40    [vol]               │
│ [^][/] [Cut before][Split][Cut after][Uncut]  [Delete]  [-][+][Fit] │
│ 0:00      5:00  |   10:00      15:00      20:00               │
│ [ beach 1 pictures  ][ beach 2 ][ party                     ] │
│ [ beach 1 sound     ][ sound   ][ sound                     ] │
└───────────────────────────────────────────────────────────────┘
```

- **Adding:** drop files in or use the button. Each becomes a clip at the end of the timeline. A file that can't be opened is named, with the reason, and the others are still added. An empty window is one large drop area.
- **Tools sit next to what they change:** brightness, rotate and crop beside the picture, cutting above the timeline, and everything about the new file in the bar at the top. "Delete" stands apart from the cutting buttons, so that it isn't hit by accident.
- **Timeline, as in Premiere:** a time ruler with a playhead to drag, and under it one lane with pictures from the clips and one with their sound as a waveform. Clips are as wide as they are long. Drag a clip to move it.
- **Two tools:** Selection, and Razor, which splits a clip where you click it.
- **Unlike Premiere (my call):** there is one video track with its own sound, gaps always close by themselves, and there are no other panels. Every tool acts on the clip at the playhead, which is highlighted and is the one in the preview. Clicking a clip moves the playhead there.
- **Cut:** find the spot, then press "Cut before" or "Cut after" to drop that side of the clip at the playhead. Or drag either end of a clip, or split it and delete a piece. While an end is dragged, the preview shows the picture at the cut. The shortest clip is 0.1 s **(my call)**.
- **Uncut:** nothing that is cut is lost, and it can come back at any time, not only through Undo.
  - Clip ends where something was cut show a small mark. Drag the end back out, or press "Uncut".
  - "Uncut" takes back one cut: the one at the end of the clip nearest the playhead **(my call)**. If the piece next to it comes from the same video, the footage between them returns and the two become one again. Otherwise the clip runs to that end of its video.
  - Two pieces that were turned or cropped differently stay separate; only the footage returns **(my call)**.
  - A clip that was deleted whole comes back with Undo, or by adding the video again.
- **Precision:** the timeline zooms (buttons, or Ctrl and the mouse wheel) around the playhead, and "Fit" shows everything again. The step buttons and arrow keys move one frame, with Shift one second.
- **Merge:** the whole timeline is exported as one video, in order.
- **Brightness:** a slider above "Rotate" for the clip at the playhead, also in the saved video. It changes the tones between black and white, which stay as they are, so nothing turns grey or is lost **(my call)**. One drag is one change to undo.
- **Volume:** a mute button and a slider beside the play buttons. They change only how loud it plays while editing; the saved video stays as loud as it is **(my call)**. The app starts at full volume.
- **Rotate:** a quarter turn clockwise per click, for the clip at the playhead. An existing crop turns with the picture.
- **Crop:** shows the whole picture of the clip at the playhead, with a box to drag by its edges, corners or middle, and dims what will go. Only "Reset", "Cancel" and "Done" are offered meanwhile.
- **Undo:** steps back through every change to the timeline. One drag is one step. Nothing asks for confirmation.
- **Keyboard (my call):** everything can be done without a mouse.

| Key | Does |
|---|---|
| Space | Play or pause |
| Left, Right / with Shift | One frame / one second |
| Q / W | Cut before / cut after (as in Premiere) |
| Ctrl+K | Split (as in Premiere) |
| V / C | Selection / Razor (as in Premiere) |
| Delete, U, R | Delete, uncut, rotate. Crop has no key |
| Ctrl+Left, Ctrl+Right | Move the clip at the playhead |
| Tab | Next control or clip |
| Ctrl+Z, Ctrl+O | Undo, add videos |
| In crop: arrows / with Shift, Enter, Esc | Move / resize the box, done, cancel |

- **Mixed clips:** the first clip sets the picture size. It also sets the frame rate, up to 60 **(my call)**. Other clips are fitted with black bars, never stretched. A clip without sound is silent.
- **Look:** a small cinema, which the user picked in version 0.4.0 from three looks, wanting more character and things easier to find. While a video plays, everything around it gets darker, as when the lights go down **(my call: only in the dark theme)**. The picture always stands on black without a tint, so that the red doesn't change how its colours look. Dark at first, because the user edits in the evening; light and "same as Windows" are in the settings. Export is the only coloured button. Click targets are at least 32 points high. [DESIGN.md](../../../DESIGN.md) has the details.

### Exporting

- The bar at the top shows progress and "Cancel". Afterwards a message under it shows the new file's name with "Open folder" **(my call)**. Editing is locked during an export **(my call)**.
- Files go next to the first video, or in a folder the user picks, which is remembered, and are named `<first video>_edited.<type>` **(my call)**. If the name is taken, a number is added. Nothing is ever overwritten.
- The type starts as that of the first video in the timeline, and follows it until the user picks another. M4V counts as MP4, and anything outside the five types starts as MP4 **(my call)**.
- The file is written under a temporary name and renamed when complete. Cancelling or failing leaves nothing behind.
- If parts of a video can't be read, the export still finishes, with the last good picture standing still there, and the window says which video it was **(my call)**. If a clip has no readable picture at all, nothing is saved.

| Type | Picture | Sound **(all my call)** |
|---|---|---|
| MP4, MOV, MKV | H.264 | AAC |
| WebM | VP9 | Opus |
| AVI | MPEG-4 | MP3, because old players expect these in AVI |

Quality is fixed at a level where the loss can't be seen. Files can be larger than the originals. WebM exports will be clearly slower than the others.

### Settings

A button with a gear wheel opens them in place of everything else, and playing pauses.

- **Theme:** the same as Windows, light or dark. It starts as dark.
- **Hot keys:** every key in the table above can be changed, except the arrow keys, Enter and Esc. A key that another action has is swapped with it, so that no action is left without one **(my call)**. Keys that Windows or the app needs are refused.
- **Version:** shows it, and checks for a newer one when asked.

### Installing and updating

- `Reelcut-Setup.exe` installs the app for one user, without an administrator.
- An installed app asks GitHub for the newest version when it is opened, and when asked to in the settings. If there is one, a message offers it, and nothing happens without a click on "Update". The user chose this over updating by itself.
- Installing closes the app and opens it again. If there is a video in the window, the app asks once more, because edits can't be saved.
- The update is about 5 MB, because it leaves out FFmpeg as long as that stays the same.
- Not signed, so Windows may warn when the installer is opened.

### Data protection

The user calls this essential. Videos, their names and everything about them stay on the computer.

- Only `src/update.rs` uses the internet. It asks GitHub two fixed questions and says nothing about the user or their videos. GitHub sees the internet address of the computer, as every website does.
- Files that aren't videos are refused, because some are lists that make FFmpeg open other files or addresses.
- There are no statistics, crash reports or accounts.

## Constraints

- Windows 10 and 11, Rust, plain words in the window. Nothing is uploaded.
- FFmpeg 9.1, the "essentials" build from [gyan.dev](https://www.gyan.dev/ffmpeg/builds/), in an `ffmpeg` folder next to the app. The setup script downloads it (about 114 MB) and checks its SHA-256.
- That build is licensed under GPLv3. This is no issue for own use. Sharing the app means meeting its terms for FFmpeg.
- No C++ build tools are assumed, as with Reelmend.

## Known limits

- HDR videos from newer phones may look different after export. Not handled in this version.
- The preview is small and at most 30 frames per second, and may skip pictures with 4K videos.
- Only the first video and first sound track of a file are used.
- Small pictures appear on the timeline first and waveforms after them. With many long videos that can take minutes; editing doesn't have to wait.
- An edit can have a few hundred pieces. Beyond that the export says there are too many. Each piece takes some memory: 100 full-HD pieces needed 3.3 GB, and 4K ones need several times that.
- Videos whose pictures come at uneven times are exported at their average speed, which can look less smooth.
- If the app is killed during an export, a `.partial` file stays behind.
- Not tried yet: videos from real phones, and playing the results on other devices than this computer.

## How we know it works

Tests make their own clips with FFmpeg, in all five types, and measure real exports:

- every type opens, and exports to every type;
- the length is right to within 0.1 s, and sound and picture end within 0.1 s of each other;
- colours in chosen places show that the cut, order, crop and rotation are right;
- clips with other shapes, frame rates, no sound or a stored direction can be merged;
- existing files and originals are unchanged, and a cancelled export leaves nothing.

The window is checked by using it, in light and dark. The user then tries real phone videos.

## Left to the builder

Code structure, exact wording, icons, how the preview is fed.
