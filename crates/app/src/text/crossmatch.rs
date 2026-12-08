use skytable_core::table::TableError;
use skytable_xmatch::{Error, Mode};

use super::{count, rows};

pub const CROSSMATCH: &str = "Cruce";
pub const CROSSMATCH_TITLE: &str = "Cruce por posición";
pub const CLOSE_CROSSMATCH: &str = "Cerrar el cruce";

pub const TABLE: &str = "Tabla";
pub const TABLE_A: &str = "Tabla A";
pub const TABLE_B: &str = "Tabla B";
pub const CHOOSE_TABLE: &str = "Elija una tabla";
pub const CHOOSE_COLUMN: &str = "Elija una columna";
pub const LONGITUDE: &str = "Longitud en grados";
pub const LATITUDE: &str = "Latitud en grados";

pub const CRITERION: &str = "Criterio";
pub const RADIUS: &str = "Radio";
pub const RADIUS_HINT: &str = "En segundos de arco.";
pub const MODE: &str = "Modo";
pub const MODE_BEST: &str = "Mejor coincidencia por fila de A";
pub const MODE_ALL: &str = "Todos los pares";
pub const MODE_UNMATCHED: &str = "Filas de A sin coincidencia";

pub const RESULT: &str = "Tabla resultante";
pub const PREFIX: &str = "Prefijo de las columnas de B";
pub const OUTER: &str = "Incluir las filas de A sin coincidencia";
pub const OUTER_HINT: &str = "Sus columnas de B quedan vacías.";
pub const UNMATCHED_RESULT: &str = "Tiene solo las columnas de A.";

pub const RUN_CROSSMATCH: &str = "Cruzar";
pub const CANCEL_CROSSMATCH: &str = "Cancelar";
pub const CROSSMATCHING: &str = "Cruzando las tablas…";
pub const CROSSMATCH_CANCELLED: &str = "Cruce cancelado.";

pub const BAD_RADIUS: &str = "Escriba un radio mayor que cero en segundos de arco, como 1,0.";
pub const NO_PREFIX: &str = "Escriba un prefijo para las columnas de B, como b.";

pub fn mode_hint(mode: Mode) -> &'static str {
    match mode {
        Mode::Best => "Cada fila de A se une a la fila de B más cercana dentro del radio.",
        Mode::All => "Cada fila de A se une a cada fila de B dentro del radio.",
        Mode::Unmatched => "La tabla tiene las filas de A sin ninguna fila de B dentro del radio.",
    }
}

pub fn prefix_hint(prefix: &str) -> String {
    format!("La columna ra de B se llama {prefix}_ra en la tabla resultante.")
}

pub fn table_choice(label: &str, table: Option<&str>) -> String {
    match table {
        Some(table) => format!("{label}: {table}. Elegir otra tabla"),
        None => format!("{label}: ninguna. Elegir una tabla"),
    }
}

pub const NO_TABLE: &str = "No hay ninguna tabla abierta. Abra una tabla o consulte el archivo de Gaia para cruzarla con otra tabla o con un catálogo de VizieR.";
pub const NO_TABLE_B: &str = "Abra otra tabla o elija un catálogo de VizieR.";

pub const PARTNER: &str = "Cruzar con";
pub const PARTNER_TABLE: &str = "Otra tabla abierta";
pub const PARTNER_VIZIER: &str = "Catálogo de VizieR";
pub const CATALOGUE: &str = "Catálogo de VizieR";
pub const CATALOGUE_HINT: &str = "Su nombre en VizieR, como II/246/out para 2MASS o I/355/gaiadr3 para Gaia DR3. El servicio X-Match de CDS hace el cruce.";
pub const NO_CATALOGUE: &str = "Escriba el nombre de un catálogo de VizieR, como II/246/out.";
pub const XMATCH_ANSWER: &str = "El servicio X-Match de CDS dio una respuesta que skytable no entiende. Vuelva a intentarlo más tarde.";

pub fn service_radius(max: f64) -> String {
    format!(
        "Escriba un radio mayor que cero y de hasta {} segundos de arco: el servicio X-Match de CDS no acepta más.",
        max.to_string().replace('.', ",")
    )
}

pub fn xmatch_error(error: &skytable_archive::Error) -> String {
    use skytable_archive::Error;

    match error {
        Error::Query { message } => format!("El servicio X-Match de CDS rechazó el cruce: {message}"),
        Error::Status { status } => format!(
            "El servicio X-Match de CDS respondió con el estado HTTP {status}. Vuelva a intentarlo más tarde."
        ),
        Error::Network(_) => "No se pudo conectar con el servicio X-Match de CDS. Puede que esté caído; compruebe también la conexión a internet.".into(),
        Error::Cancelled => CROSSMATCH_CANCELLED.into(),
        _ => XMATCH_ANSWER.into(),
    }
}

/// Why the stand-in for X-Match failed.
pub fn mirror_error(error: &skytable_archive::Error) -> String {
    use skytable_archive::Error;

    match error {
        Error::Query { message } => format!(
            "El servicio X-Match de CDS no responde, y la copia de VizieR rechazó el catálogo: {message}"
        ),
        _ => "No responden ni el servicio X-Match de CDS ni las copias de VizieR. Compruebe la conexión a internet o cruce con otra tabla abierta.".into(),
    }
}

pub fn mirror_wide(radius: f64, max: f64) -> String {
    format!(
        "El servicio X-Match de CDS no responde. Una copia de VizieR solo sirve para tablas que caben en un círculo de {max}° de radio, y esta necesita {}°. Exporte una zona más pequeña y cruce ese archivo, o cruce con otra tabla abierta.",
        format!("{radius:.1}").replace('.', ",")
    )
}

pub fn mirror_crowded(max: usize) -> String {
    format!(
        "El servicio X-Match de CDS no responde, y el catálogo tiene más de {} filas en la zona de la tabla A. Exporte una zona más pequeña y cruce ese archivo, o cruce con otra tabla abierta.",
        count(max)
    )
}

pub fn mirrored(host: &str) -> String {
    format!(
        "El servicio X-Match de CDS no respondió: el cruce se hizo aquí con la copia de VizieR en {host}."
    )
}

pub fn table_closed(operand: &str) -> String {
    format!("La tabla {operand} que eligió se ha cerrado. Elija otra.")
}

pub fn choose_column(coordinate: &str, operand: &str) -> String {
    format!("Elija la columna de {coordinate} de la tabla {operand}.")
}

pub fn column_gone(operand: &str, column: &str) -> String {
    format!("La tabla {operand} ya no tiene la columna {column}. Elija otra.")
}

pub fn crossmatched(mode: Mode, matches: usize) -> String {
    match (mode, matches) {
        (Mode::Best, 1) => "1 fila de A tiene coincidencia.".into(),
        (Mode::Best, n) => format!("{} filas de A tienen coincidencia.", count(n)),
        (Mode::All, 1) => "1 par dentro del radio.".into(),
        (Mode::All, n) => format!("{} pares dentro del radio.", count(n)),
        (Mode::Unmatched, 1) => "1 fila de A no tiene coincidencia.".into(),
        (Mode::Unmatched, n) => format!("{} filas de A no tienen coincidencia.", count(n)),
    }
}

pub fn crossmatch_error(error: &Error) -> String {
    match error {
        Error::Column(name) => {
            format!("Una de las tablas no tiene la columna {name}. Elija otra columna.")
        }
        Error::Radius(_) => BAD_RADIUS.into(),
        Error::Cancelled => CROSSMATCH_CANCELLED.into(),
        Error::Row { row, rows: total } => format!(
            "El cruce dio la fila {} de una tabla de {}. Vuelva a cruzar las tablas.",
            count(row + 1),
            rows(*total)
        ),
        Error::Duplicate(name) | Error::Table(TableError::Duplicate(name)) => format!(
            "La tabla resultante tendría dos columnas llamadas {name}. Elija otro prefijo para las columnas de B."
        ),
        Error::Table(TableError::Length {
            name,
            found,
            rows: total,
        }) => format!(
            "La columna {name} de la tabla resultante tiene {} y la tabla {}. Vuelva a cruzar las tablas.",
            rows(*found),
            rows(*total)
        ),
    }
}
