use crate::Failure;
use crate::job::Job;
use crate::yon::WorkerRoot;
use std::path::Path;

#[derive(Clone, Copy)]
pub enum ParsedRoot<'a> {
    Authored,
    JobWorker,
    Gateway(&'a str),
}

impl<'a> ParsedRoot<'a> {
    pub fn authored(path: &Path, source: &str) -> Result<Self, Failure> {
        let relative = path.to_string_lossy().replace('\\', "/");
        let job = WorkerRoot::is_worker(path)
            .then(|| Job::declared(&relative, source))
            .transpose()?
            .flatten();
        Ok(job.map_or(Self::Authored, |_| Self::JobWorker))
    }

    pub(super) fn gateway(self) -> Option<&'a str> {
        match self {
            Self::Gateway(name) => Some(name),
            Self::Authored | Self::JobWorker => None,
        }
    }

    pub(super) fn is_job(self) -> bool {
        matches!(self, Self::JobWorker)
    }
}
