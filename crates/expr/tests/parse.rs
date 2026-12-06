use skytable_expr::{Column, Columns, Condition, Expr, Number, Type, reference};

fn value(text: &str, columns: &Columns) -> f64 {
    let number = Number::parse(text, columns).unwrap_or_else(|e| panic!("{text}: {e}"));
    number.evaluate()[0]
}

fn holds(text: &str, columns: &Columns) -> bool {
    let condition = Condition::parse(text, columns).unwrap_or_else(|e| panic!("{text}: {e}"));
    condition.evaluate()[0]
}

#[test]
fn numbers_follow_precedence_and_associativity() {
    let columns = Columns::new(1);
    let cases = [
        ("product before sum", "1 + 2 * 3", 7.0),
        ("parentheses first", "(1 + 2) * 3", 9.0),
        ("subtraction from the left", "10 - 4 - 3", 3.0),
        ("division from the left", "12 / 3 / 2", 2.0),
        ("power from the right", "2 ^ 3 ^ 2", 512.0),
        ("power before negation", "-2 ^ 2", -4.0),
        ("negative exponent", "2 ^ -1", 0.5),
        ("power before product", "3 * 2 ^ 2", 12.0),
        ("double negation", "--3", 3.0),
        ("unary plus", "+3 - +1", 2.0),
        ("remainder is never negative", "-7 % 3", 2.0),
        ("remainder with product precedence", "1 + 7 % 4 * 2", 7.0),
        ("remainder stays below the divisor", "-1e-20 % 360", 0.0),
        ("decimal without integer part", ".5 + 1.", 1.5),
        ("exponent notation", "1.5e3 + 2E1 + 5e-1", 1520.5),
        ("whitespace is free", "  1+\t2\n", 3.0),
    ];

    for (name, text, want) in cases {
        assert_eq!(value(text, &columns), want, "{name}: {text}");
    }
}

#[test]
fn conditions_follow_precedence() {
    let columns = Columns::new(1);
    let cases = [
        ("and before or", "1 < 2 || 2 < 1 && 2 < 1", true),
        ("parentheses group or", "(1 < 2 || 2 < 1) && 2 < 1", false),
        ("not before and", "not 2 < 1 and 1 < 2", true),
        ("not covers a comparison", "!1 + 1 > 1", false),
        ("keywords ignore case", "NOT 1 > 2 AND 1 < 2 Or 1 > 2", true),
        ("arithmetic before comparison", "1 + 1 == 2", true),
        ("single equals", "2 = 2", true),
        ("two not-equal spellings", "1 != 2 && 1 <> 2", true),
        (
            "less or equal",
            "2 <= 2 && 2 >= 2 && !(2 < 2) && !(2 > 2)",
            true,
        ),
    ];

    for (name, text, want) in cases {
        assert_eq!(holds(text, &columns), want, "{name}: {text}");
    }
}

#[test]
fn functions_work_in_degrees() {
    let columns = Columns::new(1);
    let cases = [
        ("log10", "log10(1000)", 3.0),
        ("ln", "ln(exp(2))", 2.0),
        ("sqrt", "sqrt(16)", 4.0),
        ("abs", "abs(-3)", 3.0),
        ("pow", "pow(2, 10)", 1024.0),
        ("sin", "sin(30)", 0.5),
        ("cos", "cos(60)", 0.5),
        ("tan", "tan(45)", 1.0),
        ("asin", "asin(0.5)", 30.0),
        ("acos", "acos(0.5)", 60.0),
        ("atan", "atan(1)", 45.0),
        ("atan2", "atan2(1, -1)", 135.0),
        ("hypot", "hypot(3, 4)", 5.0),
        ("min", "min(3, -2)", -2.0),
        ("max", "max(3, -2)", 3.0),
        ("floor", "floor(-1.5)", -2.0),
        ("ceil", "ceil(-1.5)", -1.0),
        ("round half away from zero", "round(2.5) + round(-2.5)", 0.0),
        ("names ignore case", "LOG10(100)", 2.0),
        ("nested calls", "sqrt(abs(-16)) + max(1, min(5, 2))", 6.0),
    ];

    for (name, text, want) in cases {
        let got = value(text, &columns);
        assert!((got - want).abs() < 1e-12, "{name}: {text} gave {got}");
    }
}

#[test]
fn quarter_turns_are_exact() {
    let columns = Columns::new(1);
    let cases = [
        ("sine of a half turn", "sin(180)", 0.0),
        ("sine of three quarters", "sin(-90)", -1.0),
        ("cosine of a quarter turn", "cos(90)", 0.0),
        ("cosine of minus a quarter", "cos(-270)", 0.0),
        ("cosine of a full turn", "cos(720)", 1.0),
        ("tangent of a half turn", "tan(180)", 0.0),
        ("tangent of a full turn", "tan(-360)", 0.0),
        ("angle of a half turn", "atan2(sin(180), cos(180))", 180.0),
        ("angle of a quarter turn", "atan2(0, cos(90))", 0.0),
    ];

    for (name, text, want) in cases {
        assert_eq!(value(text, &columns), want, "{name}: {text}");
    }
}

#[test]
fn columns_resolve_by_name() {
    let parallax = [2.0];
    let weird = [10.0];
    let quoted = [100.0];
    let upper = [1000.0];
    let lower = [10000.0];
    let max = [5.0];
    let mut columns = Columns::new(1);
    columns.insert("parallax", Column::Real(&parallax)).unwrap();
    columns.insert("flux (e-/s)", Column::Real(&weird)).unwrap();
    columns.insert("say \"hi\"", Column::Real(&quoted)).unwrap();
    columns.insert("Mag", Column::Real(&upper)).unwrap();
    columns.insert("mag", Column::Real(&lower)).unwrap();
    columns.insert("max", Column::Real(&max)).unwrap();

    let cases = [
        ("identifier", "parallax", 2.0),
        ("other case", "PARALLAX", 2.0),
        ("quoted name", "\"flux (e-/s)\" + 1", 11.0),
        ("doubled quote", "\"say \"\"hi\"\"\"", 100.0),
        ("quoted identifier", "\"parallax\"", 2.0),
        ("exact case wins", "Mag + mag", 11000.0),
        ("column named like a function", "max + max(1, 2)", 7.0),
    ];

    for (name, text, want) in cases {
        assert_eq!(value(text, &columns), want, "{name}: {text}");
    }
}

#[test]
fn references_parse_back_to_their_column() {
    let names = [
        ("identifier", "parallax", "parallax"),
        ("accented identifier", "año", "año"),
        ("leading underscore", "_flag", "_flag"),
        ("punctuation", "flux (e-/s)", "\"flux (e-/s)\""),
        ("embedded quote", "say \"hi\"", "\"say \"\"hi\"\"\""),
        ("keyword", "Not", "\"Not\""),
        ("leading digit", "2mass_j", "\"2mass_j\""),
    ];
    let values: Vec<[f64; 1]> = (0..names.len()).map(|i| [i as f64]).collect();

    let mut columns = Columns::new(1);
    for (&(_, column, _), value) in names.iter().zip(&values) {
        columns.insert(column, Column::Real(value)).unwrap();
    }

    for ((name, column, want), [value]) in names.iter().zip(&values) {
        let written = reference(column);

        assert_eq!(written, *want, "{name}");
        assert_eq!(self::value(&written, &columns), *value, "{name}: {written}");
    }
}

#[test]
fn parse_reports_the_result_type() {
    let flag = [true];
    let mut columns = Columns::new(1);
    columns.insert("flag", Column::Logical(&flag)).unwrap();

    let cases = [
        ("number", "1 + 2", Type::Number),
        ("comparison", "1 < 2", Type::Condition),
        ("logical column", "flag", Type::Condition),
        ("missing test", "missing(1)", Type::Condition),
    ];

    for (name, text, want) in cases {
        let expr = Expr::parse(text, &columns).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(expr.kind(), want, "{name}: {text}");
    }
}

#[test]
fn integer_columns_compare_exactly() {
    let ids = [9_007_199_254_740_992_i64, 9_007_199_254_740_993, -1];
    let unsigned = [u64::MAX, u64::MAX - 1, 0];
    let mut columns = Columns::new(3);
    columns
        .insert(
            "source_id",
            Column::Integer {
                values: &ids,
                null: Some(-1),
            },
        )
        .unwrap();
    columns
        .insert(
            "big",
            Column::Unsigned {
                values: &unsigned,
                null: Some(0),
            },
        )
        .unwrap();

    let cases = [
        (
            "equal to a large literal",
            "source_id == 9007199254740993",
            [false, true, false],
        ),
        (
            "unsigned above i64",
            "big > 18446744073709551614",
            [true, false, false],
        ),
        ("negative literal", "source_id > -5", [true, true, false]),
        (
            "two integer columns",
            "source_id < big",
            [true, true, false],
        ),
        (
            "constant integer arithmetic",
            "source_id == 9007199254740992 + 1",
            [false, true, false],
        ),
        (
            "integer column arithmetic",
            "-(source_id - 1) * 2 == -18014398509481984",
            [false, true, false],
        ),
        (
            "integer remainder",
            "source_id % 2 == 1",
            [false, true, false],
        ),
        (
            "integer overflow is missing",
            "missing(big * big)",
            [true, true, true],
        ),
        (
            "integer in range is present",
            "missing(big - 1)",
            [false, false, true],
        ),
    ];

    for (name, text, want) in cases {
        let mask = Condition::parse(text, &columns).unwrap().evaluate();
        assert_eq!(mask, want, "{name}: {text}");
    }

    let numbers = [
        (
            "integer difference",
            "source_id - 9007199254740992",
            [Some(0.0), Some(1.0), None],
        ),
        (
            "integer remainder",
            "source_id % 2",
            [Some(0.0), Some(1.0), None],
        ),
        (
            "integer negation",
            "-(source_id % 2)",
            [Some(0.0), Some(-1.0), None],
        ),
        ("integer overflow", "big * big", [None, None, None]),
    ];

    for (name, text, want) in numbers {
        let values = Number::parse(text, &columns).unwrap().evaluate();
        let got: Vec<Option<f64>> = values.iter().map(|v| (!v.is_nan()).then_some(*v)).collect();
        assert_eq!(got, want, "{name}: {text}");
    }
}

#[test]
fn zeros_have_no_sign() {
    let zero = [-0.0];
    let mut columns = Columns::new(1);
    columns.insert("x", Column::Real(&zero)).unwrap();

    let cases = [
        ("negative zero literal", "-0"),
        ("negative zero column", "x"),
        ("negated zero", "-x"),
        ("zero times a negative", "x * -1"),
        ("folded zero times a negative", "0 * -1"),
        ("small negative rounded", "round(-0.4)"),
        ("small negative ceiling", "ceil(-0.5)"),
        ("sine of a half turn", "sin(180)"),
        ("sine of minus a full turn", "sin(-360)"),
        ("cosine of a quarter turn", "cos(90)"),
        ("remainder of a negative zero", "x % 360"),
    ];

    for (name, text) in cases {
        let got = value(text, &columns);
        assert!(
            got == 0.0 && got.is_sign_positive(),
            "{name}: {text} gave {got}"
        );
    }
}

#[test]
fn evaluation_matches_row_by_row_across_chunks() {
    let rows = 10_007;
    let parallax: Vec<f64> = (0..rows).map(|i| (i % 97) as f64 - 10.0).collect();
    let mag: Vec<f64> = (0..rows).map(|i| 5.0 + (i % 13) as f64).collect();
    let mut columns = Columns::new(rows);
    columns.insert("parallax", Column::Real(&parallax)).unwrap();
    columns.insert("mag", Column::Real(&mag)).unwrap();

    let values = Number::parse("mag + 5 * log10(parallax) - 10", &columns)
        .unwrap()
        .evaluate();
    let mask = Condition::parse("parallax > 0 && mag < 10", &columns)
        .unwrap()
        .evaluate();

    assert_eq!(values.len(), rows);
    assert_eq!(mask.len(), rows);
    for row in 0..rows {
        let want = mag[row] + 5.0 * parallax[row].log10() - 10.0;
        let want = if want.is_finite() { want } else { f64::NAN };
        assert!(
            values[row] == want || (values[row].is_nan() && want.is_nan()),
            "row {row}: {} != {want}",
            values[row]
        );
        assert_eq!(
            mask[row],
            parallax[row] > 0.0 && mag[row] < 10.0,
            "row {row}"
        );
    }
}

#[test]
fn empty_tables_evaluate_to_nothing() {
    let columns = Columns::new(0);

    assert!(
        Number::parse("1 + 1", &columns)
            .unwrap()
            .evaluate()
            .is_empty()
    );
    assert!(
        Condition::parse("1 < 2", &columns)
            .unwrap()
            .evaluate()
            .is_empty()
    );
}
