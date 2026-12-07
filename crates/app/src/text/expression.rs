use std::ops::Range;

use skytable_expr::{Error, ErrorKind, Type};

use crate::document::{Dependent, Problem};

pub const FILTER: &str = "Filtro";
pub const CONDITION: &str = "Condición";
pub const FILTER_HINT: &str = "Una condición sobre las columnas, como parallax > 0 && parallax_over_error > 10. Déjelo vacío para ver todas las filas.";
pub const APPLY_FILTER: &str = "Aplicar filtro";
pub const FILTER_ON: &str = "Filtro activo";
pub const FILTER_OFF_HINT: &str = "Aplique un filtro antes de activarlo";
pub const FILTERING: &str = "Filtrando…";

pub const CALCULATED: &str = "Columnas calculadas";
pub const NO_CALCULATED: &str = "Calcule una columna a partir de otras. Se usa como cualquier columna: en la tabla, los gráficos, el histograma, la ordenación y otras expresiones.";
pub const NEW_COLUMN: &str = "Nueva columna";
pub const EDIT: &str = "Editar";
pub const COLUMN_NAME: &str = "Nombre";
pub const COLUMN_UNIT: &str = "Unidad (opcional)";
pub const COLUMN_EXPRESSION: &str = "Expresión";
pub const COLUMN_HINT: &str = "Un número por fila, como phot_g_mean_mag + 5 * log10(parallax) - 10. Los ángulos de sin, cos y tan van en grados.";
pub const ADD_COLUMN: &str = "Añadir columna";
pub const SAVE_COLUMN: &str = "Guardar cambios";
pub const CANCEL_EDIT: &str = "Cancelar";
pub const CALCULATING: &str = "Calculando…";
pub const EXPRESSIONS: &str = "Expresiones";
pub const CLOSE_EXPRESSIONS: &str = "Cerrar expresiones";
pub const SUGGESTIONS: &str = "Columnas que coinciden";

pub fn passing(passed: usize, total: usize) -> String {
    match passed {
        1 => format!("1 de {} cumple el filtro.", super::rows(total)),
        n => format!(
            "{} de {} cumplen el filtro.",
            super::count(n),
            super::rows(total)
        ),
    }
}

pub fn shown(shown: usize, total: usize) -> String {
    format!("{} de {}", super::count(shown), super::rows(total))
}

pub fn edit_column(name: &str) -> String {
    format!("Editar «{name}»")
}

pub fn delete_column(name: &str) -> String {
    format!("Eliminar «{name}»")
}

pub fn editing(name: &str) -> String {
    format!("Editando «{name}»")
}

pub fn problem(text: &str, problem: &Problem, wanted: Type) -> String {
    match problem {
        Problem::Busy => "Espere a que terminen los cálculos y vuelva a intentarlo.".into(),
        Problem::EmptyName => "Error: escriba un nombre para la columna.".into(),
        Problem::TakenName(name) => {
            format!("Error: ya hay una columna «{name}». Elija otro nombre.")
        }
        Problem::Expression(error) => self::error(text, error, wanted),
        Problem::Breaks(Dependent::Column(name), _) => {
            format!("Error: la columna «{name}» usa esta columna. Cambie o elimine «{name}» antes.")
        }
        Problem::Breaks(Dependent::Filter, _) => {
            "Error: el filtro usa esta columna. Cambie o quite el filtro antes.".into()
        }
    }
}

pub fn error(text: &str, error: &Error, wanted: Type) -> String {
    let at = place(text, &error.span);

    let reason = match &error.kind {
        ErrorKind::Empty => "escriba una expresión.".into(),
        ErrorKind::TooDeep { limit } => {
            format!("la expresión anida más de {limit} niveles. Simplifíquela.")
        }
        ErrorKind::UnexpectedCharacter(character) => format!(
            "el carácter «{character}» {at} no es válido. Bórrelo, o escriba entre comillas dobles el nombre de columna que lo contiene."
        ),
        ErrorKind::InvalidNumber => {
            format!("el número {at} no es válido. Escríbalo como 12, 0.5 o 1.5e-3.")
        }
        ErrorKind::UnclosedQuote => {
            format!("falta la comilla que cierra el nombre que empieza {at}.")
        }
        ErrorKind::EmptyName => {
            format!("las comillas {at} están vacías. Escriba entre ellas el nombre de una columna.")
        }
        ErrorKind::ExpectedOperand => {
            format!("falta un número, una columna o una función {at}.")
        }
        ErrorKind::ExpectedOperator => {
            format!("falta un operador, como + o >, {at}.")
        }
        ErrorKind::UnclosedParenthesis => {
            format!("el paréntesis que se abre {at} no se cierra. Añada «)».")
        }
        ErrorKind::UnmatchedParenthesis => {
            format!("el paréntesis {at} cierra sin haberse abierto. Bórrelo o añada «(» antes.")
        }
        ErrorKind::UnknownColumn(name) => {
            format!("no hay ninguna columna «{name}» ({at}). Elija una de la lista.")
        }
        ErrorKind::AmbiguousColumn { name, matches } => format!(
            "«{name}» ({at}) puede ser {}. Escriba el nombre exacto.",
            choices(matches)
        ),
        ErrorKind::UnknownFunction(name) => format!(
            "no existe la función «{name}» ({at}). Use, por ejemplo, log10, ln, sqrt, abs o pow."
        ),
        ErrorKind::ArgumentCount {
            function,
            expected,
            found,
        } => {
            let count = format!(
                "{function} necesita {} y recibe {found} ({at}).",
                arguments(*expected)
            );
            match skytable_expr::function(function) {
                Some(signature) => format!("{count} Se escribe {signature}."),
                None => count,
            }
        }
        ErrorKind::TypeMismatch { expected, .. } => {
            mismatch(text, &error.span, *expected, wanted, &at)
        }
    };

    format!("Error: {reason}")
}

fn mismatch(text: &str, span: &Range<usize>, expected: Type, wanted: Type, at: &str) -> String {
    let whole = span.start == 0 && span.end >= text.trim_end().len();

    match (expected, whole && expected == wanted) {
        (Type::Condition, true) => {
            "el filtro necesita una condición, como «parallax > 0», no un número.".into()
        }
        (Type::Number, true) => {
            "una columna calculada necesita un número, como «parallax / parallax_error», no una condición.".into()
        }
        (Type::Condition, false) => {
            format!("aquí hace falta una condición, como «parallax > 0», no un número ({at}).")
        }
        (Type::Number, false) => format!("aquí hace falta un número, no una condición ({at})."),
    }
}

fn place(text: &str, span: &Range<usize>) -> String {
    let start = span.start.min(text.len());

    if text[start..].trim().is_empty() {
        return "al final".into();
    }

    let character = text[..start].chars().count() + 1;
    format!("en el carácter {character}")
}

fn arguments(count: usize) -> String {
    match count {
        1 => "1 argumento".into(),
        n => format!("{n} argumentos"),
    }
}

fn choices(names: &[String]) -> String {
    let quoted: Vec<String> = names.iter().map(|name| format!("«{name}»")).collect();

    match quoted.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} o {last}", rest.join(", ")),
        _ => quoted.concat(),
    }
}
