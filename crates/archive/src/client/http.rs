use std::time::Duration;

use ureq::http::Response;
use ureq::{Agent, Body};
use url::Url;

use crate::{Error, tap};

pub const USER_AGENT: &str = concat!("skytable/", env!("CARGO_PKG_VERSION"));

const CONNECT: Duration = Duration::from_secs(20);
const READ: Duration = Duration::from_secs(60);

pub(crate) fn agent() -> Agent {
    agent_reading_for(READ)
}

pub(crate) fn agent_reading_for(read: Duration) -> Agent {
    Agent::config_builder()
        .user_agent(USER_AGENT)
        .http_status_as_error(false)
        .timeout_connect(Some(CONNECT))
        .timeout_per_read(Some(read))
        .build()
        .new_agent()
}

pub(super) fn get(agent: &Agent, url: &Url) -> Result<Response<Body>, Error> {
    let response = agent.get(url.as_str()).call()?;

    check(response)
}

pub(crate) fn get_text(agent: &Agent, url: &Url) -> Result<String, Error> {
    let mut response = get(agent, url)?;

    Ok(response.body_mut().read_to_string()?)
}

pub(super) fn post(
    agent: &Agent,
    url: &Url,
    form: &[(&str, String)],
) -> Result<Response<Body>, Error> {
    let response = agent
        .post(url.as_str())
        .config()
        .max_redirects(0)
        .build()
        .send_form(form.iter().map(|(key, value)| (*key, value.as_str())))?;

    check(response)
}

pub(super) fn delete(agent: &Agent, url: &Url) -> Result<(), Error> {
    let response = agent
        .delete(url.as_str())
        .config()
        .max_redirects(0)
        .build()
        .call()?;

    check(response)?;

    Ok(())
}

pub(crate) fn check(mut response: Response<Body>) -> Result<Response<Body>, Error> {
    let status = response.status();
    if status.is_success() || status.is_redirection() {
        return Ok(response);
    }

    let body = response.body_mut().read_to_string().unwrap_or_default();
    let error = match tap::error_message(&body) {
        Some(message) => Error::Query { message },
        None => Error::Status {
            status: status.as_u16(),
        },
    };

    Err(error)
}
