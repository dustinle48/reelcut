//! The picture above the timeline.

use eframe::egui::{
    Align2, Color32, ColorImage, Context, CursorIcon, Id, Rect, Role, Sense, Stroke, StrokeKind,
    TextStyle, TextureHandle, TextureOptions, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use reelcut::edit::Crop;
use reelcut::graph::Canvas;
use reelcut::preview::Frame;

/// The preview is never larger than this, in either direction.
const LARGEST: f32 = 1280.0;
/// In thousandths.
const FPS: u32 = 30_000;

#[derive(Default)]
pub struct Picture {
    texture: Option<TextureHandle>,
    problem: Option<String>,
}

/// What the preview is made as, for a finished video and the room there is.
pub fn canvas(finished: Canvas, room: Vec2, pixels_per_point: f32) -> Canvas {
    let side = |points: f32| (points * pixels_per_point).clamp(2.0, LARGEST) as u32;
    finished.fit(side(room.x), side(room.y), FPS)
}

impl Picture {
    pub fn set(&mut self, ctx: &Context, made: Result<Frame, String>) {
        let frame = match made {
            Ok(frame) => frame,
            Err(problem) => {
                self.problem = Some(problem);
                return;
            }
        };
        self.problem = None;
        let size = [frame.width as usize, frame.height as usize];
        let image = ColorImage::from_rgb(size, &frame.rgb);
        match &mut self.texture {
            Some(texture) => texture.set(image, TextureOptions::LINEAR),
            None => {
                self.texture = Some(ctx.load_texture("picture", image, TextureOptions::LINEAR));
            }
        }
    }

    /// Draws the picture in the middle of the room there is, and says where.
    pub fn show(&self, ui: &mut Ui, room: Vec2, canvas: Canvas) -> Rect {
        let (area, response) = ui.allocate_exact_size(room, Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(Role::Image, true, "Preview"));
        let shape = vec2(canvas.width as f32, canvas.height as f32);
        let scale = (area.width() / shape.x).min(area.height() / shape.y);
        let place = Rect::from_center_size(area.center(), shape * scale);
        ui.painter().rect_filled(place, 0.0, Color32::BLACK);
        if let Some(problem) = &self.problem {
            let font = TextStyle::Body.resolve(ui.style());
            let center = Align2::CENTER_CENTER;
            let painter = ui.painter();
            let text = painter.layout(problem.clone(), font, Color32::WHITE, place.width() - 16.0);
            painter.galley(
                center.anchor_size(place.center(), text.size()).min,
                text,
                Color32::WHITE,
            );
        } else if let Some(texture) = &self.texture {
            let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            ui.painter()
                .image(texture.id(), place, whole, Color32::WHITE);
        }
        place
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Grip {
    Middle,
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Grip {
    /// Which edges it moves: -1 is the left or top one, 1 the right or bottom one.
    fn edges(self) -> (i8, i8) {
        match self {
            Grip::Middle => (0, 0),
            Grip::Left => (-1, 0),
            Grip::Right => (1, 0),
            Grip::Top => (0, -1),
            Grip::Bottom => (0, 1),
            Grip::TopLeft => (-1, -1),
            Grip::TopRight => (1, -1),
            Grip::BottomLeft => (-1, 1),
            Grip::BottomRight => (1, 1),
        }
    }

    fn cursor(self) -> CursorIcon {
        match self {
            Grip::Middle => CursorIcon::Move,
            Grip::Left | Grip::Right => CursorIcon::ResizeHorizontal,
            Grip::Top | Grip::Bottom => CursorIcon::ResizeVertical,
            Grip::TopLeft | Grip::BottomRight => CursorIcon::ResizeNwSe,
            Grip::TopRight | Grip::BottomLeft => CursorIcon::ResizeNeSw,
        }
    }
}

/// The box after dragging it. All numbers are shares of the picture. `least` is
/// the smallest size it can have.
pub fn drag(crop: Crop, grip: Grip, dx: f64, dy: f64, least: (f64, f64)) -> Crop {
    let side = |edge: i8, from: f64, length: f64, by: f64, least: f64| {
        let to = from + length;
        match (grip, edge) {
            (Grip::Middle, _) => ((from + by).min(1.0 - length).max(0.0), length),
            (_, -1) => {
                let from = (from + by).min(to - least).max(0.0);
                (from, to - from)
            }
            (_, 1) => (from, (to + by).max(from + least).min(1.0) - from),
            _ => (from, length),
        }
    };
    let (across, down) = grip.edges();
    let (x, width) = side(across, crop.x, crop.width, dx, least.0);
    let (y, height) = side(down, crop.y, crop.height, dy, least.1);
    Crop {
        x,
        y,
        width,
        height,
    }
}

/// Draws the box over the picture in `place`, and lets the user drag it.
pub fn crop_box(ui: &mut Ui, place: Rect, crop: &mut Crop, least: (f64, f64)) {
    /// How far around an edge or corner it can be grabbed.
    const AROUND: f32 = 8.0;
    const CORNER: f32 = 32.0;
    let at = |x: f64, y: f64| place.min + place.size() * vec2(x as f32, y as f32);
    let kept = Rect::from_min_max(
        at(crop.x, crop.y),
        at(crop.x + crop.width, crop.y + crop.height),
    );

    for grip in [
        Grip::Middle,
        Grip::Left,
        Grip::Right,
        Grip::Top,
        Grip::Bottom,
        Grip::TopLeft,
        Grip::TopRight,
        Grip::BottomLeft,
        Grip::BottomRight,
    ] {
        let center = match grip.edges() {
            (0, 0) => kept,
            (across, 0) => {
                let x = if across < 0 {
                    kept.left()
                } else {
                    kept.right()
                };
                Rect::from_x_y_ranges(x..=x, kept.y_range()).expand(AROUND)
            }
            (0, down) => {
                let y = if down < 0 { kept.top() } else { kept.bottom() };
                Rect::from_x_y_ranges(kept.x_range(), y..=y).expand(AROUND)
            }
            (across, down) => {
                let x = if across < 0 {
                    kept.left()
                } else {
                    kept.right()
                };
                let y = if down < 0 { kept.top() } else { kept.bottom() };
                Rect::from_center_size(pos2(x, y), Vec2::splat(CORNER))
            }
        };
        let id = Id::unique(("crop", grip.edges()));
        let response = ui
            .interact(center, id, Sense::DRAG)
            .on_hover_and_drag_cursor(grip.cursor());
        if grip == Grip::Middle {
            response.widget_info(|| WidgetInfo::labeled(Role::Image, true, "Crop box"));
        }
        if response.drag_started() {
            ui.data_mut(|data| data.insert_temp(id, *crop));
        }
        if response.dragged()
            && let Some(before) = ui.data(|data| data.get_temp::<Crop>(id))
            && let Some(moved) = ui.input(|i| i.pointer.total_drag_delta())
        {
            let moved = moved / place.size();
            *crop = drag(before, grip, moved.x.into(), moved.y.into(), least);
        }
    }

    let painter = ui.painter();
    let dark = Color32::from_black_alpha(160);
    for gone in [
        place.with_max_y(kept.top()),
        place.with_min_y(kept.bottom()),
        Rect::from_x_y_ranges(place.left()..=kept.left(), kept.y_range()),
        Rect::from_x_y_ranges(kept.right()..=place.right(), kept.y_range()),
    ] {
        painter.rect_filled(gone, 0.0, dark);
    }
    // White on black can be seen on any picture.
    for (width, colour) in [(4.0, Color32::BLACK), (2.0, Color32::WHITE)] {
        let stroke = Stroke::new(width, colour);
        painter.rect_stroke(kept, 0.0, stroke, StrokeKind::Middle);
    }
    for corner in [
        kept.left_top(),
        kept.right_top(),
        kept.left_bottom(),
        kept.right_bottom(),
    ] {
        let mark = Rect::from_center_size(corner, Vec2::splat(12.0));
        let edge = Stroke::new(1.0, Color32::BLACK);
        painter.rect(mark, 2.0, Color32::WHITE, edge, StrokeKind::Outside);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEAST: (f64, f64) = (0.05, 0.1);

    /// The edges after dragging a box from 0.2 to 0.6 and 0.3 to 0.8.
    fn edges(grip: Grip, dx: f64, dy: f64) -> [f64; 4] {
        let crop = Crop {
            x: 0.2,
            y: 0.3,
            width: 0.4,
            height: 0.5,
        };
        let new = drag(crop, grip, dx, dy, LEAST);
        let edges = [new.x, new.y, new.x + new.width, new.y + new.height];
        edges.map(|edge| (edge * 1000.0).round() / 1000.0)
    }

    #[test]
    fn each_grip_moves_its_own_edges() {
        for (grip, expected) in [
            (Grip::Middle, [0.3, 0.25, 0.7, 0.75]),
            (Grip::Left, [0.3, 0.3, 0.6, 0.8]),
            (Grip::Right, [0.2, 0.3, 0.7, 0.8]),
            (Grip::Top, [0.2, 0.25, 0.6, 0.8]),
            (Grip::Bottom, [0.2, 0.3, 0.6, 0.75]),
            (Grip::TopLeft, [0.3, 0.25, 0.6, 0.8]),
            (Grip::TopRight, [0.2, 0.25, 0.7, 0.8]),
            (Grip::BottomLeft, [0.3, 0.3, 0.6, 0.75]),
            (Grip::BottomRight, [0.2, 0.3, 0.7, 0.75]),
        ] {
            assert_eq!(edges(grip, 0.1, -0.05), expected, "{grip:?}");
        }
    }

    #[test]
    fn the_box_stays_inside_the_picture() {
        assert_eq!(edges(Grip::Middle, 9.0, 9.0), [0.6, 0.5, 1.0, 1.0]);
        assert_eq!(edges(Grip::Middle, -9.0, -9.0), [0.0, 0.0, 0.4, 0.5]);
        assert_eq!(edges(Grip::TopLeft, -9.0, -9.0), [0.0, 0.0, 0.6, 0.8]);
        assert_eq!(edges(Grip::BottomRight, 9.0, 9.0), [0.2, 0.3, 1.0, 1.0]);
    }

    #[test]
    fn the_box_keeps_a_smallest_size() {
        assert_eq!(edges(Grip::TopLeft, 9.0, 9.0), [0.55, 0.7, 0.6, 0.8]);
        assert_eq!(edges(Grip::BottomRight, -9.0, -9.0), [0.2, 0.3, 0.25, 0.4]);
    }
}
