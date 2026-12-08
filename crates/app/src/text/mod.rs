mod archive;
mod crossmatch;
mod export;
mod expression;
mod selection;

use std::io::ErrorKind;

use skytable_core::fits::ReadError;
use skytable_core::plot::{Axes, Diagram, diagram};
use skytable_core::table::Table;

use crate::document::Which;

pub use archive::*;
pub use crossmatch::*;
pub use export::*;
pub use expression::*;
pub use selection::*;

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

pub fn plot_title(table: &Table, axes: Axes) -> String {
    let x = &table.columns()[axes.x.column];
    let y = &table.columns()[axes.y.column];

    match diagram(x, y) {
        Diagram::ColourMagnitude => "Diagrama color-magnitud".into(),
        Diagram::Sky => "Posición en el cielo".into(),
        Diagram::Scatter => format!("{} frente a {}", y.name, x.name),
    }
}

pub fn plot_name(index: usize) -> String {
    format!("Gráfico {}", index + 1)
}

pub fn histogram_title(column: &str) -> String {
    format!("Histograma de {column}")
}

pub fn missing_rows(missing: usize, selected: Option<usize>) -> Vec<String> {
    let rows = match missing {
        0 => "Ninguna fila sin valor".to_string(),
        1 => "1 fila sin valor".to_string(),
        n => format!("{} filas sin valor", count(n)),
    };
    let short = format!("{} sin valor", count(missing));

    match selected {
        Some(selected) if missing > 0 => {
            let full = format!("{rows}, {} en la selección", count(selected));
            vec![full, rows, short]
        }
        _ => vec![rows, short],
    }
}

pub fn sort_hint(column: &str) -> String {
    format!("Ordenar por {column}")
}

pub fn column_choice(axis: &str, column: &str) -> String {
    format!("{axis}: {column}. Elegir otra columna")
}

pub fn axis_letter(which: Which) -> &'static str {
    match which {
        Which::X => "X",
        Which::Y => "Y",
    }
}

pub fn range_bound(bound: &str, which: Which) -> String {
    format!("{bound} de {}", axis_letter(which))
}

pub fn range_error(which: Which, error: &str) -> String {
    format!("{}: {error}", axis_letter(which))
}

pub fn fit_summary(mean: f64, sigma: f64) -> String {
    let decimals = (2 - sigma.log10().floor() as i32).clamp(0, 12) as usize;

    format!("μ = {mean:.decimals$} · σ = {sigma:.decimals$}")
}

pub fn invert(axis: &str) -> String {
    format!("Invertir el {}", axis.to_lowercase())
}

pub fn close_table(name: &str) -> String {
    format!("Cerrar {name}")
}

pub fn loading(name: &str) -> String {
    format!("Cargando {name}…")
}

pub fn row_label(row: usize) -> String {
    format!("Fila {}", count(row + 1))
}

pub fn read_error(name: &str, error: &ReadError) -> String {
    let reason = match error {
        ReadError::Io(e) if e.kind() == ErrorKind::NotFound => "el archivo no existe".into(),
        ReadError::Io(e) if e.kind() == ErrorKind::PermissionDenied => {
            "no hay permiso para leer el archivo".into()
        }
        ReadError::Io(_) => "no se pudo leer el archivo".into(),
        ReadError::Fits(_) => "no es un archivo FITS válido".into(),
        ReadError::NoTable => "el archivo no contiene una tabla".into(),
        ReadError::VoTable(_) => "no es un archivo VOTable válido".into(),
        ReadError::Serialization(form) => {
            format!("el VOTable guarda sus filas como {form}, y solo se lee TABLEDATA")
        }
        ReadError::Ecsv(_) => "no es un archivo ECSV válido".into(),
        ReadError::Ragged { line } => {
            format!("la línea {line} no tiene tantos campos como el encabezado")
        }
        ReadError::NoNumbers => "no tiene ninguna columna numérica".into(),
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

pub const OPEN: &str = "Abrir archivo…";
pub const OPEN_TITLE: &str = "Abrir una tabla";
pub const TABLE_FILTER: &str = "Tablas FITS, VOTable y CSV";
pub const ALL_FILTER: &str = "Todos los archivos";
pub const START: &str =
    "Abra una tabla FITS, VOTable o CSV o consulte el archivo de Gaia para empezar.";
pub const HINT: &str = "Dibuje un lazo en un gráfico, arrastre un intervalo en el histograma o pulse filas de la tabla para seleccionar";

pub const DISMISS: &str = "Cerrar aviso";
pub const RESIZE: &str = "Arrastre para cambiar el tamaño";
pub const SIDEBAR: &str = "Tablas y selecciones";
pub const TOOLBAR: &str = "Barra de herramientas";

pub const TABLES: &str = "Tablas";
pub const NO_TABLES: &str = "Ninguna tabla abierta.";
pub const PLOTS: &str = "Gráficos";
pub const PLOT_SETTINGS: &str = "Ajustes de gráficos";
pub const CLOSE_SETTINGS: &str = "Cerrar ajustes";

pub const TRUNCATED_TITLE: &str = "Resultado truncado.";
pub const TRUNCATED: &str = "La consulta llegó a su límite de filas, así que faltan filas. La forma del cielo no es representativa de la región consultada.";

pub const ZOOM_IN: &str = "Acercar";
pub const ZOOM_OUT: &str = "Alejar";
pub const FULL_VIEW: &str = "Vista completa";
pub const ZOOM_TOOL: &str = "Zoom";
pub const ZOOM_TOOL_HELP: &str = "Con Zoom activo, arrastre un rectángulo para acercarse a él. Sin Zoom, arrastre con Mayús pulsada.";
pub const PLOT_HELP: &str = "Arrastre con el botón izquierdo para dibujar un lazo, con Mayús para acercarse a un rectángulo y con el derecho para desplazar. Use la rueda para acercar y haga doble clic para ver todas las filas.";
pub const NO_PLOT: &str = "La tabla no tiene columnas numéricas para dibujar.";

pub const AXIS_X: &str = "Eje X";
pub const AXIS_Y: &str = "Eje Y";
pub const RESTORE_AXES: &str = "Restablecer ejes";

pub const PROJECTION: &str = "Proyección";
pub const PROJECTION_HINT: &str = "Dibuja el cielo entero en una elipse con una malla cada 30°. Las selecciones y el zoom actúan sobre la elipse.";

pub fn projection(projection: skytable_core::plot::Projection) -> &'static str {
    use skytable_core::plot::Projection;

    match projection {
        Projection::Plane => "Plana",
        Projection::Mollweide => "Mollweide",
        Projection::Aitoff => "Aitoff",
    }
}

pub const NONE: &str = "Ninguna";
pub const DEPTH: &str = "Profundidad (3-D)";
pub const DEPTH_HINT: &str = "Con una tercera columna el gráfico muestra un cubo que se puede girar. Cada eje se escala a su rango, y las selecciones y el zoom actúan sobre la vista girada.";
pub const TURN: &str = "Girar";
pub const TURN_LEFT: &str = "Girar a la izquierda";
pub const TURN_RIGHT: &str = "Girar a la derecha";
pub const TURN_UP: &str = "Inclinar hacia arriba";
pub const TURN_DOWN: &str = "Inclinar hacia abajo";
pub const ARROWS: &str = "Flechas";
pub const ARROWS_HINT: &str = "Dibuja flechas con las componentes de dos columnas, como el movimiento propio. Donde las filas se amontonan se dibuja una; al acercar salen más. La longitud es relativa a la flecha típica. Solo en gráficos planos.";
pub const ARROW_X: &str = "Componente X";
pub const ARROW_Y: &str = "Componente Y";

pub fn turn_angles(yaw: i32, pitch: i32) -> String {
    format!("Giro {yaw}°, inclinación {pitch}°")
}

pub fn optional_choice(label: &str, column: Option<&str>) -> String {
    format!("{label}: {}. Elegir otra columna", column.unwrap_or(NONE))
}

pub const HISTOGRAM: &str = "Histograma";
pub const HISTOGRAM_HELP: &str = "Arrastre con el botón izquierdo para seleccionar un intervalo, con Mayús para acercarse a él y con el derecho para desplazar. Use la rueda para acercar y haga doble clic para ver todas las filas.";
pub const COUNT_AXIS: &str = "Filas";
pub const NORMAL_AXIS: &str = "Fracción del máximo";
pub const NORMALISE: &str = "Normalizar";
pub const FIT: &str = "Ajuste gaussiano";
pub const FIT_METHOD: &str = "Mínimos cuadrados sobre los recuentos de los intervalos visibles.";
pub const FIT_METHOD_SELECTED: &str =
    "Mínimos cuadrados sobre los recuentos de la selección en los intervalos visibles.";
pub const NO_FIT: &str = "Sin ajuste: hacen falta tres intervalos con filas";

pub const AXIS_RANGE: &str = "Rango de los ejes";
pub const LOWEST: &str = "Mínimo";
pub const HIGHEST: &str = "Máximo";
pub const RANGE_HINT: &str = "La primera vista va del percentil 0,1 al 99,9; Vista completa lo muestra todo. Pulse Intro para aplicar.";
pub const RANGE_NOT_NUMBER: &str = "Escriba un número, como 12.5 o -3e4.";
pub const RANGE_ORDER: &str = "El mínimo debe ser menor que el máximo.";
pub const AUTOSCALE: &str = "Escala automática";
pub const ALL_ROWS: &str = "Todas";
pub const BINS: &str = "Intervalos";
pub const FEWER_BINS: &str = "Menos intervalos";
pub const MORE_BINS: &str = "Más intervalos";
pub const LOG_COUNTS: &str = "Recuento en escala logarítmica";
pub const RESTORE_HISTOGRAM: &str = "Restablecer histograma";

pub const TABLE_LABEL: &str = "Filas de la tabla";
pub const SCROLL_ROWS: &str = "Desplazar las filas";
pub const SCROLL_COLUMNS: &str = "Desplazar las columnas";
pub const ROW_NUMBER: &str = "Fila";
pub const MISSING: &str = "—";
pub const MISSING_LABEL: &str = "sin valor";

pub const COLUMNS: &str = "Columnas";
pub const COLUMN: &str = "Columna";
pub const UNIT: &str = "Unidad";
pub const MIN: &str = "Mín.";
pub const MAX: &str = "Máx.";
pub const MEAN: &str = "Media";
pub const MEDIAN: &str = "Mediana";
pub const STD_DEV: &str = "Desv. típ.";
pub const MISSING_COUNT: &str = "Vacíos";
pub const COMPUTING: &str = "calculando…";

#[cfg(test)]
mod tests {
    use skytable_core::plot::Axis;
    use skytable_core::table::{Column, Data, Precision};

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

    #[test]
    fn titles_a_plot_by_its_pair_of_columns() {
        let names = ["ra", "dec", "parallax", "bp_rp", "phot_g_mean_mag"];
        let columns = names
            .iter()
            .map(|name| Column {
                name: name.to_string(),
                unit: None,
                data: Data::Real {
                    values: vec![1.0],
                    precision: Precision::Double,
                },
            })
            .collect();
        let table = Table::new(1, columns).expect("a one-row table");

        let cases = [
            ("the sky", "ra", "dec", "Posición en el cielo"),
            (
                "a longitude against another column",
                "ra",
                "parallax",
                "parallax frente a ra",
            ),
            (
                "colour against magnitude",
                "bp_rp",
                "phot_g_mean_mag",
                "Diagrama color-magnitud",
            ),
            ("any other pair", "parallax", "dec", "dec frente a parallax"),
        ];

        for (name, x, y, want) in cases {
            let axis = |column: &str| Axis {
                column: table.position(column).expect("the column"),
                inverted: false,
            };
            let axes = Axes {
                x: axis(x),
                y: axis(y),
            };

            assert_eq!(plot_title(&table, axes), want, "{name}");
        }
    }
}
