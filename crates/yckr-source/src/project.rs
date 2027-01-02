mod access_check;
mod discovery_checks;
pub use discovery_checks::DiscoveryChecks;
mod capture_problem;
mod capture_vendor;
mod captured_file;
mod captured_sources;
mod declared_job;
mod discovered;
mod entry_metadata;
mod handler_node;
mod included_folders;
mod job_check;
mod job_input_check;
mod job_model_check;
#[cfg(test)]
#[allow(clippy::expect_used)]
mod job_model_check_tests;
mod job_request_check;
#[cfg(test)]
#[allow(clippy::expect_used)]
mod job_request_check_tests;
mod job_workers;
mod language_forms;
mod project_discovery;
mod role_source;
mod route_graph;
mod route_node;
#[cfg(test)]
#[allow(clippy::expect_used)]
mod route_task_tests;
mod scheduled_worker;
mod snapshot_context;
#[cfg(test)]
#[allow(clippy::expect_used)]
mod source_place_tests;
mod source_root_step;
mod source_walk;
#[cfg(test)]
#[allow(clippy::expect_used)]
mod stop_task_tests;
#[cfg(test)]
#[allow(clippy::expect_used)]
mod task_starter;
mod view_kind;
mod view_route;
mod view_source;
mod worker_job_check;
mod worker_schedules;
#[cfg(test)]
#[allow(clippy::expect_used)]
mod worker_task_tests;

pub use declared_job::DeclaredJob;
pub use handler_node::HandlerNode;
pub use project_discovery::ProjectDiscovery;
pub use route_graph::RouteGraph;
pub use route_node::RouteNode;
pub use scheduled_worker::ScheduledWorker;
pub use view_kind::ViewKind;
pub use yckr_core::companion_kind::CompanionKind;
pub use yckr_core::native_companion::NativeCompanion;

use crate::handler_declaration::{DeclaredHandler, OwnedSourceRoot};
use cap_std::fs::Dir;
use capture_problem::CaptureProblem;
use capture_vendor::CaptureVendor;
use captured_file::CapturedFile;
use captured_sources::CapturedSources;
use discovered::Discovered;
use entry_metadata::EntryMetadata;
use included_folders::IncludedFolders;
use job_check::JobCheck;
use job_input_check::JobInputCheck;
use job_model_check::JobModelCheck;
use job_request_check::JobRequestCheck;
use job_workers::JobWorkers;
use role_source::RoleSource;
use snapshot_context::SnapshotContext;
use source_root_step::SourceRootStep;
use source_walk::SourceWalk;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use view_route::ViewRoute;
use view_source::ViewSource;
use worker_job_check::WorkerJobCheck;
use worker_schedules::WorkerSchedules;

#[derive(Clone, Debug)]
pub struct Project {
    root: PathBuf,
    route_graph: RouteGraph,
    snapshot: Arc<OwnedSourceRoot>,
    capability: Arc<Dir>,
    middleware: Option<Arc<DeclaredHandler>>,
    identity: Option<Arc<DeclaredHandler>>,
    topics: yckr_core::topic_table::TopicTable,
    workers: Vec<ScheduledWorker>,
    jobs: Vec<DeclaredJob>,
    mount: yckr_core::routing::MountPath,
}

impl PartialEq for Project {
    fn eq(&self, other: &Self) -> bool {
        (&self.root, &self.route_graph) == (&other.root, &other.route_graph)
    }
}

impl Eq for Project {}

impl Project {
    pub const REMOTE_ROOTS: [&'static str; 2] = ["client/remotes", "client/clients"];

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    #[must_use]
    pub const fn route_graph(&self) -> &RouteGraph {
        &self.route_graph
    }

    pub fn snapshot_root(&self) -> &Path {
        self.snapshot.path()
    }

    pub fn load_application_for_server(
        &self,
        overrides: &crate::application::ServerOverrides,
    ) -> Result<crate::application::ApplicationConfig, crate::Failure> {
        crate::application::ApplicationConfig::load_directory_for_server(
            &self.capability(),
            overrides,
        )
    }

    pub fn capability(&self) -> Arc<Dir> {
        Arc::clone(&self.capability)
    }

    pub fn middleware(&self) -> Option<&Arc<DeclaredHandler>> {
        self.middleware.as_ref()
    }

    pub fn identity_provider(&self) -> Option<&Arc<DeclaredHandler>> {
        self.identity.as_ref()
    }

    pub fn topics(&self) -> &yckr_core::topic_table::TopicTable {
        &self.topics
    }

    pub fn workers(&self) -> &[ScheduledWorker] {
        &self.workers
    }

    pub fn jobs(&self) -> &[DeclaredJob] {
        &self.jobs
    }

    pub const fn mount(&self) -> &yckr_core::routing::MountPath {
        &self.mount
    }

    pub fn invocation_sources(&self) -> impl Iterator<Item = &Arc<DeclaredHandler>> + '_ {
        self.route_graph
            .routes()
            .iter()
            .flat_map(|route| route.handlers().iter().map(HandlerNode::source))
            .chain(self.middleware.iter())
            .chain(self.identity.iter())
            .chain(self.workers.iter().map(ScheduledWorker::source))
            .chain(self.jobs.iter().map(DeclaredJob::source))
    }
}

pub fn companion_kind(name: &str) -> Option<CompanionKind> {
    CompanionKind::from_file_name(name)
}

#[cfg(test)]
mod tests;
