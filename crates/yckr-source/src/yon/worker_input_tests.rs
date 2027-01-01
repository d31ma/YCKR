mod csharp_worker;
mod dart_worker;
mod fsharp_worker;
mod go_package_model;
mod go_worker;
mod groovy_worker;
mod java_worker;
mod javascript_worker;
mod kotlin_worker;
mod managed_worker;
mod php_worker;
mod python_worker;
mod rust_worker;
mod task_worker;
mod typescript_worker;
mod void_worker;

use crate::handler_declaration::{DeclaredHandler, OwnedSourceRoot};
use std::path::Path;

struct WorkerCase {
    parameters: &'static str,
    ruby: &'static str,
    lua: &'static str,
}

impl WorkerCase {
    const MODEL_ONLY: Self = Self {
        parameters: "mirror",
        ruby: "POST(YonGenerated.job_input(request[\"arguments\"].first))",
        lua: "controller:POST(YonGenerated.job_input(values[1]))",
    };
    const REQUEST_AND_MODEL: Self = Self {
        parameters: "request, mirror",
        ruby: "POST(YonHttp.request(request), YonGenerated.job_input(request[\"arguments\"].first))",
        lua: "controller:POST(YonRequest.of(request), YonGenerated.job_input(values[1]))",
    };
    const REQUEST_ONLY: Self = Self {
        parameters: "request",
        ruby: "POST(YonHttp.request(request))",
        lua: "controller:POST(YonRequest.of(request))",
    };
    const NOTHING: Self = Self {
        parameters: "",
        ruby: "POST()",
        lua: "controller:POST()",
    };
    const WITH_AN_INPUT: [Self; 2] = [Self::MODEL_ONLY, Self::REQUEST_AND_MODEL];
    const WITHOUT_AN_INPUT: [Self; 2] = [Self::REQUEST_ONLY, Self::NOTHING];
    const JOB: &'static str = "@Job({\"mostseconds\":60})";
    const SCHEDULE: &'static str = "@Schedule({\"fixedDelaySeconds\":30})";
    const LISTENER: &'static str = "  #[OnEvent]\n  # @param mirror [Mirror]\n  # @return [void]\n  def keep(mirror)\n    nil\n  end\n";
    const LUA_LISTENER: &'static str = "-- @OnEvent\n---@param mirror Mirror\n---@return nil\nfunction MirrorNamesService:keep(mirror)\nend\n";
    const RUBY_MODEL: [&'static str; 2] = [
        "server/models/Mirror.rb",
        "class Mirror\n  # @return [String]\n  attr_accessor :name\nend\n",
    ];
    const LUA_MODEL: [&'static str; 2] = [
        "server/models/Mirror.lua",
        "---@class Mirror\nMirror = {\n  ---@type string\n  name = \"\",\n}\n",
    ];

    fn ruby_service(listener: &str) -> [String; 2] {
        [
            String::from("server/services/MirrorNamesService.rb"),
            format!(
                "#[Service]\nclass MirrorNamesService\n  # @return [String]\n  def expected\n    \"photos\"\n  end\n\n{listener}end\n"
            ),
        ]
    }

    fn lua_service(listener: &str) -> [String; 2] {
        [
            String::from("server/services/MirrorNamesService.lua"),
            format!(
                "-- @Service\n---@class MirrorNamesService\nMirrorNamesService = {{}}\n\n---@return string\nfunction MirrorNamesService:expected()\n  return \"photos\"\nend\n\n{listener}"
            ),
        ]
    }

    fn ruby_worker(&self, marker: &str) -> String {
        let marker = marker.trim_start_matches('@');
        format!(
            "#[{marker}]\nclass Handler\n  #[Needs]\n  # @return [MirrorNamesService]\n  attr_reader :names\n\n  # @param request [Object]\n  # @param mirror [Mirror]\n  # @return [Hash]\n  def POST({})\n    {{ \"name\" => names.expected }}\n  end\nend\n",
            self.parameters
        )
    }

    fn lua_worker(&self, marker: &str) -> String {
        format!(
            "-- {marker}\n---@class Handler\nHandler = {{\n  -- @Needs\n  ---@type MirrorNamesService\n  names = nil,\n}}\n\n---@param mirror Mirror\n---@return table\nfunction Handler:POST({})\n  return {{ name = self.names:expected() }}\nend\n",
            self.parameters
        )
    }

    fn program(relative: &str, worker: &str, model: [&str; 2], service: &[String; 2]) -> String {
        let root = OwnedSourceRoot::new_project("mirror").expect("source root");
        let [service_path, service_source] = service;
        for (path, source) in [
            (relative, worker),
            (model[0], model[1]),
            (service_path.as_str(), service_source.as_str()),
        ] {
            root.stage(Path::new(path), source.as_bytes(), path)
                .expect(path);
        }
        let project = root.path().to_path_buf();
        let declared = DeclaredHandler::declare(
            project,
            Path::new(relative),
            worker.as_bytes().to_vec(),
            root,
        );
        declared
            .unwrap_or_else(|failure| panic!("{worker}\n{failure}"))
            .lowered()
            .expect("generated program")
            .to_owned()
    }

    fn ruby_program(&self, marker: &str, listener: &str) -> String {
        Self::program(
            "server/workers/mirror.rb",
            &self.ruby_worker(marker),
            Self::RUBY_MODEL,
            &Self::ruby_service(listener),
        )
    }

    fn lua_program(&self, marker: &str, listener: &str) -> String {
        Self::program(
            "server/workers/mirror.lua",
            &self.lua_worker(marker),
            Self::LUA_MODEL,
            &Self::lua_service(listener),
        )
    }

    fn assert_calls(program: &str, call: &str) {
        assert!(program.contains(call), "{call}\n{program}");
    }

    fn plain_ruby_program(&self) -> String {
        let worker = format!(
            "#[Job({{\"mostseconds\":60}})]\nclass Handler\n  # @param mirror [Mirror]\n  def self.POST({})\n    nil\n  end\nend\n",
            self.parameters
        );
        Self::program(
            "server/workers/mirror.rb",
            &worker,
            Self::RUBY_MODEL,
            &Self::ruby_service(""),
        )
    }

    fn plain_lua_program(&self) -> String {
        let worker = format!(
            "-- {}\n---@class Handler\nHandler = {{}}\n\n---@param mirror Mirror\n---@return nil\nfunction Handler.POST({})\nend\n",
            Self::JOB,
            self.parameters
        );
        Self::program(
            "server/workers/mirror.lua",
            &worker,
            Self::LUA_MODEL,
            &Self::lua_service(""),
        )
    }
}

#[test]
fn a_ruby_job_worker_that_needs_a_service_gets_its_model() {
    for case in WorkerCase::WITH_AN_INPUT {
        WorkerCase::assert_calls(&case.ruby_program(WorkerCase::JOB, ""), case.ruby);
    }
}

#[test]
fn a_lua_job_worker_that_needs_a_service_gets_its_model() {
    for case in WorkerCase::WITH_AN_INPUT {
        WorkerCase::assert_calls(&case.lua_program(WorkerCase::JOB, ""), case.lua);
    }
}

#[test]
fn a_ruby_job_worker_whose_service_listens_to_events_gets_its_model() {
    let program = WorkerCase::MODEL_ONLY.ruby_program(WorkerCase::JOB, WorkerCase::LISTENER);
    WorkerCase::assert_calls(&program, "bus.drain");
    WorkerCase::assert_calls(&program, WorkerCase::MODEL_ONLY.ruby);
}

#[test]
fn a_lua_job_worker_whose_service_listens_to_events_gets_its_model() {
    let program = WorkerCase::MODEL_ONLY.lua_program(WorkerCase::JOB, WorkerCase::LUA_LISTENER);
    WorkerCase::assert_calls(&program, "bus:drain()");
    WorkerCase::assert_calls(&program, WorkerCase::MODEL_ONLY.lua);
}

#[test]
fn a_worker_that_needs_a_service_and_takes_no_input_keeps_its_call() {
    for case in WorkerCase::WITHOUT_AN_INPUT {
        for marker in [WorkerCase::JOB, WorkerCase::SCHEDULE] {
            let ruby = case.ruby_program(marker, "");
            let lua = case.lua_program(marker, "");
            WorkerCase::assert_calls(&ruby, case.ruby);
            WorkerCase::assert_calls(&lua, case.lua);
            assert!(!ruby.contains("job_input"), "{ruby}");
            assert!(!lua.contains("job_input"), "{lua}");
        }
    }
}

#[test]
fn a_job_worker_without_needs_leaves_the_call_to_the_runner() {
    for case in WorkerCase::WITH_AN_INPUT {
        for program in [case.plain_ruby_program(), case.plain_lua_program()] {
            assert_eq!(program.matches("job_input").count(), 1, "{program}");
            assert!(!program.contains("KYCKR_FRAMES"), "{program}");
        }
    }
}

#[test]
fn a_java_job_worker_that_needs_a_service_gets_its_model() {
    java_worker::JavaWorker::WORKER.assert_takes_its_model();
}

#[test]
fn a_java_job_worker_whose_service_listens_to_events_gets_its_model() {
    java_worker::JavaWorker::WORKER.assert_takes_its_model_beside_a_listener();
}

#[test]
fn a_java_worker_that_takes_no_model_keeps_its_call() {
    java_worker::JavaWorker::WORKER.assert_keeps_its_call_without_an_input();
}

#[test]
fn a_java_timed_worker_keeps_its_call() {
    java_worker::JavaWorker::WORKER.assert_keeps_its_timed_call();
}

#[test]
fn a_groovy_job_worker_that_needs_a_service_gets_its_model() {
    groovy_worker::GroovyWorker::WORKER.assert_takes_its_model();
}

#[test]
fn a_groovy_job_worker_whose_service_listens_to_events_gets_its_model() {
    groovy_worker::GroovyWorker::WORKER.assert_takes_its_model_beside_a_listener();
}

#[test]
fn a_groovy_worker_that_takes_no_model_keeps_its_call() {
    groovy_worker::GroovyWorker::WORKER.assert_keeps_its_call_without_an_input();
}

#[test]
fn a_groovy_timed_worker_keeps_its_call() {
    groovy_worker::GroovyWorker::WORKER.assert_keeps_its_timed_call();
}

#[test]
fn a_kotlin_job_worker_that_needs_a_service_gets_its_model() {
    kotlin_worker::KotlinWorker::WORKER.assert_takes_its_model();
}

#[test]
fn a_kotlin_job_worker_whose_service_listens_to_events_gets_its_model() {
    kotlin_worker::KotlinWorker::WORKER.assert_takes_its_model_beside_a_listener();
}

#[test]
fn a_kotlin_worker_that_takes_no_model_keeps_its_call() {
    kotlin_worker::KotlinWorker::WORKER.assert_keeps_its_call_without_an_input();
}

#[test]
fn a_kotlin_timed_worker_keeps_its_call() {
    kotlin_worker::KotlinWorker::WORKER.assert_keeps_its_timed_call();
}

#[test]
fn a_csharp_job_worker_that_needs_a_service_gets_its_model() {
    csharp_worker::CsharpWorker::WORKER.assert_takes_its_model();
}

#[test]
fn a_csharp_job_worker_whose_service_listens_to_events_gets_its_model() {
    csharp_worker::CsharpWorker::WORKER.assert_takes_its_model_beside_a_listener();
}

#[test]
fn a_csharp_worker_that_takes_no_model_keeps_its_call() {
    csharp_worker::CsharpWorker::WORKER.assert_keeps_its_call_without_an_input();
}

#[test]
fn a_csharp_timed_worker_keeps_its_call() {
    csharp_worker::CsharpWorker::WORKER.assert_keeps_its_timed_call();
}

#[test]
fn an_fsharp_job_worker_that_needs_a_service_gets_its_model() {
    fsharp_worker::FsharpWorker::WORKER.assert_takes_its_model();
}

#[test]
fn an_fsharp_job_worker_whose_service_listens_to_events_gets_its_model() {
    fsharp_worker::FsharpWorker::WORKER.assert_takes_its_model_beside_a_listener();
}

#[test]
fn an_fsharp_worker_that_takes_no_model_keeps_its_call() {
    fsharp_worker::FsharpWorker::WORKER.assert_keeps_its_call_without_an_input();
}

#[test]
fn an_fsharp_timed_worker_keeps_its_call() {
    fsharp_worker::FsharpWorker::WORKER.assert_keeps_its_timed_call();
}

#[test]
fn a_javascript_job_worker_that_needs_a_service_gets_its_model() {
    javascript_worker::JavascriptWorker::WORKER.assert_takes_its_model();
}

#[test]
fn a_javascript_job_worker_whose_service_listens_to_events_gets_its_model() {
    javascript_worker::JavascriptWorker::LISTENING.assert_takes_its_model_beside_a_listener();
}

#[test]
fn a_javascript_worker_that_takes_no_model_keeps_its_call() {
    javascript_worker::JavascriptWorker::WORKER.assert_keeps_its_call_without_an_input();
}

#[test]
fn a_javascript_timed_worker_keeps_its_call() {
    javascript_worker::JavascriptWorker::WORKER.assert_keeps_its_timed_call();
}

#[test]
fn a_typescript_job_worker_that_needs_a_service_gets_its_model() {
    typescript_worker::TypescriptWorker::WORKER.assert_takes_its_model();
}

#[test]
fn a_typescript_job_worker_whose_service_listens_to_events_gets_its_model() {
    typescript_worker::TypescriptWorker::LISTENING.assert_takes_its_model_beside_a_listener();
}

#[test]
fn a_typescript_worker_that_takes_no_model_keeps_its_call() {
    typescript_worker::TypescriptWorker::WORKER.assert_keeps_its_call_without_an_input();
}

#[test]
fn a_typescript_timed_worker_keeps_its_call() {
    typescript_worker::TypescriptWorker::WORKER.assert_keeps_its_timed_call();
}

#[test]
fn a_python_job_worker_that_needs_a_service_gets_its_model() {
    python_worker::PythonWorker::WORKER.assert_takes_its_model();
}

#[test]
fn a_python_job_worker_whose_service_listens_to_events_gets_its_model() {
    python_worker::PythonWorker::LISTENING.assert_takes_its_model_beside_a_listener();
}

#[test]
fn a_python_worker_that_takes_no_model_keeps_its_call() {
    python_worker::PythonWorker::WORKER.assert_keeps_its_call_without_an_input();
}

#[test]
fn a_python_timed_worker_keeps_its_call() {
    python_worker::PythonWorker::WORKER.assert_keeps_its_timed_call();
}

#[test]
fn a_php_job_worker_that_needs_a_service_gets_its_model() {
    php_worker::PhpWorker::WORKER.assert_takes_its_model();
}

#[test]
fn a_php_job_worker_whose_service_listens_to_events_gets_its_model() {
    php_worker::PhpWorker::LISTENING.assert_takes_its_model_beside_a_listener();
}

#[test]
fn a_php_worker_that_takes_no_model_keeps_its_call() {
    php_worker::PhpWorker::WORKER.assert_keeps_its_call_without_an_input();
}

#[test]
fn a_dart_job_worker_that_needs_a_service_gets_its_model() {
    dart_worker::DartWorker::WORKER.assert_takes_its_model();
}

#[test]
fn a_dart_job_worker_whose_service_listens_to_events_gets_its_model() {
    dart_worker::DartWorker::WORKER.assert_takes_its_model_beside_a_listener();
}

#[test]
fn a_dart_worker_that_takes_no_model_keeps_its_call() {
    dart_worker::DartWorker::WORKER.assert_keeps_its_call_without_an_input();
}

#[test]
fn a_dart_timed_worker_keeps_its_call() {
    dart_worker::DartWorker::WORKER.assert_keeps_its_timed_call();
}

#[test]
fn a_rust_job_worker_that_needs_a_service_gets_its_model() {
    rust_worker::RustWorker::WORKER.assert_takes_its_model();
}

#[test]
fn a_rust_job_worker_whose_service_listens_to_events_gets_its_model() {
    rust_worker::RustWorker::WORKER.assert_takes_its_model_beside_a_listener();
}

#[test]
fn a_rust_worker_that_takes_no_model_keeps_its_call() {
    rust_worker::RustWorker::WORKER.assert_keeps_its_call_without_an_input();
}

#[test]
fn a_rust_timed_worker_keeps_its_call() {
    rust_worker::RustWorker::WORKER.assert_keeps_its_timed_call();
}

#[test]
fn a_go_job_worker_that_needs_a_service_gets_its_model() {
    go_worker::GoWorker::WORKER.assert_takes_its_model();
}

#[test]
fn a_go_job_worker_whose_service_listens_to_events_gets_its_model() {
    go_worker::GoWorker::WORKER.assert_takes_its_model_beside_a_listener();
}

#[test]
fn a_go_worker_that_takes_no_model_keeps_its_call() {
    go_worker::GoWorker::WORKER.assert_keeps_its_call_without_an_input();
}

#[test]
fn a_go_timed_worker_keeps_its_call() {
    go_worker::GoWorker::WORKER.assert_keeps_its_timed_call();
}

#[test]
fn a_typescript_job_worker_reads_an_open_frame() {
    typescript_worker::TypescriptWorker::assert_reads_an_open_frame();
}

#[test]
fn a_rust_job_worker_names_the_frame_it_reads() {
    rust_worker::RustWorker::assert_names_the_frame_it_reads();
}

#[test]
#[should_panic(expected = "a PHP method takes no request parameter")]
fn a_php_job_worker_that_takes_only_the_request_is_refused() {
    php_worker::PhpWorker::program_with_only_the_request();
}

#[test]
#[should_panic(expected = "a PHP method takes no request parameter")]
fn a_php_timed_worker_that_takes_a_model_is_refused() {
    php_worker::PhpWorker::timed_program_with_a_model();
}

#[test]
fn a_go_job_worker_that_takes_the_request_and_a_model_is_told_to_take_the_model_alone() {
    let refusal = go_worker::GoWorker::refusal_of_the_request_and_a_model();
    for expected in [
        "A Go job worker that declares Needs takes one parameter in POST",
        "POST(mirror Mirror)",
    ] {
        assert!(refusal.contains(expected), "{expected}\n{refusal}");
    }
    for unrelated in ["@FromPath", "@FromBody", "@RequestRoute"] {
        assert!(!refusal.contains(unrelated), "{unrelated}\n{refusal}");
    }
}

#[test]
fn a_java_worker_whose_service_listens_to_events_gets_the_native_request() {
    java_worker::JavaWorker::WORKER.assert_takes_the_native_request_beside_a_listener();
}

#[test]
fn a_groovy_worker_whose_service_listens_to_events_gets_the_native_request() {
    groovy_worker::GroovyWorker::WORKER.assert_takes_the_native_request_beside_a_listener();
}

#[test]
fn a_kotlin_worker_whose_service_listens_to_events_gets_the_native_request() {
    kotlin_worker::KotlinWorker::WORKER.assert_takes_the_native_request_beside_a_listener();
}

#[test]
fn a_csharp_worker_whose_service_listens_to_events_gets_the_native_request() {
    csharp_worker::CsharpWorker::WORKER.assert_takes_the_native_request_beside_a_listener();
}

#[test]
fn an_fsharp_worker_whose_service_listens_to_events_gets_the_native_request() {
    fsharp_worker::FsharpWorker::WORKER.assert_takes_the_native_request_beside_a_listener();
}

#[test]
fn a_javascript_worker_whose_service_listens_to_events_gets_the_native_request() {
    javascript_worker::JavascriptWorker::LISTENING
        .assert_takes_the_native_request_beside_a_listener();
}

#[test]
fn a_typescript_worker_whose_service_listens_to_events_gets_the_native_request() {
    typescript_worker::TypescriptWorker::LISTENING
        .assert_takes_the_native_request_beside_a_listener();
}

#[test]
fn a_python_worker_whose_service_listens_to_events_gets_the_native_request() {
    python_worker::PythonWorker::LISTENING.assert_takes_the_native_request_beside_a_listener();
}

#[test]
fn a_dart_worker_whose_service_listens_to_events_gets_the_native_request() {
    dart_worker::DartWorker::WORKER.assert_takes_the_native_request_beside_a_listener();
}

#[test]
fn a_rust_worker_whose_service_listens_to_events_gets_the_native_request() {
    rust_worker::RustWorker::WORKER.assert_takes_the_native_request_beside_a_listener();
}

#[test]
fn a_go_worker_whose_service_listens_to_events_gets_the_native_request() {
    go_worker::GoWorker::WORKER.assert_takes_the_native_request_beside_a_listener();
}

#[test]
fn a_ruby_worker_whose_service_listens_to_events_gets_the_native_request() {
    for case in [WorkerCase::REQUEST_ONLY, WorkerCase::REQUEST_AND_MODEL] {
        let program = case.ruby_program(WorkerCase::JOB, WorkerCase::LISTENER);
        WorkerCase::assert_calls(&program, "bus.drain");
        WorkerCase::assert_calls(&program, case.ruby);
    }
}

#[test]
fn a_lua_worker_whose_service_listens_to_events_gets_the_native_request() {
    for case in [WorkerCase::REQUEST_ONLY, WorkerCase::REQUEST_AND_MODEL] {
        let program = case.lua_program(WorkerCase::JOB, WorkerCase::LUA_LISTENER);
        WorkerCase::assert_calls(&program, "bus:drain()");
        WorkerCase::assert_calls(&program, case.lua);
    }
}

#[test]
fn a_java_worker_whose_post_returns_nothing_answers_nothing() {
    java_worker::JavaWorker::WITHOUT_AN_ANSWER.assert_answers_nothing_after_the_call();
}

#[test]
fn a_groovy_worker_whose_post_returns_nothing_answers_nothing() {
    groovy_worker::GroovyWorker::WITHOUT_AN_ANSWER.assert_answers_nothing_after_the_call();
}

#[test]
fn a_csharp_worker_whose_post_returns_nothing_answers_nothing() {
    csharp_worker::CsharpWorker::WITHOUT_AN_ANSWER.assert_answers_nothing_after_the_call();
}

#[test]
fn an_fsharp_worker_whose_post_returns_nothing_answers_nothing() {
    fsharp_worker::FsharpWorker::WITHOUT_AN_ANSWER.assert_answers_nothing_after_the_call();
}

#[test]
fn a_kotlin_worker_whose_post_returns_nothing_answers_null() {
    kotlin_worker::KotlinWorker::assert_answers_null_for_unit();
}

#[test]
fn a_csharp_worker_finishes_its_task_before_its_events_are_sent() {
    task_worker::TaskWorker::CSHARP.assert_finishes_before_its_events_are_sent();
}

#[test]
fn an_fsharp_worker_finishes_its_task_before_its_events_are_sent() {
    task_worker::TaskWorker::FSHARP.assert_finishes_before_its_events_are_sent();
}
