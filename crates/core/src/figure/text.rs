use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};

use super::Colour;
use super::canvas::Canvas;

pub const LINE_HEIGHT: f32 = 1.3;

const ELLIPSIS: char = '…';

#[derive(Clone, Copy)]
pub enum Anchor {
    Start,
    Middle,
    End,
}

#[derive(Clone, Copy)]
pub struct Pen<'a> {
    pub font: &'a FontRef<'static>,
    pub size: f32,
    pub colour: Colour,
}

impl Pen<'_> {
    pub fn width(&self, content: &str) -> f32 {
        let font = self.font.as_scaled(self.scale(1.0));
        let mut width = 0.0;
        let mut previous = None;

        for character in content.chars() {
            let glyph = font.glyph_id(character);

            if let Some(previous) = previous {
                width += font.kern(previous, glyph);
            }
            width += font.h_advance(glyph);
            previous = Some(glyph);
        }

        width
    }

    pub fn fitted(&self, content: &str, room: f32) -> String {
        if self.width(content) <= room {
            return content.to_string();
        }

        let mut shown: String = content.to_string();
        while !shown.is_empty() {
            shown.pop();

            let candidate = format!("{}{ELLIPSIS}", shown.trim_end());
            if self.width(&candidate) <= room {
                return candidate;
            }
        }

        String::new()
    }

    pub fn draw(&self, canvas: &mut Canvas, content: &str, at: (f32, f32), anchor: Anchor) -> f32 {
        let width = self.width(content);
        let left = match anchor {
            Anchor::Start => at.0,
            Anchor::Middle => at.0 - width / 2.0,
            Anchor::End => at.0 - width,
        };

        let factor = canvas.scale();
        let font = self.font.as_scaled(self.scale(factor));
        let line = self.size * LINE_HEIGHT * factor;
        let baseline =
            at.1 * factor + (line - (font.ascent() - font.descent())) / 2.0 + font.ascent();

        let mut x = left * factor;
        let mut previous = None;

        for character in content.chars() {
            let id = font.glyph_id(character);

            if let Some(previous) = previous {
                x += font.kern(previous, id);
            }

            let glyph = id.with_scale_and_position(font.scale(), point(x, baseline));
            if let Some(outline) = self.font.outline_glyph(glyph) {
                let bounds = outline.px_bounds();

                outline.draw(|gx, gy, coverage| {
                    let px = bounds.min.x as i64 + i64::from(gx);
                    let py = bounds.min.y as i64 + i64::from(gy);

                    if let (Ok(px), Ok(py)) = (u32::try_from(px), u32::try_from(py)) {
                        canvas.blend(px, py, self.colour, coverage);
                    }
                });
            }

            x += font.h_advance(id);
            previous = Some(id);
        }

        width
    }

    fn scale(&self, factor: f32) -> PxScale {
        let em = self.size * factor;
        let units = self.font.units_per_em().unwrap_or(1.0);

        PxScale::from(em * self.font.height_unscaled() / units)
    }
}
