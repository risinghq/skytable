# The Hyades in proper motion

Goal: find the Hyades as a clump in proper motion among nearby stars, see that
its members lie on a tight main sequence, and compute their Galactic space
velocity. This follows the Hyades example in Mark Taylor's TOPCAT tutorial.

![The Hyades: the proper-motion clump selected with a lasso, its colour-magnitude diagram and its parallax histogram](../images/hyades.png)

## Steps

1. Press **Archivo**, paste this query and press **Ejecutar consulta**:

   ```sql
   SELECT ra, dec, pmra, pmdec, parallax, radial_velocity, bp_rp,
          phot_g_mean_mag + 5*log10(parallax/100) AS g_abs
   FROM gaiadr3.gaia_source
   WHERE parallax > 15 AND parallax_over_error > 5 AND radial_velocity IS NOT NULL
   ```

   About 60 000 stars within 67 pc open as a table. The query computes the
   absolute magnitude `g_abs` on the archive.

2. Press **Expresiones**. Under **Filtro**, type this **Condición** and press
   **Aplicar filtro**:

   ```text
   ra > 50 && ra < 85 && dec > 0 && dec < 30
   ```

   About 1900 stars in the cluster's part of the sky pass.

3. Press **Gráficos**. Under **Gráfico 2**, set **Eje X** to `pmra` and **Eje
   Y** to `pmdec`.
4. The cluster is a clump near `pmra` 100, `pmdec` −28, apart from the field
   stars round (0, 0). Hold Shift and drag a rectangle round it to zoom in, then
   draw a lasso round it. Save the selection as `hyades`.
5. Type `campo` in the name field and press **Invertir** under **Combinar**.
   Press Escape to clear the lasso.
6. Under **Gráfico 1**, set **Eje Y** to `g_abs`. Its name marks it as a
   magnitude, so bright stars sit at the top.
7. Scroll to **Histograma**, set its **Columna** to `parallax` and read the
   `hyades` and `campo` lines of `parallax` in the column statistics.
8. Press **Expresiones**. Under **Columnas calculadas**, add three columns with
   the **Unidad** `km/s`: `U`, `V` and `W`. Their **Expresión** is:

   ```text
   uvw_u(ra, dec, parallax, pmra, pmdec, radial_velocity)
   ```

   and the same with `uvw_v` and `uvw_w`.

9. Read the `hyades` line of `U`, `V` and `W` in the column statistics.
10. Under **Gráfico 2**, set **Eje X** to `U`, **Eje Y** to `V` and
    **Profundidad (3-D)** to `W`. Turn the cube with the **Girar** buttons.

## Result

About 310 stars are selected. Their parallax has a mean near 20.9 mas and a
median near 21.0 mas, so the cluster is about 48 pc away. In the
colour-magnitude diagram the cluster is a narrow main sequence in one colour,
and the field stars spread round it in another. The 1582 field stars that pass
the filter have a parallax standard deviation near 10.8 mas, four times the
cluster's 2.7 mas.

The `hyades` selection's Galactic velocity relative to the Sun has medians near
U = −42, V = −19 and W = −1 km/s. The means are near −40, −19 and −0.5 km/s,
because the lasso also takes some field stars.

The members share one space velocity, so in the cube the `hyades` selection sits
as a clump near those medians.

The workflow test takes 41 actions and about 38 s up to step 9. The query takes
19 s, and 13 actions add the three velocity columns. The cube adds three choices
and the turns.
