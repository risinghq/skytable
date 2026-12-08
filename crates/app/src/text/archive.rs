use std::time::Duration;

use skytable_archive::{Error, GAIA_ROW_CAP, Phase, Received};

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
pub const LIMIT: &str = "Límite de filas";
pub const RUN_QUERY: &str = "Ejecutar consulta";
pub const CANCEL_QUERY: &str = "Cancelar";

pub const CONE: &str = "Cono";
pub const CONE_HINT: &str = "Este formulario escribe en la consulta ADQL una búsqueda de Gaia DR3 en un cono, con las columnas de los gráficos. Puede editarla antes de ejecutarla.";
pub const CLUSTER: &str = "Cúmulo";
pub const FIND_CLUSTER: &str = "Buscar";
pub const CONE_RA: &str = "ra (°)";
pub const CONE_DEC: &str = "dec (°)";
pub const CONE_RADIUS: &str = "Radio (°)";
pub const CONE_PARALLAX: &str = "Paralaje mínima (mas)";
pub const CONE_RUWE: &str = "RUWE máximo";
pub const CONE_CUTS_HINT: &str = "Opcionales. Déjelos vacíos para no filtrar.";
pub const WRITE_CONE: &str = "Escribir la consulta";

pub const NO_ADQL: &str = "Escriba una consulta ADQL o rellene el cono.";
pub const NO_CLUSTER: &str = "Escriba el nombre de un cúmulo.";
pub const CHECK_FIELD: &str = "Revise este campo.";
pub const BAD_RA: &str = "Escriba ra en grados, de 0 a 360.";
pub const BAD_DEC: &str = "Escriba dec en grados, de −90 a 90.";
pub const BAD_CONE_RADIUS: &str = "Escriba un radio en grados mayor que 0 y no mayor que 180.";
pub const BAD_PARALLAX: &str = "Escriba la paralaje mínima en mas, como 1,5, o déjela vacía.";
pub const BAD_RUWE: &str = "Escriba un RUWE máximo mayor que 0, como 1,4, o déjelo vacío.";

pub const SENDING: &str = "Enviando la consulta…";
pub const DOWNLOADING: &str = "Descargando el resultado…";
pub const CANCELLED: &str = "Consulta cancelada.";
pub const LIMIT_REACHED_TITLE: &str = "Resultado truncado";

pub const SERVICE: &str = "Servicio";
pub const SERVICE_GAIA: &str = "Gaia DR3";
pub const SERVICE_VIZIER: &str = "VizieR";
pub const VIZIER_TABLE: &str = "Tabla de VizieR";
pub const VIZIER_HINT: &str = "Busca en la tabla de VizieR que escriba, como II/246/out (2MASS), en las columnas RAJ2000 y DEJ2000. La tabla debe tenerlas.";
pub const VIZIER_NO_CUTS: &str =
    "VizieR no tiene paralaje ni RUWE para filtrar. Deje esos campos vacíos.";
pub const NO_VIZIER_TABLE: &str = "Escriba el nombre de una tabla de VizieR.";
pub const LOOKING_UP: &str = "Buscando el nombre en Sesame…";

pub fn cluster_hint(names: &[&str]) -> String {
    format!(
        "Se conocen {}. Otro nombre se busca en Sesame (CDS).",
        names.join(", ")
    )
}

pub fn unknown_cluster(name: &str) -> String {
    format!("Ni la tabla ni Sesame conocen «{name}». Escriba ra, dec y el radio.")
}

pub fn resolver_error(error: &Error) -> String {
    match error {
        Error::Status { status } => format!(
            "Sesame respondió con el estado HTTP {status}. Vuelva a intentarlo más tarde o escriba ra y dec."
        ),
        _ => "No se pudo consultar Sesame. Compruebe la conexión a internet o escriba ra y dec."
            .into(),
    }
}

pub fn limit_hint() -> String {
    format!(
        "El archivo no devuelve más filas que este número. Además, el archivo de Gaia corta cada consulta anónima en {} filas.",
        count(usize::try_from(GAIA_ROW_CAP).unwrap_or(usize::MAX))
    )
}

pub fn bad_limit() -> String {
    format!(
        "Escriba un número entero de 1 a {}.",
        count(usize::try_from(GAIA_ROW_CAP).unwrap_or(usize::MAX))
    )
}

pub fn elapsed(elapsed: Duration, received: Option<Received>) -> String {
    let seconds = format!("{} s", elapsed.as_secs());

    match received {
        Some(Received { rows: done, total }) => format!(
            "{seconds} · {} de {} recibidas",
            count(usize::try_from(done).unwrap_or(usize::MAX)),
            rows(usize::try_from(total).unwrap_or(usize::MAX))
        ),
        None => seconds,
    }
}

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
        Error::Query { message } => format!("El archivo rechazó la consulta: {message}"),
        Error::Status { status } => format!(
            "El archivo respondió con el estado HTTP {status}. Vuelva a intentarlo más tarde."
        ),
        Error::Network(_) => "No se pudo conectar con el archivo. Puede que esté caído; compruebe también la conexión a internet.".into(),
        Error::Protocol(_) => "El archivo dio una respuesta que skytable no entiende. Vuelva a intentarlo más tarde.".into(),
        Error::Aborted => "El archivo detuvo la consulta. Vuelva a ejecutarla.".into(),
        Error::Archived => "El archivo ya no guarda el resultado. Vuelva a ejecutar la consulta.".into(),
        Error::Stalled { phase } => format!(
            "La consulta quedó parada en el archivo, en la fase {}, y no terminará. Vuelva a ejecutarla.",
            format!("{phase:?}").to_uppercase()
        ),
        Error::Cancelled => CANCELLED.into(),
        Error::Io(_) => "No se pudo guardar el resultado en el disco. Compruebe que queda espacio libre.".into(),
    }
}
