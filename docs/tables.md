# Tables

Open one or more FITS or VOTable files by naming them on the command line:

```sh
target/release/skytable gaia.fits hst.fits
```

**Abrir archivo…** or Ctrl+O opens a file dialog. A Gaia query from
[the archive panel](archive.md) and a [crossmatch](crossmatch.md) open their
results as tables too.

![M4 from the Gaia archive: the sidebar, two plots, the histogram, the rows and the column statistics](images/overview.png)

## Reading a file

skytable reads the first binary table of a FITS file. It takes column names and
units from the header, and reads TSCAL, TZERO and TNULL. Text, logical, complex
and array columns are skipped.

Of a VOTable, it reads the first table, if its rows are written as `TABLEDATA`.
It keeps the same column kinds: numbers, one per cell.

A Gaia result cut off at the archive's row limit shows a warning, because the
sky shape of a truncated result is not representative. A file says so with
`QUERY_STATUS` set to `OVERFLOW`.

## The window

The sidebar lists the open tables and the saved selections. A click on a table
shows it. The sidebar, the plots, the table and the column list sit in panes you
resize by dragging the lines between them.

## Rows

The table scrolls through millions of rows. Each header gives the column's name
and unit. A click on a header sorts by that column, ascending and then
descending, and a third click restores the file order. Missing values sort last.
A missing value shows as a dash.

## Column statistics

The column list gives each column's unit, minimum, maximum, mean, median,
standard deviation (**Desv. típ.**) and number of missing values (**Vacíos**).
Below them, one line per shown [saved selection](selections.md) and one,
**Selección**, for the current selection give the same figures for their rows,
each marked with its colour. With a [filter](columns-and-filters.md), the
figures cover the rows that pass. With **Solo la selección**, the first line
describes the selected rows.
