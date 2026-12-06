use gpui::{
    App, Bounds, ContentMask, ElementId, ElementInputHandler, Entity, GlobalElementId, LayoutId,
    PaintQuad, Pixels, Point, Style, TextAlign, TextRun, UnderlineStyle, Window, fill, point,
    prelude::*, px, relative, size,
};

use super::TextInput;
use super::layout::Layout;
use crate::theme;

const ERROR_MARK: Pixels = px(8.0);
const ERROR_LINE: Pixels = px(2.0);
const CARET: Pixels = px(1.5);

pub struct TextElement {
    pub input: Entity<TextInput>,
}

pub struct Prepainted {
    layout: Option<Layout>,
    origin: Point<Pixels>,
    cursor: Option<PaintQuad>,
    selection: Vec<PaintQuad>,
    error: Vec<PaintQuad>,
}

impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = Prepainted;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let rows = self.input.read(cx).rows.unwrap_or(1);

        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        style.size.height = (window.line_height() * rows as f32).into();

        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let input = self.input.read(cx);
        let selected = input.selected.clone();
        let cursor = input.cursor();
        let style = window.text_style();
        let line_height = window.line_height();

        let (shown, colour) = if input.content.is_empty() && input.placeholder {
            (input.label.clone(), theme::neutral(11).into())
        } else {
            (input.content.clone(), style.color)
        };

        let run = TextRun {
            len: shown.len(),
            font: style.font(),
            color: colour,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs = match input.marked.as_ref() {
            Some(marked) => [
                TextRun {
                    len: marked.start,
                    ..run.clone()
                },
                TextRun {
                    len: marked.end - marked.start,
                    underline: Some(UnderlineStyle {
                        color: Some(run.color),
                        thickness: px(1.0),
                        wavy: false,
                    }),
                    ..run.clone()
                },
                TextRun {
                    len: shown.len() - marked.end,
                    ..run
                },
            ]
            .into_iter()
            .filter(|run| run.len > 0)
            .collect(),
            None => vec![run],
        };

        let font_size = style.font_size.to_pixels(window.rem_size());
        let viewport = size(bounds.size.width - CARET, bounds.size.height);
        let wrap = input.rows.map(|_| viewport.width);
        let lines = window
            .text_system()
            .shape_text(shown.clone(), font_size, &runs, wrap, None)
            .map(|lines| lines.into_vec())
            .unwrap_or_default();
        let layout = Layout::new(shown, lines, line_height);

        let caret = layout.position(cursor);
        let farthest = point(
            (layout.width() - viewport.width).max(px(0.0)),
            (layout.height() - viewport.height).max(px(0.0)),
        );
        let mut scroll = input.scroll;
        if input.follow {
            scroll.x = scroll.x.max(caret.x - viewport.width).min(caret.x);
            scroll.y = scroll
                .y
                .max(caret.y + line_height - viewport.height)
                .min(caret.y);
        }
        let scroll = point(
            scroll.x.clamp(px(0.0), farthest.x),
            scroll.y.clamp(px(0.0), farthest.y),
        );
        let origin = bounds.origin - scroll;

        let place = |row: Bounds<Pixels>| Bounds::new(origin + row.origin, row.size);
        let (selection, cursor) = if selected.is_empty() {
            let caret = fill(
                Bounds::new(origin + caret, size(CARET, line_height)),
                theme::accent(),
            );

            (Vec::new(), Some(caret))
        } else {
            let highlight = layout
                .rows(selected, bounds.size.width)
                .into_iter()
                .map(|row| fill(place(row), theme::accent_soft()))
                .collect();

            (highlight, None)
        };

        let error = input
            .span
            .clone()
            .map(|span| {
                let end = input.content.len();
                layout
                    .rows(span.start.min(end)..span.end.min(end), bounds.size.width)
                    .into_iter()
                    .map(|row| {
                        let row = place(row);
                        let width = if row.size.width > px(0.0) {
                            row.size.width
                        } else {
                            ERROR_MARK
                        };

                        fill(
                            Bounds::new(
                                point(row.left(), row.bottom() - ERROR_LINE),
                                size(width, ERROR_LINE),
                            ),
                            theme::danger(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();

        self.input.update(cx, |input, _| input.scroll = scroll);

        Prepainted {
            layout: Some(layout),
            origin,
            cursor,
            selection,
            error,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        prepainted: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus = self.input.read(cx).focus.clone();
        window.handle_input(
            &focus,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );

        let Some(layout) = prepainted.layout.take() else {
            return;
        };
        let line_height = layout.line_height();
        let mask = ContentMask { bounds };

        window.with_content_mask(Some(mask), |window| {
            for selection in prepainted.selection.drain(..) {
                window.paint_quad(selection);
            }

            layout.paint_lines(prepainted.origin, |origin, line| {
                line.paint(origin, line_height, TextAlign::Left, None, window, cx)
                    .ok();
            });

            for error in prepainted.error.drain(..) {
                window.paint_quad(error);
            }

            if focus.is_focused(window)
                && let Some(cursor) = prepainted.cursor.take()
            {
                window.paint_quad(cursor);
            }
        });

        self.input.update(cx, |input, _| {
            input.layout = Some(layout);
            input.bounds = Some(bounds);
        });
    }
}
