use std::io::{self, BufRead, BufReader, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::thread;

use mockito::{Matcher, Mock, Server, ServerGuard};

use crate::{Client, Mirrors, Resolver, USER_AGENT, XMatch};

pub const JOB_ID: &str = "21c2b8ff-f0f1-11f1-8bc2-bc97e148b76b-O";

pub const RESULT: &[u8] = include_bytes!("fixtures/result.fits");
pub const RESULT_ROWS: u64 = 5;
pub const RESULT_DATA: usize = 8640;
pub const RESULT_ROW_BYTES: usize = 40;
pub const JOB_ERROR: &str = include_str!("fixtures/job-error.xml");
pub const ERROR: &str = include_str!("fixtures/error.xml");
pub const REJECTED: &str = include_str!("fixtures/rejected.xml");
pub const OVERLOADED: &str = include_str!("fixtures/overloaded.html");

pub const SESAME_FOUND: &str = include_str!("fixtures/sesame.txt");
pub const SESAME_UNKNOWN: &str = include_str!("fixtures/sesame-unknown.txt");

pub struct Archive {
    pub server: ServerGuard,
}

impl Archive {
    pub fn start() -> Archive {
        Archive {
            server: Server::new(),
        }
    }

    pub fn client(&self) -> Client {
        Client::new(&format!("{}/tap", self.server.url())).expect("a valid fake URL")
    }

    pub fn resolver(&self) -> Resolver {
        Resolver::new(&format!("{}/sesame", self.server.url())).expect("a valid fake URL")
    }

    pub fn xmatch(&self) -> XMatch {
        XMatch::new(&format!("{}/xmatch", self.server.url())).expect("a valid fake URL")
    }

    pub fn mirrors(&self) -> Mirrors {
        Mirrors::new(&[&format!("{}/vizier", self.server.url())]).expect("a valid fake URL")
    }

    /// Answers a mirror's cone search of `catalogue`.
    pub fn mirrors_cone(&mut self, catalogue: &str, status: usize, body: &str) -> Mock {
        self.server
            .mock("GET", "/vizier")
            .match_header("user-agent", USER_AGENT)
            .match_query(Matcher::UrlEncoded("-source".into(), catalogue.into()))
            .with_status(status)
            .with_header("content-type", "application/x-votable+xml")
            .with_body(body)
            .create()
    }

    /// Answers a crossmatch whose form holds every one of `fields`, each a
    /// part's name and value, such as `("cat2", "vizier:II/246/out")`.
    pub fn crossmatches(&mut self, fields: &[(&str, &str)], status: usize, body: &str) -> Mock {
        let parts = fields
            .iter()
            .map(|(name, value)| {
                Matcher::Regex(format!(
                    "name=\"{}\"[^\\r\\n]*\\r\\n(?:[^\\r\\n]+\\r\\n)*\\r\\n{}\\r\\n",
                    regex_escape(name),
                    regex_escape(value)
                ))
            })
            .collect();

        self.server
            .mock("POST", "/xmatch")
            .match_header("user-agent", USER_AGENT)
            .match_header(
                "content-type",
                Matcher::Regex("^multipart/form-data".into()),
            )
            .match_body(Matcher::AllOf(parts))
            .with_status(status)
            .with_header("content-type", "application/x-votable+xml")
            .with_body(body)
            .create()
    }

    /// Answers a name lookup. `escaped` is the query string the resolver must send.
    pub fn knows(&mut self, escaped: &str, body: &str) {
        self.server
            .mock("GET", "/sesame")
            .match_query(Matcher::Exact(escaped.into()))
            .with_body(body)
            .create();
    }

    pub fn job_url(&self) -> String {
        format!("{}{}", self.server.url(), job(""))
    }

    pub fn accepts(&mut self, adql: &str, limit: u64) {
        let location = self.job_url();
        self.server
            .mock("POST", "/tap/async")
            .match_header("user-agent", USER_AGENT)
            .match_body(Matcher::AllOf(vec![
                Matcher::UrlEncoded("REQUEST".into(), "doQuery".into()),
                Matcher::UrlEncoded("LANG".into(), "ADQL".into()),
                Matcher::UrlEncoded("RESPONSEFORMAT".into(), "fits".into()),
                Matcher::UrlEncoded("MAXREC".into(), limit.to_string()),
                Matcher::UrlEncoded("QUERY".into(), adql.into()),
                Matcher::UrlEncoded("PHASE".into(), "RUN".into()),
            ]))
            .with_status(303)
            .with_header("location", &location)
            .with_body(format!("Location: {location}"))
            .create();
    }

    pub fn rejects(&mut self, status: usize, content_type: &str, body: &str) {
        self.server
            .mock("POST", "/tap/async")
            .with_status(status)
            .with_header("content-type", content_type)
            .with_body(body)
            .create();
    }

    pub fn phases(&mut self, phases: &[&str]) {
        for phase in phases {
            self.server
                .mock("GET", job("/phase").as_str())
                .with_header("content-type", "text/plain;charset=UTF-8")
                .with_body(*phase)
                .create();
        }
    }

    pub fn serves(&mut self, path: &str, status: usize, content_type: &str, body: &[u8]) {
        self.server
            .mock("GET", job(path).as_str())
            .with_status(status)
            .with_header("content-type", content_type)
            .with_body(body)
            .create();
    }

    pub fn breaks(&mut self, path: &str, content_type: &str, start: &'static [u8]) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free local port");
        let address = listener.local_addr().expect("a bound local address");
        let content_type = content_type.to_string();

        thread::spawn(move || {
            if let Ok((stream, _)) = listener.accept() {
                let _ = cut_short(&stream, &content_type, start);
            }
        });

        self.server
            .mock("GET", job(path).as_str())
            .with_status(303)
            .with_header("location", &format!("http://{address}/"))
            .create();
    }

    pub fn deletes(&mut self) -> Mock {
        self.server
            .mock("DELETE", job("").as_str())
            .with_status(303)
            .with_header("location", &format!("{}/tap/async", self.server.url()))
            .create()
    }
}

fn regex_escape(text: &str) -> String {
    text.chars()
        .flat_map(|c| {
            let escape = "\\.+*?()|[]{}^$".contains(c).then_some('\\');
            escape.into_iter().chain([c])
        })
        .collect()
}

pub fn job(path: &str) -> String {
    format!("/tap/async/{JOB_ID}{path}")
}

fn cut_short(stream: &TcpStream, content_type: &str, start: &[u8]) -> io::Result<()> {
    let mut request = BufReader::new(stream);
    let mut line = String::new();
    while request.read_line(&mut line)? > 2 {
        line.clear();
    }

    let mut response = stream;
    write!(
        response,
        "HTTP/1.1 200 OK\r\ncontent-type: {content_type}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
        start.len() + 1
    )?;
    response.write_all(start)?;
    response.flush()?;

    stream.shutdown(Shutdown::Write)
}
