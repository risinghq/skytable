use gpui::{AppContext, AsyncWindowContext, WeakEntity};
use skytable_archive::{Backoff, Cancel, Client, Error, Job, Phase, Query};
use skytable_core::fits::ReadError;

use crate::document::{self, Loaded};
use crate::text;
use crate::workspace::Workspace;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Sending,
    Waiting(Phase),
    Downloading,
}

pub struct Fetched {
    pub loaded: Loaded,
    pub limit: u64,
    pub truncated: bool,
}

pub enum Failure {
    Archive(Error),
    Read { name: String, error: ReadError },
    Cancelled,
}

impl Failure {
    pub fn message(&self) -> String {
        match self {
            Failure::Archive(error) => text::archive_error(error),
            Failure::Read { name, error } => text::read_error(name, error),
            Failure::Cancelled => text::CANCELLED.into(),
        }
    }
}

impl From<Error> for Failure {
    fn from(error: Error) -> Failure {
        match error {
            Error::Cancelled => Failure::Cancelled,
            error => Failure::Archive(error),
        }
    }
}

pub async fn fetch(
    this: &WeakEntity<Workspace>,
    id: u64,
    client: Client,
    query: Query,
    name: String,
    cancel: Cancel,
    cx: &mut AsyncWindowContext,
) -> Result<Fetched, Failure> {
    let submitting = client.clone();
    let job = cx
        .background_spawn(async move { submitting.submit(&query) })
        .await?;

    let fetched = follow(this, id, &client, &job, name, &cancel, cx).await;

    cx.background_spawn(async move { client.delete(&job) })
        .detach();

    fetched
}

async fn follow(
    this: &WeakEntity<Workspace>,
    id: u64,
    client: &Client,
    job: &Job,
    name: String,
    cancel: &Cancel,
    cx: &mut AsyncWindowContext,
) -> Result<Fetched, Failure> {
    let mut backoff = Backoff::default();

    loop {
        if cancel.is_cancelled() {
            return Err(Failure::Cancelled);
        }

        let (polling, polled) = (client.clone(), job.clone());
        let phase = cx
            .background_spawn(async move { polling.poll(&polled) })
            .await?;
        show(this, id, Step::Waiting(phase), cx)?;

        if phase == Phase::Completed {
            break;
        }

        cx.background_executor().timer(backoff.pause()).await;
    }

    show(this, id, Step::Downloading, cx)?;

    let (client, job, cancel) = (client.clone(), job.clone(), cancel.clone());
    cx.background_spawn(async move { download(&client, &job, name, &cancel) })
        .await
}

fn download(client: &Client, job: &Job, name: String, cancel: &Cancel) -> Result<Fetched, Failure> {
    let folder = tempfile::tempdir().map_err(Error::Io)?;
    let path = folder.path().join(&name);

    let fetched = client.download(job, &path, cancel)?;
    let loaded =
        document::load(&path, fetched.truncated).map_err(|error| Failure::Read { name, error })?;

    Ok(Fetched {
        loaded,
        limit: job.limit(),
        truncated: fetched.truncated,
    })
}

fn show(
    this: &WeakEntity<Workspace>,
    id: u64,
    step: Step,
    cx: &mut AsyncWindowContext,
) -> Result<(), Failure> {
    this.update(cx, |this, cx| this.show_step(id, step, cx))
        .map_err(|_| Failure::Cancelled)
}
