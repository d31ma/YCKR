use super::{
    CapturedFile, CapturedSources, DeclaredJob, JobModelCheck, JobRequestCheck, SnapshotContext,
    WorkerSchedules,
};
use crate::handler_declaration::lowercase_extension;
use crate::interpreters::Workers;
use crate::job::Job;
use crate::job_input::JobInput;
use std::path::Path;
use std::sync::Arc;
use yckr_core::failure::{Failure, diagnostic, source_span};
use yckr_core::plan::{ParameterSource, Route, RouteParameter};
use yckr_core::route_types::{ModelTable, RouteTypes, Shape};
use yckr_diagnostics::Diagnostic;

pub(super) struct JobWorkers;

impl JobWorkers {
    const WORKER_ROOT: &'static str = "server/workers/";
    const CODE: u16 = 1504;
    const INPUT_NAME: &'static str = "input";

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
        let root = context.source_root.path();
        diagnostics.extend(JobModelCheck::refusal(root, &relative, input.as_deref()));
        diagnostics.extend(JobRequestCheck::refusal(root, &relative, input.as_deref()));
        let contents = std::str::from_utf8(&file.bytes).unwrap_or_default();
        let (input_shape, input_models) = Self::typed_input(
            context.source_root.path(),
            &relative,
            contents,
            input.as_deref(),
        );
        let source = context
            .discover_handler(&file.relative, file.bytes.clone())
            .map_err(|failure| diagnostics.extend_from_slice(failure.diagnostics()))
            .ok()?;
        Some(DeclaredJob {
            relative,
            job,
            source,
            input,
            input_shape,
            input_models: Arc::new(input_models),
        })
    }

    fn typed_input(
        root: &Path,
        relative: &str,
        contents: &str,
        input: Option<&str>,
    ) -> (Option<Shape>, ModelTable) {
        input
            .and_then(|written| Self::resolved_input(root, relative, contents, written))
            .map_or_else(
                || (None, ModelTable::default()),
                |(shape, models)| (Some(shape), models),
            )
    }

    fn resolved_input(
        root: &Path,
        relative: &str,
        contents: &str,
        written: &str,
    ) -> Option<(Shape, ModelTable)> {
        let extension = lowercase_extension(Path::new(relative));
        let mut routes = [Self::input_route(written)];
        let models = RouteTypes::resolve(&extension, root, contents, &mut routes).ok()?;
        let [route] = routes;
        let input = route.parameters.into_iter().next()?;
        Some((input.shape, models))
    }

    fn input_route(written: &str) -> Route {
        Route {
            documentation: format!("@param {{{written}}} {}", Self::INPUT_NAME),
            parameters: vec![Self::input_parameter(written)],
            ..Route::default()
        }
    }

    fn input_parameter(written: &str) -> RouteParameter {
        RouteParameter {
            source: ParameterSource::Body,
            name: String::from(Self::INPUT_NAME),
            code_name: String::from(Self::INPUT_NAME),
            type_text: written.to_owned(),
            shape: Shape::Any,
        }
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

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::super::{DeclaredJob, ProjectDiscovery};
    use super::JobWorkers;
    use serde_json::json;
    use std::path::Path;
    use tempfile::TempDir;
    use yckr_core::route_types::Shape;

    struct WorkerProject;

    impl WorkerProject {
        const PAGE: [&'static str; 2] = ["client/pages/view.html", "<main>Page</main>"];
        const TYPESCRIPT_MODEL: [&'static str; 2] = [
            "server/models/Mirror.ts",
            "export interface Mirror {\n  name: string;\n}\n",
        ];
        const TYPESCRIPT: [[&'static str; 2]; 2] = [
            Self::TYPESCRIPT_MODEL,
            [
                "server/workers/mirror.ts",
                "@Job({\"mostseconds\":60})\nclass Handler { static POST(mirror: Mirror) { return {}; } }\n",
            ],
        ];
        const JAVASCRIPT: [[&'static str; 2]; 2] = [
            Self::TYPESCRIPT_MODEL,
            [
                "server/workers/mirror.js",
                "@Job({\"mostseconds\":60})\nclass Handler {\n  /** @param {Mirror} mirror */\n  static POST(request, mirror) { return {}; }\n}\n",
            ],
        ];
        const JAVA: [[&'static str; 2]; 2] = [
            [
                "server/models/Mirror.java",
                "public record Mirror(String name) {}\n",
            ],
            [
                "server/workers/mirror.java",
                "@Job({\"mostseconds\":60})\nclass Handler { static Object POST(Mirror mirror) { return null; } }\n",
            ],
        ];
        const PYTHON: [[&'static str; 2]; 2] = [
            [
                "server/models/Mirror.py",
                "from dataclasses import dataclass\n\n\n@dataclass\nclass Mirror:\n    name: str\n",
            ],
            [
                "server/workers/mirror.py",
                "@job({\"mostseconds\":60})\nclass Handler:\n    @staticmethod\n    def POST(request, mirror: Mirror):\n        return {}\n",
            ],
        ];
        const LUA: [[&'static str; 2]; 2] = [
            [
                "server/models/Mirror.lua",
                "---@class Mirror\n---@field name string\nMirror = {}\n",
            ],
            [
                "server/workers/mirror.lua",
                "-- @Job({\"mostseconds\":60})\n---@class Handler\nHandler = {}\n\n---@param mirror Mirror\n---@return nil\nfunction Handler.POST(mirror)\nend\n",
            ],
        ];
        const FSHARP: [[&'static str; 2]; 2] = [
            [
                "server/models/Mirror.fs",
                "type Mirror = { name: string }\n",
            ],
            [
                "server/workers/mirror.fs",
                "[<Job({\"mostseconds\":60})>]\ntype Handler() =\n    static member POST(mirror: Mirror) : obj = null\n",
            ],
        ];
        const CPP: [[&'static str; 2]; 2] = [
            [
                "server/models/Mirror.hpp",
                "class Mirror {\npublic:\n    std::string name;\n};\n",
            ],
            [
                "server/workers/mirror.hpp",
                "class [[Job({\"mostseconds\":60})]] Handler { public: void POST(Mirror mirror) {} };\n",
            ],
        ];
        const RUBY_MODEL: [&'static str; 2] = [
            "server/models/Mirror.rb",
            "class Mirror\n  # @return [String]\n  attr_accessor :name\nend\n",
        ];
        const WITHOUT_INPUT: [&'static str; 2] = [
            "server/workers/mirror.ts",
            "@Job({\"mostseconds\":60})\nclass Handler { static POST(request) { return {}; } }\n",
        ];

        fn written(files: &[[&str; 2]]) -> TempDir {
            let root = tempfile::tempdir().expect("project");
            for [relative, contents] in files {
                Self::write(&root.path().join(relative), contents);
            }
            root
        }

        fn write(path: &Path, contents: &str) {
            std::fs::create_dir_all(path.parent().expect("parent")).expect("directory");
            std::fs::write(path, contents).expect("source");
        }

        fn job(files: &[[&str; 2]]) -> DeclaredJob {
            let root = Self::written(&[&[Self::PAGE], files].concat());
            let project = ProjectDiscovery::discover(root.path()).expect("discovery");
            project.jobs().first().expect("job").clone()
        }

        fn mirror() -> Shape {
            Shape::Model(String::from("Mirror"))
        }

        fn proves_its_model(files: &[[&str; 2]]) {
            let job = Self::job(files);
            let shape = job.input_shape().expect("shape");
            let checked = |value| job.input_models().check(shape, &value, "input");
            assert_eq!(shape, &Self::mirror());
            assert_eq!(checked(json!({"name": "photos"})), Ok(()));
            assert_eq!(
                checked(json!({})),
                Err(String::from("'input.name' is required"))
            );
        }
    }

    #[test]
    fn a_typescript_job_gives_the_shape_and_the_models_of_its_input() {
        WorkerProject::proves_its_model(&WorkerProject::TYPESCRIPT);
    }

    #[test]
    fn a_javascript_job_gives_the_shape_and_the_models_of_its_documented_input() {
        WorkerProject::proves_its_model(&WorkerProject::JAVASCRIPT);
    }

    #[test]
    fn a_java_job_gives_the_shape_and_the_models_of_its_input() {
        WorkerProject::proves_its_model(&WorkerProject::JAVA);
    }

    #[test]
    fn a_python_job_gives_the_shape_and_the_models_of_its_input() {
        WorkerProject::proves_its_model(&WorkerProject::PYTHON);
    }

    #[test]
    fn a_lua_job_gives_the_shape_and_the_models_of_its_documented_input() {
        WorkerProject::proves_its_model(&WorkerProject::LUA);
    }

    #[test]
    fn an_fsharp_job_gives_the_shape_and_the_models_of_its_input() {
        WorkerProject::proves_its_model(&WorkerProject::FSHARP);
    }

    #[test]
    fn a_cpp_job_gives_the_shape_and_the_models_of_its_input() {
        WorkerProject::proves_its_model(&WorkerProject::CPP);
    }

    #[test]
    fn a_ruby_input_type_resolves_to_its_model() {
        let root = WorkerProject::written(&[WorkerProject::RUBY_MODEL]);
        let (shape, models) =
            JobWorkers::typed_input(root.path(), "server/workers/mirror.rb", "", Some("Mirror"));
        let shape = shape.expect("shape");
        assert_eq!(shape, WorkerProject::mirror());
        assert!(models.check(&shape, &json!({}), "input").is_err());
    }

    #[test]
    fn a_job_without_an_input_gives_no_shape_and_no_models() {
        let job = WorkerProject::job(&[
            WorkerProject::TYPESCRIPT_MODEL,
            WorkerProject::WITHOUT_INPUT,
        ]);
        assert_eq!(job.input_shape(), None);
        assert!(job.input_models().models.is_empty());
    }

    #[test]
    fn a_job_whose_input_is_not_a_model_still_starts_and_gives_no_shape() {
        let [_, worker] = WorkerProject::TYPESCRIPT;
        let job = WorkerProject::job(&[worker]);
        assert_eq!(job.input(), Some("Mirror"));
        assert_eq!(job.input_shape(), None);
        assert!(job.input_models().models.is_empty());
    }
}
