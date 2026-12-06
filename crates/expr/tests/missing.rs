use skytable_expr::{Column, Columns, Condition, Number};

const PARALLAX: [f64; 4] = [2.0, f64::NAN, -1.0, f64::INFINITY];
const IDS: [i64; 4] = [7, -999, 3, 4];
const FLAGS: [bool; 4] = [true, true, false, true];

fn columns() -> Columns<'static> {
    let mut columns = Columns::new(4);
    columns.insert("parallax", Column::Real(&PARALLAX)).unwrap();
    columns
        .insert(
            "id",
            Column::Integer {
                values: &IDS,
                null: Some(-999),
            },
        )
        .unwrap();
    columns.insert("flag", Column::Logical(&FLAGS)).unwrap();
    columns
}

#[test]
fn numbers_are_missing_when_an_operand_or_result_is_undefined() {
    let columns = columns();
    let cases: [(&str, &str, [Option<f64>; 4]); 14] = [
        (
            "NaN and infinity are missing",
            "parallax",
            [Some(2.0), None, Some(-1.0), None],
        ),
        (
            "integer null",
            "id + 0",
            [Some(7.0), None, Some(3.0), Some(4.0)],
        ),
        (
            "log of a negative",
            "log10(parallax)",
            [Some(2f64.log10()), None, None, None],
        ),
        (
            "log of zero",
            "ln(parallax + 1)",
            [Some(3f64.ln()), None, None, None],
        ),
        (
            "division by zero",
            "1 / (parallax - 2)",
            [None, None, Some(-1.0 / 3.0), None],
        ),
        ("zero over zero", "0 / 0", [None; 4]),
        (
            "square root of a negative",
            "sqrt(parallax)",
            [Some(2f64.sqrt()), None, None, None],
        ),
        (
            "power of missing to zero",
            "pow(parallax, 0)",
            [Some(1.0), None, Some(1.0), None],
        ),
        (
            "power of one to missing",
            "1 ^ parallax",
            [Some(1.0), None, Some(1.0), None],
        ),
        (
            "min does not skip missing",
            "min(parallax, 5)",
            [Some(2.0), None, Some(-1.0), None],
        ),
        ("tangent at its pole", "tan(90)", [None; 4]),
        ("tangent at its other pole", "tan(-270 + 0 * id)", [None; 4]),
        (
            "overflow",
            "exp(parallax * 1000)",
            [None, None, Some(0.0), None],
        ),
        (
            "whole number beyond 128 bits",
            "170141183460469231731687303715884105728",
            [None; 4],
        ),
    ];

    for (name, text, want) in cases {
        let got = Number::parse(text, &columns).unwrap().evaluate();
        let got: Vec<Option<f64>> = got.iter().map(|v| (!v.is_nan()).then_some(*v)).collect();
        assert_eq!(got, want, "{name}: {text}");
    }
}

#[test]
fn missing_values_never_satisfy_a_condition() {
    let columns = columns();
    let cases = [
        ("comparison", "parallax > 0", [true, false, false, false]),
        (
            "negated comparison",
            "not parallax > 0",
            [false, false, true, false],
        ),
        (
            "double negation",
            "!!(parallax > 0)",
            [true, false, false, false],
        ),
        (
            "or with a true side",
            "parallax > 0 || flag",
            [true, true, false, true],
        ),
        (
            "or with a false side",
            "parallax > 0 || 1 > 2",
            [true, false, false, false],
        ),
        (
            "and with a false side",
            "not (parallax > 0 && 1 > 2)",
            [true, true, true, true],
        ),
        (
            "and with a true side",
            "not (parallax > 0 && 1 < 2)",
            [false, false, true, false],
        ),
        (
            "equality",
            "parallax == parallax",
            [true, false, true, false],
        ),
        ("inequality", "parallax != 5", [true, false, true, false]),
        ("integer null", "id >= 0", [true, false, true, true]),
        (
            "missing test",
            "missing(parallax)",
            [false, true, false, true],
        ),
        (
            "missing integer",
            "missing(id)",
            [false, true, false, false],
        ),
        (
            "missing condition",
            "missing(parallax > 0 || 1 > 2)",
            [false, true, false, true],
        ),
        (
            "present",
            "!missing(log10(parallax))",
            [true, false, false, false],
        ),
        (
            "whole number beyond 128 bits",
            "missing(170141183460469231731687303715884105728)",
            [true; 4],
        ),
    ];

    for (name, text, want) in cases {
        let got = Condition::parse(text, &columns).unwrap().evaluate();
        assert_eq!(got, want, "{name}: {text}");
    }
}
