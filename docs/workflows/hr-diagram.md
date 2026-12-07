# The local HR diagram

Goal: draw the Hertzsprung-Russell diagram of the stars within 100 pc. This is
the "HR diagram" example of Mark Taylor's TOPCAT tutorial.

![The HR diagram of 253 000 stars within 100 pc, shaded by density](../images/hr-diagram.png)

## Steps

1. Press **Archivo**, set **Límite de filas** to `1000000`, and run:

   ```sql
   SELECT source_id, ra, dec, parallax, phot_g_mean_mag, bp_rp, astrometric_excess_noise
   FROM gaiadr3.gaia_source
   WHERE parallax > 10 AND parallax_over_error > 10
     AND phot_bp_mean_flux_over_error > 10 AND phot_rp_mean_flux_over_error > 10
   ```

   The archive takes about a minute. The panel shows the job's phase and the
   seconds since the query was sent, then counts the rows as they download.

2. Press **Expresiones** and add a column `g_abs` with **Unidad** `mag`:

   ```text
   phot_g_mean_mag + 5 * log10(parallax / 100)
   ```

3. Under **Filtro**, apply `astrometric_excess_noise < 1`.
4. Press **Gráficos** and set **Eje Y** of **Gráfico 1** to `g_abs`. Its **Eje
   X** is already `bp_rp`. Because `g_abs` is in `mag`, its axis grows downward
   by itself.

## Result

About 306 500 stars come back and about 253 000 pass the filter. The density
shading shows the main sequence, the giant branch above it, and the white dwarf
sequence below it. The dense main sequence keeps its structure, and a lone star
stays visible. About 9200 stars lie in the white dwarf region, `bp_rp` below 0.8
and `g_abs` above 10.

The workflow test takes 14 actions and about 57 s, of which 52 s is the query.
Adding `g_abs` to 306 517 rows takes about 7 ms, and the filter about 1 ms.
