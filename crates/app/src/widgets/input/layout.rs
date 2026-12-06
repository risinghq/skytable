use std::ops::Range;

use gpui::{Bounds, Pixels, Point, SharedString, WrappedLine, point, px};

pub struct Layout {
    pub text: SharedString,
    paragraphs: Vec<Paragraph>,
    line_height: Pixels,
}

struct Paragraph {
    start: usize,
    top: Pixels,
    line: WrappedLine,
}

impl Layout {
    pub fn new(text: SharedString, lines: Vec<WrappedLine>, line_height: Pixels) -> Layout {
        let mut paragraphs = Vec::with_capacity(lines.len());
        let mut start = 0;
        let mut top = px(0.0);

        for line in lines {
            let (length, height) = (line.len(), line.size(line_height).height);
            paragraphs.push(Paragraph { start, top, line });

            start += length + 1;
            top += height;
        }

        Layout {
            text,
            paragraphs,
            line_height,
        }
    }

    pub fn line_height(&self) -> Pixels {
        self.line_height
    }

    pub fn width(&self) -> Pixels {
        self.paragraphs
            .iter()
            .map(|paragraph| paragraph.line.width())
            .fold(px(0.0), Pixels::max)
    }

    pub fn height(&self) -> Pixels {
        self.paragraphs.last().map_or(self.line_height, |last| {
            last.top + last.line.size(self.line_height).height
        })
    }

    pub fn position(&self, index: usize) -> Point<Pixels> {
        let Some(paragraph) = self.paragraph_at(index) else {
            return point(px(0.0), px(0.0));
        };
        let local = (index - paragraph.start).min(paragraph.line.len());
        let position = paragraph
            .line
            .position_for_index(local, self.line_height)
            .unwrap_or_default();

        point(position.x, paragraph.top + position.y)
    }

    pub fn index_for(&self, position: Point<Pixels>) -> usize {
        let y = position.y.max(px(0.0));
        let Some(paragraph) = self
            .paragraphs
            .iter()
            .rev()
            .find(|paragraph| paragraph.top <= y)
        else {
            return 0;
        };

        let bottom = paragraph.line.size(self.line_height).height - px(0.5);
        let local = point(position.x.max(px(0.0)), (y - paragraph.top).min(bottom));
        let index = match paragraph
            .line
            .closest_index_for_position(local, self.line_height)
        {
            Ok(index) | Err(index) => index,
        };

        paragraph.start + index
    }

    pub fn rows(&self, range: Range<usize>, width: Pixels) -> Vec<Bounds<Pixels>> {
        let start = self.position(range.start);
        let end = self.position(range.end);
        let height = self.line_height;

        if start.y == end.y {
            return vec![Bounds::from_corners(start, point(end.x, end.y + height))];
        }

        let first = Bounds::from_corners(start, point(width, start.y + height));
        let last = Bounds::from_corners(point(px(0.0), end.y), point(end.x, end.y + height));
        let middle = (end.y > start.y + height)
            .then(|| Bounds::from_corners(point(px(0.0), start.y + height), point(width, end.y)));

        [Some(first), middle, Some(last)]
            .into_iter()
            .flatten()
            .collect()
    }

    fn paragraph_at(&self, index: usize) -> Option<&Paragraph> {
        self.paragraphs
            .iter()
            .rev()
            .find(|paragraph| paragraph.start <= index)
    }

    pub fn paint_lines(
        &self,
        origin: Point<Pixels>,
        mut paint: impl FnMut(Point<Pixels>, &WrappedLine),
    ) {
        for paragraph in &self.paragraphs {
            paint(point(origin.x, origin.y + paragraph.top), &paragraph.line);
        }
    }
}
