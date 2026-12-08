mod archive;
mod crossmatch;
mod plots;
mod selections;
mod workflows;

use std::path::PathBuf;
use std::sync::Arc;

use gpui::{
    Bounds, Entity, InputEvent, KeyUpEvent, Keystroke, Modifiers, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, PlatformInput, Point, ScrollDelta, ScrollEvent,
    TestAppContext, VisualTestContext, point, px,
};
use skytable_archive::{Client, Mirrors, Resolver, XMatch};
use skytable_core::select::{Interval, Selection};
use skytable_core::table::Direction;
use skytable_core::{fits, sample};

use super::{Services, Workspace};
use crate::document::{Calculated, Document, Format, Outcome, Pane, Subset, Which};
use crate::{plot, text};

const ROWS: usize = 5_000;

struct Opened {
    _folders: Vec<tempfile::TempDir>,
    workspace: Entity<Workspace>,
    cx: VisualTestContext,
}

fn open(cx: &mut TestAppContext) -> Opened {
    open_samples(cx, 1)
}

fn open_samples(cx: &mut TestAppContext, count: usize) -> Opened {
    let files = (0..count)
        .map(|_| sample_file(sample::gaia_fits(ROWS, 1)))
        .collect();

    open_files(cx, files)
}

fn open_files(cx: &mut TestAppContext, files: Vec<(tempfile::TempDir, PathBuf)>) -> Opened {
    launch(cx, files, Client::gaia())
}

/// Services that only the given Gaia client can reach. The others point at a closed port, so a
/// test never touches the network by accident.
fn offline(gaia: Client) -> Services {
    const CLOSED: &str = "http://127.0.0.1:9";

    Services {
        gaia,
        vizier: Client::new(&format!("{CLOSED}/tap")).expect("a valid URL"),
        names: Resolver::new(&format!("{CLOSED}/sesame")).expect("a valid URL"),
        xmatch: XMatch::new(&format!("{CLOSED}/xmatch")).expect("a valid URL"),
        mirrors: Mirrors::new(&[&format!("{CLOSED}/vizier")]).expect("a valid URL"),
    }
}

fn launch(
    cx: &mut TestAppContext,
    files: Vec<(tempfile::TempDir, PathBuf)>,
    client: Client,
) -> Opened {
    launch_with(cx, files, offline(client))
}

fn launch_with(
    cx: &mut TestAppContext,
    files: Vec<(tempfile::TempDir, PathBuf)>,
    services: Services,
) -> Opened {
    let (folders, paths): (Vec<_>, Vec<_>) = files.into_iter().unzip();

    cx.update(crate::bind_keys);
    let (workspace, cx) =
        cx.add_window_view(|window, cx| Workspace::new(paths, services, window, cx));
    let mut cx = cx.clone();
    settle(&mut cx);

    Opened {
        _folders: folders,
        workspace,
        cx,
    }
}

fn sample_file(bytes: Vec<u8>) -> (tempfile::TempDir, PathBuf) {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let path = folder.path().join("gaia.fits");
    std::fs::write(&path, bytes).expect("the sample file is written");

    (folder, path)
}

fn settle(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    cx.run_until_parked();
}

fn document(opened: &mut Opened) -> Entity<Document> {
    opened.workspace.read_with(&opened.cx, |workspace, _| {
        workspace.document().expect("the table is open").clone()
    })
}

fn selection(opened: &mut Opened) -> Selection {
    let doc = document(opened);
    doc.read_with(&opened.cx, |document, _| {
        document.selection.as_ref().clone()
    })
}

fn bounds(opened: &mut Opened, selector: &'static str) -> Bounds<Pixels> {
    opened
        .cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} is on screen"))
}

fn click(opened: &mut Opened, at: Point<Pixels>, modifiers: Modifiers) {
    opened.cx.simulate_click(at, modifiers);
    settle(&mut opened.cx);
}

fn row(grid: Bounds<Pixels>, index: f32) -> Point<Pixels> {
    point(
        grid.left() + px(200.0),
        grid.top() + px(44.0) + px(24.0) * (index + 0.5),
    )
}

fn column(opened: &mut Opened, name: &str) -> usize {
    let doc = document(opened);
    doc.read_with(&opened.cx, |document, _| {
        document.data.table.position(name).expect("the column")
    })
}

fn listed(opened: &mut Opened, name: &str) -> Vec<f64> {
    let doc = document(opened);
    doc.read_with(&opened.cx, |document, _| {
        let values = document
            .data
            .table
            .column(name)
            .expect("the column")
            .values();

        (0..document.rows.len())
            .filter_map(|index| document.rows.get(index))
            .map(|row| values[row])
            .filter(|value| value.is_finite())
            .collect()
    })
}

#[gpui::test]
fn a_lasso_selects_rows_and_scrolls_the_table_to_them(cx: &mut TestAppContext) {
    let mut opened = open(cx);
    let plot = bounds(&mut opened, "plot-0");
    let at = |fx: f32, fy: f32| {
        point(
            plot.left() + plot.size.width * fx,
            plot.top() + plot.size.height * fy,
        )
    };

    let corners = [(0.15, 0.30), (0.85, 0.30), (0.85, 0.85), (0.15, 0.85)];
    let gesture = std::iter::once(down(at(0.15, 0.30)))
        .chain(corners.map(|(fx, fy)| drag(at(fx, fy))))
        .chain([up(at(0.15, 0.85))]);
    opened.cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        for event in gesture {
            window.dispatch_event(event, cx);
        }
    });
    settle(&mut opened.cx);

    let doc = document(&mut opened);
    doc.read_with(&opened.cx, |document, _| {
        let selection = &document.selection;
        let top = document.position.top as usize;
        let shown = document
            .rows
            .get(top)
            .expect("a row at the top of the table");

        assert!(selection.count() > 0, "the lasso selected no rows");
        assert!(selection.count() < ROWS, "the lasso selected every row");
        assert!(
            document.plots.iter().all(|plot| plot.lasso.is_empty()),
            "no lasso stays pending after the mouse is released"
        );
        assert!(
            selection.contains(shown),
            "the table scrolled to a selected row"
        );
        assert!(
            document.stats_of(&document.selection).is_some(),
            "the statistics of the selected rows are computed"
        );
    });
}

#[gpui::test]
fn a_range_dragged_on_the_histogram_selects_its_rows(cx: &mut TestAppContext) {
    let mut opened = open(cx);
    let area = plot::inset(bounds(&mut opened, "drawing-histogram"));
    let at = |fx: f32| {
        point(
            area.left() + area.size.width * fx,
            area.top() + area.size.height * 0.5,
        )
    };
    let (from, to) = (at(0.65), at(0.35));

    let gesture = [down(from), drag(at(0.5)), drag(to), up(to)];
    opened.cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        for event in gesture {
            window.dispatch_event(event, cx);
        }
    });
    settle(&mut opened.cx);

    let doc = document(&mut opened);
    doc.read_with(&opened.cx, |document, _| {
        let histogram = document.histogram.as_ref().expect("a histogram");
        let values = histogram.values.as_ref().expect("binned values");
        let value = |at| histogram.view.value(plot::fraction(area, at).0);
        let want = Interval::new(value(from), value(to))
            .expect("a range with width")
            .select(&values.values);

        let shown = document
            .rows
            .get(document.position.top as usize)
            .expect("a row at the top of the table");

        assert!(want.count() > 0, "the range holds rows");
        assert_eq!(
            document.selection.as_ref(),
            &want,
            "the selection is the rows inside the dragged range"
        );
        assert!(
            histogram.range.is_none(),
            "no range stays pending after the mouse is released"
        );
        assert!(
            document.selection.contains(shown),
            "the table scrolled to a selected row"
        );
    });
}

#[gpui::test]
fn table_rows_select_and_a_saved_selection_comes_back(cx: &mut TestAppContext) {
    let mut opened = open(cx);
    let grid = bounds(&mut opened, "grid");

    click(&mut opened, row(grid, 0.0), Modifiers::none());
    click(&mut opened, row(grid, 2.0), Modifiers::shift());
    let picked = selection(&mut opened);
    assert_eq!(
        picked.rows().collect::<Vec<_>>(),
        [0, 1, 2],
        "a click and a shift-click select the rows between them"
    );

    let name = bounds(&mut opened, "selection-name");
    click(&mut opened, name.center(), Modifiers::none());
    opened.cx.simulate_input("Cúmulo");
    opened.cx.simulate_keystrokes("enter");
    settle(&mut opened.cx);

    let doc = document(&mut opened);
    let saved: Vec<String> = doc.read_with(&opened.cx, |document, _| {
        document
            .saved
            .iter()
            .map(|saved| saved.name.clone())
            .collect()
    });
    assert_eq!(
        saved,
        ["Cúmulo"],
        "enter saves the selection under its name"
    );

    opened.cx.simulate_keystrokes("escape");
    settle(&mut opened.cx);
    assert!(
        selection(&mut opened).is_empty(),
        "escape clears the selection"
    );

    let restore = bounds(&mut opened, "saved-0");
    click(&mut opened, restore.center(), Modifiers::none());
    assert_eq!(
        selection(&mut opened),
        picked,
        "the saved selection comes back"
    );

    let delete = bounds(&mut opened, "delete-saved-0");
    click(&mut opened, delete.center(), Modifiers::none());
    let left = doc.read_with(&opened.cx, |document, _| document.saved.len());
    assert_eq!(left, 0, "the saved selection is deleted");
}

#[gpui::test]
fn a_column_header_sorts_the_rows(cx: &mut TestAppContext) {
    let mut opened = open(cx);
    let header = bounds(&mut opened, "column-phot_g_mean_mag");

    click(&mut opened, header.center(), Modifiers::none());
    let ascending = listed(&mut opened, "phot_g_mean_mag");
    assert!(
        ascending.is_sorted(),
        "the first click sorts from smallest to largest"
    );

    click(&mut opened, header.center(), Modifiers::none());
    let descending = listed(&mut opened, "phot_g_mean_mag");
    assert!(
        descending.iter().rev().is_sorted(),
        "the second click sorts from largest to smallest"
    );
}

#[gpui::test]
fn the_wheel_zooms_a_plot_and_full_view_restores_it(cx: &mut TestAppContext) {
    let cases = [
        ("a scatter plot", "plot-1", "full-view-1", Pane::Plot(1)),
        (
            "the histogram",
            "histogram",
            "full-view-histogram",
            Pane::Histogram,
        ),
    ];

    for (name, pane_selector, full_selector, pane) in cases {
        let mut opened = open(cx);
        let pane_bounds = bounds(&mut opened, pane_selector);
        let doc = document(&mut opened);
        let span = |opened: &mut Opened| {
            doc.read_with(&opened.cx, |document, _| match pane {
                Pane::Plot(index) => {
                    let plot = &document.plots[index];
                    let full = plot.full().expect("the plot has data");
                    (plot.view.x, full.x, plot.view == full)
                }
                Pane::Histogram => {
                    let histogram = document.histogram.as_ref().expect("a histogram");
                    let full = histogram.full().expect("the histogram has data");
                    (histogram.view, full, histogram.view == full)
                }
            })
        };

        opened.cx.simulate_event(ScrollEvent {
            position: pane_bounds.center(),
            delta: ScrollDelta::Lines(point(0.0, 3.0)),
            ..Default::default()
        });
        settle(&mut opened.cx);
        let (zoomed, full, _) = span(&mut opened);
        assert!(
            zoomed.high() - zoomed.low() < full.high() - full.low(),
            "{name}: the wheel narrows the view"
        );

        let button = bounds(&mut opened, full_selector);
        click(&mut opened, button.center(), Modifiers::none());
        let (_, _, restored) = span(&mut opened);
        assert!(restored, "{name}: full view shows every row again");
    }
}

#[gpui::test]
fn two_files_with_the_same_name_both_finish_loading(cx: &mut TestAppContext) {
    let opened = open_samples(cx, 2);

    opened.workspace.read_with(&opened.cx, |workspace, _| {
        assert_eq!(workspace.tables.len(), 2, "both tables open");
        assert!(
            workspace.loading.is_empty(),
            "no load stays listed as in progress"
        );
    });
}

#[gpui::test]
fn the_header_and_the_scrollbar_do_not_select_rows_behind_them(cx: &mut TestAppContext) {
    let mut opened = open(cx);
    let doc = document(&mut opened);
    let ra = column(&mut opened, "ra");

    doc.update(&mut opened.cx, |document, cx| {
        document.scroll_to(100.5, 0.0, cx)
    });
    settle(&mut opened.cx);
    let header = bounds(&mut opened, "column-ra");
    click(
        &mut opened,
        point(header.center().x, header.bottom() - px(3.0)),
        Modifiers::none(),
    );

    let sort = doc.read_with(&opened.cx, |document, _| document.sort);
    assert!(
        selection(&mut opened).is_empty(),
        "a click on a header selects no row"
    );
    assert_eq!(
        sort,
        Some((ra, Direction::Ascending)),
        "a click on a header sorts"
    );

    let grid = bounds(&mut opened, "grid");
    click(
        &mut opened,
        point(grid.left() + px(200.0), grid.bottom() - px(6.0)),
        Modifiers::none(),
    );
    assert!(
        selection(&mut opened).is_empty(),
        "a click on the column scrollbar selects no row"
    );
}

#[gpui::test]
fn picks_in_the_table_keep_the_list_of_selected_rows(cx: &mut TestAppContext) {
    let mut opened = open(cx);
    let doc = document(&mut opened);
    let grid = bounds(&mut opened, "grid");

    doc.update(&mut opened.cx, |document, cx| {
        document.set_selection(Arc::new(Selection::from_rows(ROWS, 0..500)), cx);
        document.set_only_selected(true, cx);
    });
    settle(&mut opened.cx);

    click(&mut opened, row(grid, 0.0), Modifiers::none());
    opened.cx.simulate_keystrokes("down down");
    settle(&mut opened.cx);
    let (listed, cursor) = doc.read_with(&opened.cx, |document, _| {
        (document.rows.len(), document.position.cursor)
    });
    assert_eq!(listed, 500, "a click and the arrows keep the listed rows");
    assert_eq!(cursor, Some(2), "the arrows move the cursor down the list");

    doc.update(&mut opened.cx, |document, cx| {
        document.scroll_to(200.0, 0.0, cx)
    });
    settle(&mut opened.cx);
    let toggle = opened.cx.update(|_, cx| Modifiers::secondary_key(cx));
    click(&mut opened, row(grid, 1.0), toggle);
    let (listed, top, count) = doc.read_with(&opened.cx, |document, _| {
        (
            document.rows.len(),
            document.position.top,
            document.selection.count(),
        )
    });
    assert_eq!(listed, 500, "a toggle keeps the listed rows");
    assert_eq!(top, 200.0, "a toggle keeps the scroll position");
    assert_eq!(count, 2, "the toggle adds the row to the selection");
}

#[gpui::test]
fn a_sort_survives_a_relist_while_it_runs(cx: &mut TestAppContext) {
    let mut opened = open(cx);
    let doc = document(&mut opened);
    let magnitude = column(&mut opened, "phot_g_mean_mag");

    doc.update(&mut opened.cx, |document, cx| {
        document.sort_by(magnitude, cx);
        document.set_only_selected(true, cx);
        document.set_only_selected(false, cx);
    });
    settle(&mut opened.cx);

    let values = listed(&mut opened, "phot_g_mean_mag");
    assert!(values.len() > ROWS / 2, "the rows are listed");
    assert!(values.is_sorted(), "the rows follow the sort");
}

#[gpui::test]
fn the_same_column_picked_twice_is_plotted(cx: &mut TestAppContext) {
    let mut opened = open(cx);
    let doc = document(&mut opened);
    let ra = column(&mut opened, "ra");

    doc.update(&mut opened.cx, |document, cx| {
        document.set_column(0, Which::X, ra, cx);
        document.set_column(0, Which::X, ra, cx);
    });
    settle(&mut opened.cx);

    let label = doc.read_with(&opened.cx, |document, _| {
        let series = document.plots[0].series.as_ref().expect("a series");
        series.x.label.clone()
    });
    assert!(label.starts_with("ra"), "the plot draws ra, not {label}");
}

#[gpui::test]
fn a_chosen_column_sets_the_direction_of_its_axis(cx: &mut TestAppContext) {
    let mut opened = open(cx);
    let doc = document(&mut opened);

    let cases = [
        ("parallax replaces ra on x", 1, Which::X, "parallax", false),
        ("ra on x grows leftward", 1, Which::X, "ra", true),
        (
            "parallax replaces the magnitude on y",
            0,
            Which::Y,
            "parallax",
            false,
        ),
        (
            "a magnitude on y grows downward",
            0,
            Which::Y,
            "phot_g_mean_mag",
            true,
        ),
        (
            "a magnitude on x grows rightward",
            0,
            Which::X,
            "phot_g_mean_mag",
            false,
        ),
    ];

    for (name, plot, which, column_name, want) in cases {
        let index = column(&mut opened, column_name);
        doc.update(&mut opened.cx, |document, cx| {
            document.set_column(plot, which, index, cx);
        });
        settle(&mut opened.cx);

        let inverted = doc.read_with(&opened.cx, |document, _| {
            let axes = document.plots[plot].axes;
            match which {
                Which::X => axes.x.inverted,
                Which::Y => axes.y.inverted,
            }
        });
        assert_eq!(inverted, want, "{name}");
    }

    let ra = column(&mut opened, "ra");
    doc.update(&mut opened.cx, |document, cx| {
        document.invert(1, Which::X, cx);
        document.set_column(1, Which::X, ra, cx);
    });
    let kept = doc.read_with(&opened.cx, |document, _| document.plots[1].axes.x.inverted);
    assert!(!kept, "picking the plotted column again keeps the flip");
}

#[gpui::test]
fn typing_in_the_column_list_jumps_to_the_matching_column(cx: &mut TestAppContext) {
    let mut opened = open(cx);
    let doc = document(&mut opened);
    let names: Vec<String> = doc.read_with(&opened.cx, |document, _| {
        document
            .data
            .table
            .columns()
            .iter()
            .map(|column| column.name.clone())
            .collect()
    });
    let want = names
        .iter()
        .position(|name| name.starts_with("parallax_"))
        .expect("the sample has a parallax_ column");
    let column = |opened: &mut Opened| {
        doc.read_with(&opened.cx, |document, _| document.plots[0].axes.x.column)
    };

    let workspace = opened.workspace.clone();
    opened.cx.update(|window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.side = Some(super::Side::Settings);
            workspace.fields[0].focus(window, cx);
            cx.notify();
        })
    });
    settle(&mut opened.cx);

    press(&mut opened, "enter");
    opened.cx.simulate_input("parallax_");
    press(&mut opened, "enter");

    assert_eq!(
        column(&mut opened),
        want,
        "the typed letters move to the first column that starts with them"
    );
}

#[gpui::test]
fn the_keyboard_chooses_an_axis_column(cx: &mut TestAppContext) {
    let mut opened = open(cx);
    let doc = document(&mut opened);
    let column = |opened: &mut Opened| {
        doc.read_with(&opened.cx, |document, _| document.plots[0].axes.x.column)
    };
    let before = column(&mut opened);

    let workspace = opened.workspace.clone();
    opened.cx.update(|window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.side = Some(super::Side::Settings);
            workspace.fields[0].focus(window, cx);
            cx.notify();
        })
    });
    settle(&mut opened.cx);

    press(&mut opened, "enter");
    opened.cx.simulate_keystrokes("down");
    press(&mut opened, "enter");

    assert_eq!(
        column(&mut opened),
        before + 1,
        "enter opens the list, down moves to the next column and enter picks it"
    );
    opened.cx.update(|window, cx| {
        let workspace = workspace.read(cx);
        assert!(workspace.menu.is_none(), "the list closes");
        assert!(
            workspace.fields[0].is_focused(window),
            "focus returns to the field"
        );
    });
}

#[gpui::test]
fn a_list_opened_at_the_foot_of_the_window_stays_inside_it(cx: &mut TestAppContext) {
    let mut opened = open(cx);
    let settings = bounds(&mut opened, "plot-settings");
    click(&mut opened, settings.center(), Modifiers::none());

    let field = bounds(&mut opened, "menu-field-4");
    let width = opened.cx.update(|window, _| window.viewport_size().width);
    let window = Bounds::new(
        point(px(0.0), px(0.0)),
        gpui::size(width, field.bottom() + px(40.0)),
    );
    opened.cx.simulate_resize(window.size);
    settle(&mut opened.cx);
    click(&mut opened, field.center(), Modifiers::none());

    let names: Vec<String> = document(&mut opened).read_with(&opened.cx, |document, _| {
        document
            .data
            .table
            .columns()
            .iter()
            .map(|column| column.name.clone())
            .collect()
    });
    for name in names {
        let selector: &'static str = format!("menu-option-{name}").leak();
        let option = bounds(&mut opened, selector);
        assert!(
            option.top() >= window.top() && option.bottom() <= window.bottom(),
            "the option {name} {option:?} is inside the window {window:?}"
        );
    }
}

#[gpui::test]
fn a_calculated_column_feeds_a_filter_that_narrows_the_rows(cx: &mut TestAppContext) {
    let mut opened = open(cx);
    let toggle = bounds(&mut opened, "expressions");
    click(&mut opened, toggle.center(), Modifiers::none());

    let name = bounds(&mut opened, "column-name");
    click(&mut opened, name.center(), Modifiers::none());
    opened.cx.simulate_input("parallax_over_error");

    let expression = bounds(&mut opened, "column-expression");
    click(&mut opened, expression.center(), Modifiers::none());
    opened.cx.simulate_input("parallax / parallax_er");
    opened.cx.simulate_keystrokes("tab enter");
    settle(&mut opened.cx);

    let doc = document(&mut opened);
    let (parallax, ratio, want) = doc.read_with(&opened.cx, |document, _| {
        let table = &document.data.table;
        let values = |name: &str| table.column(name).expect(name).values().into_owned();

        let parallax = values("parallax");
        let error = values("parallax_error");
        let want: Vec<f64> = parallax.iter().zip(&error).map(|(p, e)| p / e).collect();

        (parallax, values("parallax_over_error"), want)
    });
    assert!(
        ratio
            .iter()
            .zip(&want)
            .all(|(got, want)| got == want || got.is_nan() && want.is_nan()),
        "the completed expression divides each parallax by its error"
    );

    let filter = bounds(&mut opened, "filter-input");
    click(&mut opened, filter.center(), Modifiers::none());
    opened
        .cx
        .simulate_input("parallax > 0 && parallax_over_error > 10");
    opened.cx.simulate_keystrokes("enter");
    settle(&mut opened.cx);

    let passing: Vec<usize> = (0..ROWS)
        .filter(|&row| parallax[row] > 0.0 && ratio[row] > 10.0)
        .collect();
    let shown = |opened: &mut Opened| {
        let doc = document(opened);
        doc.read_with(&opened.cx, |document, _| {
            (0..document.rows.len())
                .filter_map(|index| document.rows.get(index))
                .collect::<Vec<_>>()
        })
    };
    assert!(
        !passing.is_empty() && passing.len() < ROWS,
        "the sample has rows on both sides of the filter"
    );
    assert_eq!(
        shown(&mut opened),
        passing,
        "the table lists the rows that pass"
    );

    opened.cx.simulate_keystrokes("end");
    opened.cx.simulate_input(" &&");
    opened.cx.simulate_keystrokes("enter");
    settle(&mut opened.cx);

    let error = opened.workspace.read_with(&opened.cx, |workspace, _| {
        workspace.expressions.filter_error.clone()
    });
    assert_eq!(
        error.as_deref(),
        Some("Error: falta un número, una columna o una función al final."),
        "an unfinished condition says where it stops"
    );
    assert_eq!(shown(&mut opened), passing, "the last valid filter stays");

    let active = bounds(&mut opened, "filter-active");
    click(&mut opened, active.center(), Modifiers::none());
    assert_eq!(
        shown(&mut opened).len(),
        ROWS,
        "turning the filter off lists every row"
    );
}

#[gpui::test]
fn the_smallest_window_holds_every_pane(cx: &mut TestAppContext) {
    let overflow = sample::fits_plus(&sample::gaia(ROWS, 1), &[("QUERY_STATUS", "OVERFLOW")]);
    let mut opened = open_files(cx, vec![sample_file(overflow)]);

    opened.workspace.update(&mut opened.cx, |workspace, cx| {
        workspace.error = Some("No se pudo leer el archivo. ".repeat(20));
        cx.notify();
    });
    let settings = bounds(&mut opened, "plot-settings");
    click(&mut opened, settings.center(), Modifiers::none());

    let smallest = super::smallest_window();
    opened.cx.simulate_resize(smallest);
    settle(&mut opened.cx);

    let window = Bounds::new(point(px(0.0), px(0.0)), smallest);
    let toolbar = bounds(&mut opened, "toolbar");
    for button in ["archive", "crossmatch", "plot-settings", "export"] {
        let button_bounds = bounds(&mut opened, button);
        assert!(
            toolbar.contains(&button_bounds.origin) && button_bounds.right() <= toolbar.right(),
            "the {button} button {button_bounds:?} is inside the toolbar {toolbar:?}"
        );
    }

    for pane in [
        "toolbar",
        "sidebar",
        "plot-0",
        "plot-1",
        "histogram",
        "grid",
        "columns-pane",
        "settings-panel",
    ] {
        let pane_bounds = bounds(&mut opened, pane);
        assert!(
            window.contains(&pane_bounds.origin)
                && pane_bounds.right() <= window.right()
                && pane_bounds.bottom() <= window.bottom(),
            "{pane} {pane_bounds:?} is inside the window {window:?}"
        );
    }
}

#[gpui::test]
fn a_table_export_holds_the_listed_rows_and_calculated_columns(cx: &mut TestAppContext) {
    let mut opened = open(cx);
    let doc = document(&mut opened);
    let magnitude = column(&mut opened, "phot_g_mean_mag");

    doc.update(&mut opened.cx, |document, cx| {
        document
            .add_column(
                Calculated {
                    name: "parallax_over_error".into(),
                    unit: Some("1".into()),
                    text: "parallax / parallax_error".into(),
                },
                cx,
            )
            .expect("a valid column");
    });
    settle(&mut opened.cx);
    doc.update(&mut opened.cx, |document, cx| {
        document
            .set_filter("parallax_over_error > 5", cx)
            .expect("a valid filter");
        document.sort_by(magnitude, cx);
    });
    settle(&mut opened.cx);

    let folder = tempfile::tempdir().expect("a temporary folder");
    let cases = [
        ("FITS", Format::Fits, "export.fits"),
        ("CSV", Format::Csv, "export.ecsv"),
    ];

    for (name, format, file) in cases {
        let path = folder.path().join(file);
        doc.update(&mut opened.cx, |document, cx| {
            document.export_table(format, Subset::Filtered, path.clone(), cx);
        });
        settle(&mut opened.cx);

        doc.read_with(&opened.cx, |document, _| {
            let table = &document.data.table;
            let listed: Vec<usize> = (0..document.rows.len())
                .filter_map(|index| document.rows.get(index))
                .collect();

            assert!(
                !listed.is_empty() && listed.len() < ROWS,
                "the filter keeps some rows"
            );
            assert!(
                matches!(&document.export.outcome, Some(Outcome::Wrote(wrote)) if *wrote == path),
                "{name}: the export reports where it saved"
            );

            if format == Format::Csv {
                let written = std::fs::read_to_string(&path).expect("a readable export");
                let lines = written.lines().filter(|line| !line.starts_with('#'));

                assert!(written.starts_with("# %ECSV 1.0"), "{name}: an ECSV header");
                assert_eq!(
                    lines.count(),
                    listed.len() + 1,
                    "{name}: a header row and one line per listed row"
                );
                return;
            }

            let written = fits::read_path(&path).expect("a readable export").table;
            assert_eq!(
                written.rows(),
                listed.len(),
                "{name}: one row per listed row"
            );
            assert_eq!(
                written.columns().len(),
                table.columns().len(),
                "{name}: every column, calculated ones included"
            );

            for (got, want) in written.columns().iter().zip(table.columns()) {
                let values = want.values();
                let expected: Vec<f64> = listed.iter().map(|&row| values[row]).collect();
                let same = got
                    .values()
                    .iter()
                    .zip(&expected)
                    .all(|(a, b)| a == b || a.is_nan() && b.is_nan());

                assert_eq!(
                    (&got.name, &got.unit),
                    (&want.name, &want.unit),
                    "{name}: column header"
                );
                assert!(same, "{name}: {} holds the listed rows in order", want.name);
            }
        });
    }
}

#[gpui::test]
fn a_plot_export_is_a_png_of_the_figure(cx: &mut TestAppContext) {
    let mut opened = open(cx);
    let doc = document(&mut opened);
    let folder = tempfile::tempdir().expect("a temporary folder");

    for (name, pane) in [
        ("scatter plot", Pane::Plot(0)),
        ("histogram", Pane::Histogram),
    ] {
        let path = folder.path().join(format!("{name}.png"));
        doc.update(&mut opened.cx, |document, cx| {
            let sketch = plot::Sketch::new(document, pane).expect("a drawn pane");
            document.export_plot(move || sketch.draw(), path.clone(), cx);
        });
        settle(&mut opened.cx);

        let file = std::fs::File::open(&path).expect("the exported image");
        let reader = png::Decoder::new(std::io::BufReader::new(file))
            .read_info()
            .expect("a PNG header");
        let info = reader.info();

        assert_eq!(
            (info.width, info.height),
            (1600, 1200),
            "{name}: twice the 800 by 600 figure"
        );
    }
}

#[gpui::test]
fn a_failed_export_says_why_in_spanish(cx: &mut TestAppContext) {
    let mut opened = open(cx);
    let doc = document(&mut opened);
    let folder = tempfile::tempdir().expect("a temporary folder");
    let path = folder.path().join("missing").join("export.fits");

    doc.update(&mut opened.cx, |document, cx| {
        document.export_table(Format::Fits, Subset::All, path.clone(), cx);
    });
    settle(&mut opened.cx);

    doc.read_with(&opened.cx, |document, _| {
        let Some(Outcome::Failed(failed, error)) = &document.export.outcome else {
            panic!("the export into a missing folder fails");
        };

        assert_eq!(
            text::write_error(failed, error),
            "No se pudo guardar export.fits: la carpeta ya no existe. Elija otra."
        );
    });
    assert!(!path.exists(), "no file is left behind");
}

fn press(opened: &mut Opened, key: &'static str) {
    opened.cx.simulate_keystrokes(key);
    let release = KeyUpEvent {
        keystroke: Keystroke::parse(key).expect("a key"),
    };
    opened.cx.update(|window, cx| {
        window.dispatch_event(release.to_platform_input(), cx);
    });
    settle(&mut opened.cx);
}

fn down(position: Point<Pixels>) -> PlatformInput {
    MouseDownEvent {
        button: MouseButton::Left,
        position,
        modifiers: Modifiers::none(),
        click_count: 1,
        first_mouse: false,
    }
    .to_platform_input()
}

fn drag(position: Point<Pixels>) -> PlatformInput {
    MouseMoveEvent {
        position,
        pressed_button: Some(MouseButton::Left),
        modifiers: Modifiers::none(),
    }
    .to_platform_input()
}

fn up(position: Point<Pixels>) -> PlatformInput {
    MouseUpEvent {
        button: MouseButton::Left,
        position,
        modifiers: Modifiers::none(),
        click_count: 1,
    }
    .to_platform_input()
}
