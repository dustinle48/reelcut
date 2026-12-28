---
name: Reelcut
description: A Windows video editor that looks like a small cinema, where the lights go down while the video plays.
colors:
  bar: "#3b0f19"
  screen: "#060606"
  lights-down: "#080505"
  ground: "#1f080d"
  surface: "#340f18"
  panel: "#2f0c14"
  clip: "#4a1420"
  button: "#521825"
  button-hovered: "#692232"
  line: "#762e3d"
  text: "#f8ead8"
  weak: "#d6afa6"
  main: "#e3ab45"
  main-hovered: "#f0c066"
  on-main: "#24130a"
  mark: "#e3ab45"
  green: "#8ad680"
  amber: "#ffd65a"
  red: "#ffa096"
  light-ground: "#f0e2df"
  light-surface: "#fdf7f5"
  light-panel: "#faf0ed"
  light-clip: "#fdf7f5"
  light-button: "#fdf7f5"
  light-button-hovered: "#f4dcd8"
  light-line: "#cda8a8"
  light-text: "#2a0a11"
  light-weak: "#6a3e45"
  light-main: "#8a1f35"
  light-main-hovered: "#701629"
  light-on-main: "#ffffff"
  light-mark: "#8a1f35"
  light-green: "#14682c"
  light-amber: "#864a00"
  light-red: "#b41c1c"
typography:
  opening:
    fontFamily: "Segoe UI Semibold"
    fontSize: "24px"
  title:
    fontFamily: "Segoe UI Semibold"
    fontSize: "20px"
  time:
    fontFamily: "Segoe UI Semibold"
    fontSize: "18px"
  heading:
    fontFamily: "Segoe UI Semibold"
    fontSize: "16px"
  body:
    fontFamily: "Segoe UI"
    fontSize: "14px"
  small:
    fontFamily: "Segoe UI"
    fontSize: "12px"
rounded:
  clip: "4px"
  notice: "6px"
  button: "8px"
spacing:
  row: "4px"
  item: "8px"
  gap: "12px"
  margin: "16px"
components:
  button:
    backgroundColor: "{colors.button}"
    textColor: "{colors.text}"
    typography: "{typography.body}"
    rounded: "{rounded.button}"
    padding: "5px 12px"
    height: "32px"
  button-hovered:
    backgroundColor: "{colors.button-hovered}"
  button-export:
    backgroundColor: "{colors.main}"
    textColor: "{colors.on-main}"
    rounded: "{rounded.button}"
    height: "36px"
  button-export-hovered:
    backgroundColor: "{colors.main-hovered}"
  button-icon:
    textColor: "{colors.text}"
    rounded: "{rounded.button}"
    size: "32px"
  panel:
    backgroundColor: "{colors.panel}"
    textColor: "{colors.text}"
    rounded: "{rounded.button}"
    padding: "12px"
    width: "204px"
  notice:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.text}"
    rounded: "{rounded.notice}"
    padding: "6px 12px"
  clip:
    backgroundColor: "{colors.clip}"
    textColor: "{colors.text}"
    typography: "{typography.small}"
    rounded: "{rounded.clip}"
---

# Design System: Reelcut

The code decides how Reelcut looks, and this file explains it. Colours, fonts, icons and shared buttons are in [src/look.rs](src/look.rs). The layout is in `src/main.rs`, `src/timeline.rs`, `src/picture.rs` and `src/settings.rs`. There is no CSS.

The list at the top repeats the values for design tools. Its colours have the names of the fields of `Colours`: those of `DARK` as they are, those of `LIGHT` with `light-` in front. One "px" there is one point in the code. If the two differ, the code is right: correct this file.

## Overview

**Creative North Star: "The small cinema"**

The window is a cinema hall: dark red velvet, ivory text and a little brass, with the picture on a black screen. The owner picked this look. It replaces the usual grey editor with one blue button.

**The lights go down while a video plays** and come back up on pause. This is the one effect that makes Reelcut recognisable. Everything else keeps still.

It is dark at first, because the owner edits in the evening in a dim room, and dark surroundings suit videos best. Light and "Same as Windows" are in the settings.

**Key Characteristics:**

- Dark red around the work, black beside the picture.
- One coloured button: Export.
- Brass shows where you are: the playhead, the current clip and the focus.
- Tools sit next to what they change.
- Flat areas, thin lines and round corners.

## Colors

Velvet, ivory and brass in the dark theme. In the light theme, pale rose with velvet for the marks. The bar at the top is the same dark red in both.

### Primary

- **Brass** (`main`, `mark`): In the dark theme it is used for:
  - Export, and the bar that shows its progress
  - the border of the current clip
  - the playhead
  - the frame around the button that has the focus
  - the small arrows at the ends of a clip where something was cut
  - short moments of dragging: the line where a clip will land, the frame of "Drop to add", and the ring of a slider's handle
- **Velvet red** (`main`, `mark` in `LIGHT`): Does the same outside the bar in the light theme, where brass would be too pale to see. Inside the bar, Export, its progress and the focus stay brass, because `bar()` always uses the dark colours.

### Neutral

- **Velvet** (`BAR`, `ground`, `panel`, `surface`): The bar, the window, the panel beside the picture, and notices and menus.
- **Lighter velvet** (`clip`, `button`, `button_hovered`, `line`): Clips, buttons, and the lines around them.
- **Ivory** (`text`) and **dusty rose** (`weak`): Text, and text that matters less, such as lengths and hints. The sound of a clip is drawn in `weak` too.
- **Black** (`SCREEN`): The area around the picture, the whole frame while cropping, and the screen between the curtains.
- **Nearly black** (`LIGHTS_DOWN`): What the velvet fades towards while playing.

### Messages

`green` is for saved, `amber` for a problem and `red` for a failed export. Each comes with its own icon and a sentence. A cancelled export uses `weak` and the warning icon.

### Named Rules

**The Black Screen Rule.** The room around the picture is neutral black (`SCREEN`), in both themes. A colour beside a picture changes how the picture's own colours look, and here people judge brightness by eye. A small black edge (`EDGE` in `src/picture.rs`) stays on all sides, also when the picture fills its room.

**The One Button Rule.** Export is the only coloured button (`primary_button`). Every other button, also "Done" and "Choose videos", is plain.

**The Lights Rule.** While playing, everything around the picture darkens, but text, icons and marks stay bright, and so does the picture. This happens only in the dark theme: in the light theme, the dark text couldn't be read on a ground that goes dark.

**The Readable Rule.** Text and marks have a contrast of at least 4.5:1. The test `everything_is_readable` in `src/look.rs` checks both themes, also with the lights halfway and fully down.

## Typography

**Text:** Segoe UI (`segoeui.ttf`), 14 points.
**Stronger text:** Segoe UI Semibold (`seguisb.ttf`), through `heavy()`.
**Icons:** Segoe Fluent Icons (`SegoeIcons.ttf`) on Windows 11, Segoe MDL2 Assets (`segmdl2.ttf`) on Windows 10.

All fonts are read from Windows, so none is shipped, and the app looks at home there. Use only icons that both icon fonts have: the test `icons_are_there_on_windows_10_and_11` checks every one in `Icon`.

### Hierarchy

- **Opening** (semibold, 24): "Drop your videos here".
- **Title** (semibold, 20): "Reelcut" and "Settings" in the bar.
- **Time** (semibold, 18): where the playhead is.
- **Heading** (semibold, 16): "This clip", and the parts of the settings.
- **Body** (regular, 14): buttons, labels and messages. "Export", "Done" and "Choose videos" are semibold.
- **Small** (regular, 12): the ruler and the names of clips. The name of the current clip is semibold.

## Layout

The window opens at 1000 × 700 points and can shrink to 760 × 560. From top to bottom:

1. **The bar** (`bar`), 56 high: add videos and undo on the left, where to save, the type, Export and settings on the right. In a narrow window the name "Reelcut" goes first.
2. **Messages**, only when there are any.
3. **The picture**, with the panel "This clip" beside it (204 wide): brightness, rotate and crop, which change the clip under the playhead.
4. **Playing** (`transport`): the time, Play in the middle, the length and the volume.
5. **Cutting** (`cutting`): the two tools, then the cuts. Delete stands apart so that it isn't hit by accident. Zoom is on the right.
6. **The timeline** over the full width: a ruler, then for each clip its name (24 high), small pictures (56) and sound (32).

The picture gets all the height that is left. There are 16 points at the window's edges (`MARGIN`), 12 between the parts, and 8 between buttons.

Cropping and the settings each replace the whole window, with their own bar and "Done" at the top right.

## Elevation & Depth

Flat. Depth comes from lighter and darker velvet and 1-point lines. The app adds no shadows; only menus and hover texts keep the one that egui gives them.

### Movement

`lights()` fades between 0 and 1 in 0.4 seconds:

- `dim()` moves the ground, bar, panel, clips, buttons and lines up to 70 % of the way to `LIGHTS_DOWN`.
- `dim_light()` halves the brightness of the small pictures and the sound on the timeline.
- Export, messages, the chosen tool, and a button that is hovered or has the focus don't darken.

## Shapes

- **8 points:** buttons and the panel.
- **6 points:** notices.
- **4 points:** clips.
- **Square:** the picture and the black around it.

Lines are 1 point. Thicker ones mean something: 2 for the focus or the chosen tool, 3 for the current clip.

## Components

### Buttons

- **Plain:** At least 32 high (`HEIGHT`), with a line around it. Lighter when hovered, a 2-point frame in `mark` with the focus, pale when it can't be used.
- **Export** (`primary_button`): Brass, semibold, at least 100 × 36 (`MAIN_HEIGHT`). With the focus, its frame is ivory, because brass on brass wouldn't show. While exporting, a progress bar with the percentage and "Cancel" take its place.
- **Icon only** (`icon_button`): 32 × 32, without a box until it is hovered. It always has a name, which shows on hover and is read aloud by screen readers.
- **Tools** (`tool_button`): Two icons, of which one is chosen. The chosen one has a box and a 2-point frame in `text`. With the focus, the frame is in `mark`.

### Choices and sliders

- **Radio buttons** (`radio`): For the theme. The chosen one has a dot.
- **Sliders** (`slider`): A thin line with a round handle, in `weak`, and as high as a button to click.

### Panel and notices

- **Panel** (`panel`): 12 points of room inside, no line around it.
- **Notice** (`message`): An icon and a line around it in the colour of the message, the text, and a button to close it. Long text scrolls, so that the picture keeps its room.

### Timeline

- **Clip:** Its name, pictures and sound in one box. The current clip has a brass border and a semibold name. A clip that has the focus also gets a thin inner frame in `text`.
- **Cut mark:** A small arrow beside the name points at what is missing. Hovering there says how to bring it back.
- **Playhead:** A brass line with a head in the ruler. Dark edges keep it visible on any picture.

### Crop box

White lines and handles with black edges can be seen on any picture. What goes away is darkened. No theme colour is used here.

### Curtain

`curtain()` draws a closed velvet curtain on both sides of a black screen. It is only shown while there are no videos.

## Images

| File | Where it comes from |
|---|---|
| `assets/logo.png`, `assets/reelcut.ico` | Drawn by [assets/logo.ps1](assets/logo.ps1): a brass play sign on velvet red with a cut through it. Change the script and run it, never the images. |
| `docs/images/reelcut.png`, `playing.png`, `crop.png` | Screenshots of the real app, at a display scale of 125 %. The demo videos in them were made from the project's own drawings, without material from anyone else. |
| `docs/images/download.svg` | The download button in the README, drawn by hand in the colours of Export. |

When the look changes, take the screenshots again with the same kind of videos: nothing private, and nothing from others.

## Do's and Don'ts

### Do:

- **Do** take colours from `colours(ui)` and use the shared buttons in `src/look.rs`.
- **Do** make everything that can be clicked at least 32 points high.
- **Do** say everything in a second way besides colour: an icon, a word, a shape or a thicker line.
- **Do** give every icon button a name, and make everything work from the keyboard.
- **Do** add new pairs of colours to `everything_is_readable`, and new icons to the list `ALL` in the tests.
- **Do** look at both themes, and at the dark one while playing.

### Don't:

- **Don't** put a tinted colour in the black room around the picture.
- **Don't** make a second coloured button.
- **Don't** use brass as decoration in the window. It means Export, or "here".
- **Don't** dim text, icons or marks while playing, and don't dim the light theme.
- **Don't** add fonts or icons that Windows 10 doesn't have without one that takes their place.
