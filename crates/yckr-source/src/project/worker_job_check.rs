use super::{DeclaredJob, ScheduledWorker};
use crate::worker_job_start::WorkerJobStart;
use yckr_core::failure::{Failure, diagnostic};
use yckr_core::optional_type::OptionalType;
use yckr_diagnostics::Diagnostic;

pub(super) struct WorkerJobCheck;

impl WorkerJobCheck {
    const HELP: &'static str = "The job name is the file name of a worker in server/workers that has a @Job marker, and the value that the scheduled worker's POST returns is the one model that the job's POST takes.";

    const GO_FORMS: &'static str = " In Go, POST returns Model, *Model, (Model, error) or (*Model, error). A nil model or an error starts no job.";

    pub(super) fn check(
        workers: &[ScheduledWorker],
        jobs: &[DeclaredJob],
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        diagnostics.extend(workers.iter().filter_map(|worker| {
            let start = worker.job_start.as_ref()?;
            Self::refusal(worker.relative(), start, jobs)
        }));
    }

    fn refusal(path: &str, start: &WorkerJobStart, jobs: &[DeclaredJob]) -> Option<Diagnostic> {
        jobs.iter()
            .find(|job| job.name() == start.job())
            .map_or_else(
                || Some(Self::unknown(path, start)),
                |job| Self::mismatch(path, start, job),
            )
    }

    fn unknown(path: &str, start: &WorkerJobStart) -> Diagnostic {
        let name = start.job();
        Self::refused(
            path,
            format!(
                "'{path}' starts the job '{name}', but no worker in server/workers declares @Job with that name"
            ),
        )
    }

    fn mismatch(path: &str, start: &WorkerJobStart, job: &DeclaredJob) -> Option<Diagnostic> {
        let fits = job.input() == Some(start.input());
        (!fits).then(|| Self::refused(path, Self::mismatch_message(path, start, job)))
    }

    fn mismatch_message(path: &str, start: &WorkerJobStart, job: &DeclaredJob) -> String {
        let (name, returns, worker) = (start.job(), start.input(), job.relative());
        let takes = job
            .input()
            .map_or_else(|| String::from("no input"), |input| format!("a {input}"));
        format!(
            "'{path}' starts the job '{name}' with a {returns}, but the job worker '{worker}' takes {takes}"
        )
    }

    fn help(path: &str) -> String {
        let language = path.rsplit_once('.').map_or("", |(_, extension)| extension);
        let go_forms = ["", Self::GO_FORMS][usize::from(OptionalType::is_go(language))];
        format!("{}{go_forms}", Self::HELP)
    }

    fn refused(path: &str, message: String) -> Diagnostic {
        diagnostic(
            Failure::yckr_code(WorkerJobStart::CODE),
            message,
            Some(Self::help(path)),
            None,
        )
    }
}
