use std::io::ErrorKind;

use skytable_core::fits::ReadError;

const GROUP_SEPARATOR: char = '\u{a0}';

pub fn count(n: usize) -> String {
    let digits = n.to_string();

    if digits.len() <= 4 {
        return digits;
    }

    let mut grouped = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push(GROUP_SEPARATOR);
        }
        grouped.push(digit);
    }

    grouped
}

pub fn rows(rows: usize) -> String {
    match rows {
        1 => "1 fila".into(),
        n => format!("{} filas", count(n)),
    }
}

pub fn selected(selected: usize, total: usize) -> String {
    match selected {
        1 => format!("1 de {} seleccionada", rows(total)),
        n => format!("{} de {} seleccionadas", count(n), rows(total)),
    }
}

pub fn read_error(name: &str, error: &ReadError) -> String {
    let reason = match error {
        ReadError::Io(e) if e.kind() == ErrorKind::NotFound => "el archivo no existe".into(),
        ReadError::Io(e) if e.kind() == ErrorKind::PermissionDenied => {
            "no hay permiso para leer el archivo".into()
        }
        ReadError::Io(_) => "no se pudo leer el archivo".into(),
        ReadError::Fits(_) => "no es un archivo FITS válido".into(),
        ReadError::NoTable => "el archivo no contiene una tabla binaria".into(),
        ReadError::TooLarge { .. } => {
            "la cabecera describe más filas de las que contiene el archivo".into()
        }
        ReadError::TooManyColumns { .. } => {
            "la cabecera describe más de 999 columnas, el máximo de FITS".into()
        }
        ReadError::Short { name, .. } => format!("la columna {name} está incompleta"),
    };

    format!("No se pudo abrir {name}: {reason}.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_digits_the_spanish_way() {
        let cases = [
            ("single digit", 7, "7"),
            ("four digits stay together", 7149, "7149"),
            ("five digits", 50_000, "50\u{a0}000"),
            ("seven digits", 1_000_000, "1\u{a0}000\u{a0}000"),
            ("six digits", 144_275, "144\u{a0}275"),
        ];

        for (name, n, want) in cases {
            assert_eq!(count(n), want, "{name}");
        }
    }
}
