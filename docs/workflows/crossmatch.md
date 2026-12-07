# Crossmatch a shifted copy

Goal: check the crossmatch on a case with a known answer. TOPCAT's tutorial
matches Gaia to a Hubble catalogue at 1 arcsec. Here the second table is a copy
of the first, moved 0.4 arcsec east, so every star should find its copy at 0.4
arcsec.

![The offsets of the best matches, with the true matches selected and the separation histogram at 0.4 arcsec](../images/crossmatch.png)

## Steps

1. Press **Archivo**, run this query of a 0.05° cone in NGC 346, and keep the
   result, `gaia-1.fits`:

   ```sql
   SELECT source_id, ra, dec
   FROM gaiadr3.gaia_source
   WHERE 1 = CONTAINS(POINT('ICRS', ra, dec), CIRCLE('ICRS', 14.7708, -72.1758, 0.05))
   ```

2. Press **Expresiones** and add a column `ra_shift` with **Unidad** `deg`:

   ```text
   ra + 0.4 / 3600 / cos(dec)
   ```

   Dividing by `cos(dec)` makes the shift 0.4 arcsec on the sky, not in right
   ascension.

3. Press **Exportar**, choose **FITS**, press **Exportar tabla…** and save the
   table as `gaia-1-copia.fits`. Open that file with **Abrir archivo…**.
4. Press **Cruce**. Set **Tabla A** to `gaia-1.fits` and **Tabla B** to
   `gaia-1-copia.fits`. For table B, set the longitude to `ra_shift`: the panel
   picks `ra` by default. Keep **Radio** at 1.0 and **Mejor coincidencia por
   fila de A**, and press **Cruzar**.
5. The result opens as `cruce-1`. Its `separation_b` column holds the distance
   of each pair in arcseconds.
6. Press **Expresiones** and add two columns, both in `arcsec`:

   ```text
   deltaRa   3600 * (b_ra_shift - ra) * cos(dec)
   deltaDec  3600 * (b_dec - dec)
   ```

7. Under **Gráficos**, plot `deltaDec` against `deltaRa`. Draw a lasso round the
   point at (0.4, 0) and save the selection as `true match`.
8. Open **Cruce** again and run **Todos los pares**, then **Filas de A sin
   coincidencia**, with the same tables.

## Result

| Mode                             | Rows | What it means                        |
| -------------------------------- | ---- | ------------------------------------ |
| Mejor coincidencia por fila de A | 5822 | Every row of A has a match.          |
| Todos los pares                  | 6640 | Crowded stars have more than one.    |
| Filas de A sin coincidencia      | 0    | No row of A is left without a match. |

The median of `separation_b` is 0.400 arcsec. The lasso holds 5766 of the 5822
best matches: their `deltaRa` is 0.400 and their `deltaDec` 0.000 arcsec. In the
other 56 rows, a neighbour's copy lies closer than the star's own.

The workflow test takes 48 actions and about 18 s. The crossmatch itself runs in
under 10 ms.
