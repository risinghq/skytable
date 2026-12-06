use skytable_expr::{Column, Columns, ColumnsError, Condition, ErrorKind, Expr, Number, Type};

const VALUES: [f64; 1] = [1.0];
const FLAGS: [bool; 1] = [true];

fn columns() -> Columns<'static> {
    let mut columns = Columns::new(1);
    columns.insert("parallax", Column::Real(&VALUES)).unwrap();
    columns.insert("Gmag", Column::Real(&VALUES)).unwrap();
    columns.insert("GMAG", Column::Real(&VALUES)).unwrap();
    columns.insert("flag", Column::Logical(&FLAGS)).unwrap();
    columns
}

#[test]
fn errors_name_their_kind_and_place() {
    let columns = columns();
    let cases = [
        ("empty", "   ", ErrorKind::Empty, 0..3),
        (
            "stray character",
            "parallax # 2",
            ErrorKind::UnexpectedCharacter('#'),
            9..10,
        ),
        (
            "single ampersand",
            "flag & flag",
            ErrorKind::UnexpectedCharacter('&'),
            5..6,
        ),
        (
            "exponent without digits",
            "1e+ 2",
            ErrorKind::InvalidNumber,
            0..3,
        ),
        (
            "number too large",
            "1 + 1e999",
            ErrorKind::InvalidNumber,
            4..9,
        ),
        (
            "unclosed quote",
            "1 + \"flux",
            ErrorKind::UnclosedQuote,
            4..9,
        ),
        ("empty quoted name", "\"\" + 1", ErrorKind::EmptyName, 0..2),
        (
            "missing right operand",
            "parallax +",
            ErrorKind::ExpectedOperand,
            10..10,
        ),
        (
            "operator as operand",
            "parallax * / 2",
            ErrorKind::ExpectedOperand,
            11..12,
        ),
        (
            "keyword as operand",
            "and > 1",
            ErrorKind::ExpectedOperand,
            0..3,
        ),
        (
            "two operands in a row",
            "parallax 2",
            ErrorKind::ExpectedOperator,
            9..10,
        ),
        (
            "comma outside a call",
            "1, 2",
            ErrorKind::ExpectedOperator,
            1..2,
        ),
        (
            "unclosed parenthesis",
            "2 * (1 + parallax",
            ErrorKind::UnclosedParenthesis,
            4..5,
        ),
        (
            "unclosed call",
            "sqrt(parallax",
            ErrorKind::UnclosedParenthesis,
            4..5,
        ),
        (
            "extra in parentheses",
            "(1 2)",
            ErrorKind::ExpectedOperator,
            3..4,
        ),
        (
            "unmatched parenthesis",
            "parallax)",
            ErrorKind::UnmatchedParenthesis,
            8..9,
        ),
        (
            "unknown column",
            "1 + paralax",
            ErrorKind::UnknownColumn("paralax".into()),
            4..11,
        ),
        (
            "unknown quoted column",
            "\"bp rp\" > 1",
            ErrorKind::UnknownColumn("bp rp".into()),
            0..7,
        ),
        (
            "ambiguous column",
            "gmag",
            ErrorKind::AmbiguousColumn {
                name: "gmag".into(),
                matches: vec!["Gmag".into(), "GMAG".into()],
            },
            0..4,
        ),
        (
            "unknown function",
            "2 * log(parallax)",
            ErrorKind::UnknownFunction("log".into()),
            4..7,
        ),
        (
            "too many arguments",
            "1 + sqrt(1, 2)",
            ErrorKind::ArgumentCount {
                function: "sqrt".into(),
                expected: 1,
                found: 2,
            },
            4..14,
        ),
        (
            "too few arguments",
            "atan2(1)",
            ErrorKind::ArgumentCount {
                function: "atan2".into(),
                expected: 2,
                found: 1,
            },
            0..8,
        ),
        (
            "condition in arithmetic",
            "1 + (parallax > 0)",
            ErrorKind::TypeMismatch {
                expected: Type::Number,
                found: Type::Condition,
            },
            4..18,
        ),
        (
            "number in logic",
            "flag && parallax * 2",
            ErrorKind::TypeMismatch {
                expected: Type::Condition,
                found: Type::Number,
            },
            8..20,
        ),
        (
            "chained comparison",
            "0 < parallax < 2",
            ErrorKind::TypeMismatch {
                expected: Type::Number,
                found: Type::Condition,
            },
            0..12,
        ),
        (
            "logical column in a function",
            "abs(flag)",
            ErrorKind::TypeMismatch {
                expected: Type::Number,
                found: Type::Condition,
            },
            4..8,
        ),
        (
            "unary plus on a condition",
            "+flag",
            ErrorKind::TypeMismatch {
                expected: Type::Number,
                found: Type::Condition,
            },
            1..5,
        ),
        (
            "multibyte text before the error",
            "\"π\" + é?",
            ErrorKind::UnexpectedCharacter('?'),
            9..10,
        ),
    ];

    for (name, text, kind, span) in cases {
        let error = Expr::parse(text, &columns).expect_err(name);
        assert_eq!((error.kind, error.span), (kind, span), "{name}: {text}");
    }
}

#[test]
fn a_parse_for_one_type_rejects_the_other() {
    let columns = columns();

    let number = Number::parse(" flag ", &columns).expect_err("a condition");
    let condition = Condition::parse("(parallax + 1)", &columns).expect_err("a number");

    assert_eq!(
        (number.kind, number.span),
        (
            ErrorKind::TypeMismatch {
                expected: Type::Number,
                found: Type::Condition
            },
            1..5
        )
    );
    assert_eq!(
        (condition.kind, condition.span),
        (
            ErrorKind::TypeMismatch {
                expected: Type::Condition,
                found: Type::Number
            },
            0..14
        )
    );
}

#[test]
fn columns_must_match_the_table() {
    let short = [1.0];
    let long = [1.0, 2.0];
    let mut columns = Columns::new(2);
    columns.insert("a", Column::Real(&long)).unwrap();

    let cases = [
        (
            "wrong length",
            "b",
            Column::Real(&short),
            ColumnsError::Length {
                name: "b".into(),
                found: 1,
                rows: 2,
            },
        ),
        (
            "same name twice",
            "a",
            Column::Real(&long),
            ColumnsError::Duplicate("a".into()),
        ),
    ];

    for (name, column_name, column, want) in cases {
        assert_eq!(columns.insert(column_name, column), Err(want), "{name}");
    }
}

#[test]
fn nesting_stops_at_fifty_levels() {
    let columns = columns();
    let cases = [
        (
            "parentheses",
            format!("{}1{}", "(".repeat(50), ")".repeat(50)),
            format!("{}1{}", "(".repeat(51), ")".repeat(51)),
            50..51,
        ),
        (
            "signs",
            format!("{}1", "-".repeat(50)),
            format!("{}1", "-".repeat(51)),
            50..51,
        ),
        (
            "negations",
            format!("{}flag", "!".repeat(49)),
            format!("{}flag", "!".repeat(50)),
            0..54,
        ),
        (
            "calls",
            format!("{}parallax{}", "abs(".repeat(49), ")".repeat(49)),
            format!("{}parallax{}", "abs(".repeat(50), ")".repeat(50)),
            0..258,
        ),
        (
            "power",
            format!("parallax{}", "^parallax".repeat(49)),
            format!("parallax{}", "^parallax".repeat(50)),
            0..458,
        ),
        ("far too deep", "1".into(), "(".repeat(100_000), 50..51),
    ];

    for (name, deepest, too_deep, span) in cases {
        match Expr::parse(&deepest, &columns).unwrap_or_else(|e| panic!("{name}: {e}")) {
            Expr::Number(number) => assert_eq!(number.evaluate().len(), 1, "{name}"),
            Expr::Condition(condition) => assert_eq!(condition.evaluate().len(), 1, "{name}"),
        }

        let error = Expr::parse(&too_deep, &columns).expect_err(name);
        assert_eq!(
            (error.kind, error.span),
            (ErrorKind::TooDeep { limit: 50 }, span),
            "{name}"
        );
    }
}

#[test]
fn flat_chains_do_not_count_as_nesting() {
    let rows = 300;
    let x: Vec<f64> = (0..rows).map(|i| i as f64).collect();
    let mut columns = Columns::new(rows);
    columns.insert("x", Column::Real(&x)).unwrap();

    let any: Vec<String> = (0..200).map(|i| format!("x == {i}")).collect();
    let mask = Condition::parse(&any.join(" || "), &columns)
        .unwrap()
        .evaluate();
    let want: Vec<bool> = (0..rows).map(|i| i < 200).collect();
    assert_eq!(mask, want, "200 comparisons joined by ||");

    let all: Vec<String> = (0..200).map(|i| format!("x != {i}")).collect();
    let mask = Condition::parse(&all.join(" && "), &columns)
        .unwrap()
        .evaluate();
    let want: Vec<bool> = (0..rows).map(|i| i >= 200).collect();
    assert_eq!(mask, want, "200 comparisons joined by &&");

    let sum = Number::parse(&vec!["x"; 200].join(" + "), &columns)
        .unwrap()
        .evaluate();
    let want: Vec<f64> = x.iter().map(|v| v * 200.0).collect();
    assert_eq!(sum, want, "a sum of 200 columns");

    let product = Number::parse(&vec!["1"; 200].join(" * "), &columns)
        .unwrap()
        .evaluate();
    assert_eq!(product, vec![1.0; rows], "a product of 200 numbers");
}
