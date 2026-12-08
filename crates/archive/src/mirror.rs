use ureq::Agent;
use url::Url;

use crate::client::http;
use crate::{Cancel, Error};

/// VizieR copies outside CDS. They answer cone searches but have neither TAP nor
/// X-Match.
pub const MIRRORS: [&str; 2] = [
    "https://vizier.cfa.harvard.edu/viz-bin/votable",
    "https://vizier.idia.ac.za/viz-bin/votable",
];

/// A circle on the sky, in degrees, ICRS.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    pub ra: f64,
    pub dec: f64,
    pub radius: f64,
}

pub struct Found {
    /// A VOTable whose rows give their position in `_RAJ2000` and `_DEJ2000`.
    pub votable: Vec<u8>,
    /// The host that answered.
    pub host: String,
}

#[derive(Clone, Debug)]
pub struct Mirrors {
    agent: Agent,
    services: Vec<Url>,
}

impl Mirrors {
    pub fn new(services: &[&str]) -> Result<Mirrors, url::ParseError> {
        Ok(Mirrors {
            agent: http::agent(),
            services: services
                .iter()
                .map(|service| Url::parse(service))
                .collect::<Result<_, _>>()?,
        })
    }

    pub fn vizier() -> Mirrors {
        Mirrors::new(&MIRRORS).expect("the mirror URLs parse")
    }

    /// The rows of a VizieR table inside `region`, at most `rows` of them, from
    /// the first mirror that answers.
    pub fn cone(
        &self,
        catalogue: &str,
        region: Region,
        rows: usize,
        cancel: &Cancel,
    ) -> Result<Found, Error> {
        let mut failure = Error::Network("no mirror is configured".into());

        for service in &self.services {
            cancel.check()?;

            match self.ask(service, catalogue.trim(), region, rows) {
                Ok(votable) => {
                    cancel.check()?;

                    return Ok(Found {
                        votable,
                        host: service.host_str().unwrap_or_default().to_owned(),
                    });
                }
                Err(error @ Error::Query { .. }) => return Err(error),
                Err(error) => failure = error,
            }
        }

        Err(failure)
    }

    fn ask(
        &self,
        service: &Url,
        catalogue: &str,
        region: Region,
        rows: usize,
    ) -> Result<Vec<u8>, Error> {
        let mut url = service.clone();
        url.query_pairs_mut()
            .append_pair("-source", catalogue)
            .append_pair("-c", &format!("{:.7}{:+.7}", region.ra, region.dec))
            .append_pair("-c.rd", &format!("{:.7}", region.radius))
            .append_pair("-out.max", &rows.to_string())
            .append_pair("-out.add", "_RAJ,_DEJ")
            .append_pair("-oc.form", "d");

        let response = self.agent.get(url.as_str()).call()?;
        let body = http::check(response)?
            .body_mut()
            .with_config()
            .limit(u64::MAX)
            .read_to_vec()?;

        read(body)
    }
}

/// VizieR answers a refused request with HTTP 200, no table and an `Error` note.
/// A truncated answer carries the same kind of note after its table, so the note
/// only means refusal when there is no table.
fn read(body: Vec<u8>) -> Result<Vec<u8>, Error> {
    let document = std::str::from_utf8(&body)
        .ok()
        .and_then(|text| roxmltree::Document::parse(text).ok())
        .ok_or_else(|| Error::Protocol("the mirror did not answer with a VOTable".into()))?;

    if document
        .descendants()
        .any(|node| node.tag_name().name() == "TABLE")
    {
        return Ok(body);
    }

    let refusal = document
        .descendants()
        .filter(|node| node.tag_name().name() == "INFO" && node.attribute("name") == Some("Error"))
        .find_map(|node| node.attribute("value"));

    match refusal {
        Some(message) => Err(Error::Query {
            message: message.to_owned(),
        }),
        None => Err(Error::Protocol(
            "the mirror answered without a table".into(),
        )),
    }
}
