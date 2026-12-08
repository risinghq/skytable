# The parallax of sigma Orionis

Goal: estimate the distance of the young cluster round sigma Orionis from Gaia
alone, with cuts in proper motion and parallax. Caballero (2018,
arXiv:1805.05092) finds a mean parallax of 2.56 ± 0.29 mas, about 390 pc, for
the cluster's known members.

![sigma Orionis: the proper-motion column and the filter in the expressions panel](../images/expressions.png)

## Steps

1. Press **Archivo** and run this query of the 30 arcmin round sigma Ori:

   ```sql
   SELECT source_id, ra, dec, parallax, parallax_error, pmra, pmdec, phot_g_mean_mag, bp_rp
   FROM gaiadr3.gaia_source
   WHERE 1 = CONTAINS(POINT('ICRS', ra, dec), CIRCLE('ICRS', 84.6865, -2.6, 0.5))
   ```

2. Press **Expresiones** and add a column `pm` with **Unidad** `mas/yr`:

   ```text
   hypot(pmra, pmdec)
   ```

3. Under **Filtro**, apply:

   ```text
   pm < 15 && parallax > 1.5 && parallax < 3.7
   ```

4. Read the mean and median of `parallax` in the column statistics.

## Result

About 11 500 stars come back and about 1240 pass the filter. Their parallax has
a mean near 2.28 mas, a standard deviation near 0.51 mas and a median near 2.32
mas, about 440 pc.

That is below Caballero's 2.56 mas. The cuts keep field stars, which pull the
mean down. Caballero's value comes from 281 known members of the cluster, not
from a cut in Gaia. Tighter Gaia-only cuts bring the mean to 2.38–2.43 mas. The
[archive panel](../archive.md) can now query VizieR, where a published member
list lives, and [crossmatch](../crossmatch.md) it with the Gaia cone. That path
is not measured yet: VizieR's TAP service did not answer while it was built.

The workflow test takes 11 actions and about 12 s, of which 8 s is the query.
