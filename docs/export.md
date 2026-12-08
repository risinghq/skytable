# Export

**Exportar** saves the open table or its plots, or copies rows into a new table.

![The export panel with Exportar tabla… and Crear tabla](images/export-window.png)

## Tables

Under **Tabla**, pick a **Formato** and the **Filas**: all rows, the rows that
pass the filter, or the selected rows. Then press **Exportar tabla…** and choose
a file. The rows keep the table's order, and the calculated columns are
included.

A FITS file keeps each column's name, type, unit and missing values, and opens
again in skytable. FITS allows only names and units in plain ASCII of up to 68
characters, so a table with a column outside that limit exports as CSV only.

CSV is written in the
[ECSV](https://github.com/astropy/astropy-APEs/blob/main/APE6.rst) format: a
commented header gives each column's type and unit, and a missing value is an
empty field. Python reads it with astropy:

```python
from astropy.table import Table

stars = Table.read("gaia-filtradas.ecsv")
```

astropy picks the format from the `.ecsv` extension. For a file with another
name, pass `format="ascii.ecsv"`.

## A new table

**Crear tabla** opens the chosen **Filas** as a new table in the sidebar,
without a file. The rows keep the table's order. The calculated columns come
along as plain columns with their values. The table is named after the open one
and the rows, such as `gaia-1-filtradas`. A saved selection that is brought back
and then copied gives its name, such as `gaia-1-comoving`, when the filter hides
none of its rows. Otherwise the copy is `gaia-1-seleccion`.

The new table works like an opened file: it can be filtered, plotted,
crossmatched and exported.

## Plots

Under **Gráficos**, each plot and the histogram export as a 1600 × 1200 PNG
image with its title, axes, ticks and labels. A 3-D plot names the three axes of
its cube under the image.

## Animations

Two kinds of plot also export as a looping 800 × 600 GIF, which PowerPoint,
Keynote and Google Slides play as an inserted picture. The **Animar** button
appears under **Gráficos** only for these:

- A 3-D plot turns once, from the angle on screen.
- A flat plot of `ra` and `dec`, with `pmra` and `pmdec` chosen as its arrows,
  moves each star along its proper motion. The title counts the years. skytable
  picks a span in which a typical star crosses a visible part of the plot, and
  the button states it.

The motion is a straight line on the sky: `ra` changes by `pmra / cos(dec)` and
`dec` by `pmdec`. It ignores radial velocity and gravity, so over long spans it
shows the direction of the stars, not where they will be.

## Failures

Every export is written in the background. The file appears only once it is
complete, so a failed export leaves an existing file as it was. The panel says
in Spanish why it failed.
