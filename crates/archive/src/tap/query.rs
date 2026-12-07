#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Query {
    pub adql: String,
    pub limit: u64,
}

impl Query {
    pub const DEFAULT_LIMIT: u64 = 100_000;

    pub fn new(adql: impl Into<String>, limit: u64) -> Query {
        Query {
            adql: adql.into(),
            limit,
        }
    }

    pub(crate) fn form(&self) -> [(&'static str, String); 6] {
        [
            ("REQUEST", "doQuery".to_owned()),
            ("LANG", "ADQL".to_owned()),
            ("RESPONSEFORMAT", "fits".to_owned()),
            ("MAXREC", self.limit.to_string()),
            ("QUERY", self.adql.clone()),
            ("PHASE", "RUN".to_owned()),
        ]
    }
}
