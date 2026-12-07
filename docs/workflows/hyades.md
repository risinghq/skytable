# The Hyades in proper motion

Goal: find the Hyades as a clump in proper motion among nearby stars, and see
that its members lie on a tight main sequence. This follows the Hyades example
in Mark Taylor's TOPCAT tutorial.

![The Hyades: the proper-motion clump selected with a lasso, its colour-magnitude diagram and its parallax histogram](../images/hyades.png)

## Steps

1. Press **Archivo**, paste this query, set **Límite de filas** to `100000` and
   press **Ejecutar consulta**:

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
   stars round (0, 0). Zoom in on it with the mouse wheel and draw a lasso round
   it. Save the selection as `hyades`.
5. Under **Gráfico 1**, set **Eje Y** to `g_abs`. A column computed in the query
   has no unit, so tick **Invertir el eje y** to put bright stars at the top.
6. Set the histogram's **Columna** to `parallax` and read the **Selección** line
   of `parallax` in the column statistics.

## Result

About 310 stars are selected. Their parallax has a mean near 20.9 mas and a
median near 21.0 mas, so the cluster is about 48 pc away. In the
colour-magnitude diagram the selection is a narrow main sequence, while the
field stars spread round it.

The workflow test takes 55 actions and about 28 s. The query takes 18 s, and 36
of the actions are wheel notches to reach the clump.

## Not in skytable

The tutorial then computes Galactic space velocities with `astromUVW` and shows
the cluster in a 3-D cube. skytable has neither. See
[the comparison with TOPCAT](../comparison.md).
