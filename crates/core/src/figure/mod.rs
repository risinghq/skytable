mod canvas;
mod text;

use std::io::{self, Write};

use ab_glyph::FontRef;

use canvas::Canvas;
use text::{Anchor, LINE_HEIGHT, Pen};

pub type Colour = [u8; 4];

pub struct Inset {
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
}

pub const INSET: Inset = Inset {
    left: 56.0,
    right: 16.0,
    top: 32.0,
    bottom: 48.0,
};

const HEADER: f32 = 40.0;
const HEADER_PADDING: f32 = 8.0;
const TICK: f32 = 5.0;
const TICK_GAP: f32 = 4.0;
const TITLE_GAP: f32 = 24.0;
const CAPTION: f32 = 22.0;
const SWATCH: f32 = 8.0;
const SWATCH_GAP: f32 = 4.0;
const LEGEND_GAP: f32 = 12.0;
const BAR_GAP_FROM: f32 = 4.0;
const Y_LABEL_RISE: f32 = 0.65;
const NOTE_INSET: f32 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    fn right(&self) -> f32 {
        self.left + self.width
    }

    fn bottom(&self) -> f32 {
        self.top + self.height
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    pub width: f32,
    pub height: f32,
    pub scale: f32,
}

impl Layout {
    pub const EXPORT: Layout = Layout {
        width: 800.0,
        height: 600.0,
        scale: 2.0,
    };

    pub fn area(&self) -> Rect {
        let top = HEADER + 1.0 + INSET.top;

        Rect {
            left: INSET.left,
            top,
            width: (self.width - INSET.left - INSET.right).max(1.0),
            height: (self.height - top - INSET.bottom).max(1.0),
        }
    }

    pub fn pixels(&self) -> (u32, u32) {
        let area = self.area();

        (
            (area.width * self.scale).round() as u32,
            (area.height * self.scale).round() as u32,
        )
    }
}

pub const REGULAR: &[u8] = include_bytes!("../../assets/fonts/IBMPlexSans-Regular.ttf");
pub const SEMIBOLD: &[u8] = include_bytes!("../../assets/fonts/IBMPlexSans-SemiBold.ttf");

pub struct Style {
    pub small: f32,
    pub body: f32,
    pub background: Colour,
    pub rule: Colour,
    pub frame: Colour,
    pub tick: Colour,
    pub muted: Colour,
    pub ink: Colour,
}

pub struct Tick {
    pub fraction: f64,
    pub label: String,
}

pub struct Axis {
    pub title: String,
    pub ticks: Vec<Tick>,
}

pub struct Bar {
    pub from: f64,
    pub to: f64,
    pub height: f64,
    pub colour: Colour,
}

pub enum Body {
    Density(Vec<[u8; 4]>),
    Bars(Vec<Bar>),
}

pub struct Line {
    pub points: Vec<(f64, f64)>,
    pub width: f32,
    pub colour: Colour,
}

pub struct Note {
    pub text: String,
    pub colour: Colour,
}

pub struct Swatch {
    pub colour: Colour,
    pub label: String,
}

pub struct Figure {
    pub layout: Layout,
    pub title: String,
    pub x: Axis,
    pub y: Axis,
    pub body: Body,
    pub lines: Vec<Line>,
    pub note: Option<Note>,
    pub legend: Vec<Swatch>,
    pub caption: Vec<String>,
    pub style: Style,
}

struct Pens<'a> {
    title: Pen<'a>,
    label: Pen<'a>,
    axis: Pen<'a>,
}

pub fn write_png(figure: &Figure, out: &mut impl Write) -> io::Result<()> {
    paint(figure).encode(out)
}

/// A looping GIF that shows each frame for `delay` hundredths of a second and the last one for
/// `last`. Every frame must have the size of the first.
pub fn write_gif(
    frames: impl IntoIterator<Item = Figure>,
    delay: u16,
    last: u16,
    out: &mut impl Write,
) -> io::Result<()> {
    let mut frames = frames.into_iter().map(|figure| paint(&figure)).peekable();
    let Some((width, height)) = frames.peek().map(Canvas::size) else {
        return Ok(());
    };

    let mut encoder = gif::Encoder::new(out, width, height, &[]).map_err(canvas::gif_error)?;
    encoder
        .set_repeat(gif::Repeat::Infinite)
        .map_err(canvas::gif_error)?;

    while let Some(canvas) = frames.next() {
        let wait = if frames.peek().is_some() { delay } else { last };

        encoder
            .write_frame(&canvas.frame(wait))
            .map_err(canvas::gif_error)?;
    }

    Ok(())
}

fn paint(figure: &Figure) -> Canvas {
    let regular = FontRef::try_from_slice(REGULAR).expect("the bundled regular font parses");
    let bold = FontRef::try_from_slice(SEMIBOLD).expect("the bundled semibold font parses");
    let style = &figure.style;
    let pens = Pens {
        title: Pen {
            font: &bold,
            size: style.body,
            colour: style.ink,
        },
        label: Pen {
            font: &regular,
            size: style.small,
            colour: style.muted,
        },
        axis: Pen {
            font: &regular,
            size: style.body,
            colour: style.ink,
        },
    };

    let layout = figure.layout;
    let area = layout.area();
    let mut canvas = Canvas::new(layout.width, layout.height, layout.scale, style.background);

    header(&mut canvas, figure, &pens);
    body(&mut canvas, figure, area);
    lines(&mut canvas, figure, area);
    note(&mut canvas, figure, area, &pens);
    axes(&mut canvas, figure, area, &pens);
    captions(&mut canvas, figure, area, &pens);

    canvas
}

fn header(canvas: &mut Canvas, figure: &Figure, pens: &Pens) {
    let width = figure.layout.width;
    let room = width - 2.0 * HEADER_PADDING;
    let title = pens.title.fitted(&figure.title, room);
    let top = (HEADER - pens.title.size * LINE_HEIGHT) / 2.0;

    pens.title
        .draw(canvas, &title, (HEADER_PADDING, top), Anchor::Start);
    canvas.fill(0.0, HEADER, width, 1.0, figure.style.rule);
}

fn body(canvas: &mut Canvas, figure: &Figure, area: Rect) {
    match &figure.body {
        Body::Density(pixels) => {
            canvas.image(area.left, area.top, figure.layout.pixels(), pixels);
        }
        Body::Bars(bars) => {
            for bar in bars {
                let from = bar.from.min(bar.to).max(0.0) as f32;
                let to = bar.from.max(bar.to).min(1.0) as f32;
                if from >= to {
                    continue;
                }

                let mut span = area.width * (to - from);
                if span >= BAR_GAP_FROM {
                    span -= 1.0;
                }
                let tall = area.height * bar.height.clamp(0.0, 1.0) as f32;

                canvas.fill(
                    area.left + area.width * from,
                    area.bottom() - tall,
                    span.max(1.0),
                    tall,
                    bar.colour,
                );
            }
        }
    }
}

fn lines(canvas: &mut Canvas, figure: &Figure, area: Rect) {
    let at = |(x, height): (f64, f64)| {
        (
            area.left + area.width * x.clamp(0.0, 1.0) as f32,
            area.bottom() - area.height * height.clamp(0.0, 1.0) as f32,
        )
    };

    for line in &figure.lines {
        for pair in line.points.windows(2) {
            canvas.stroke(at(pair[0]), at(pair[1]), line.width, line.colour);
        }
    }
}

fn note(canvas: &mut Canvas, figure: &Figure, area: Rect, pens: &Pens) {
    let Some(note) = &figure.note else {
        return;
    };
    let pen = Pen {
        colour: note.colour,
        ..pens.label
    };

    pen.draw(
        canvas,
        &note.text,
        (area.right() - NOTE_INSET, area.top + NOTE_INSET),
        Anchor::End,
    );
}

fn axes(canvas: &mut Canvas, figure: &Figure, area: Rect, pens: &Pens) {
    let style = &figure.style;
    canvas.outline(area.left, area.top, area.width, area.height, style.frame);

    for tick in &figure.x.ticks {
        let x = area.left + tick.fraction as f32 * area.width;

        canvas.fill(x, area.bottom(), 1.0, TICK, style.tick);
        pens.label.draw(
            canvas,
            &tick.label,
            (x, area.bottom() + TICK + TICK_GAP),
            Anchor::Middle,
        );
    }

    for tick in &figure.y.ticks {
        let y = area.top + tick.fraction as f32 * area.height;

        canvas.fill(area.left - TICK, y, TICK, 1.0, style.tick);
        pens.label.draw(
            canvas,
            &tick.label,
            (
                area.left - TICK - TICK_GAP,
                y - pens.label.size * Y_LABEL_RISE,
            ),
            Anchor::End,
        );
    }

    pens.axis.draw(
        canvas,
        &figure.x.title,
        (area.left + area.width / 2.0, area.bottom() + TITLE_GAP),
        Anchor::Middle,
    );
    pens.axis.draw(
        canvas,
        &figure.y.title,
        (area.left, area.top - TITLE_GAP),
        Anchor::Start,
    );
}

fn captions(canvas: &mut Canvas, figure: &Figure, area: Rect, pens: &Pens) {
    let top = area.top - CAPTION;
    let mut left = area.left;

    for swatch in &figure.legend {
        canvas.fill(left, top + SWATCH_GAP, SWATCH, SWATCH, swatch.colour);
        left += SWATCH + SWATCH_GAP;
        left += pens
            .label
            .draw(canvas, &swatch.label, (left, top), Anchor::Start);
        left += LEGEND_GAP;
    }

    let title = pens.axis.width(&figure.y.title) + LEGEND_GAP;
    let room = area.right() - left.max(area.left + title);
    let caption = figure
        .caption
        .iter()
        .find(|form| pens.label.width(form) <= room);

    if let Some(caption) = caption {
        pens.label
            .draw(canvas, caption, (area.right(), top), Anchor::End);
    }
}
