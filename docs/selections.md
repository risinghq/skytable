# Selections

Draw a lasso with the left button in either plot to select the rows inside it.

![A lasso around a cluster in proper-motion space](images/selection.png)

The selection shows in both plots, the histogram, the table and the column
statistics. The table scrolls to the first selected row, and the toolbar says
how many rows are selected.

## Ways to select

| Do                                    | Selects                       |
| ------------------------------------- | ----------------------------- |
| Draw a lasso in a plot                | The rows inside it            |
| Drag a range on the histogram         | The rows with values in it    |
| Click a table row                     | That row                      |
| Ctrl+click a row (Cmd+click on macOS) | Adds or removes that row      |
| Shift+click a row, or Shift+↑↓        | The rows from the last pick   |
| Escape, or **Limpiar selección**      | Nothing: clears the selection |

A new lasso or range replaces the selection.

**Solo la selección** in the toolbar narrows the window to the selected rows:
the table lists them, the plots and the histogram draw them, and the column
statistics describe them. Clearing the selection turns it off.

## Saved selections

Type a name in the sidebar's name field and press Enter or **Guardar
selección**. Without a name, the selection is saved as `Selección 1`,
`Selección 2` and so on. Saving under a name that exists replaces that
selection. A click on a saved selection brings it back, and × deletes it. Saved
selections last while the table is open.

Each saved selection has its own colour, shown in the box before its name. The
plots and the histogram draw every saved selection whose box is ticked over the
density of all rows, and the current selection last, in blue. Untick the box to
hide a selection from the plots and the statistics. The histogram's legend names
each colour.

![The comoving stars of M4 and the field in two colours](images/m4.png)

## Combine selections

Under **Combinar** in the sidebar, choose two saved selections as **A** and
**B**, then press one of:

| Button           | Saves                           | Default name |
| ---------------- | ------------------------------- | ------------ |
| **Unión**        | The rows in A or in B           | `A ∪ B`      |
| **Intersección** | The rows in both A and B        | `A ∩ B`      |
| **Diferencia**   | The rows of A that are not in B | `A − B`      |
| **Invertir**     | The rows of the table not in A  | `fuera de A` |

The result is a new saved selection, shown at once in the next free colour. A
name typed in the name field first is used instead of the default.

## Counts

"N de M seleccionadas" means N selected rows out of the M rows that pass the
[filter](columns-and-filters.md), or out of every row when no filter is on. The
toolbar and each saved selection count the same way, and a note above the saved
selections says which total they use.

With a filter, the selected rows are the rows you picked that also pass it.
Picked rows that the filter hides stay picked and come back when the filter is
off. **Guardar selección** saves the rows that are selected. A saved selection
keeps its rows under any filter, and the plots, the statistics and its count
show the ones that pass.

## A table from a selection

**Crear tabla** under **Exportar** opens the chosen rows as a new table in the
sidebar, without writing a file. See [Export](export.md#a-new-table).
