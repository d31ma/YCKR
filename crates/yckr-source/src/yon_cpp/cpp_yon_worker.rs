use super::CppYonController;
use crate::Failure;
use crate::job::Job;
use crate::schedule::Schedule;
use crate::tac_cpp::{CppClass, CppFailure, CppFile, CppMarkerCheck, CppMemberKind};
use std::path::Path;
use yckr_core::plan::Route;

pub struct CppYonWorker;

impl CppYonWorker {
    const FOLDER: &'static str = "server/workers";
    const CLASS: &'static str = "Handler";
    const METHOD: &'static str = "POST";
    const SCHEDULE: &'static str = "Schedule";
    const JOB: &'static str = "Job";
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

    fn class_marker<'a>(class: &'a CppClass, name: &str) -> Option<(usize, &'a str)> {
        class
            .markers
            .iter()
            .find(|marker| marker.name == name)
            .map(|marker| (marker.at, marker.arguments.as_str()))
    }

    fn route(path: &Path, class: &CppClass) -> Result<Route, Failure> {
        let named = class.name == Self::CLASS;
        let post = class.members.iter().find(|member| {
            [
                named,
                member.kind == CppMemberKind::Method,
                member.name == Self::METHOD,
                member.parameters.is_empty(),
            ] == [true, true, true, true]
        });
        post.map(|member| Route {
            verb: String::from(Self::METHOD),
            method: member.name.clone(),
            returns: member.plain_type(),
            ..Route::default()
        })
        .ok_or_else(|| {
            CppFailure::coded(
                Failure::yckr_code(CppYonController::CODE),
                path,
                class.name_at,
                Self::SHAPE,
            )
        })
    }
}
