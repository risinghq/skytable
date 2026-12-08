use std::fmt::Write;

const COLUMNS: &str =
    "source_id, ra, dec, parallax, parallax_error, pmra, pmdec, phot_g_mean_mag, bp_rp, ruwe";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cone {
    pub ra: f64,
    pub dec: f64,
    pub radius: f64,
    pub parallax: Option<f64>,
    pub ruwe: Option<f64>,
}

impl Cone {
    pub fn adql(&self) -> String {
        let mut adql = format!(
            "SELECT {COLUMNS}
FROM gaiadr3.gaia_source
WHERE 1 = CONTAINS(
    POINT('ICRS', ra, dec),
    CIRCLE('ICRS', {}, {}, {}))",
            self.ra, self.dec, self.radius
        );

        if let Some(parallax) = self.parallax {
            write!(adql, "\n  AND parallax >= {parallax}").expect("a String takes writes");
        }
        if let Some(ruwe) = self.ruwe {
            write!(adql, "\n  AND ruwe <= {ruwe}").expect("a String takes writes");
        }

        adql
    }

    /// A cone search of one VizieR table, on the J2000 position columns most tables carry. The
    /// Gaia cuts do not apply, so the caller refuses them first.
    pub fn adql_vizier(&self, table: &str) -> String {
        format!(
            "SELECT *
FROM \"{}\"
WHERE 1 = CONTAINS(
    POINT('ICRS', RAJ2000, DEJ2000),
    CIRCLE('ICRS', {}, {}, {}))",
            table.replace('"', "\"\""),
            self.ra,
            self.dec,
            self.radius
        )
    }
}

/// The radius a cone gets for a name the resolver found, when the form has none.
pub const OBJECT_RADIUS: f64 = 0.2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cluster {
    names: &'static [&'static str],
    pub ra: f64,
    pub dec: f64,
    pub radius: f64,
    pub parallax: Option<f64>,
}

pub const CLUSTERS: [Cluster; 6] = [
    Cluster {
        names: &["M4", "NGC 6121"],
        ra: 245.89675,
        dec: -26.52575,
        radius: 0.3,
        parallax: None,
    },
    Cluster {
        names: &["Pléyades", "Pleyades", "Pleiades", "M45", "Melotte 22"],
        ra: 56.60083,
        dec: 24.11389,
        radius: 1.0,
        parallax: None,
    },
    Cluster {
        names: &["Híades", "Hiades", "Hyades", "Melotte 25"],
        ra: 67.44708,
        dec: 16.94806,
        radius: 10.0,
        parallax: Some(15.0),
    },
    Cluster {
        names: &["sigma Ori", "σ Ori", "sig Ori", "sigma Orionis"],
        ra: 84.68652,
        dec: -2.60008,
        radius: 0.5,
        parallax: None,
    },
    Cluster {
        names: &["M67", "NGC 2682"],
        ra: 132.84583,
        dec: 11.81389,
        radius: 0.5,
        parallax: None,
    },
    Cluster {
        names: &["Omega Cen", "ω Cen", "Omega Centauri", "NGC 5139"],
        ra: 201.697,
        dec: -47.47947,
        radius: 0.15,
        parallax: None,
    },
];

impl Cluster {
    pub fn name(&self) -> &'static str {
        self.names[0]
    }
}

pub fn resolve(name: &str) -> Option<&'static Cluster> {
    let wanted = folded(name);

    CLUSTERS
        .iter()
        .find(|cluster| cluster.names.iter().any(|known| folded(known) == wanted))
}

pub fn number(typed: &str) -> Option<f64> {
    let typed = typed.trim().replace(',', ".").replace('\u{2212}', "-");

    typed.parse().ok().filter(|value: &f64| value.is_finite())
}

fn folded(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}
