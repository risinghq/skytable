use skytable_core::select::{Interval, Selection};

#[test]
fn edits_a_selection_by_row() {
    let picked = Selection::from_rows(5, [1, 3, 9]);
    let empty = Selection::default();

    let cases = [
        (
            "from rows, ignoring rows past the end",
            picked.clone(),
            vec![1, 3],
        ),
        ("toggle a row on", picked.toggled(5, 0), vec![0, 1, 3]),
        ("toggle a row off", picked.toggled(5, 3), vec![1]),
        ("toggle on an empty selection", empty.toggled(5, 4), vec![4]),
        (
            "intersect with another selection",
            picked.intersection(&Selection::from_rows(5, [0, 3, 4])),
            vec![3],
        ),
        (
            "intersect with an empty selection",
            picked.intersection(&empty),
            vec![],
        ),
    ];

    for (name, selection, want) in cases {
        assert_eq!(selection.rows().collect::<Vec<_>>(), want, "{name}");
        assert_eq!(selection.count(), want.len(), "{name}: count");
        assert!(
            (0..5).all(|row| selection.contains(row) == want.contains(&row)),
            "{name}: contains"
        );
    }

    assert!(!empty.contains(2), "an empty selection holds no row");
}

#[test]
fn selects_rows_in_an_interval() {
    let values = [0.0, 0.5, 1.0, f64::NAN, 2.0, -1.0];

    let cases = [
        ("both ends are inside", 0.5, 2.0, vec![1, 2, 4]),
        ("a leftward drag selects the same", 2.0, 0.5, vec![1, 2, 4]),
        ("an interval with no rows", 3.0, 4.0, vec![]),
    ];

    for (name, from, to, want) in cases {
        let interval = Interval::new(from, to).expect("a valid interval");

        assert_eq!(
            interval.select(&values).rows().collect::<Vec<_>>(),
            want,
            "{name}"
        );
    }

    let empty = [("no width", 1.0, 1.0), ("a missing end", f64::NAN, 1.0)];
    for (name, from, to) in empty {
        assert!(Interval::new(from, to).is_none(), "{name}");
    }
}
