mod http;

use std::path::Path;
use std::time::Duration;

use ureq::Agent;
use url::Url;

pub use http::USER_AGENT;

use crate::{Cancel, Error, Fetched, Job, Phase, Query, result, tap, uws};

pub const GAIA: &str = "https://gea.esac.esa.int/tap-server/tap";

const FIRST_PAUSE: Duration = Duration::from_millis(250);
const LONGEST_PAUSE: Duration = Duration::from_secs(4);

#[derive(Clone, Debug)]
pub struct Client {
    agent: Agent,
    jobs: Url,
}

impl Client {
    pub fn new(service: &str) -> Result<Client, url::ParseError> {
        let mut jobs = Url::parse(service)?;
        jobs.path_segments_mut()
            .map_err(|()| url::ParseError::RelativeUrlWithCannotBeABaseBase)?
            .pop_if_empty()
            .push("async");

        Ok(Client {
            agent: http::agent(),
            jobs,
        })
    }

    pub fn gaia() -> Client {
        Client::new(GAIA).expect("the Gaia archive URL parses")
    }

    pub fn run(&self, query: &Query, path: &Path, cancel: &Cancel) -> Result<Fetched, Error> {
        let job = self.submit(query)?;

        let fetched = self
            .wait(&job, cancel)
            .and_then(|()| self.download(&job, path, cancel));

        let _ = self.delete(&job);

        fetched
    }

    pub fn submit(&self, query: &Query) -> Result<Job, Error> {
        let response = http::post(&self.agent, &self.jobs, &query.form())?;

        let location = response
            .headers()
            .get("location")
            .and_then(|value| value.to_str().ok())
            .ok_or_else(|| Error::Protocol("the archive created no job".to_owned()))?;
        let url = self
            .jobs
            .join(location)
            .ok()
            .filter(|url| !url.cannot_be_a_base())
            .ok_or_else(|| Error::Protocol(format!("the job address {location:?} is invalid")))?;

        Ok(Job::new(url, query.limit))
    }

    pub fn phase(&self, job: &Job) -> Result<Phase, Error> {
        http::get_text(&self.agent, &job.resource(&["phase"]))?.parse()
    }

    pub fn wait(&self, job: &Job, cancel: &Cancel) -> Result<(), Error> {
        let mut pause = FIRST_PAUSE;

        loop {
            cancel.check()?;

            match self.phase(job)? {
                Phase::Queued | Phase::Executing | Phase::Suspended => {}
                Phase::Completed => return Ok(()),
                Phase::Error => return Err(self.failure(job)),
                Phase::Aborted => return Err(Error::Aborted),
                Phase::Archived => return Err(Error::Archived),
                phase @ (Phase::Pending | Phase::Held | Phase::Unknown) => {
                    return Err(Error::Stalled { phase });
                }
            }

            cancel.sleep(pause)?;
            pause = (pause * 2).min(LONGEST_PAUSE);
        }
    }

    pub fn download(&self, job: &Job, path: &Path, cancel: &Cancel) -> Result<Fetched, Error> {
        cancel.check()?;
        let response = http::get(&self.agent, &job.resource(&["results", "result"]))?;

        result::save(
            response.into_body().into_reader(),
            path,
            job.limit(),
            cancel,
        )
    }

    pub fn abort(&self, job: &Job) -> Result<(), Error> {
        let form = [("PHASE", "ABORT".to_owned())];
        http::post(&self.agent, &job.resource(&["phase"]), &form)?;

        Ok(())
    }

    pub fn delete(&self, job: &Job) -> Result<(), Error> {
        http::delete(&self.agent, &job.resource(&[]))
    }

    fn failure(&self, job: &Job) -> Error {
        let message = self.error_summary(job).or_else(|| self.error_document(job));

        match message {
            Some(message) => Error::Query { message },
            None => Error::Protocol("the job failed without an error message".to_owned()),
        }
    }

    fn error_summary(&self, job: &Job) -> Option<String> {
        let document = http::get_text(&self.agent, &job.resource(&[])).ok()?;

        uws::error_summary(&document)
    }

    fn error_document(&self, job: &Job) -> Option<String> {
        match http::get_text(&self.agent, &job.resource(&["error"])) {
            Ok(document) => tap::error_message(&document),
            Err(Error::Query { message }) => Some(message),
            Err(_) => None,
        }
    }
}
