use std::io::ErrorKind;
use std::path::Path;

use skytable_core::fits::{TextProblem, WriteError};

use super::count;

pub const EXPORT: &str = "Exportar";
pub const CLOSE_EXPORT: &str = "Cerrar exportación";

pub const EXPORT_TABLE: &str = "Tabla";
pub const TABLE_HINT: &str = "Incluye las columnas calculadas, en el orden de la tabla.";
pub const FORMAT: &str = "Formato";
pub const FITS: &str = "FITS";
pub const FITS_HINT: &str =
    "Guarda tipos, unidades y valores vacíos. Se abre en skytable y TOPCAT.";
pub const CSV: &str = "CSV (ECSV)";
pub const CSV_HINT: &str =
    "Texto con tipos y unidades en la cabecera. Se lee con astropy en Python y en TOPCAT.";
pub const ROWS: &str = "Filas";
pub const NO_FILTER: &str = "No hay ningún filtro activo.";
pub const EXPORT_TABLE_BUTTON: &str = "Exportar tabla…";
pub const EXPORT_TABLE_TITLE: &str = "Exportar la tabla";
pub const CREATE_TABLE: &str = "Crear tabla";
pub const CREATE_TABLE_HINT: &str =
    "Abre estas filas como una tabla nueva, sin archivo, con las columnas calculadas.";
pub const NO_COLUMNS: &str = "La tabla no tiene columnas numéricas que exportar.";

pub const EXPORT_PLOTS: &str = "Gráficos";
pub const PLOTS_HINT: &str = "Imagen PNG de 1600 × 1200 píxeles, con título, ejes y etiquetas. \
     Un gráfico 3D, o uno de ra y dec con flechas pmra y pmdec, también se anima en GIF.";
pub const EXPORT_PLOT_TITLE: &str = "Exportar el gráfico";
pub const EXPORT_ANIMATION_TITLE: &str = "Exportar la animación";
pub const GIF_ANIMATIONS: &str = "Animaciones GIF";

pub const FITS_TABLES: &str = "Tablas FITS";
pub const CSV_TABLES: &str = "CSV con tipos (ECSV)";
pub const PNG_IMAGES: &str = "Imágenes PNG";

pub const WRITING: &str = "Guardando…";

pub fn subset_all(rows: usize) -> String {
    format!("Todas ({})", count(rows))
}

pub fn subset_filtered(rows: Option<usize>) -> String {
    match rows {
        Some(rows) => format!("Las que pasan el filtro ({})", count(rows)),
        None => "Las que pasan el filtro".into(),
    }
}

pub fn subset_selected(rows: Option<usize>) -> String {
    match rows {
        Some(rows) => format!("Las seleccionadas ({})", count(rows)),
        None => "Las seleccionadas".into(),
    }
}

pub fn export_plot(name: &str) -> String {
    format!("Exportar {} en PNG…", name.to_lowercase())
}

pub fn export_animation(name: &str, years: Option<u64>) -> String {
    let motion = match years {
        Some(years) => format!("{} años", count(years as usize)),
        None => "giro".into(),
    };

    format!("Animar {} ({motion})…", name.to_lowercase())
}

pub fn cube_axes(width: &str, height: &str, depth: &str) -> String {
    format!("Ejes del cubo: ancho {width} · alto {height} · fondo {depth}")
}

pub fn moved_title(title: &str, years: usize) -> String {
    format!("{title} · +{} años", count(years))
}

pub fn wrote(path: &Path) -> String {
    format!("Guardado en {}.", path.display())
}

pub fn write_error(path: &Path, error: &WriteError) -> String {
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into(),
    );

    let reason = match error {
        WriteError::Io(e) => match e.kind() {
            ErrorKind::PermissionDenied => {
                "no hay permiso para escribir en esa carpeta. Elija otra".into()
            }
            ErrorKind::NotFound => "la carpeta ya no existe. Elija otra".into(),
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded => {
                "el disco está lleno. Libere espacio o elija otro disco".into()
            }
            ErrorKind::ReadOnlyFilesystem => {
                "el disco es de solo lectura. Elija otra carpeta".into()
            }
            _ => format!("el sistema respondió «{e}»"),
        },
        WriteError::Name { column, problem } => match problem {
            TextProblem::NotAscii => format!(
                "FITS solo admite nombres de columna sin acentos ni símbolos especiales. Cambie el nombre de «{column}» o exporte en CSV"
            ),
            TextProblem::TooLong => format!(
                "FITS admite nombres de columna de hasta 68 caracteres. Acorte «{column}» o exporte en CSV"
            ),
        },
        WriteError::Unit { column, problem } => match problem {
            TextProblem::NotAscii => format!(
                "FITS solo admite unidades sin acentos ni símbolos especiales. Cambie la unidad de «{column}» o exporte en CSV"
            ),
            TextProblem::TooLong => format!(
                "FITS admite unidades de hasta 68 caracteres. Acorte la unidad de «{column}» o exporte en CSV"
            ),
        },
        WriteError::Range { column, value } => format!(
            "la columna «{column}» tiene el valor {value}, que su tipo de entero no puede guardar. Exporte en CSV"
        ),
    };

    format!("No se pudo guardar {name}: {reason}.")
}
