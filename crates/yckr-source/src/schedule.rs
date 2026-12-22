use crate::Failure;
use serde_json::{Map, Value};
use yckr_core::failure::{diagnostic, source_span};
use yckr_core::outgoing_hosts_rule::OutgoingHostsRule;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Schedule {
    pub every_seconds: u64,
    pub initial_seconds: u64,
    pub changes_outgoing_hosts: Option<String>,
}

impl Schedule {
    const MIN_SECONDS: u64 = 1;
    const MAX_SECONDS: u64 = 86_400;
    const OUTGOING_HOSTS: &'static str = "changesOutgoingHosts";
    const KEYS: [&str; 3] = [
        "fixedDelaySeconds",
        "initialDelaySeconds",
        Self::OUTGOING_HOSTS,
    ];
    const NAMES: [&str; 2] = ["Schedule", "schedule"];

    pub fn declared(relative: &str, source: &str) -> Result<Option<Self>, Failure> {
        let cpp = yckr_core::cpp_source::CppSource::is_cpp(std::path::Path::new(relative));
        Self::routed(cpp, relative, source)
    }

    pub fn written(relative: &str, at: usize, arguments: &str) -> Result<Self, Failure> {
        parse(relative, at, &format!("({arguments})"))
    }

    fn outgoing_hosts(
        relative: &str,
        at: usize,
        object: &Map<String, Value>,
    ) -> Result<Option<String>, Failure> {
        object
            .get(Self::OUTGOING_HOSTS)
            .map(|group| {
                OutgoingHostsRule::group_name(&group.to_string()).ok_or_else(|| {
                    failure(
                        relative,
                        at,
                        "Schedule.changesOutgoingHosts must be the name of a group from outgoing.runtime, with only lowercase letters and digits",
                    )
                })
            })
            .transpose()
    }

    fn routed(cpp: bool, relative: &str, source: &str) -> Result<Option<Self>, Failure> {
        if cpp {
            return crate::yon_cpp::CppYonWorker::schedule(relative, source);
        }
        Self::declared_outside_cpp(relative, source)
    }

    fn declared_outside_cpp(relative: &str, source: &str) -> Result<Option<Self>, Failure> {
        crate::lua_source::LuaView::of(std::path::Path::new(relative), source).map_or_else(
            || declared(relative, source),
            |view| Self::declared_in_lua(&view),
        )
    }

    fn declared_in_lua(view: &crate::lua_source::LuaView) -> Result<Option<Self>, Failure> {
        let shadow = view.path().to_string_lossy().replace('\\', "/");
        declared(&shadow, view.text()).map_err(|failure| view.failure(&failure))
    }
}

pub fn declared(relative: &str, source: &str) -> Result<Option<Schedule>, Failure> {
    let lines = crate::own_line_marker::OwnLineMarker::find(relative, source, &Schedule::NAMES)
        .map_err(|error| failure(relative, 0, error))?;
    if let Some(second) = lines.get(1) {
        return Err(failure(
            relative,
            second.start,
            "A worker declares one Schedule marker; split the work into two workers instead",
        ));
    }
    lines
        .first()
        .map(|line| parse(relative, line.start, &source[line.clone()]))
        .transpose()
}

fn parse(relative: &str, at: usize, line: &str) -> Result<Schedule, Failure> {
    let object = arguments_object(relative, at, line)?;
    let has_unknown_key = object
        .keys()
        .any(|key| !Schedule::KEYS.contains(&key.as_str()));
    if has_unknown_key {
        return Err(failure(
            relative,
            at,
            "Schedule accepts fixedDelaySeconds and the optional initialDelaySeconds and changesOutgoingHosts",
        ));
    }
    let every = seconds(&object, "fixedDelaySeconds", Schedule::MIN_SECONDS);
    let Some(every_seconds) = every else {
        return Err(failure(
            relative,
            at,
            "Schedule.fixedDelaySeconds must be an integer from 1 to 86400",
        ));
    };
    let changes_outgoing_hosts = Schedule::outgoing_hosts(relative, at, &object)?;
    if !object.contains_key("initialDelaySeconds") {
        return Ok(Schedule {
            every_seconds,
            initial_seconds: every_seconds,
            changes_outgoing_hosts,
        });
    }
    let Some(initial_seconds) = seconds(&object, "initialDelaySeconds", 0) else {
        return Err(failure(
            relative,
            at,
            "Schedule.initialDelaySeconds must be an integer from 0 to 86400",
        ));
    };
    Ok(Schedule {
        every_seconds,
        initial_seconds,
        changes_outgoing_hosts,
    })
}

fn arguments_object(relative: &str, at: usize, line: &str) -> Result<Map<String, Value>, Failure> {
    let incomplete = "Schedule requires one complete own-line argument list";
    let Some(open) = line.find('(') else {
        return Err(failure(relative, at, incomplete));
    };
    let close = line.rfind(')').filter(|close| *close > open);
    let Some(close) = close else {
        return Err(failure(relative, at, incomplete));
    };
    let parsed = serde_json::from_str::<serde_json::Value>(&line[open + 1..close]).ok();
    let Some(Value::Object(object)) = parsed else {
        return Err(failure(
            relative,
            at,
            "Schedule configuration must be a strict JSON object, never an expression",
        ));
    };
    Ok(object)
}

fn seconds(object: &Map<String, Value>, key: &str, minimum: u64) -> Option<u64> {
    let value = object.get(key)?.as_u64()?;
    if !(minimum..=Schedule::MAX_SECONDS).contains(&value) {
        return None;
    }
    Some(value)
}

fn failure(relative: &str, at: usize, message: impl Into<String>) -> Failure {
    let help = "A worker declares its cadence with one own-line Schedule marker or with \
             .yckrrc.workers, never both; intervals are 1 to 86400 seconds.";
    Failure::one(diagnostic(
        Failure::yckr_code(1502),
        message,
        Some(String::from(help)),
        source_span(relative, at, at + 1),
    ))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::{Schedule, declared};

    #[test]
    fn every_worker_language_declares_the_same_cadence() {
        let cases = [
            (
                "server/workers/beat.js",
                "@Schedule({\"fixedDelaySeconds\":30})\nclass BeatController { static POST() { return {}; } }",
            ),
            (
                "server/workers/beat.ts",
                "@Schedule({\"fixedDelaySeconds\":30})\nclass BeatController { static POST() { return {}; } }",
            ),
            (
                "server/workers/beat.py",
                "@schedule({\"fixedDelaySeconds\":30})\nclass BeatController:\n    pass",
            ),
            (
                "server/workers/beat.php",
                "#[Schedule({\"fixedDelaySeconds\":30})]\nclass BeatController {}",
            ),
            (
                "server/workers/beat.java",
                "@Schedule({\"fixedDelaySeconds\":30})\nclass BeatController {}",
            ),
            (
                "server/workers/beat.kt",
                "@Schedule({\"fixedDelaySeconds\":30})\nclass BeatController {}",
            ),
            (
                "server/workers/beat.cs",
                "[Schedule({\"fixedDelaySeconds\":30})]\nclass BeatController {}",
            ),
            (
                "server/workers/beat.rs",
                "#[Schedule({\"fixedDelaySeconds\":30})]\nstruct BeatController {}",
            ),
            (
                "server/workers/beat.fs",
                "[<Schedule({\"fixedDelaySeconds\":30})>]\ntype Handler() =\n    static member POST() = ()",
            ),
            (
                "server/workers/beat.dart",
                "@Schedule({\"fixedDelaySeconds\":30})\nclass BeatController {}",
            ),
            (
                "server/workers/beat.go",
                "// @Schedule({\"fixedDelaySeconds\":30})\ntype Handler struct{}",
            ),
            (
                "server/workers/beat.lua",
                "-- @Schedule({\"fixedDelaySeconds\":30})\n---@class Handler\nHandler = {}\n\n---@return nil\nfunction Handler.POST()\nend\n",
            ),
        ];
        for (relative, source) in cases {
            let schedule = Schedule::declared(relative, source)
                .unwrap_or_else(|failure| panic!("{relative}: {failure:?}"))
                .unwrap_or_else(|| panic!("{relative}: no schedule"));
            assert_eq!(
                schedule,
                Schedule {
                    every_seconds: 30,
                    initial_seconds: 30,
                    changes_outgoing_hosts: None,
                },
                "{relative}"
            );
        }
    }

    #[test]
    fn a_worker_names_the_outgoing_host_group_that_it_changes() {
        let cases = [
            (
                "server/workers/hosts.go",
                "// @Schedule({\"fixedDelaySeconds\":30,\"changesOutgoingHosts\":\"buckets\"})\ntype Handler struct{}",
            ),
            (
                "server/workers/hosts.hpp",
                "#pragma once\n#include <vector>\n\nclass [[Schedule({\"fixedDelaySeconds\":30,\"changesOutgoingHosts\":\"buckets\"})]] Handler {\npublic:\n    std::vector<int> POST() { return {}; }\n};\n",
            ),
        ];
        for (relative, source) in cases {
            let schedule = Schedule::declared(relative, source)
                .expect("valid marker")
                .expect("a schedule");
            assert_eq!(
                schedule.changes_outgoing_hosts.as_deref(),
                Some("buckets"),
                "{relative}"
            );
        }
    }

    #[test]
    fn a_wrong_outgoing_host_group_name_is_refused() {
        for group in [
            "\"\"",
            "\"Buckets\"",
            "\"a-b\"",
            "7",
            "null",
            "[\"buckets\"]",
        ] {
            let source = format!(
                "// @Schedule({{\"fixedDelaySeconds\":30,\"changesOutgoingHosts\":{group}}})\ntype Handler struct{{}}"
            );
            let failure = Schedule::declared("server/workers/hosts.go", &source)
                .expect_err("refused")
                .to_string();
            assert!(failure.contains("YC1502"), "{group}: {failure}");
            assert!(
                failure.contains("changesOutgoingHosts"),
                "{group}: {failure}"
            );
        }
    }

    #[test]
    fn lowering_erases_the_marker_without_adding_a_runtime() {
        let cases = [
            (
                "server/workers/beat.js",
                "@Schedule({\"fixedDelaySeconds\":30})\nclass Handler { static POST() { return {}; } }\n",
                "Schedule",
            ),
            (
                "server/workers/beat.py",
                "@schedule({\"fixedDelaySeconds\":30})\nclass Handler:\n    @staticmethod\n    def POST(request):\n        return {}\n",
                "scheduled",
            ),
            (
                "server/workers/beat.php",
                "#[Schedule({\"fixedDelaySeconds\":30})]\nclass Handler { public static function POST($request) { return []; } }\n",
                "Schedule",
            ),
            (
                "server/workers/beat.rs",
                "#[Schedule({\"fixedDelaySeconds\":30})]\nstruct Handler {}\nimpl Handler { fn POST(&self) -> Json { Json::null() } }\n",
                "Schedule",
            ),
            (
                "server/workers/beat.go",
                "// @Schedule({\"fixedDelaySeconds\":30})\ntype Handler struct{}\n\nfunc (Handler) POST() any { return nil }\n",
                "Schedule",
            ),
        ];
        for (relative, source, marker) in cases {
            let lowered = crate::behavior::lower(std::path::Path::new(relative), source, "yon")
                .unwrap_or_else(|failure| panic!("{relative}: {failure:?}"))
                .unwrap_or_else(|| panic!("{relative}: the marker was left in place"));
            assert!(!lowered.contains(marker), "{relative}: {lowered}");
            assert!(
                !lowered.contains("__tachyon_create_behaviors__")
                    && !lowered.contains("BehaviorContext"),
                "{relative}: {lowered}"
            );
            assert_eq!(lowered.len(), source.len(), "{relative}: source shifted");
        }
    }

    #[test]
    fn an_initial_delay_is_separate_from_the_interval() {
        let schedule = declared(
            "server/workers/beat.js",
            "@Schedule({\"fixedDelaySeconds\":60,\"initialDelaySeconds\":0})\nclass BeatController {}",
        )
        .expect("declared")
        .expect("schedule");
        assert_eq!(schedule.every_seconds, 60);
        assert_eq!(schedule.initial_seconds, 0);
    }

    #[test]
    fn unbounded_duplicate_and_commented_markers_fail_closed() {
        for source in [
            "@Schedule({\"fixedDelaySeconds\":0})\nclass BeatController {}",
            "@Schedule({\"fixedDelaySeconds\":86401})\nclass BeatController {}",
            "@Schedule({\"fixedDelaySeconds\":10,\"cron\":\"* * * * *\"})\nclass BeatController {}",
            "@Schedule({\"initialDelaySeconds\":10})\nclass BeatController {}",
            "@Schedule(10)\nclass BeatController {}",
            "@Schedule({\"fixedDelaySeconds\":10})\n@Schedule({\"fixedDelaySeconds\":20})\nclass BeatController {}",
        ] {
            assert!(
                declared("server/workers/beat.js", source).is_err(),
                "accepted {source}"
            );
        }
        assert_eq!(
            declared(
                "server/workers/beat.js",
                "// @Schedule({\"fixedDelaySeconds\":10})\nclass BeatController {}",
            )
            .expect("declared"),
            None,
            "a commented marker schedules nothing"
        );
    }

    #[test]
    fn a_bad_lua_marker_fails_at_its_lua_line() {
        let unbounded =
            "-- @Schedule({\"fixedDelaySeconds\":0})\n---@class Handler\nHandler = {}\n";
        let failure =
            Schedule::declared("server/workers/beat.lua", unbounded).expect_err("refused");
        let span = &failure.diagnostics()[0].spans[0];
        assert_eq!(span.file, "server/workers/beat.lua", "{failure}");
        assert_eq!(span.start, 0, "{failure}");
    }
}
