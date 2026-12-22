use crate::Failure;
use serde_json::{Map, Value};
use yckr_core::failure::{diagnostic, source_span};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Job {
    pub most_seconds: u64,
    pub most_at_once: u64,
    pub most_waiting: u64,
    pub restart: bool,
    pub start_with_server: bool,
    pub restart_after_seconds: Option<u64>,
}

impl Job {
    const NAMES: [&str; 2] = ["Job", "job"];
    const KEYS: [&str; 6] = [
        Self::MOST_SECONDS,
        Self::MOST_AT_ONCE,
        Self::MOST_WAITING,
        Self::RESTART,
        Self::START_WITH_SERVER,
        Self::RESTART_AFTER,
    ];
    const MOST_SECONDS: &str = "mostseconds";
    const MOST_AT_ONCE: &str = "mostatonce";
    const MOST_WAITING: &str = "mostwaiting";
    const RESTART: &str = "restart";
    const START_WITH_SERVER: &str = "startwithserver";
    const RESTART_AFTER: &str = "restartafterseconds";
    const RESTART_AFTER_LIMIT: u64 = 3_600;
    const RESTART_ALONE: &str = "Job.restartafterseconds needs \"startwithserver\":true, because only a job that starts with the server is started again after a failure";
    const RESTART_TWICE: &str = "Job.restart and Job.startwithserver cannot both be true: a job that starts with the server already starts at every server start";
    const SECONDS_LIMIT: u64 = 86_400;
    const AT_ONCE_LIMIT: u64 = 1_024;
    const WAITING_LIMIT: u64 = 100_000;
    const DEFAULT_WAITING: u64 = 100;
    const CODE: u16 = 1504;

    pub fn declared(relative: &str, source: &str) -> Result<Option<Self>, Failure> {
        let cpp = yckr_core::cpp_source::CppSource::is_cpp(std::path::Path::new(relative));
        Self::routed(cpp, relative, source)
    }

    pub fn written(relative: &str, at: usize, arguments: &str) -> Result<Self, Failure> {
        let object = Self::object(relative, at, &format!("({arguments})"))?;
        Self::from_object(relative, at, &object)
    }

    fn routed(cpp: bool, relative: &str, source: &str) -> Result<Option<Self>, Failure> {
        if cpp {
            return crate::yon_cpp::CppYonWorker::job(relative, source);
        }
        Self::declared_outside_cpp(relative, source)
    }

    fn declared_outside_cpp(relative: &str, source: &str) -> Result<Option<Self>, Failure> {
        crate::lua_source::LuaView::of(std::path::Path::new(relative), source).map_or_else(
            || Self::declared_in_text(relative, source),
            |view| Self::declared_in_lua(&view),
        )
    }

    fn declared_in_lua(view: &crate::lua_source::LuaView) -> Result<Option<Self>, Failure> {
        let shadow = view.path().to_string_lossy().replace('\\', "/");
        Self::declared_in_text(&shadow, view.text()).map_err(|failure| view.failure(&failure))
    }

    fn declared_in_text(relative: &str, source: &str) -> Result<Option<Self>, Failure> {
        let lines = crate::own_line_marker::OwnLineMarker::find(relative, source, &Self::NAMES)
            .map_err(|error| Self::failure(relative, 0, error))?;
        let first = lines.first();
        Self::refuse_second(relative, &lines)?;
        first
            .map(|line| Self::parse(relative, line.start, &source[line.clone()]))
            .transpose()
    }

    fn refuse_second(relative: &str, lines: &[std::ops::Range<usize>]) -> Result<(), Failure> {
        let Some(second) = lines.get(1) else {
            return Ok(());
        };
        Err(Self::failure(
            relative,
            second.start,
            "A worker declares one Job marker",
        ))
    }

    fn parse(relative: &str, at: usize, line: &str) -> Result<Self, Failure> {
        let object = Self::object(relative, at, line)?;
        Self::from_object(relative, at, &object)
    }

    fn from_object(
        relative: &str,
        at: usize,
        object: &Map<String, Value>,
    ) -> Result<Self, Failure> {
        Self::refuse_unknown_keys(relative, at, object)?;
        let most_seconds = Self::number(relative, at, object, Self::MOST_SECONDS, None)?;
        let most_at_once = Self::number(relative, at, object, Self::MOST_AT_ONCE, Some(1))?;
        let most_waiting = Self::number(
            relative,
            at,
            object,
            Self::MOST_WAITING,
            Some(Self::DEFAULT_WAITING),
        )?;
        let restart = Self::flag(relative, at, object, Self::RESTART)?;
        let start_with_server = Self::flag(relative, at, object, Self::START_WITH_SERVER)?;
        let restart_after_seconds = Self::restart_after(relative, at, object)?;
        Self {
            most_seconds,
            most_at_once,
            most_waiting,
            restart,
            start_with_server,
            restart_after_seconds,
        }
        .checked_starts(relative, at)
    }

    fn refuse_unknown_keys(
        relative: &str,
        at: usize,
        object: &Map<String, Value>,
    ) -> Result<(), Failure> {
        let unknown = object
            .keys()
            .find(|key| !Self::KEYS.contains(&key.as_str()));
        let Some(key) = unknown else {
            return Ok(());
        };
        Err(Self::failure(
            relative,
            at,
            format!(
                "Job does not know `{key}`; it accepts mostseconds and the optional mostatonce, mostwaiting, restart, startwithserver and restartafterseconds"
            ),
        ))
    }

    fn number(
        relative: &str,
        at: usize,
        object: &Map<String, Value>,
        key: &str,
        default: Option<u64>,
    ) -> Result<u64, Failure> {
        let found = object.get(key).map(Value::as_u64);
        let value = found.unwrap_or(default);
        let range = Self::range(key);
        value
            .filter(|value| range.contains(value))
            .ok_or_else(|| Self::out_of_range(relative, at, key, &range))
    }

    fn range(key: &str) -> std::ops::RangeInclusive<u64> {
        match key {
            Self::MOST_SECONDS => 1..=Self::SECONDS_LIMIT,
            Self::MOST_AT_ONCE => 1..=Self::AT_ONCE_LIMIT,
            Self::RESTART_AFTER => 1..=Self::RESTART_AFTER_LIMIT,
            _ => 0..=Self::WAITING_LIMIT,
        }
    }

    fn out_of_range(
        relative: &str,
        at: usize,
        key: &str,
        range: &std::ops::RangeInclusive<u64>,
    ) -> Failure {
        let message = format!(
            "Job.{key} must be a whole number from {} to {}",
            range.start(),
            range.end()
        );
        Self::failure(relative, at, message)
    }

    fn checked_starts(self, relative: &str, at: usize) -> Result<Self, Failure> {
        let alone = [self.start_with_server, self.restart_after_seconds.is_some()];
        if alone == [false, true] {
            return Err(Self::failure(relative, at, Self::RESTART_ALONE));
        }
        if [self.start_with_server, self.restart] == [true, true] {
            return Err(Self::failure(relative, at, Self::RESTART_TWICE));
        }
        Ok(self)
    }

    fn restart_after(
        relative: &str,
        at: usize,
        object: &Map<String, Value>,
    ) -> Result<Option<u64>, Failure> {
        object
            .contains_key(Self::RESTART_AFTER)
            .then(|| Self::number(relative, at, object, Self::RESTART_AFTER, None))
            .transpose()
    }

    fn flag(
        relative: &str,
        at: usize,
        object: &Map<String, Value>,
        key: &str,
    ) -> Result<bool, Failure> {
        let Some(value) = object.get(key) else {
            return Ok(false);
        };
        value
            .as_bool()
            .ok_or_else(|| Self::failure(relative, at, format!("Job.{key} must be true or false")))
    }

    fn object(relative: &str, at: usize, line: &str) -> Result<Map<String, Value>, Failure> {
        let open = line.find('(');
        let close = line.rfind(')');
        let inside = open
            .zip(close)
            .filter(|(open, close)| close > open)
            .map(|(open, close)| &line[open + 1..close]);
        let parsed = inside.and_then(|text| serde_json::from_str::<Value>(text).ok());
        let Some(Value::Object(object)) = parsed else {
            return Err(Self::failure(
                relative,
                at,
                "Job needs one strict JSON object on its own line, for example @Job({\"mostseconds\":3600})",
            ));
        };
        Ok(object)
    }

    fn failure(relative: &str, at: usize, message: impl Into<String>) -> Failure {
        let help = "A job worker declares its longest time with one own-line Job marker, \
             for example @Job({\"mostseconds\":3600}); it never has a Schedule.";
        Failure::one(diagnostic(
            Failure::yckr_code(Self::CODE),
            message,
            Some(String::from(help)),
            source_span(relative, at, at + 1),
        ))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::Job;

    const FULL: &str = "{\"mostseconds\":60,\"mostatonce\":2,\"mostwaiting\":10,\"restart\":true}";

    fn expected() -> Job {
        Job {
            most_seconds: 60,
            most_at_once: 2,
            most_waiting: 10,
            restart: true,
            start_with_server: false,
            restart_after_seconds: None,
        }
    }

    fn sources() -> Vec<(&'static str, String)> {
        vec![
            (
                "server/workers/mirror.js",
                format!("@Job({FULL})\nclass Handler {{ static POST() {{ return {{}}; }} }}"),
            ),
            (
                "server/workers/mirror.ts",
                format!("@Job({FULL})\nclass Handler {{ static POST() {{ return {{}}; }} }}"),
            ),
            (
                "server/workers/mirror.py",
                format!("@job({FULL})\nclass Handler:\n    pass"),
            ),
            (
                "server/workers/mirror.php",
                format!("#[Job({FULL})]\nclass Handler {{}}"),
            ),
            (
                "server/workers/mirror.java",
                format!("@Job({FULL})\nclass Handler {{}}"),
            ),
            (
                "server/workers/mirror.kt",
                format!("@Job({FULL})\nclass Handler {{}}"),
            ),
            (
                "server/workers/mirror.cs",
                format!("[Job({FULL})]\nclass Handler {{}}"),
            ),
            (
                "server/workers/mirror.rs",
                format!("#[Job({FULL})]\nstruct Handler {{}}"),
            ),
            (
                "server/workers/mirror.rb",
                format!("#[Job({FULL})]\nclass Handler\nend"),
            ),
            (
                "server/workers/mirror.fs",
                format!("[<Job({FULL})>]\ntype Handler() =\n    static member POST() = ()"),
            ),
            (
                "server/workers/mirror.dart",
                format!("@Job({FULL})\nclass Handler {{}}"),
            ),
            (
                "server/workers/mirror.go",
                format!("// @Job({FULL})\ntype Handler struct{{}}"),
            ),
            (
                "server/workers/mirror.lua",
                format!(
                    "-- @Job({FULL})\n---@class Handler\nHandler = {{}}\n\n---@return nil\nfunction Handler.POST()\nend\n"
                ),
            ),
            (
                "server/workers/mirror.hpp",
                format!(
                    "#pragma once\n\nclass [[Job({FULL})]] Handler {{\npublic:\n    void POST() {{}}\n}};\n"
                ),
            ),
        ]
    }

    #[test]
    fn every_worker_language_reads_the_same_job_settings() {
        for (relative, source) in sources() {
            let job = Job::declared(relative, &source)
                .unwrap_or_else(|failure| panic!("{relative}: {failure:?}"));
            assert_eq!(job, Some(expected()), "{relative}");
        }
    }

    #[test]
    fn a_job_with_only_its_longest_time_takes_the_defaults() {
        let source = "@Job({\"mostseconds\":3600})\nclass Handler {}";
        let job = Job::declared("server/workers/mirror.ts", source).expect("job");
        assert_eq!(
            job,
            Some(Job {
                most_seconds: 3600,
                most_at_once: 1,
                most_waiting: 100,
                restart: false,
                start_with_server: false,
                restart_after_seconds: None,
            })
        );
    }

    #[test]
    fn every_worker_language_reads_a_job_that_starts_with_the_server() {
        let settings = "{\"mostseconds\":60,\"startwithserver\":true,\"restartafterseconds\":30}";
        for (relative, source) in sources() {
            let job = Job::declared(relative, &source.replace(FULL, settings))
                .unwrap_or_else(|failure| panic!("{relative}: {failure:?}"))
                .unwrap_or_else(|| panic!("{relative}: no job"));
            assert!(job.start_with_server, "{relative}");
            assert_eq!(job.restart_after_seconds, Some(30), "{relative}");
        }
    }

    #[test]
    fn a_job_that_starts_with_the_server_may_leave_out_the_restart() {
        let source = "@Job({\"mostseconds\":60,\"startwithserver\":true})\nclass Handler {}";
        let job = Job::declared("server/workers/mirror.ts", source).expect("job");
        let found = job.map(|job| (job.start_with_server, job.restart_after_seconds));
        assert_eq!(found, Some((true, None)));
    }

    #[test]
    fn a_worker_without_a_job_marker_has_no_job() {
        let source = "@Schedule({\"fixedDelaySeconds\":30})\nclass Handler {}";
        let job = Job::declared("server/workers/beat.ts", source).expect("read");
        assert_eq!(job, None);
    }

    #[test]
    fn bad_job_settings_are_refused() {
        let cases = [
            ("{\"mostatonce\":1}", "mostseconds"),
            ("{\"mostseconds\":0}", "mostseconds"),
            ("{\"mostseconds\":86401}", "mostseconds"),
            ("{\"mostseconds\":1.5}", "mostseconds"),
            ("{\"mostseconds\":\"60\"}", "mostseconds"),
            ("{\"mostseconds\":60,\"mostatonce\":0}", "mostatonce"),
            ("{\"mostseconds\":60,\"mostatonce\":1025}", "mostatonce"),
            ("{\"mostseconds\":60,\"mostwaiting\":100001}", "mostwaiting"),
            ("{\"mostseconds\":60,\"restart\":\"yes\"}", "restart"),
            ("{\"mostseconds\":60,\"every\":1}", "every"),
            ("60", "strict JSON object"),
            (
                "{\"mostseconds\":60,\"startwithserver\":1}",
                "Job.startwithserver must be true or false",
            ),
            (
                "{\"mostseconds\":60,\"startwithserver\":true,\"restartafterseconds\":0}",
                "Job.restartafterseconds must be a whole number from 1 to 3600",
            ),
            (
                "{\"mostseconds\":60,\"startwithserver\":true,\"restartafterseconds\":3601}",
                "Job.restartafterseconds must be a whole number from 1 to 3600",
            ),
            (
                "{\"mostseconds\":60,\"startwithserver\":true,\"restartafterseconds\":null}",
                "Job.restartafterseconds must be a whole number from 1 to 3600",
            ),
            (
                "{\"mostseconds\":60,\"restartafterseconds\":30}",
                "Job.restartafterseconds needs",
            ),
            (
                "{\"mostseconds\":60,\"startwithserver\":false,\"restartafterseconds\":30}",
                "Job.restartafterseconds needs",
            ),
            (
                "{\"mostseconds\":60,\"startwithserver\":true,\"restart\":true}",
                "cannot both be true",
            ),
            (
                "{\"mostseconds\":60,\"startWithServer\":true}",
                "startwithserver",
            ),
        ];
        for (settings, expected) in cases {
            let source = format!("@Job({settings})\nclass Handler {{}}");
            let failure = Job::declared("server/workers/mirror.ts", &source).expect_err(settings);
            assert!(
                format!("{failure:?}").contains(expected),
                "{settings}: {failure:?}"
            );
        }
    }

    #[test]
    fn a_second_job_marker_is_refused() {
        let source = "@Job({\"mostseconds\":60})\n@Job({\"mostseconds\":60})\nclass Handler {}";
        let failure = Job::declared("server/workers/mirror.ts", source).expect_err("twice");
        assert!(
            format!("{failure:?}").contains("one Job marker"),
            "{failure:?}"
        );
    }

    #[test]
    fn a_bad_cpp_job_marker_is_refused() {
        let source = "#pragma once\n\nclass [[Job({\"mostatonce\":1})]] Handler {\npublic:\n    void POST() {}\n};\n";
        let failure = Job::declared("server/workers/mirror.hpp", source).expect_err("refused");
        assert!(
            format!("{failure:?}").contains("mostseconds"),
            "{failure:?}"
        );
    }

    #[test]
    fn lowering_erases_the_job_marker_without_adding_a_runtime() {
        let cases = [
            (
                "server/workers/mirror.js",
                format!("@Job({FULL})\nclass Handler {{ static POST() {{ return {{}}; }} }}\n"),
                "@Job",
            ),
            (
                "server/workers/mirror.py",
                format!(
                    "@job({FULL})\nclass Handler:\n    @staticmethod\n    def POST(request):\n        return {{}}\n"
                ),
                "@job",
            ),
            (
                "server/workers/mirror.php",
                format!(
                    "#[Job({FULL})]\nclass Handler {{ public static function POST($request) {{ return []; }} }}\n"
                ),
                "Job(",
            ),
            (
                "server/workers/mirror.rs",
                format!(
                    "#[Job({FULL})]\nstruct Handler {{}}\nimpl Handler {{ fn POST(&self) -> Json {{ Json::null() }} }}\n"
                ),
                "Job(",
            ),
            (
                "server/workers/mirror.go",
                format!(
                    "// @Job({FULL})\ntype Handler struct{{}}\n\nfunc (Handler) POST() any {{ return nil }}\n"
                ),
                "Job(",
            ),
        ];
        for (relative, source, marker) in cases {
            let lowered = crate::behavior::lower(std::path::Path::new(relative), &source, "yon")
                .unwrap_or_else(|failure| panic!("{relative}: {failure:?}"))
                .unwrap_or_else(|| panic!("{relative}: the marker was left in place"));
            assert!(!lowered.contains(marker), "{relative}: {lowered}");
            assert!(
                !lowered.contains("BehaviorContext"),
                "{relative}: {lowered}"
            );
            assert_eq!(lowered.len(), source.len(), "{relative}: source shifted");
        }
    }
}
