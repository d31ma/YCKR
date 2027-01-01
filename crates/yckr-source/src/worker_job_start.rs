use crate::Failure;
use crate::lua_source::LuaView;
use crate::own_line_marker::OwnLineMarker;
use crate::yon::parser::WorkerReturns;
use crate::yon::{CSharpTask, WorkerRoot};
use std::ops::Range;
use std::path::Path;
use yckr_core::cpp_source::CppSource;
use yckr_core::failure::{diagnostic, source_span};
use yckr_core::job_rule::JobRule;
use yckr_core::optional_type::OptionalType;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkerJobStart {
    job: String,
    input: String,
}

impl WorkerJobStart {
    pub const CODE: u16 = 1505;
    const NAMES: [&'static str; 2] = ["StartsJob", "starts_job"];
    const LUA_MARKER: (&'static str, &'static str) = ("-- @StartsJob(", "--  StartsJob(");
    const BEFORE_NAME: [char; 4] = ['@', '[', '<', ':'];
    const NAME: &'static str = "StartsJob on a worker takes the name of a job in server/workers, written in quotes, with only lowercase letters and digits, for example StartsJob(\"mirror\")";
    const PLACE: &'static str = "StartsJob in a worker belongs directly on the POST method, because the value that POST returns is the input of the job";
    const TWICE: &'static str =
        "A worker starts one job. Keep one StartsJob marker, or split the work into two workers";
    const OWN_LINE: &'static str =
        "Write StartsJob on its own line before the POST method, without a namespace";
    const UNTYPED: &'static str = "A worker with StartsJob needs a written return type on POST: the model that the job's POST method takes, or that model or nothing. In JavaScript write `@returns {Mirror | null}`";
    const HELP: &'static str = "The value that a scheduled worker's POST returns is the input of the job. An empty value starts no job.";

    pub fn declared(relative: &str, source: &str) -> Result<Option<Self>, Failure> {
        let cpp = CppSource::is_cpp(Path::new(relative));
        Self::routed(cpp, relative, source)
    }

    pub fn erased(path: &Path, source: &str) -> Option<String> {
        let relative = path.to_string_lossy().replace('\\', "/");
        let read = [WorkerRoot::is_worker(path), !CppSource::is_cpp(path)] == [true, true];
        let lines = read.then(|| OwnLineMarker::find(&relative, source, &Self::NAMES).ok())??;
        let (marker, comment) = Self::LUA_MARKER;
        let plain = source.replace(marker, comment);
        let text = [source, &plain][usize::from(yckr_core::lua_syntax::is_lua(path))];
        let blanked = lines.iter().fold(text.to_owned(), Self::blanked);
        (blanked != source).then_some(blanked)
    }

    pub fn written(
        relative: &str,
        at: usize,
        arguments: &str,
        returns: Option<&str>,
    ) -> Result<Self, Failure> {
        let language = relative.rsplit_once('.').map_or("", |(_, value)| value);
        let job =
            JobRule::job_name(arguments).ok_or_else(|| Self::failure(relative, at, Self::NAME))?;
        let returns = returns.ok_or_else(|| Self::failure(relative, at, Self::PLACE))?;
        let finished = CSharpTask::result(language, returns.trim());
        let input = OptionalType::value(language, finished);
        Self::refuse_when(input.is_empty(), relative, at, Self::UNTYPED)?;
        Ok(Self { job, input })
    }

    pub fn job(&self) -> &str {
        &self.job
    }

    pub fn input(&self) -> &str {
        &self.input
    }

    fn blanked(text: String, line: &Range<usize>) -> String {
        let mut blanked = text;
        let blank = yckr_core::polyglot::blank_out(&blanked[line.clone()]);
        blanked.replace_range(line.clone(), &blank);
        blanked
    }

    fn routed(cpp: bool, relative: &str, source: &str) -> Result<Option<Self>, Failure> {
        if cpp {
            return crate::yon_cpp::CppYonWorker::job_start(relative, source);
        }
        Self::declared_outside_cpp(relative, source)
    }

    fn declared_outside_cpp(relative: &str, source: &str) -> Result<Option<Self>, Failure> {
        LuaView::of(Path::new(relative), source).map_or_else(
            || Self::declared_in_text(relative, source),
            |view| Self::declared_in_lua(&view),
        )
    }

    fn declared_in_lua(view: &LuaView) -> Result<Option<Self>, Failure> {
        let shadow = view.path().to_string_lossy().replace('\\', "/");
        Self::declared_in_text(&shadow, view.text()).map_err(|failure| view.failure(&failure))
    }

    fn declared_in_text(relative: &str, source: &str) -> Result<Option<Self>, Failure> {
        let lines = OwnLineMarker::find(relative, source, &Self::NAMES)
            .map_err(|error| Self::failure(relative, 0, error))?;
        Self::refuse_other_forms(relative, source, &lines)?;
        let second = lines.get(1).map(|line| line.start);
        Self::refuse_when(
            second.is_some(),
            relative,
            second.unwrap_or_default(),
            Self::TWICE,
        )?;
        lines
            .first()
            .map(|line| Self::read(relative, source, line))
            .transpose()
    }

    fn read(relative: &str, source: &str, line: &Range<usize>) -> Result<Self, Failure> {
        let text = &source[line.clone()];
        let arguments = text
            .split_once('(')
            .and_then(|(_, rest)| rest.rsplit_once(')'))
            .map_or("", |(inside, _)| inside);
        let returns = WorkerReturns::read(Path::new(relative), source, line.end);
        Self::written(relative, line.start, arguments, returns.as_deref())
    }

    fn refuse_other_forms(
        relative: &str,
        source: &str,
        lines: &[Range<usize>],
    ) -> Result<(), Failure> {
        let language = relative.rsplit_once('.').map_or("", |(_, value)| value);
        let mask = yckr_core::lexical::code_mask(language, source);
        let code = OwnLineMarker::visible_code(source, &mask.code);
        let other = Self::marker_names(&code)
            .into_iter()
            .find(|at| !lines.iter().any(|line| line.contains(at)));
        Self::refuse_when(
            other.is_some(),
            relative,
            other.unwrap_or_default(),
            Self::OWN_LINE,
        )
    }

    fn marker_names(code: &str) -> Vec<usize> {
        Self::NAMES
            .iter()
            .flat_map(|name| code.match_indices(name))
            .filter(|(at, name)| Self::is_marker_name(code, *at, name))
            .map(|(at, _)| at)
            .collect()
    }

    fn is_marker_name(code: &str, at: usize, name: &str) -> bool {
        let marked = code[..at].ends_with(Self::BEFORE_NAME);
        let called = code[at + name.len()..].trim_start().starts_with('(');
        [marked, called] == [true, true]
    }

    fn refuse_when(refused: bool, relative: &str, at: usize, message: &str) -> Result<(), Failure> {
        (!refused)
            .then_some(())
            .ok_or_else(|| Self::failure(relative, at, message))
    }

    fn failure(relative: &str, at: usize, message: &str) -> Failure {
        Failure::one(diagnostic(
            Failure::yckr_code(Self::CODE),
            message,
            Some(String::from(Self::HELP)),
            source_span(relative, at, at + 1),
        ))
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic)]
#[path = "worker_job_start_tests.rs"]
mod tests;
