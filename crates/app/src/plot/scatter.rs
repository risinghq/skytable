use gpui::{App, Bounds, Entity, PathBuilder, Pixels, Window, point, px};
use skytable_core::plot::{Projection, View};

use super::axes::{self, Axis};
use super::graticule;
use crate::document::{Document, Fraction};
use crate::{theme, timing};

pub fn paint(
    doc: &Entity<Document>,
    index: usize,
    area: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let scale = window.scale_factor();
    let pixels = (
        (f32::from(area.size.width) * scale).round().max(1.0) as u32,
        (f32::from(area.size.height) * scale).round().max(1.0) as u32,
    );

    doc.update(cx, |document, cx| {
        document.want_raster(index, pixels, super::dot(scale), cx)
    });

    let plot = &doc.read(cx).plots[index];
    let series = plot.series.clone();
    let view = plot.view;
    let lasso = plot.lasso.clone();
    let image = plot.raster.as_ref().and_then(|raster| {
        let current = series.as_ref()?.id == raster.key.series;
        let placed = placed(area, view, raster.key.view)?;

        current.then(|| (raster.image.clone(), placed))
    });

    if let Some(series) = &series {
        paint_graticule(area, series.projection, view, window);
    }

    if let Some((image, placed)) = image {
        window
            .paint_image(area, placed, Default::default(), image, 0, false)
            .ok();
    }

    if let Some(series) = &series {
        let projection = series.projection;
        let x = Axis {
            rulers: axes::series_rulers(
                projection,
                view.x,
                axes::x_target(area.size.width.into()),
                &series.x,
            ),
            title: &series.x.label,
        };
        let y = Axis {
            rulers: axes::series_rulers(
                projection,
                view.y,
                axes::y_target(area.size.height.into()),
                &series.y,
            ),
            title: &series.y.label,
        };

        axes::paint(area, &x, &y, window, cx);
    }

    if !lasso.is_empty() {
        timing::drag_frame();
    }
    paint_lasso(area, &lasso, window);
}

fn paint_graticule(area: Bounds<Pixels>, projection: Projection, view: View, window: &mut Window) {
    for run in graticule::lines(projection, view) {
        let at = |&(fx, fy): &(f64, f64)| {
            point(
                area.left() + area.size.width * fx as f32,
                area.top() + area.size.height * fy as f32,
            )
        };

        let mut path = PathBuilder::stroke(px(1.0));
        path.move_to(at(&run[0]));
        for vertex in &run[1..] {
            path.line_to(at(vertex));
        }

        if let Ok(path) = path.build() {
            window.paint_path(path, theme::neutral(6));
        }
    }
}

fn placed(area: Bounds<Pixels>, view: View, drawn: View) -> Option<Bounds<Pixels>> {
    let left = view.x.fraction(drawn.x.start);
    let right = view.x.fraction(drawn.x.end);
    let top = view.y.fraction(drawn.y.start);
    let bottom = view.y.fraction(drawn.y.end);

    let finite = [left, right, top, bottom].iter().all(|f| f.is_finite());
    if !finite || left >= right || top >= bottom {
        return None;
    }

    let at = |fx: f64, fy: f64| {
        point(
            area.left() + area.size.width * fx as f32,
            area.top() + area.size.height * fy as f32,
        )
    };

    Some(Bounds::from_corners(at(left, top), at(right, bottom)))
}

fn paint_lasso(area: Bounds<Pixels>, lasso: &[Fraction], window: &mut Window) {
    let [first, rest @ ..] = lasso else {
        return;
    };
    if rest.is_empty() {
        return;
    }

    let at = |&(fx, fy): &Fraction| {
        point(
            area.left() + area.size.width * fx as f32,
            area.top() + area.size.height * fy as f32,
        )
    };

    let mut path = PathBuilder::stroke(px(1.5));
    path.move_to(at(first));
    for vertex in rest {
        path.line_to(at(vertex));
    }
    path.close();

    if let Ok(path) = path.build() {
        window.paint_path(path, theme::accent());
    }
}
