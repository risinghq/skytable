use super::{count, rows};

pub const SELECTIONS: &str = "Selecciones guardadas";
pub const NO_SELECTIONS: &str = "Seleccione filas y guárdelas con un nombre para volver a ellas.";
pub const SELECTION_NAME: &str = "Nombre de la selección";
pub const SAVE_SELECTION: &str = "Guardar selección";
pub const SAVE_DISABLED: &str = "Seleccione filas antes de guardar";
pub const CLEAR_SELECTION: &str = "Limpiar selección";
pub const ONLY_SELECTED: &str = "Solo la selección";
pub const NO_ROWS_SELECTED: &str = "No hay filas seleccionadas.";
pub const SELECTED_ROWS: &str = "Selección";

pub const COUNTED_OVER_ALL: &str = "Cuentas sobre todas las filas.";
pub const COUNTED_OVER_FILTERED: &str = "Cuentas sobre las filas que pasan el filtro.";

pub const COMBINE: &str = "Combinar";
pub const FIRST_OPERAND: &str = "A";
pub const SECOND_OPERAND: &str = "B";
pub const CHOOSE_SELECTION: &str = "Elija una selección";
pub const UNION: &str = "Unión";
pub const INTERSECTION: &str = "Intersección";
pub const DIFFERENCE: &str = "Diferencia";
pub const INVERT: &str = "Invertir";
pub const UNION_HINT: &str = "Guarda las filas que están en A o en B.";
pub const INTERSECTION_HINT: &str = "Guarda las filas que están en A y en B.";
pub const DIFFERENCE_HINT: &str = "Guarda las filas de A que no están en B.";
pub const INVERT_HINT: &str = "Guarda las filas que no están en A.";
pub const COMBINE_DISABLED: &str = "Guarde dos selecciones para combinarlas.";
pub const INVERT_DISABLED: &str = "Guarde una selección para invertirla.";

pub fn selected(selected: usize, total: usize) -> String {
    match selected {
        1 => format!("1 de {} seleccionada", rows(total)),
        n => format!("{} de {} seleccionadas", count(n), rows(total)),
    }
}

pub fn selection_name(number: usize) -> String {
    format!("Selección {number}")
}

pub fn restore_selection(name: &str) -> String {
    format!("Restaurar «{name}»")
}

pub fn delete_selection(name: &str) -> String {
    format!("Eliminar «{name}»")
}

pub fn show_selection(name: &str) -> String {
    format!("Mostrar «{name}» en los gráficos y las estadísticas")
}

pub fn operand_choice(operand: &str, name: Option<&str>) -> String {
    match name {
        Some(name) => format!("Selección {operand}: {name}. Elegir otra"),
        None => format!("Selección {operand}. {CHOOSE_SELECTION}"),
    }
}

pub fn union(a: &str, b: &str) -> String {
    format!("{a} ∪ {b}")
}

pub fn intersection(a: &str, b: &str) -> String {
    format!("{a} ∩ {b}")
}

pub fn difference(a: &str, b: &str) -> String {
    format!("{a} − {b}")
}

pub fn inverted(a: &str) -> String {
    format!("fuera de {a}")
}
