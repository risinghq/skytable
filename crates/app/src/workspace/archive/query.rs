use std::sync::Arc;

use gpui::{AppContext, AsyncWindowContext, WeakEntity};
use skytable_archive::{Backoff, Cancel, Client, Error, Job, Phase, Progress, Query};
use skytable_core::fits::{self, ReadError};
use skytable_core::table::{Column, Table};

use crate::document::Loaded;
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

pub struct Request {
    pub id: u64,
    pub client: Client,
    pub query: Query,
    pub name: String,
    pub cancel: Cancel,
    pub progress: Progress,
}

pub async fn fetch(
    this: &WeakEntity<Workspace>,
    request: Request,
    cx: &mut AsyncWindowContext,
) -> Result<Fetched, Failure> {
    let (submitting, query) = (request.client.clone(), request.query.clone());
    let job = cx
        .background_spawn(async move { submitting.submit(&query) })
        .await?;

    let client = request.client.clone();
    let fetched = follow(this, request, &job, cx).await;

    cx.background_spawn(async move { client.delete(&job) })
        .detach();

    fetched
}

async fn follow(
    this: &WeakEntity<Workspace>,
    request: Request,
    job: &Job,
    cx: &mut AsyncWindowContext,
) -> Result<Fetched, Failure> {
    let mut backoff = Backoff::default();

    loop {
        if request.cancel.is_cancelled() {
            return Err(Failure::Cancelled);
        }

        let (polling, polled) = (request.client.clone(), job.clone());
        let phase = cx
            .background_spawn(async move { polling.poll(&polled) })
            .await?;
        show(this, request.id, Step::Waiting(phase), cx)?;

        if phase == Phase::Completed {
            break;
        }

        cx.background_executor().timer(backoff.pause()).await;
    }

    show(this, request.id, Step::Downloading, cx)?;

    let job = job.clone();
    cx.background_spawn(async move { download(&request, &job) })
        .await
}

fn download(request: &Request, job: &Job) -> Result<Fetched, Failure> {
    let Request {
        client,
        name,
        cancel,
        progress,
        ..
    } = request;

    let folder = tempfile::tempdir().map_err(Error::Io)?;
    let path = folder.path().join(name);

    let fetched = client.download(job, &path, cancel, progress)?;
    let document = fits::read_path(&path).map_err(|error| Failure::Read {
        name: name.clone(),
        error,
    })?;

    let loaded = Loaded::new(
        name.clone(),
        name_magnitudes(document.table),
        fetched.truncated || document.truncated,
    );

    Ok(Fetched {
        loaded,
        limit: job.limit(),
        truncated: fetched.truncated,
    })
}

fn name_magnitudes(table: Table) -> Table {
    let rows = table.rows();
    let columns = table.columns().to_vec();
    drop(table);

    let columns = columns
        .into_iter()
        .map(Arc::unwrap_or_clone)
        .map(|mut column| {
            if column.unit.is_none() && is_magnitude_name(&column) {
                column.unit = Some("mag".into());
            }
            column
        })
        .collect();

    Table::new(rows, columns).expect("each column keeps its length")
}

fn is_magnitude_name(column: &Column) -> bool {
    let name = column.name.to_ascii_lowercase();
    name.ends_with("_abs") || name.ends_with("_mag")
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
