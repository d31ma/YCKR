use super::{DeclaredJob, ScheduledWorker};
use crate::worker_job_start::WorkerJobStart;
use yckr_core::failure::{Failure, diagnostic};
use yckr_diagnostics::Diagnostic;

pub(super) struct WorkerJobCheck;

impl WorkerJobCheck {
    const HELP: &'static str = "The job name is the file name of a worker in server/workers that has a @Job marker, and the value that the scheduled worker's POST returns is the one model that the job's POST takes.";

    const FORMS: [(&'static str, &'static str); 4] = [
        (
            "go",
            " In Go, POST returns Model, *Model, (Model, error) or (*Model, error). A nil model or an error starts no job.",
        ),
        (
            "rs",
            " In Rust, POST returns Model, Option<Model>, Result<Model, E> or Result<Option<Model>, E>. None or an error starts no job.",
        ),
        (
            "cs",
            " In C#, POST returns Model, Model?, Task<Model?> or ValueTask<Model?>. An empty value starts no job.",
        ),
        (
            "fs",
            " In F#, POST returns Model, Model option, Task<Model option> or ValueTask<Model option>. None starts no job.",
        ),
    ];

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
        let forms = Self::FORMS
            .iter()
            .find(|(named, _)| *named == language)
            .map_or("", |(_, forms)| forms);
        format!("{}{forms}", Self::HELP)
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

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use crate::project::ProjectDiscovery;
    use std::fs;

    struct RustStarter;

    impl RustStarter {
        const FILES: [(&str, &str); 4] = [
            ("client/pages/tac.html", "<main>Page</main>"),
            (
                "server/models/Mirror.rs",
                "pub struct Mirror {\n    pub name: String,\n}\n",
            ),
            (
                "server/models/Order.rs",
                "pub struct Order {\n    pub count: i64,\n}\n",
            ),
            (
                "server/workers/mirror.rs",
                "#[Job({\"mostseconds\":60})]\nstruct Handler {}\nimpl Handler {\n    fn POST(mirror: Mirror) {}\n}\n",
            ),
        ];
        const STARTER: &str = "server/workers/beat.rs";
        const FORMS: &str = "In Rust, POST returns Model, Option<Model>, Result<Model, E> or Result<Option<Model>, E>";

        fn jobs(returns: &str) -> Result<usize, String> {
            let root = tempfile::tempdir().expect("project");
            let starter = format!(
                "#[Schedule({{\"fixedDelaySeconds\":30}})]\nstruct Handler {{}}\nimpl Handler {{\n    #[StartsJob(\"mirror\")]\n    fn POST() -> {returns} {{ panic!(\"not run\") }}\n}}\n"
            );
            let files = Self::FILES
                .into_iter()
                .chain([(Self::STARTER, starter.as_str())]);
            for (relative, text) in files {
                let path = root.path().join(relative);
                fs::create_dir_all(path.parent().expect("parent")).expect("folder");
                fs::write(path, text).expect("source");
            }
            ProjectDiscovery::discover(root.path())
                .map(|project| project.jobs().len())
                .map_err(|failure| failure.to_string())
        }
    }

    #[test]
    fn a_rust_scheduled_worker_may_return_the_job_input_and_an_error() {
        for returns in [
            "Mirror",
            "Option<Mirror>",
            "Result<Mirror, DiskFull>",
            "Result<Option<Mirror>, DiskFull>",
            "std::result::Result<Option<Mirror>, DiskFull>",
            "Result<\n    Mirror,\n    DiskFull,\n>",
        ] {
            assert_eq!(RustStarter::jobs(returns), Ok(1), "{returns}");
        }
    }

    #[test]
    fn a_rust_scheduled_worker_with_another_form_is_refused_with_the_rust_forms() {
        for returns in [
            "Order",
            "Result<Order, DiskFull>",
            "Result<Vec<Mirror>, DiskFull>",
        ] {
            let rendered = RustStarter::jobs(returns).expect_err(returns);
            assert!(rendered.contains("YC1505"), "{returns}: {rendered}");
            assert!(rendered.contains("takes a Mirror"), "{returns}: {rendered}");
            assert!(
                rendered.contains(RustStarter::FORMS),
                "{returns}: {rendered}"
            );
            assert!(!rendered.contains("In Go"), "{returns}: {rendered}");
        }
    }
}
