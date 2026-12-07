use ureq::Agent;
use url::Url;

use crate::Error;
use crate::client::http;

pub const SESAME: &str = "https://cds.unistra.fr/cgi-bin/nph-sesame/-oI/SNV";

/// A position on the sky in decimal degrees, ICRS.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Position {
    pub ra: f64,
    pub dec: f64,
}

/// The CDS Sesame name resolver. It asks Simbad, NED and VizieR in turn and answers with the
/// first position found.
#[derive(Clone, Debug)]
pub struct Resolver {
    agent: Agent,
    service: Url,
}

impl Resolver {
    pub fn new(service: &str) -> Result<Resolver, url::ParseError> {
        Ok(Resolver {
            agent: http::agent(),
            service: Url::parse(service)?,
        })
    }

    pub fn cds() -> Resolver {
        Resolver::new(SESAME).expect("the Sesame URL parses")
    }

    /// `Ok(None)` means the service answered and knows no such object.
    pub fn resolve(&self, name: &str) -> Result<Option<Position>, Error> {
        let mut url = self.service.clone();
        url.set_query(Some(&escaped(name.trim())));

        let answer = http::get_text(&self.agent, &url)?;

        Ok(parse(&answer))
    }
}

/// Sesame reads the whole query string as the name, so only the characters that end or alter a
/// query need escaping. The URL type encodes spaces and non-ASCII text itself.
fn escaped(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            '%' => "%25".to_owned(),
            '&' => "%26".to_owned(),
            '+' => "%2B".to_owned(),
            '#' => "%23".to_owned(),
            c => c.to_string(),
        })
        .collect()
}

/// The `%J` line of a Sesame answer holds the position: `%J 84.68652243 -2.60007866 = 05 38 ...`.
fn parse(answer: &str) -> Option<Position> {
    let line = answer.lines().find_map(|line| line.strip_prefix("%J "))?;
    let mut numbers = line.split_whitespace().map(str::parse::<f64>);

    let ra = numbers.next()?.ok()?;
    let dec = numbers.next()?.ok()?;

    ((0.0..=360.0).contains(&ra) && (-90.0..=90.0).contains(&dec)).then_some(Position { ra, dec })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_position_line_gives_the_coordinates() {
        let answer = "# sigma Ori\t#Q1\n%C.0 Y*O\n%J 84.68652243 -2.60007866 = 05 38 44.765  -02 36 00.28 \n";

        assert_eq!(
            parse(answer),
            Some(Position {
                ra: 84.68652243,
                dec: -2.60007866
            })
        );
    }

    #[test]
    fn an_answer_without_a_position_gives_none() {
        let cases = [
            "# nothing\n#! *** NNNothing found ***\n",
            "",
            "%J abc def\n",
            "%J 400 10\n",
            "%J 10 95\n",
            "%J 10\n",
        ];

        for case in cases {
            assert_eq!(parse(case), None, "{case:?}");
        }
    }

    #[test]
    fn characters_that_end_a_query_are_escaped() {
        assert_eq!(escaped("a&b+c#d%e f"), "a%26b%2Bc%23d%25e f");
    }
}
