# Calculated columns and filters

**Expresiones** opens the panel that adds calculated columns and filters rows.
[Expressions](expressions.md) describes the language both use.

![The expressions panel with a proper-motion column and a filter on sigma Orionis](images/expressions.png)

## Calculated columns

Under **Columnas calculadas**, give a **Nombre**, an optional **Unidad** and an
**Expresión**, then press Enter or **Añadir columna**. For example, the absolute
magnitude:

```text
phot_g_mean_mag + 5 * log10(parallax / 100)
```

A calculated column works like a column of the file: in the table, the
statistics, sorting, the plot axes, the histogram and later expressions. It can
use the file's columns and the calculated columns listed above it. **Editar**
changes it, and × deletes it unless another column or the filter uses it.
Calculated columns last while the table is open, and [export](export.md) writes
them to the file.

## Filter

Under **Filtro**, type a **Condición** and press Enter or **Aplicar filtro**:

```text
parallax > 0 && parallax_over_error > 10
```

The table, the plots, the histogram and the statistics then show only the rows
that pass, and the panel says how many pass. A row whose value is missing never
passes. **Filtro activo** turns the filter off and on again.

## Errors and completion

An invalid expression is explained in Spanish above its input, with the place
where it fails, and that place is underlined. While you type a name, a list
offers the columns that match, then the functions whose name starts with it,
shown with their arguments, such as `sep(ra, dec, ra0, dec0)`. Tab, a click, or
the arrow keys and Enter take one. A function is written with its opening
parenthesis. A call with the wrong number of arguments is explained with the
same form.
