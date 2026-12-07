mod backoff;
pub(crate) mod http;

use std::path::Path;

use ureq::Agent;
use url::Url;

pub use backoff::Backoff;
pub use http::USER_AGENT;

use crate::{Cancel, Error, Fetched, Job, Phase, Progress, Query, result, tap, uws};

pub const GAIA: &str = "https://gea.esac.esa.int/tap-server/tap";
pub const GAIA_ROW_CAP: u64 = 3_000_000;
pub const VIZIER: &str = "https://tapvizier.cds.unistra.fr/TAPVizieR/tap";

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

    pub fn vizier() -> Client {
        Client::new(VIZIER).expect("the VizieR archive URL parses")
    }

    pub fn run(
        &self,
        query: &Query,
        path: &Path,
        cancel: &Cancel,
        progress: &Progress,
    ) -> Result<Fetched, Error> {
        let job = self.submit(query)?;

        let fetched = self
            .wait(&job, cancel)
            .and_then(|()| self.download(&job, path, cancel, progress));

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

    pub fn poll(&self, job: &Job) -> Result<Phase, Error> {
        match self.phase(job)? {
            phase @ (Phase::Queued | Phase::Executing | Phase::Suspended | Phase::Completed) => {
                Ok(phase)
            }
            Phase::Error => Err(self.failure(job)),
            Phase::Aborted => Err(Error::Aborted),
            Phase::Archived => Err(Error::Archived),
            phase @ (Phase::Pending | Phase::Held | Phase::Unknown) => {
                Err(Error::Stalled { phase })
            }
        }
    }

    pub fn wait(&self, job: &Job, cancel: &Cancel) -> Result<(), Error> {
        let mut backoff = Backoff::default();

        loop {
            cancel.check()?;

            if self.poll(job)? == Phase::Completed {
                return Ok(());
            }

            cancel.sleep(backoff.pause())?;
        }
    }

    pub fn download(
        &self,
        job: &Job,
        path: &Path,
        cancel: &Cancel,
        progress: &Progress,
    ) -> Result<Fetched, Error> {
        cancel.check()?;
        let response = http::get(&self.agent, &job.resource(&["results", "result"]))?;

        result::save(
            response.into_body().into_reader(),
            path,
            job.limit(),
            cancel,
            progress,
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
        let summary_failure = match self.error_message(job, &[], uws::error_summary) {
            Ok(Some(message)) => return Error::Query { message },
            Ok(None) => None,
            Err(error) => Some(error),
        };

        match self.error_message(job, &["error"], tap::error_message) {
            Ok(Some(message)) => Error::Query { message },
            Ok(None) => summary_failure.unwrap_or_else(|| {
                Error::Protocol("the job failed without an error message".to_owned())
            }),
            Err(error) => summary_failure.unwrap_or(error),
        }
    }

    fn error_message(
        &self,
        job: &Job,
        resource: &[&str],
        parse: fn(&str) -> Option<String>,
    ) -> Result<Option<String>, Error> {
        match http::get_text(&self.agent, &job.resource(resource)) {
            Ok(document) => Ok(parse(&document)),
            Err(Error::Query { message }) => Ok(Some(message)),
            Err(error) => Err(error),
        }
    }
}
