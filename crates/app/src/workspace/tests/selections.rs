use std::sync::Arc;

use gpui::{Modifiers, TestAppContext};
use skytable_core::select::Selection;

use super::archive::press;
use super::{Opened, ROWS, bounds, click, column, document, open, row, selection, settle};
use crate::document::{Calculated, Document, Pane};
use crate::theme::Ink;
use crate::{plot, text};

fn pick_rows(opened: &mut Opened, from: f32, to: f32) {
    let grid = bounds(opened, "grid");

    click(opened, row(grid, from), Modifiers::none());
    click(opened, row(grid, to), Modifiers::shift());
}

fn type_name(opened: &mut Opened, name: &str) {
    let field = bounds(opened, "selection-name");

    click(opened, field.center(), Modifiers::none());
    opened.cx.simulate_input(name);
}

fn save(opened: &mut Opened, name: &str) {
    type_name(opened, name);
    opened.cx.simulate_keystrokes("enter");
    settle(&mut opened.cx);
}

fn read<T>(opened: &mut Opened, read: impl FnOnce(&Document) -> T) -> T {
    let doc = document(opened);
    doc.read_with(&opened.cx, |document, _| read(document))
}

fn saved(opened: &mut Opened) -> Vec<(String, Vec<usize>)> {
    read(opened, |document| {
        document
            .saved
            .iter()
            .map(|saved| (saved.name.clone(), saved.selection.rows().collect()))
            .collect()
    })
}

fn layers(opened: &mut Opened) -> Vec<(String, Ink, usize)> {
    read(opened, |document| {
        document
            .layers
            .iter()
            .map(|layer| (layer.name.clone(), layer.ink, layer.rows.count()))
            .collect()
    })
}

fn two_saved(cx: &mut TestAppContext) -> Opened {
    let mut opened = open(cx);

    pick_rows(&mut opened, 0.0, 2.0);
    save(&mut opened, "A");
    pick_rows(&mut opened, 2.0, 3.0);
    save(&mut opened, "B");
    opened.cx.simulate_keystrokes("escape");
    settle(&mut opened.cx);

    opened
}

#[gpui::test]
fn saved_selections_show_together_in_their_own_colours(cx: &mut TestAppContext) {
    let mut opened = two_saved(cx);

    assert_eq!(
        layers(&mut opened),
        [
            ("A".into(), Ink::Saved(0), 3),
            ("B".into(), Ink::Saved(1), 2),
        ],
        "each saved selection is drawn in its own colour"
    );

    let binned = read(&mut opened, |document| {
        let state = document.histogram.as_ref().expect("a histogram");
        let binned = state.current().expect("the binned histogram");

        (binned.histogram.layers(), binned.layers.len())
    });
    assert_eq!(
        binned,
        (2, 2),
        "the histogram counts each visible selection"
    );

    let legend = read(&mut opened, |document| {
        plot::Sketch::new(document, Pane::Histogram)
            .expect("a drawn histogram")
            .draw()
            .legend
            .into_iter()
            .map(|swatch| (swatch.label, swatch.colour))
            .collect::<Vec<_>>()
    });
    let names: Vec<&str> = legend.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        [text::ALL_ROWS, "A", "B"],
        "the drawn figure's legend names every layer"
    );
    assert!(
        legend[1].1 != legend[0].1 && legend[2].1 != legend[1].1 && legend[2].1 != legend[0].1,
        "each saved layer draws in its own colour"
    );

    let stats = read(&mut opened, |document| {
        document
            .layers
            .iter()
            .all(|layer| document.stats_of(&layer.rows).is_some())
    });
    assert!(stats, "the statistics cover each visible selection");

    pick_rows(&mut opened, 4.0, 4.0);
    assert_eq!(
        layers(&mut opened).last(),
        Some(&("Selección".into(), Ink::Selection, 1)),
        "the current selection is drawn last, in the accent"
    );

    press(&mut opened, "visible-saved-0");
    let names: Vec<String> = layers(&mut opened)
        .into_iter()
        .map(|(name, _, _)| name)
        .collect();
    assert_eq!(
        names,
        ["B", "Selección"],
        "a hidden selection leaves the plots"
    );

    press(&mut opened, "delete-saved-1");
    pick_rows(&mut opened, 5.0, 5.0);
    save(&mut opened, "C");
    let colours: Vec<usize> = read(&mut opened, |document| {
        document.saved.iter().map(|saved| saved.colour).collect()
    });
    assert_eq!(
        colours,
        [0, 1],
        "a new selection takes the first free colour"
    );
}

#[gpui::test]
fn combining_saved_selections_makes_new_ones(cx: &mut TestAppContext) {
    let mut opened = two_saved(cx);
    let everything_but_a: Vec<usize> = (3..ROWS).collect();

    let cases: [(&str, &'static str, &str, &str, Vec<usize>); 5] = [
        ("union", "combine-union", "", "A ∪ B", vec![0, 1, 2, 3]),
        (
            "intersection under a typed name",
            "combine-intersection",
            "Común",
            "Común",
            vec![2],
        ),
        ("difference", "combine-difference", "", "A − B", vec![0, 1]),
        (
            "invert",
            "combine-invert",
            "",
            "fuera de A",
            everything_but_a,
        ),
        (
            "a second operand chosen from the list",
            "combine-difference",
            "Solo B",
            "Solo B",
            vec![3],
        ),
    ];

    for (case, button, typed, name, rows) in cases {
        if case == "a second operand chosen from the list" {
            press(&mut opened, "menu-field-11");
            press(&mut opened, "menu-option-B");
            press(&mut opened, "menu-field-12");
            press(&mut opened, "menu-option-A");
        }
        if !typed.is_empty() {
            type_name(&mut opened, typed);
        }

        press(&mut opened, button);

        let last = saved(&mut opened).pop().expect("a saved selection");
        assert_eq!(last, (name.to_string(), rows), "{case}");
    }

    let visible = read(&mut opened, |document| {
        document.saved.iter().all(|saved| saved.visible)
    });
    assert!(visible, "a combined selection is shown at once");
}

#[gpui::test]
fn only_the_selection_narrows_the_table_the_plots_and_the_statistics(cx: &mut TestAppContext) {
    let mut opened = open(cx);
    let parallax = column(&mut opened, "parallax");

    pick_rows(&mut opened, 0.0, 2.0);
    press(&mut opened, "only-selected");

    let (listed, hidden, binned, stats, want) = read(&mut opened, |document| {
        let values = document.data.table.columns()[parallax].values();
        let picked: Vec<f64> = document.selection.rows().map(|row| values[row]).collect();
        let want = picked.iter().sum::<f64>() / picked.len() as f64;

        let hidden: Vec<usize> = document
            .plots
            .iter()
            .map(|plot| plot.series.as_ref().expect("a plotted series").x.hidden)
            .collect();
        let histogram = document.histogram.as_ref().expect("a histogram");
        let binned = histogram.values.as_ref().expect("histogram values").hidden;
        let stats = document
            .shown_stats(parallax)
            .expect("the statistics of the selection")
            .mean;

        (document.rows.len(), hidden, binned, stats, want)
    });

    assert_eq!(listed, 3, "the table lists the selected rows");
    assert_eq!(
        hidden,
        [ROWS - 3, ROWS - 3],
        "the plots draw the selected rows"
    );
    assert_eq!(binned, ROWS - 3, "the histogram counts the selected rows");
    assert!(
        (stats - want).abs() < 1e-9,
        "the statistics describe the selection"
    );
    assert!(
        layers(&mut opened).is_empty(),
        "the selection that narrows the view is not drawn over itself"
    );

    press(&mut opened, "clear");
    let (only, listed) = read(&mut opened, |document| {
        (document.only_selected, document.rows.len())
    });
    assert_eq!(
        (only, listed),
        (false, ROWS),
        "clearing the selection lists every row again"
    );
}

fn type_filter(opened: &mut Opened, condition: &str) {
    press(opened, "expressions");
    let filter = bounds(opened, "filter-input");
    click(opened, filter.center(), Modifiers::none());
    opened.cx.simulate_input(condition);
    opened.cx.simulate_keystrokes("enter");
    settle(&mut opened.cx);
}

fn listed(opened: &mut Opened) -> Vec<usize> {
    read(opened, |document| {
        (0..document.rows.len())
            .filter_map(|index| document.rows.get(index))
            .collect()
    })
}

#[derive(Clone, Copy)]
enum Emptied {
    ByFilter,
    ByToggle,
}

#[gpui::test]
fn the_toolbar_turns_only_the_selection_off_when_its_view_is_empty(cx: &mut TestAppContext) {
    let cases = [
        (
            "the filter hides every selected row, then the checkbox",
            Emptied::ByFilter,
            "only-selected",
        ),
        (
            "the filter hides every selected row, then clear",
            Emptied::ByFilter,
            "clear",
        ),
        (
            "the last selected row is toggled off, then clear",
            Emptied::ByToggle,
            "clear",
        ),
    ];

    for (case, emptied, button) in cases {
        let mut opened = open(cx);
        let parallax = column(&mut opened, "parallax");
        let last = match emptied {
            Emptied::ByFilter => 2.0,
            Emptied::ByToggle => 0.0,
        };

        pick_rows(&mut opened, 0.0, last);
        press(&mut opened, "only-selected");

        let want = match emptied {
            Emptied::ByFilter => {
                let (cut, passing) = read(&mut opened, |document| {
                    let values = document.data.table.columns()[parallax].values();
                    let cut = (0..3).map(|row| values[row]).fold(f64::MIN, f64::max);
                    let passing: Vec<usize> = (0..ROWS).filter(|&row| values[row] > cut).collect();

                    (cut, passing)
                });
                assert!(!passing.is_empty(), "{case}: some rows pass the filter");

                type_filter(&mut opened, &format!("parallax > {cut}"));
                assert!(
                    listed(&mut opened).is_empty(),
                    "{case}: the filter hides every selected row"
                );
                passing
            }
            Emptied::ByToggle => {
                let grid = bounds(&mut opened, "grid");
                let toggle = opened.cx.update(|_, cx| Modifiers::secondary_key(cx));
                click(&mut opened, row(grid, 0.0), toggle);
                assert!(
                    read(&mut opened, |document| document.selection.is_empty()),
                    "{case}: no row is selected"
                );
                (0..ROWS).collect()
            }
        };

        press(&mut opened, button);

        let only = read(&mut opened, |document| document.only_selected);
        assert!(!only, "{case}: the toolbar turns the narrowing off");
        assert_eq!(
            listed(&mut opened),
            want,
            "{case}: the table lists every row that passes the filter"
        );
    }
}

#[gpui::test]
fn a_pick_inside_the_narrowed_view_keeps_its_statistics(cx: &mut TestAppContext) {
    let mut opened = open(cx);
    let parallax = column(&mut opened, "parallax");

    pick_rows(&mut opened, 0.0, 9.0);
    press(&mut opened, "only-selected");

    let cut = read(&mut opened, |document| {
        let values = document.data.table.columns()[parallax].values();
        let mut first: Vec<f64> = (0..10).map(|row| values[row]).collect();
        first.sort_by(f64::total_cmp);
        first[5]
    });
    type_filter(&mut opened, &format!("parallax > {cut}"));
    assert!(
        listed(&mut opened).len() > 1,
        "the filter keeps some of the selected rows"
    );

    let scope = |opened: &mut Opened| {
        read(opened, |document| {
            let scope = document.scope.clone().expect("a scope");
            let counted = document.stats_of(&scope).is_some();
            (Arc::as_ptr(&scope), counted)
        })
    };
    let (before, counted) = scope(&mut opened);
    assert!(counted, "the narrowed view has its statistics");

    let grid = bounds(&mut opened, "grid");
    click(&mut opened, row(grid, 1.0), Modifiers::none());
    assert_eq!(
        read(&mut opened, |document| document.selection.count()),
        1,
        "the click picks one listed row"
    );

    let (after, counted) = scope(&mut opened);
    assert_eq!(after, before, "a pick keeps the narrowed view");
    assert!(counted, "and keeps its statistics");
}

#[gpui::test]
fn counts_are_of_the_rows_under_the_filter(cx: &mut TestAppContext) {
    let mut opened = open(cx);
    let parallax = column(&mut opened, "parallax");

    pick_rows(&mut opened, 0.0, 9.0);
    save(&mut opened, "Diez");

    let doc = document(&mut opened);
    let (cut, passing) = doc.read_with(&opened.cx, |document, _| {
        let values = document.data.table.columns()[parallax].values();
        let mut first: Vec<f64> = (0..10).map(|row| values[row]).collect();
        first.sort_by(f64::total_cmp);
        let cut = first[5];

        let passing: Vec<usize> = (0..10).filter(|&row| values[row] > cut).collect();
        (cut, passing)
    });
    assert!(
        !passing.is_empty() && passing.len() < 10,
        "the filter keeps some of the ten rows"
    );

    doc.update(&mut opened.cx, |document, cx| {
        document
            .set_filter(&format!("parallax > {cut}"), cx)
            .expect("a valid filter");
    });
    settle(&mut opened.cx);

    let (shown, selected, filtered) = read(&mut opened, |document| {
        let shown: Vec<usize> = document.saved[0].shown.rows().collect();
        (shown, document.selection.count(), document.filtered_rows())
    });
    assert_eq!(
        shown, passing,
        "a saved selection counts its rows that pass"
    );
    assert_eq!(
        selected,
        passing.len(),
        "the current selection counts its rows that pass"
    );
    assert!(filtered < ROWS, "both are counted over the rows that pass");
    assert_eq!(
        saved(&mut opened)[0].1.len(),
        10,
        "the saved selection keeps the rows the filter hides"
    );
}

#[gpui::test]
fn a_selection_becomes_a_new_table_with_its_calculated_columns(cx: &mut TestAppContext) {
    let mut opened = open(cx);
    let doc = document(&mut opened);

    doc.update(&mut opened.cx, |document, cx| {
        document
            .add_column(
                Calculated {
                    name: "parallax_over_error".into(),
                    unit: None,
                    text: "parallax / parallax_error".into(),
                },
                cx,
            )
            .expect("a valid column");
    });
    settle(&mut opened.cx);

    pick_rows(&mut opened, 1.0, 3.0);
    save(&mut opened, "Cúmulo 1.5/2");
    let picked: Selection = selection(&mut opened);

    press(&mut opened, "export");
    press(&mut opened, "subset-selected");
    press(&mut opened, "create-table");

    let tables = opened
        .workspace
        .read_with(&opened.cx, |workspace, _| workspace.tables.len());
    assert_eq!(tables, 2, "the new table opens in the sidebar");

    let copy = document(&mut opened);
    let (name, file, rows, columns, values) = copy.read_with(&opened.cx, |document, _| {
        let table = &document.data.table;
        let ratio = table
            .column("parallax_over_error")
            .expect("the calculated column")
            .values()
            .into_owned();

        (
            document.data.name.clone(),
            document.data.file_name("seleccion", "fits"),
            table.rows(),
            table.columns().len(),
            ratio,
        )
    });
    let (source_file, source_columns, want) = doc.read_with(&opened.cx, |document, _| {
        let table = &document.data.table;
        let ratio = table
            .column("parallax_over_error")
            .expect("the calculated column")
            .values();

        (
            document.data.file_name("seleccion", "fits"),
            table.columns().len(),
            picked.rows().map(|row| ratio[row]).collect::<Vec<f64>>(),
        )
    });

    assert_eq!(
        name, "gaia-Cúmulo 1.5/2",
        "the table is named after the selection"
    );
    assert_eq!(
        source_file, "gaia-seleccion.fits",
        "a file's export is named after it without its extension"
    );
    assert_eq!(
        file, "gaia-Cúmulo 1.5_2-seleccion.fits",
        "the new table's export keeps its whole name, with a slash made safe"
    );
    assert_eq!(rows, 3, "the table holds the selected rows");
    assert_eq!(columns, source_columns, "every column comes along");
    let bits = |values: &[f64]| {
        values
            .iter()
            .map(|value| value.to_bits())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        bits(&values),
        bits(&want),
        "the calculated column keeps its values"
    );
}

#[gpui::test]
fn a_copy_of_a_saved_selection_the_filter_cuts_is_not_named_after_it(cx: &mut TestAppContext) {
    let mut opened = open(cx);
    let parallax = column(&mut opened, "parallax");

    pick_rows(&mut opened, 1.0, 3.0);
    save(&mut opened, "Cúmulo");

    let (cut, passing) = read(&mut opened, |document| {
        let values = document.data.table.columns()[parallax].values();
        let cut = (1..4).map(|row| values[row]).fold(f64::MAX, f64::min);
        let passing = (1..4).filter(|&row| values[row] > cut).count();
        (cut, passing)
    });
    assert_eq!(passing, 2, "the filter keeps two of the three saved rows");

    type_filter(&mut opened, &format!("parallax > {cut}"));
    press(&mut opened, "export");
    press(&mut opened, "subset-selected");
    press(&mut opened, "create-table");

    let copy = document(&mut opened);
    let (name, rows) = copy.read_with(&opened.cx, |document, _| {
        (document.data.name.clone(), document.data.table.rows())
    });
    assert_eq!(
        (name.as_str(), rows),
        ("gaia-seleccion", 2),
        "a copy of part of a saved selection keeps the generic name"
    );
}
