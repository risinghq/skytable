# The Gaia archive

**Archivo** opens the panel that queries the ESA Gaia archive. In an empty
window, **Consultar el archivo de Gaia** opens it too. The panel needs network
access.

![The archive panel with a cone round sigma Orionis and its result](images/archive.png)

## Search a cone

The **Cono** form writes a cone search of Gaia DR3 into the ADQL box. The query
stays visible, and you can edit it before you run it.

1. Type a cluster under **Cúmulo** and press **Buscar** or Enter. The form fills
   in the centre, a radius and the cluster's parallax cut, if it has one. A cut
   you typed stays. Or type **ra (°)**, **dec (°)** and **Radio (°)** yourself.
2. Optionally, type a **Paralaje mínima (mas)** or a **RUWE máximo**. An empty
   field adds no cut.
3. Press **Escribir la consulta**, or Enter in any of those fields.

The form knows these clusters:

| Cluster   | Also found as                       | Radius | Parallax cut |
| --------- | ----------------------------------- | ------ | ------------ |
| M4        | NGC 6121                            | 0.3°   |              |
| Pléyades  | Pleyades, Pleiades, M45, Melotte 22 | 1°     |              |
| Híades    | Hiades, Hyades, Melotte 25          | 10°    | 15 mas       |
| sigma Ori | σ Ori, sig Ori, sigma Orionis       | 0.5°   |              |
| M67       | NGC 2682                            | 0.5°   |              |
| Omega Cen | ω Cen, Omega Centauri, NGC 5139     | 0.15°  |              |

Names match without regard to case or spaces. Decimals take a point or a comma.

The query selects the columns the plots use: `source_id`, `ra`, `dec`,
`parallax`, `parallax_error`, `pmra`, `pmdec`, `phot_g_mean_mag`, `bp_rp` and
`ruwe`. M4 writes this:

```sql
SELECT source_id, ra, dec, parallax, parallax_error, pmra, pmdec, phot_g_mean_mag, bp_rp, ruwe
FROM gaiadr3.gaia_source
WHERE 1 = CONTAINS(
    POINT('ICRS', ra, dec),
    CIRCLE('ICRS', 245.89675, -26.52575, 0.3))
```

A value the form cannot use is named in red under the fields, and the ADQL box
is left as it was.

## Run a query

1. Write or edit the query under **Consulta ADQL**.
2. Set **Límite de filas**, 100 000 by default. The archive returns at most this
   many rows. The Gaia archive also stops every anonymous query at 3 000 000
   rows, so the limit goes from 1 to 3 000 000.
3. Press **Ejecutar consulta**, or Ctrl+Enter (Cmd+Enter on macOS).

While the archive works, the panel shows the job's phase and the seconds since
the query was sent. During the download it also counts the rows received out of
the result's total. **Cancelar** stops the query.

The result opens as a new table, named after the query's number: `gaia-1.fits`,
`gaia-2.fits` and so on. It stays in memory until [export](export.md) writes it
to a file. Its columns keep the units the archive gives them. A column the query
computes, such as `g_abs`, has none. When its name ends in `_abs` or `_mag`,
skytable gives it the unit `mag`, so its axis grows downward like any magnitude.

The [workflows](workflows/README.md) give more queries.

## When a query goes wrong

The panel shows the archive's own message when it rejects a query. It says in
Spanish when the archive cannot be reached. A result that holds exactly its row
limit was probably cut off, so the panel and the table warn about it: raise the
limit or narrow the query, and run it again. A failed or cancelled query opens
no table.

The panel keeps the form, the query and the limit until the app closes.

## Privacy

Queries are anonymous. Each request names the client as `skytable` and its
version, and carries no personal data.
