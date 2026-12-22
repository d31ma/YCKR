use crate::handler_declaration::DeclaredHandler;
use crate::worker_job_start::WorkerJobStart;
use std::sync::Arc;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScheduledWorker {
    pub(super) relative: String,
    pub(super) every_seconds: u64,
    pub(super) initial_seconds: u64,
    pub(super) changes_outgoing_hosts: Option<String>,
    pub(super) job_start: Option<WorkerJobStart>,
    pub(super) source: Arc<DeclaredHandler>,
}

impl ScheduledWorker {
    pub fn relative(&self) -> &str {
        &self.relative
    }

    pub const fn initial_seconds(&self) -> u64 {
        self.initial_seconds
    }

    pub const fn every_seconds(&self) -> u64 {
        self.every_seconds
    }

    pub fn changes_outgoing_hosts(&self) -> Option<&str> {
        self.changes_outgoing_hosts.as_deref()
    }

    pub fn starts_job(&self) -> Option<&str> {
        self.job_start.as_ref().map(WorkerJobStart::job)
    }

    pub const fn source(&self) -> &Arc<DeclaredHandler> {
        &self.source
    }
}
