use super::CppYonController;
use crate::Failure;
use crate::job::Job;
use crate::schedule::Schedule;
use crate::tac_cpp::{
    CppAttribute, CppClass, CppFailure, CppFile, CppMarkerCheck, CppMember, CppMemberKind,
    CppParameter,
};
use crate::worker_job_start::WorkerJobStart;
use std::path::Path;
use yckr_core::cpp_type_text::CppTypeText;
use yckr_core::plan::{ParameterSource, Route, RouteParameter};
use yckr_core::shape::Shape;

pub struct CppYonWorker;

impl CppYonWorker {
    const FOLDER: &'static str = "server/workers";
    const CLASS: &'static str = "Handler";
    const METHOD: &'static str = "POST";
    const SCHEDULE: &'static str = "Schedule";
    const JOB: &'static str = "Job";
    const STARTS_JOB: &'static str = "StartsJob";
    const MOST_JOB_INPUTS: usize = 1;
    const JOB_SHAPE: &'static str = "A C++ job worker in server/workers is a `class [[Job({...})]] Handler` with a `POST` method that takes at most one model, the job input, for example `void POST(Mirror mirror) {}`";
    const SHAPE: &'static str = "A C++ worker in server/workers is a `class Handler` with a `POST()` method that takes no parameters; the runtime calls it on the worker's schedule, for example `class [[Schedule({\"fixedDelaySeconds\":300})]] Handler { public: void POST() {} };`";

    pub fn is_worker(path: &Path) -> bool {
        path.starts_with(Self::FOLDER)
    }

    pub fn read(path: &Path, source: &str) -> Result<CppYonController, Failure> {
        let file = CppFile::read(path, source)?;
        CppMarkerCheck::check(path, &file.class)?;
        let route = Self::route(path, &file.class)?;
        Ok(CppYonController {
            file,
            source: source.to_owned(),
            path: path.to_path_buf(),
            routes: vec![route],
        })
    }

    pub fn schedule(relative: &str, source: &str) -> Result<Option<Schedule>, Failure> {
        let file = CppFile::read(Path::new(relative), source)?;
        Self::class_marker(&file.class, Self::SCHEDULE)
            .map(|(at, arguments)| Schedule::written(relative, at, arguments))
            .transpose()
    }

    pub fn job(relative: &str, source: &str) -> Result<Option<Job>, Failure> {
        let file = CppFile::read(Path::new(relative), source)?;
        Self::class_marker(&file.class, Self::JOB)
            .map(|(at, arguments)| Job::written(relative, at, arguments))
            .transpose()
    }

    pub fn job_input(relative: &str, source: &str) -> Result<Option<String>, Failure> {
        let path = Path::new(relative);
        let file = CppFile::read(path, source)?;
        let route = Self::route(path, &file.class)?;
        Ok(route
            .parameters
            .first()
            .map(|parameter| parameter.type_text.clone()))
    }

    pub fn job_start(relative: &str, source: &str) -> Result<Option<WorkerJobStart>, Failure> {
        let file = CppFile::read(Path::new(relative), source)?;
        file.class
            .members
            .iter()
            .find_map(Self::job_marker)
            .map(|(member, marker)| {
                let returns = (member.name == Self::METHOD).then(|| member.plain_type());
                WorkerJobStart::written(relative, marker.at, &marker.arguments, returns.as_deref())
            })
            .transpose()
    }

    fn job_marker(member: &CppMember) -> Option<(&CppMember, &CppAttribute)> {
        member
            .markers
            .iter()
            .find(|marker| marker.name == Self::STARTS_JOB)
            .map(|marker| (member, marker))
    }

    fn class_marker<'a>(class: &'a CppClass, name: &str) -> Option<(usize, &'a str)> {
        class
            .markers
            .iter()
            .find(|marker| marker.name == name)
            .map(|marker| (marker.at, marker.arguments.as_str()))
    }

    fn route(path: &Path, class: &CppClass) -> Result<Route, Failure> {
        let job = Self::class_marker(class, Self::JOB).is_some();
        let most = usize::from(job) * Self::MOST_JOB_INPUTS;
        let named = class.name == Self::CLASS;
        let post = class.members.iter().find(|member| {
            [
                named,
                member.kind == CppMemberKind::Method,
                member.name == Self::METHOD,
                member.parameters.len() <= most,
            ] == [true, true, true, true]
        });
        post.map(Self::post_route)
            .ok_or_else(|| Self::shape_failure(path, class, job))
    }

    fn post_route(member: &CppMember) -> Route {
        Route {
            verb: String::from(Self::METHOD),
            method: member.name.clone(),
            returns: member.plain_type(),
            parameters: member
                .parameters
                .iter()
                .map(Self::input_parameter)
                .collect(),
            ..Route::default()
        }
    }

    fn input_parameter(parameter: &CppParameter) -> RouteParameter {
        RouteParameter {
            source: ParameterSource::Body,
            name: parameter.name.clone(),
            code_name: parameter.name.clone(),
            type_text: CppTypeText::plain(&parameter.type_text),
            shape: Shape::default(),
        }
    }

    fn shape_failure(path: &Path, class: &CppClass, job: bool) -> Failure {
        let shape = if job { Self::JOB_SHAPE } else { Self::SHAPE };
        CppFailure::coded(
            Failure::yckr_code(CppYonController::CODE),
            path,
            class.name_at,
            shape,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::CppYonWorker;
    use std::path::Path;

    fn read(source: &str) -> String {
        format!(
            "{:?}",
            CppYonWorker::read(Path::new("server/workers/mirror.cpp"), source)
                .map(|read| read.routes)
        )
    }

    #[test]
    fn a_scheduled_worker_post_with_a_parameter_is_refused() {
        let found = read(
            "class [[Schedule({\"fixedDelaySeconds\":30})]] Handler { public: void POST(Mirror mirror) {} };\n",
        );
        assert!(found.contains("takes no parameters"), "{found}");
    }

    #[test]
    fn a_job_worker_post_takes_one_model_and_not_two() {
        let one = read(
            "class [[Job({\"mostseconds\":60})]] Handler { public: void POST(Mirror mirror) {} };\n",
        );
        let two = read(
            "class [[Job({\"mostseconds\":60})]] Handler { public: void POST(Mirror a, Mirror b) {} };\n",
        );
        assert!(one.contains("type_text: \"Mirror\""), "{one}");
        assert!(two.contains("at most one model"), "{two}");
    }
}
