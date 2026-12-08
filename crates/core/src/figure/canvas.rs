use std::io::{self, Write};

use super::Colour;

const POINTS_PER_INCH: f32 = 72.0;
const METRES_PER_INCH: f32 = 0.0254;
/// How hard the GIF palette is searched, from 1 (best) to 30 (fastest).
const GIF_SPEED: i32 = 10;

pub struct Canvas {
    width: u32,
    height: u32,
    scale: f32,
    pixels: Vec<[u8; 4]>,
}

impl Canvas {
    pub fn new(width: f32, height: f32, scale: f32, background: Colour) -> Self {
        let width = (width * scale).round() as u32;
        let height = (height * scale).round() as u32;

        Self {
            width,
            height,
            scale,
            pixels: vec![background; width as usize * height as usize],
        }
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    pub fn fill(&mut self, left: f32, top: f32, width: f32, height: f32, colour: Colour) {
        let x0 = self.device(left, self.width);
        let x1 = self.device(left + width, self.width).max(x0 + 1);
        let y0 = self.device(top, self.height);
        let y1 = self.device(top + height, self.height).max(y0 + 1);

        for y in y0..y1.min(self.height) {
            for x in x0..x1.min(self.width) {
                self.blend(x, y, colour, 1.0);
            }
        }
    }

    pub fn stroke(&mut self, from: (f32, f32), to: (f32, f32), width: f32, colour: Colour) {
        let length = (to.0 - from.0).hypot(to.1 - from.1);
        let steps = (length * self.scale * 2.0).ceil().max(1.0) as usize;
        let half = width / 2.0;

        for step in 0..=steps {
            let t = step as f32 / steps as f32;
            let x = from.0 + (to.0 - from.0) * t;
            let y = from.1 + (to.1 - from.1) * t;

            self.fill(x - half, y - half, width, width, colour);
        }
    }

    pub fn outline(&mut self, left: f32, top: f32, width: f32, height: f32, colour: Colour) {
        self.fill(left, top, width, 1.0, colour);
        self.fill(left, top + height - 1.0, width, 1.0, colour);
        self.fill(left, top, 1.0, height, colour);
        self.fill(left + width - 1.0, top, 1.0, height, colour);
    }

    pub fn image(&mut self, left: f32, top: f32, size: (u32, u32), pixels: &[[u8; 4]]) {
        assert_eq!(
            pixels.len(),
            size.0 as usize * size.1 as usize,
            "the image holds width times height pixels"
        );

        let x0 = self.device(left, self.width);
        let y0 = self.device(top, self.height);

        for (index, &pixel) in pixels.iter().enumerate() {
            let x = x0 + index as u32 % size.0;
            let y = y0 + index as u32 / size.0;

            if x < self.width && y < self.height {
                self.blend(x, y, pixel, 1.0);
            }
        }
    }

    pub fn blend(&mut self, x: u32, y: u32, colour: Colour, coverage: f32) {
        if x >= self.width || y >= self.height {
            return;
        }

        let alpha = f32::from(colour[3]) / 255.0 * coverage.clamp(0.0, 1.0);
        let pixel = &mut self.pixels[y as usize * self.width as usize + x as usize];

        for channel in 0..3 {
            let over = f32::from(colour[channel]);
            let under = f32::from(pixel[channel]);
            pixel[channel] = (over * alpha + under * (1.0 - alpha)).round() as u8;
        }
        pixel[3] = 255;
    }

    pub fn size(&self) -> (u16, u16) {
        let fit = |side: u32| u16::try_from(side).expect("a figure side fits a GIF");

        (fit(self.width), fit(self.height))
    }

    pub fn frame(&self, delay: u16) -> gif::Frame<'static> {
        let (width, height) = self.size();
        let mut bytes: Vec<u8> = self.pixels.iter().flatten().copied().collect();
        let mut frame = gif::Frame::from_rgba_speed(width, height, &mut bytes, GIF_SPEED);
        frame.delay = delay;

        frame
    }

    pub fn encode(&self, out: &mut impl Write) -> io::Result<()> {
        let mut encoder = png::Encoder::new(out, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);

        let per_metre = (self.scale * POINTS_PER_INCH / METRES_PER_INCH).round() as u32;
        encoder.set_pixel_dims(Some(png::PixelDimensions {
            xppu: per_metre,
            yppu: per_metre,
            unit: png::Unit::Meter,
        }));

        let bytes: Vec<u8> = self.pixels.iter().flatten().copied().collect();
        let mut writer = encoder.write_header().map_err(io_error)?;
        writer.write_image_data(&bytes).map_err(io_error)?;
        writer.finish().map_err(io_error)
    }

    fn device(&self, logical: f32, limit: u32) -> u32 {
        ((logical * self.scale).round().max(0.0) as u32).min(limit)
    }
}

pub fn gif_error(error: gif::EncodingError) -> io::Error {
    match error {
        gif::EncodingError::Io(error) => error,
        other => io::Error::other(other),
    }
}

fn io_error(error: png::EncodingError) -> io::Error {
    match error {
        png::EncodingError::IoError(error) => error,
        other => io::Error::other(other),
    }
}
