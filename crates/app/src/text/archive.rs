use skytable_archive::{Error, Phase};

use super::{count, rows};

pub const ARCHIVE: &str = "Archivo";
pub const ARCHIVE_TITLE: &str = "Archivo de Gaia";
pub const CLOSE_ARCHIVE: &str = "Cerrar el archivo de Gaia";
pub const QUERY_ARCHIVE: &str = "Consultar el archivo de Gaia";

pub const ADQL: &str = "Consulta ADQL";
pub const ADQL_HINT: &str = if cfg!(target_os = "macos") {
    "Se ejecuta en el archivo de Gaia de la ESA. Cmd+Intro también la ejecuta."
} else {
    "Se ejecuta en el archivo de Gaia de la ESA. Ctrl+Intro también la ejecuta."
};
pub const EXAMPLE: &str = "Usar el ejemplo de las Pléyades";
pub const EXAMPLE_HINT: &str =
    "Estrellas de Gaia DR3 más brillantes que G = 15 a menos de 0,5° del centro de las Pléyades.";
pub const LIMIT: &str = "Límite de filas";
pub const LIMIT_HINT: &str = "El archivo no devuelve más filas que este número.";
pub const RUN_QUERY: &str = "Ejecutar consulta";
pub const CANCEL_QUERY: &str = "Cancelar";

pub const NO_ADQL: &str = "Escriba una consulta ADQL o use el ejemplo.";
pub const BAD_LIMIT: &str = "Escriba un número entero mayor que cero, como 2000.";

pub const SENDING: &str = "Enviando la consulta…";
pub const DOWNLOADING: &str = "Descargando el resultado…";
pub const CANCELLED: &str = "Consulta cancelada.";
pub const LIMIT_REACHED_TITLE: &str = "Resultado truncado";

pub fn phase(phase: Phase) -> &'static str {
    match phase {
        Phase::Queued => "En cola en el archivo…",
        Phase::Executing => "El archivo está ejecutando la consulta…",
        Phase::Suspended => "El archivo ha pausado la consulta y la reanudará…",
        _ => "Esperando al archivo…",
    }
}

pub fn opened(name: &str, count: usize) -> String {
    format!("Se abrió {name} con {}.", rows(count))
}

pub fn limit_reached(limit: u64) -> String {
    format!(
        "La tabla tiene {} filas, justo el límite, así que faltan filas. Suba el límite o acote la consulta.",
        count(usize::try_from(limit).unwrap_or(usize::MAX))
    )
}

pub fn archive_error(error: &Error) -> String {
    match error {
        Error::Query { message } => format!("El archivo de Gaia rechazó la consulta: {message}"),
        Error::Status { status } => format!(
            "El archivo de Gaia respondió con el estado HTTP {status}. Vuelva a intentarlo más tarde."
        ),
        Error::Network(_) => "No se pudo conectar con el archivo de Gaia. Compruebe la conexión a internet y vuelva a intentarlo.".into(),
        Error::Protocol(_) => "El archivo de Gaia dio una respuesta que skytable no entiende. Vuelva a intentarlo más tarde.".into(),
        Error::Aborted => "El archivo de Gaia detuvo la consulta. Vuelva a ejecutarla.".into(),
        Error::Archived => "El archivo de Gaia ya no guarda el resultado. Vuelva a ejecutar la consulta.".into(),
        Error::Stalled { phase } => format!(
            "La consulta quedó parada en el archivo de Gaia, en la fase {}, y no terminará. Vuelva a ejecutarla.",
            format!("{phase:?}").to_uppercase()
        ),
        Error::Cancelled => CANCELLED.into(),
        Error::Io(_) => "No se pudo guardar el resultado en el disco. Compruebe que queda espacio libre.".into(),
    }
}
