use super::{CapturedFile, CapturedSources, DeclaredJob, SnapshotContext, WorkerSchedules};
use crate::interpreters::Workers;
use crate::job::Job;
use crate::job_input::JobInput;
use std::path::Path;
use yckr_core::failure::{Failure, diagnostic, source_span};
use yckr_diagnostics::Diagnostic;

pub(super) struct JobWorkers;

impl JobWorkers {
    const WORKER_ROOT: &'static str = "server/workers/";
    const CODE: u16 = 1504;

    pub(super) fn discover(
        context: &SnapshotContext<'_>,
        captured: &CapturedSources,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Vec<DeclaredJob> {
        let configured = WorkerSchedules::configured(&captured.configs, &mut Vec::new());
        let declared = Self::declared(&captured.server, diagnostics);
        let untimed = Self::untimed(declared, &configured, diagnostics);
        Self::compiled_all(context, &captured.server, untimed, diagnostics)
    }

    fn declared(
        server_files: &[CapturedFile],
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Vec<(String, Job)> {
        server_files
            .iter()
            .filter_map(|file| Self::declared_in(file, diagnostics))
            .collect()
    }

    fn untimed(
        declared: Vec<(String, Job)>,
        configured: &Workers,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Vec<(String, Job)> {
        declared
            .into_iter()
            .filter(|(relative, _)| Self::once(configured, relative, diagnostics))
            .collect()
    }

    fn compiled_all(
        context: &SnapshotContext<'_>,
        server_files: &[CapturedFile],
        untimed: Vec<(String, Job)>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Vec<DeclaredJob> {
        untimed
            .into_iter()
            .filter_map(|(relative, job)| {
                Self::compiled(context, server_files, relative, job, diagnostics)
            })
            .collect()
    }

    fn declared_in(
        file: &CapturedFile,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<(String, Job)> {
        let portable = file.portable();
        let worker_bytes = portable
            .starts_with(Self::WORKER_ROOT)
            .then_some(file.bytes.as_slice())?;
        let source = std::str::from_utf8(worker_bytes).ok()?;
        let job = Job::declared(&portable, source)
            .map_err(|failure| diagnostics.extend_from_slice(failure.diagnostics()))
            .ok()
            .flatten()?;
        Some((portable, job))
    }

    fn once(configured: &Workers, relative: &str, diagnostics: &mut Vec<Diagnostic>) -> bool {
        let timed = configured.iter().any(|(name, _)| name == relative);
        if timed {
            diagnostics.push(Self::timed_job(relative));
        }
        !timed
    }

    fn timed_job(relative: &str) -> Diagnostic {
        diagnostic(
            Failure::yckr_code(Self::CODE),
            format!(
                "Worker '{relative}' declares Job and a .yckrrc interval; a job runs only when a route starts it"
            ),
            Some(String::from("Delete the .yckrrc entry or the Job marker.")),
            source_span(relative, 0, relative.len()),
        )
    }

    fn compiled(
        context: &SnapshotContext<'_>,
        server_files: &[CapturedFile],
        relative: String,
        job: Job,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<DeclaredJob> {
        let file = server_files
            .iter()
            .find(|file| file.relative == Path::new(&relative))?;
        let input = Self::input(&relative, &file.bytes, diagnostics)?;
        let source = context
            .discover_handler(&file.relative, file.bytes.clone())
            .map_err(|failure| diagnostics.extend_from_slice(failure.diagnostics()))
            .ok()?;
        Some(DeclaredJob {
            relative,
            job,
            source,
            input,
        })
    }

    fn input(
        relative: &str,
        bytes: &[u8],
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Option<String>> {
        let source = std::str::from_utf8(bytes).ok()?;
        JobInput::declared(relative, source)
            .map_err(|failure| diagnostics.extend_from_slice(failure.diagnostics()))
            .ok()
    }
}
