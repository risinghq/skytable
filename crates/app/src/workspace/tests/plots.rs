use gpui::{
    InputEvent, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, PlatformInput, Point,
    TestAppContext, point, px, size,
};
use skytable_core::figure::Figure;
use skytable_core::plot::{Diagram, Projection, Scale, Turn, diagram};
use skytable_core::sample;

use super::archive::{press, replace};
use super::{Opened, bounds, document, drag, open, open_files, sample_file, settle};
use crate::document::{Pane, Which};
use crate::theme::Ink;
use crate::workspace::menu::{Extra, Field};
use crate::{plot, text};

#[derive(Clone, Copy)]
enum Start {
    Shift,
    Tool,
}

#[derive(Debug, PartialEq)]
struct Shown {
    x: Scale,
    y: Option<Scale>,
}

#[derive(Clone, Copy)]
enum Of {
    Current,
    Central,
    Full,
}

type Typed = (
    &'static str,
    &'static [(&'static str, &'static str)],
    Pane,
    (f64, f64),
    &'static [&'static str],
);

fn view(opened: &mut Opened, pane: Pane, of: Of) -> Shown {
    let doc = document(opened);

    doc.read_with(&opened.cx, |document, _| match pane {
        Pane::Plot(index) => {
            let plot = &document.plots[index];
            let view = match of {
                Of::Current => plot.view,
                Of::Central => plot.central().expect("the plot has data"),
                Of::Full => plot.full().expect("the plot has data"),
            };

            Shown {
                x: view.x,
                y: Some(view.y),
            }
        }
        Pane::Histogram => {
            let histogram = document.histogram.as_ref().expect("a histogram");
            let x = match of {
                Of::Current => histogram.view,
                Of::Central => histogram.central().expect("the histogram has data"),
                Of::Full => histogram.full().expect("the histogram has data"),
            };

            Shown { x, y: None }
        }
    })
}

fn near(got: Scale, want: Scale) -> bool {
    let within = (want.high() - want.low()).abs() * 1e-9;

    (got.start - want.start).abs() <= within && (got.end - want.end).abs() <= within
}

pub(super) fn mouse_down(
    position: Point<Pixels>,
    modifiers: Modifiers,
    click_count: usize,
) -> PlatformInput {
    MouseDownEvent {
        button: MouseButton::Left,
        position,
        modifiers,
        click_count,
        first_mouse: false,
    }
    .to_platform_input()
}

fn mouse_up(position: Point<Pixels>, click_count: usize) -> PlatformInput {
    MouseUpEvent {
        button: MouseButton::Left,
        position,
        modifiers: Modifiers::none(),
        click_count,
    }
    .to_platform_input()
}

fn dispatch(opened: &mut Opened, events: Vec<PlatformInput>) {
    opened.cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        for event in events {
            window.dispatch_event(event, cx);
        }
    });
    settle(&mut opened.cx);
}

fn tall(opened: &mut Opened) {
    opened.cx.simulate_resize(size(px(1600.0), px(3200.0)));
    settle(&mut opened.cx);
}

fn histogram_figure(opened: &mut Opened) -> Figure {
    let doc = document(opened);

    doc.read_with(&opened.cx, |document, _| {
        plot::Sketch::new(document, Pane::Histogram)
            .expect("a drawn histogram")
            .draw()
    })
}

#[gpui::test]
fn a_box_zooms_a_plot_and_a_double_click_shows_every_row(cx: &mut TestAppContext) {
    let cases = [
        ("shift-drag on a scatter plot", Pane::Plot(0), Start::Shift),
        (
            "the zoom tool on a scatter plot",
            Pane::Plot(1),
            Start::Tool,
        ),
        ("shift-drag on the histogram", Pane::Histogram, Start::Shift),
        (
            "the zoom tool on the histogram",
            Pane::Histogram,
            Start::Tool,
        ),
    ];

    for (name, pane, start) in cases {
        let mut opened = open(cx);
        let (drawing, tool): (&'static str, &'static str) = match pane {
            Pane::Plot(0) => ("drawing-0", "zoom-tool-0"),
            Pane::Plot(_) => ("drawing-1", "zoom-tool-1"),
            Pane::Histogram => ("drawing-histogram", "zoom-tool-histogram"),
        };

        let first = view(&mut opened, pane, Of::Current);
        assert_eq!(
            first,
            view(&mut opened, pane, Of::Central),
            "{name}: the first view leaves out the outer 0.1 percent of each axis"
        );

        let modifiers = match start {
            Start::Shift => Modifiers::shift(),
            Start::Tool => {
                press(&mut opened, tool);
                Modifiers::none()
            }
        };

        let area = plot::inset(bounds(&mut opened, drawing));
        let at = |fx: f32, fy: f32| {
            point(
                area.left() + area.size.width * fx,
                area.top() + area.size.height * fy,
            )
        };
        let (from, to) = (at(0.6, 0.8), at(0.2, 0.3));
        dispatch(
            &mut opened,
            vec![
                mouse_down(from, modifiers, 1),
                drag(at(0.4, 0.5)),
                drag(to),
                mouse_up(to, 1),
            ],
        );

        let (fx, fy) = (
            (plot::fraction(area, to).0, plot::fraction(area, from).0),
            (plot::fraction(area, to).1, plot::fraction(area, from).1),
        );
        let zoomed = view(&mut opened, pane, Of::Current);
        assert!(
            near(zoomed.x, first.x.between(fx.0, fx.1)),
            "{name}: x spans the box, got {:?}",
            zoomed.x
        );
        if let (Some(got), Some(before)) = (zoomed.y, first.y) {
            assert!(
                near(got, before.between(fy.0, fy.1)),
                "{name}: y spans the box, got {got:?}"
            );
        }
        assert!(
            super::selection(&mut opened).is_empty(),
            "{name}: a box selects no rows"
        );

        let centre = area.center();
        dispatch(
            &mut opened,
            vec![
                mouse_down(centre, Modifiers::none(), 1),
                mouse_up(centre, 1),
                mouse_down(centre, Modifiers::none(), 2),
                mouse_up(centre, 2),
            ],
        );
        assert_eq!(
            view(&mut opened, pane, Of::Current),
            view(&mut opened, pane, Of::Full),
            "{name}: a double click shows every row"
        );
    }
}

#[gpui::test]
fn a_typed_axis_range_sets_the_view_and_says_what_is_wrong(cx: &mut TestAppContext) {
    let mut opened = open(cx);
    tall(&mut opened);
    press(&mut opened, "plot-settings");

    let first = view(&mut opened, Pane::Plot(0), Of::Current);
    let histogram = view(&mut opened, Pane::Histogram, Of::Current);

    let cases: [Typed; 4] = [
        (
            "a comma decimal sets the minimum",
            &[("range-low-x-0", "1,5")],
            Pane::Plot(0),
            (1.5, first.x.high()),
            &[],
        ),
        (
            "a maximum below the minimum",
            &[("range-high-x-0", "1")],
            Pane::Plot(0),
            (1.5, first.x.high()),
            &["range-error-x-0"],
        ),
        (
            "a word is not a number",
            &[("range-low-x-histogram", "doce")],
            Pane::Histogram,
            (histogram.x.low(), histogram.x.high()),
            &["range-error-x-0", "range-error-x-histogram"],
        ),
        (
            "both bounds of the histogram",
            &[
                ("range-low-x-histogram", "12"),
                ("range-high-x-histogram", "18"),
            ],
            Pane::Histogram,
            (12.0, 18.0),
            &["range-error-x-0"],
        ),
    ];

    for (name, typed, pane, want, alerts) in cases {
        for &(field, value) in typed {
            replace(&mut opened, field, value);
        }
        opened.cx.simulate_keystrokes("enter");
        settle(&mut opened.cx);

        let got = view(&mut opened, pane, Of::Current).x;
        assert_eq!((got.low(), got.high()), want, "{name}: the view");

        let shown = ["range-error-x-0", "range-error-x-histogram"]
            .into_iter()
            .filter(|selector| opened.cx.debug_bounds(selector).is_some())
            .collect::<Vec<_>>();
        assert_eq!(shown, alerts.to_vec(), "{name}: the alerts shown");
    }

    press(&mut opened, "autoscale-histogram");
    assert_eq!(
        view(&mut opened, Pane::Histogram, Of::Current),
        view(&mut opened, Pane::Histogram, Of::Central),
        "Escala automática returns to the first view"
    );
}

#[gpui::test]
fn the_histogram_normalises_and_fits_a_gaussian(cx: &mut TestAppContext) {
    let mut opened = open(cx);
    tall(&mut opened);
    press(&mut opened, "plot-settings");
    press(&mut opened, "normalise");
    press(&mut opened, "gaussian-fit");

    let figure = histogram_figure(&mut opened);
    let labels: Vec<&str> = figure
        .y
        .ticks
        .iter()
        .map(|tick| tick.label.as_str())
        .collect();
    assert_eq!(
        figure.y.title,
        text::NORMAL_AXIS,
        "the count axis says what it counts"
    );
    assert!(
        labels.contains(&"1"),
        "the count axis marks the peak at 1, got {labels:?}"
    );
    assert_eq!(figure.lines.len(), 1, "the fitted curve is drawn");
    assert!(
        figure
            .note
            .as_ref()
            .is_some_and(|note| note.text.starts_with("μ = ")),
        "the fitted mean and sigma are written on the plot"
    );
    assert!(
        opened.cx.debug_bounds("fit-result").is_some(),
        "the settings show the fit and how it was made"
    );

    let area = plot::inset(bounds(&mut opened, "drawing-histogram"));
    let at = |fx: f32| {
        point(
            area.left() + area.size.width * fx,
            area.top() + area.size.height * 0.5,
        )
    };
    dispatch(
        &mut opened,
        vec![
            mouse_down(at(0.3), Modifiers::none(), 1),
            drag(at(0.5)),
            drag(at(0.7)),
            mouse_up(at(0.7), 1),
        ],
    );

    let doc = document(&mut opened);
    let (fit, want, shown) = doc.read_with(&opened.cx, |document, _| {
        let histogram = document.histogram.as_ref().expect("a histogram");
        let binned = histogram.current().expect("binned rows");
        let layer = binned
            .layers
            .iter()
            .position(|layer| layer.ink == Ink::Selection)
            .expect("the current selection is a layer");

        (
            binned.fit,
            binned.histogram.gaussian(binned.histogram.selected(layer)),
            histogram.view,
        )
    });
    let fit = fit.expect("the selection is fitted");
    assert_eq!(Some(fit), want, "the fit follows the selected rows");
    assert!(
        (shown.low()..shown.high()).contains(&fit.mean),
        "the fitted mean {} lies in the view",
        fit.mean
    );

    let figure = histogram_figure(&mut opened);
    assert_eq!(
        figure.lines.len(),
        2,
        "the outline of all rows and the fitted curve are drawn"
    );

    let selected = super::selection(&mut opened);
    let centre = area.center();
    dispatch(
        &mut opened,
        vec![
            mouse_down(centre, Modifiers::none(), 1),
            mouse_up(centre, 1),
            mouse_down(centre, Modifiers::none(), 2),
            mouse_up(centre, 2),
        ],
    );
    assert_eq!(
        super::selection(&mut opened),
        selected,
        "a double click keeps the selection"
    );
    assert_eq!(
        view(&mut opened, Pane::Histogram, Of::Current),
        view(&mut opened, Pane::Histogram, Of::Full),
        "a double click shows every row"
    );
}

#[gpui::test]
fn the_sky_plot_is_drawn_in_a_projection_and_a_lasso_still_selects(cx: &mut TestAppContext) {
    let mut opened = open(cx);
    tall(&mut opened);
    press(&mut opened, "plot-settings");

    let doc = document(&mut opened);
    let sky = doc.read_with(&opened.cx, |document, _| {
        document
            .plots
            .iter()
            .position(|plot| {
                let columns = document.data.table.columns();
                diagram(&columns[plot.axes.x.column], &columns[plot.axes.y.column]) == Diagram::Sky
            })
            .expect("a sky plot")
    });
    let choose: &'static str = format!("projection-{sky}-Mollweide").leak();
    let plane: &'static str = format!("projection-{sky}-Plana").leak();
    let drawing: &'static str = format!("drawing-{sky}").leak();
    press(&mut opened, choose);

    doc.read_with(&opened.cx, |document, _| {
        let series = document.plots[sky].series.as_ref().expect("a series");

        assert_eq!(series.shape.projection, Projection::Mollweide);
        assert!(
            series.x.values.iter().all(|x| x.is_nan() || x.abs() <= 2.0),
            "longitudes land inside the ellipse"
        );
        assert!(
            series.y.values.iter().all(|y| y.is_nan() || y.abs() <= 1.0),
            "latitudes land inside the ellipse"
        );
    });

    lasso(&mut opened, drawing);
    assert!(
        super::selection(&mut opened).count() > 0,
        "a lasso on the projected sky selects rows"
    );

    press(&mut opened, plane);
    doc.read_with(&opened.cx, |document, _| {
        let series = document.plots[sky].series.as_ref().expect("a series");

        assert_eq!(series.shape.projection, Projection::Plane);
    });
}

#[gpui::test]
fn a_depth_column_turns_a_plot_into_a_cube_that_rotates_and_still_selects(cx: &mut TestAppContext) {
    let mut opened = open(cx);
    tall(&mut opened);
    press(&mut opened, "plot-settings");
    let doc = document(&mut opened);

    choose(&mut opened, Field::Extra(0, Extra::Depth), "parallax");
    let flat_x = doc.read_with(&opened.cx, |document, _| {
        let series = document.plots[0].series.as_ref().expect("a series");

        assert!(series.shape.depth.is_some(), "the series has a depth");
        assert!(!series.flat(), "a 3-D series is not flat");
        assert_eq!(series.guides().len(), 12, "the cube has twelve edges");
        series.x.values.clone()
    });

    press(&mut opened, "turn-0-left");
    doc.read_with(&opened.cx, |document, _| {
        let plot = &document.plots[0];
        let series = plot.series.as_ref().expect("a series");

        assert_eq!(plot.turn.yaw, Turn::default().yaw - Turn::STEP);
        assert_ne!(series.x.values, flat_x, "turning the cube moves the points");
        assert!(
            series.guides().into_iter().flatten().all(|(x, y)| {
                let at = (plot.view.x.fraction(x), plot.view.y.fraction(y));
                (0.0..=1.0).contains(&at.0) && (0.0..=1.0).contains(&at.1)
            }),
            "the view holds the whole cube"
        );
    });

    lasso(&mut opened, "drawing-0");
    assert!(
        super::selection(&mut opened).count() > 0,
        "a lasso on the turned cube selects rows"
    );
}

#[gpui::test]
fn two_arrow_columns_give_the_plot_arrows(cx: &mut TestAppContext) {
    let mut opened = open(cx);
    tall(&mut opened);
    press(&mut opened, "plot-settings");
    let doc = document(&mut opened);
    let plane = doc.read_with(&opened.cx, |document, _| {
        document
            .plots
            .iter()
            .position(|plot| plot.series.as_ref().is_some_and(|series| series.flat()))
            .expect("a flat plot")
    });
    let arrows = |document: &crate::document::Document| {
        document.plots[plane]
            .series
            .as_ref()
            .expect("a series")
            .arrows
            .is_some()
    };

    choose(
        &mut opened,
        Field::Extra(plane, Extra::Arrow(Which::X)),
        "ra_error",
    );
    assert!(
        !doc.read_with(&opened.cx, |document, _| arrows(document)),
        "one component draws no arrows"
    );

    choose(
        &mut opened,
        Field::Extra(plane, Extra::Arrow(Which::Y)),
        "dec_error",
    );
    assert!(
        doc.read_with(&opened.cx, |document, _| arrows(document)),
        "both components draw arrows"
    );
}

#[gpui::test]
fn a_cube_and_a_map_with_proper_motions_export_as_moving_gifs(cx: &mut TestAppContext) {
    let rows = 500;
    let mut columns = sample::gaia(rows, 1);
    for (name, motion) in [("pmra", 20.0), ("pmdec", -45.0)] {
        columns.push(sample::SampleColumn {
            name: name.into(),
            unit: Some("mas/yr".into()),
            values: sample::Values::F64((0..rows).map(|row| motion + (row % 7) as f64).collect()),
        });
    }
    let mut opened = open_files(cx, vec![sample_file(sample::fits_plus(&columns, &[]))]);
    tall(&mut opened);
    press(&mut opened, "plot-settings");
    let doc = document(&mut opened);
    let sky = doc.read_with(&opened.cx, |document, _| {
        document
            .plots
            .iter()
            .position(|plot| {
                let columns = document.data.table.columns();
                diagram(&columns[plot.axes.x.column], &columns[plot.axes.y.column]) == Diagram::Sky
            })
            .expect("a sky plot")
    });
    let folder = tempfile::tempdir().expect("a temporary folder");
    let animate = |opened: &mut Opened, name: &str| {
        let path = folder.path().join(name);
        doc.update(&mut opened.cx, |document, cx| {
            let animation =
                plot::Animation::new(document, Pane::Plot(sky)).expect("an animated plot");
            document.export_animation(move |out| animation.write(out), path.clone(), cx);
        });
        settle(&mut opened.cx);
        frames(&path)
    };

    doc.read_with(&opened.cx, |document, _| {
        assert!(
            plot::Animation::new(document, Pane::Plot(sky)).is_none(),
            "a still map has nothing to move"
        );
    });

    choose(
        &mut opened,
        Field::Extra(sky, Extra::Arrow(Which::X)),
        "pmra",
    );
    choose(
        &mut opened,
        Field::Extra(sky, Extra::Arrow(Which::Y)),
        "pmdec",
    );
    let drift = animate(&mut opened, "drift.gif");
    assert_eq!(drift.len(), 61, "the start and sixty steps");
    assert_ne!(drift[0], drift[60], "the stars move");

    choose(&mut opened, Field::Extra(sky, Extra::Depth), "parallax");
    let turn = animate(&mut opened, "turn.gif");
    assert_eq!(turn.len(), 72, "a full turn in steps of five degrees");
    assert_ne!(turn[0], turn[18], "a quarter turn looks different");
}

fn frames(path: &std::path::Path) -> Vec<Vec<u8>> {
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::RGBA);
    let file = std::fs::File::open(path).expect("the exported animation");
    let mut decoder = options.read_info(file).expect("a GIF header");
    assert_eq!((decoder.width(), decoder.height()), (800, 600));

    std::iter::from_fn(|| {
        let frame = decoder.read_next_frame().expect("a readable frame")?;

        Some(frame.buffer.to_vec())
    })
    .collect()
}

fn choose(opened: &mut Opened, field: Field, option: &str) {
    let field: &'static str = format!("menu-field-{}", field.index()).leak();
    let option: &'static str = format!("menu-option-{option}").leak();
    press(opened, field);
    press(opened, option);
}

fn lasso(opened: &mut Opened, drawing: &'static str) {
    let plot = bounds(opened, drawing);
    let at = |fx: f32, fy: f32| {
        point(
            plot.left() + plot.size.width * fx,
            plot.top() + plot.size.height * fy,
        )
    };
    let corners = [(0.25, 0.25), (0.75, 0.25), (0.75, 0.75), (0.25, 0.75)];
    let gesture = std::iter::once(super::down(at(0.25, 0.25)))
        .chain(corners.map(|(fx, fy)| drag(at(fx, fy))))
        .chain([super::up(at(0.25, 0.75))]);
    opened.cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        for event in gesture {
            window.dispatch_event(event, cx);
        }
    });
    settle(&mut opened.cx);
}
