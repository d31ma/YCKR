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
            .ok()?;
        Self::refuse_plain_input(&portable, source, job.as_ref(), diagnostics);
        Some((portable, job?))
    }

    fn refuse_plain_input(
        relative: &str,
        source: &str,
        job: Option<&Job>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let checked = Self::plain_text_worker(relative, job);
        let input = checked.then(|| JobInput::declared(relative, source));
        let refused = input.is_some_and(|found| !matches!(found, Ok(None)));
        diagnostics.extend(refused.then(|| Self::plain_input(relative)));
    }

    fn plain_text_worker(relative: &str, job: Option<&Job>) -> bool {
        let cpp = yckr_core::cpp_source::CppSource::is_cpp(Path::new(relative));
        [job.is_none(), cpp] == [true, false]
    }

    fn plain_input(relative: &str) -> Diagnostic {
        diagnostic(
            Failure::yckr_code(Self::CODE),
            format!(
                "Worker '{relative}' has a POST input but no @Job marker; only a job worker's POST takes an input, the model that its @StartsJob method returns"
            ),
            Some(String::from(
                "Add a @Job marker to the worker, or remove the parameter after `request`.",
            )),
            source_span(relative, 0, relative.len()),
        )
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
                "Worker '{relative}' declares Job and a .yckrrc interval; a job never runs on an interval"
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
        let input = Self::input(&relative, &file.bytes)
            .map_err(|failure| diagnostics.extend_from_slice(failure.diagnostics()))
            .ok()?;
        let started = Self::refuse_server_input(&relative, job, input.as_deref());
        diagnostics.extend(started);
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

    fn refuse_server_input(relative: &str, job: Job, input: Option<&str>) -> Option<Diagnostic> {
        let model = input.filter(|_| job.start_with_server)?;
        Some(diagnostic(
            Failure::yckr_code(Self::CODE),
            format!(
                "Job worker '{relative}' starts with the server, so its POST takes no input, but it takes a {model}"
            ),
            Some(String::from(
                "Remove the parameter, or remove startwithserver and start the job from a route or a scheduled worker.",
            )),
            source_span(relative, 0, relative.len()),
        ))
    }

    fn input(relative: &str, bytes: &[u8]) -> Result<Option<String>, Failure> {
        let source = std::str::from_utf8(bytes).unwrap_or_default();
        JobInput::declared(relative, source)
    }
}
