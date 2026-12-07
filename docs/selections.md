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

A new lasso or range replaces the selection. **Solo la selección** in the
toolbar lists only the selected rows in the table.

## Saved selections

Type a name in the sidebar's name field and press Enter or **Guardar
selección**. Without a name, the selection is saved as `Selección 1`,
`Selección 2` and so on. A click on a saved selection brings it back, and ×
deletes it. Saved selections last while the table is open.

With a [filter](columns-and-filters.md), the selected rows are the rows you
picked that also pass the filter. Picked rows that the filter hides stay picked
and come back when the filter is off. **Guardar selección** saves the rows that
are selected.
