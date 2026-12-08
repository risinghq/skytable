# Crossmatch

**Cruce** joins two open tables by sky position into a new table.

![The crossmatch panel with a table and its shifted copy](images/crossmatch-panel.png)

## Run a crossmatch

1. Under **Tabla A** and **Tabla B**, pick the two tables. With fewer than two
   open tables, the panel says why it cannot run.
2. Check the longitude and latitude column of each, in degrees. `ra` and `dec`,
   or another [sky position pair](plots.md#sky-projections), are chosen for you.
   A single renamed column, such as a calculated `ra_shift` next to `dec`, is
   chosen by hand: open the list and type the start of its name to jump to it.
3. Set **Radio** in arcseconds, 1.0 by default.
4. Pick a **Modo**:
   - **Mejor coincidencia por fila de A** joins each row of A to the nearest row
     of B within the radius.
   - **Todos los pares** joins each row of A to every row of B within the
     radius.
   - **Filas de A sin coincidencia** keeps the rows of A that have none.
5. Press **Cruzar**. It stays pinned below the panel, so it shows without
   scrolling.

The crossmatch runs in the background, and **Cancelar** stops it. The panel then
says how many rows or pairs matched.

## The result

The result opens as a new table named `cruce-1`, `cruce-2` and so on. It holds
A's columns, then B's columns named with a prefix, then the separation of each
pair in arcseconds. With the default prefix `b`, B's `ra` becomes `b_ra` and the
separation is `separation_b`. **Prefijo de las columnas de B** changes the
prefix.

**Incluir las filas de A sin coincidencia** keeps the rows of A without a match,
with empty B columns.

All rows take part, whatever the filter, and calculated columns come along. The
result stays in memory until [export](export.md) writes it to a file. A failed
or cancelled crossmatch opens no table, and the panel says in Spanish what to
fix.

[Crossmatch a shifted copy](workflows/crossmatch.md) walks through all three
modes.
