//! The picture above the timeline.

use eframe::egui::{
    Align2, Color32, ColorImage, Context, Rect, Role, Sense, TextStyle, TextureHandle,
    TextureOptions, Ui, Vec2, WidgetInfo, pos2, vec2,
};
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

    /// Draws the picture in the middle of the room there is.
    pub fn show(&self, ui: &mut Ui, room: Vec2, canvas: Canvas) {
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
    }
}
