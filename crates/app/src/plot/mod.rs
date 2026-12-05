mod axes;
mod raster;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use gpui::{
    App, Bounds, CursorStyle, DispatchPhase, Hitbox, HitboxBehavior, IntoElement, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, PathBuilder, Pixels, Point, Styled, Window,
    canvas, fill, point, px,
};
use skytable_core::select::Selection;

pub use raster::{Ramps, Raster};

use crate::dataset::Dataset;
use crate::{theme, timing};

const LEFT: Pixels = px(52.0);
const RIGHT: Pixels = px(12.0);
const TOP: Pixels = px(28.0);
const BOTTOM: Pixels = px(44.0);

pub type Fraction = (f64, f64);

pub enum Stroke {
    Begin(Fraction),
    Extend(Fraction),
    End,
}

pub type OnStroke = Rc<dyn Fn(usize, Stroke, &mut Window, &mut App)>;

pub struct Plot {
    pub index: usize,
    pub dataset: Rc<Dataset>,
    pub selection: Rc<Selection>,
    pub generation: u64,
    pub ramps: Rc<Ramps>,
    pub raster: Rc<RefCell<Option<Raster>>>,
    pub lasso: Vec<Fraction>,
    pub on_stroke: OnStroke,
}

impl Plot {
    pub fn element(self) -> impl IntoElement {
        canvas(
            |bounds, window, _| window.insert_hitbox(inset(bounds), HitboxBehavior::Normal),
            move |_, hitbox, window, cx| self.paint(hitbox, window, cx),
        )
        .size_full()
    }

    fn paint(self, hitbox: Hitbox, window: &mut Window, cx: &mut App) {
        let start = Instant::now();
        let area = hitbox.bounds;

        let Some((x, y)) = self.dataset.columns(self.index) else {
            return;
        };
        let Ok(axes) = &self.dataset.plots[self.index] else {
            return;
        };

        window.paint_quad(fill(area, theme::neutral(1)));
        raster::paint(
            &mut self.raster.borrow_mut(),
            area,
            raster::Source {
                dataset: &self.dataset,
                x,
                y,
                view: axes.view(),
                selection: &self.selection,
                generation: self.generation,
                ramps: &self.ramps,
            },
            window,
        );
        axes::paint(area, axes, window, cx);
        paint_lasso(area, &self.lasso, window);

        window.set_cursor_style(CursorStyle::Crosshair, &hitbox);
        listen(self.index, area, self.on_stroke, window);

        timing::painted(self.index, start.elapsed());
    }
}

fn inset(bounds: Bounds<Pixels>) -> Bounds<Pixels> {
    Bounds::from_corners(
        point(bounds.left() + LEFT, bounds.top() + TOP),
        point(bounds.right() - RIGHT, bounds.bottom() - BOTTOM),
    )
}

fn fraction(area: Bounds<Pixels>, at: Point<Pixels>) -> Fraction {
    let fx = (at.x - area.left()) / area.size.width;
    let fy = (at.y - area.top()) / area.size.height;

    (f64::from(fx.clamp(0.0, 1.0)), f64::from(fy.clamp(0.0, 1.0)))
}

fn listen(index: usize, area: Bounds<Pixels>, on_stroke: OnStroke, window: &mut Window) {
    let begin = on_stroke.clone();
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        if phase == DispatchPhase::Bubble
            && event.button == MouseButton::Left
            && area.contains(&event.position)
        {
            begin(
                index,
                Stroke::Begin(fraction(area, event.position)),
                window,
                cx,
            );
        }
    });

    let extend = on_stroke.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        if phase == DispatchPhase::Bubble && event.pressed_button == Some(MouseButton::Left) {
            extend(
                index,
                Stroke::Extend(fraction(area, event.position)),
                window,
                cx,
            );
        }
    });

    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
        if phase == DispatchPhase::Bubble && event.button == MouseButton::Left {
            on_stroke(index, Stroke::End, window, cx);
        }
    });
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
