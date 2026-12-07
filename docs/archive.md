# The Gaia archive

**Archivo** opens the panel that queries the ESA Gaia archive. In an empty
window, **Consultar el archivo de Gaia** opens it too. The panel needs network
access.

![The archive panel with an ADQL query](images/archive.png)

## Run a query

1. Type an ADQL query under **Consulta ADQL**. **Usar el ejemplo de las
   Pléyades** fills in a cone search of Gaia DR3: the stars brighter than G = 15
   within 0.5° of the Pleiades.
2. Set **Límite de filas**. The archive returns at most this many rows, 2000 by
   default.
3. Press **Ejecutar consulta**, or Ctrl+Enter (Cmd+Enter on macOS).

The panel shows the job's phase while the archive works, and **Cancelar** stops
it. The result opens as a new table, named after the query's number:
`gaia-1.fits`, `gaia-2.fits` and so on. It stays in memory until
[export](export.md) writes it to a file.

A cone search is a `CONTAINS` clause on `POINT` and `CIRCLE`:

```sql
SELECT source_id, ra, dec, parallax, pmra, pmdec, phot_g_mean_mag, bp_rp
FROM gaiadr3.gaia_source
WHERE 1 = CONTAINS(POINT(ra, dec), CIRCLE(245.897, -26.526, 0.3))
```

The [workflows](workflows/README.md) give more queries.

## When a query goes wrong

The panel shows the archive's own message when it rejects a query. It says in
Spanish when the archive cannot be reached. A result that holds exactly its row
limit was probably cut off, so the panel and the table warn about it: raise the
limit and run the query again. A failed or cancelled query opens no table.

The panel keeps the last query and limit until the app closes.

## Privacy

Queries are anonymous. Each request names the client as `skytable` and its
version, and carries no personal data.
