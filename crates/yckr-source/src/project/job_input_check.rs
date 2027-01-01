use super::DeclaredJob;
use super::language_forms::LanguageForms;
use crate::yon::CSharpTask;
use yckr_core::failure::{Failure, diagnostic};
use yckr_core::optional_type::OptionalType;
use yckr_core::plan::Route;
use yckr_core::route_types::RouteTypes;
use yckr_diagnostics::Diagnostic;

pub(super) struct JobInputCheck;

impl JobInputCheck {
    const CODE: u16 = 1504;
    const HELP: &'static str = "A route with @StartsJob returns the input of the job: the one model the job worker's POST takes. Make the two types the same.";
    const FORMS: [(&'static str, &'static str); 4] = [
        (
            "go",
            " In Go the method returns Model or (Model, error). A route that returns an error starts no job.",
        ),
        (
            "rs",
            " In Rust the method returns Model or Result<Model, E>. A route that returns an error starts no job.",
        ),
        (
            "cs",
            " In C# the method returns Model, Task<Model> or ValueTask<Model>. A route that throws an error starts no job.",
        ),
        (
            "fs",
            " In F# the method returns Model, Task<Model> or ValueTask<Model>. A route that throws an error starts no job.",
        ),
    ];
    const RETURNS_TAG: &'static str = "@returns";

    pub(super) fn refusals(routes: &[(&str, &Route)], jobs: &[DeclaredJob]) -> Vec<Diagnostic> {
        routes
            .iter()
            .filter_map(|(path, route)| Self::refusal(path, route, jobs))
            .collect()
    }

    fn refusal(path: &str, route: &Route, jobs: &[DeclaredJob]) -> Option<Diagnostic> {
        let name = route.starts_job.as_deref()?;
        let job = jobs.iter().find(|job| job.name() == name)?;
        let returns = Self::returns(route);
        let language = LanguageForms::language(path);
        let finished = CSharpTask::result(language, returns.trim());
        let input = OptionalType::without_error(language, finished);
        let matches = job.input() == Some(input);
        (!matches).then(|| Self::mismatch(path, &returns, job))
    }

    fn returns(route: &Route) -> String {
        if !route.returns.is_empty() {
            return route.returns.clone();
        }
        RouteTypes::documented_type(&route.documentation, Self::RETURNS_TAG, "")
    }

    fn mismatch(path: &str, returns: &str, job: &DeclaredJob) -> Diagnostic {
        diagnostic(
            Failure::yckr_code(Self::CODE),
            Self::message(path, returns, job),
            Some(LanguageForms::help(path, Self::HELP, &Self::FORMS)),
            None,
        )
    }

    fn message(path: &str, returns: &str, job: &DeclaredJob) -> String {
        if returns.is_empty() {
            return Self::untyped_message(path, job);
        }
        Self::typed_message(path, returns, job)
    }

    fn untyped_message(path: &str, job: &DeclaredJob) -> String {
        let name = job.name();
        let input = job.input().unwrap_or("Model");
        format!(
            "'{path}' starts the job '{name}', but its route has no return type. Write the job input as its return type: '-> {input}' in Python, ': {input}' where the language types returns, or a doc comment line '@returns {{{input}}}' (JavaScript) or '@return {input}' (Ruby, PHP, Lua)"
        )
    }

    fn typed_message(path: &str, returns: &str, job: &DeclaredJob) -> String {
        let name = job.name();
        let worker = job.relative();
        job.input().map_or_else(
            || format!("'{path}' starts the job '{name}' with a {returns}, but the job worker '{worker}' takes no input"),
            |input| format!("'{path}' starts the job '{name}' with a {returns}, but the job worker '{worker}' takes a {input}"),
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
        const STARTER: &str = "server/controllers/MirrorsController.rs";
        const FORMS: &str = "In Rust the method returns Model or Result<Model, E>";

        fn jobs(returns: &str) -> Result<usize, String> {
            let root = tempfile::tempdir().expect("project");
            let starter = format!(
                "#[RequestRoute(\"/mirrors\")]\n#[Public]\nstruct MirrorsController {{}}\nimpl MirrorsController {{\n    fn new() -> Self {{ Self {{}} }}\n    #[PostRoute(\"/run\")]\n    #[StartsJob(\"mirror\")]\n    fn post_mirror(&self) -> {returns} {{ panic!(\"not run\") }}\n}}\n"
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
    fn a_rust_route_may_return_the_job_input_and_an_error() {
        for returns in [
            "Mirror",
            "Result<Mirror, DiskFull>",
            "std::result::Result<Mirror, DiskFull>",
            "Result<Mirror, Box<dyn std::error::Error>>",
            "Result<\n    Mirror,\n    DiskFull,\n>",
        ] {
            assert_eq!(RustStarter::jobs(returns), Ok(1), "{returns}");
        }
    }

    #[test]
    fn a_rust_route_with_another_form_is_refused_with_the_rust_forms() {
        for returns in [
            "Order",
            "Result<Order, DiskFull>",
            "Result<Vec<Mirror>, DiskFull>",
            "Result<Option<Mirror>, DiskFull>",
            "Option<Mirror>",
        ] {
            let rendered = RustStarter::jobs(returns).expect_err(returns);
            assert!(rendered.contains("YC1504"), "{returns}: {rendered}");
            assert!(rendered.contains("takes a Mirror"), "{returns}: {rendered}");
            assert!(
                rendered.contains(RustStarter::FORMS),
                "{returns}: {rendered}"
            );
            assert!(!rendered.contains("In Go"), "{returns}: {rendered}");
        }
    }
}
