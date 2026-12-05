use skytable_core::select::Selection;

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
