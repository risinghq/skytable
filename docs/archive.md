# The archives

**Archivo** opens the panel that queries the ESA Gaia archive or the CDS VizieR
service. In an empty window, **Consultar el archivo de Gaia** opens it too. The
panel needs network access.

Under **Servicio**, **Gaia DR3** queries the Gaia archive and **VizieR** queries
any VizieR catalogue. Both speak ADQL over TAP, so the form, the query box and
the row limit work the same way.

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

Any other name goes to the CDS [Sesame](https://cds.unistra.fr/cgi-bin/Sesame)
resolver, which asks Simbad, NED and VizieR in turn. While it looks, the panel
says **Buscando el nombre en Sesame…**. A found object fills in its centre and
keeps the radius you typed, or 0.2° when the field is empty. It sets no parallax
cut. A name Sesame does not know, or a failed lookup, is named in red, and you
can type the centre yourself.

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

## Search a VizieR catalogue

With **VizieR** chosen, type the catalogue's table under **Tabla de VizieR**,
such as `II/246/out` for 2MASS, the default. The form writes a cone search on
the table's `RAJ2000` and `DEJ2000` columns and returns all its columns:

```sql
SELECT *
FROM "II/246/out"
WHERE 1 = CONTAINS(
    POINT('ICRS', RAJ2000, DEJ2000),
    CIRCLE('ICRS', 84.68652243, -2.60007866, 0.2))
```

The table must have those two columns. VizieR tables carry no Gaia parallax or
RUWE, so the form refuses those cuts. Write any other query in the ADQL box.

These queries have no fallback. The VizieR mirrors do not speak ADQL, so while
CDS is down the query fails. A [crossmatch](crossmatch.md#when-x-match-is-down)
can still use a mirror.

The automated tests reach VizieR through a local stand-in that answers like the
service. The live service was down while the tests were written, so they do not
prove that a given table answers.

## Run a query

1. Write or edit the query under **Consulta ADQL**.
2. Set **Límite de filas**, 100 000 by default. The archive returns at most this
   many rows. The Gaia archive also stops every anonymous query at 3 000 000
   rows, so the limit goes from 1 to 3 000 000.
3. Press **Ejecutar consulta**, or Ctrl+Enter (Cmd+Enter on macOS).

While the archive works, the panel shows the job's phase and the seconds since
the query was sent. During the download it also counts the rows received out of
the result's total. **Cancelar** stops the query.

The result opens as a new table, named after the service and the query's number:
`gaia-1.fits`, `vizier-2.fits` and so on. It stays in memory until
[export](export.md) writes it to a file. Its columns keep the units the archive
gives them. A column the query computes, such as `g_abs`, has none. When its
name ends in `_abs` or `_mag`, skytable gives it the unit `mag`, so its axis
grows downward like any magnitude.

The [workflows](workflows/README.md) give more queries.

## When a query goes wrong

The panel shows the archive's own message when it rejects a query. It says in
Spanish when the archive cannot be reached. A result that holds exactly its row
limit was probably cut off, so the panel and the table warn about it: raise the
limit or narrow the query, and run it again. A failed or cancelled query opens
no table.

The panel keeps the form, the query and the limit until the app closes.

## Privacy

Queries and name lookups are anonymous. Each request names the client as
`skytable` and its version, and carries no personal data.
