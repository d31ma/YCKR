use crate::tac_cpp::CppPrelude;

pub struct CppYonRuntime;

impl CppYonRuntime {
    const HOST_STORAGE: &'static str = include_str!("yckr/yon_host_storage.hpp");
    const HOST: &'static str = include_str!("yckr/yon_host.hpp");
    const TEST_HOST: &'static str = include_str!("yckr/yon_test_host.hpp");
    const FAKES: &'static str = include_str!("yckr/yon_fakes.hpp");
    const LOG: &'static str = include_str!("yckr/yon_log.hpp");
    const PIECES: &'static [&'static str] = &[
        include_str!("yckr/yon_text.hpp"),
        include_str!("yckr/yon_frame.hpp"),
        include_str!("yckr/yon_request.hpp"),
        include_str!("yckr/yon_answer.hpp"),
        include_str!("yckr/yon_events.hpp"),
        include_str!("yckr/yon_delivery.hpp"),
        include_str!("yckr/yon_needs.hpp"),
        include_str!("yckr/yon_frames.hpp"),
        include_str!("yckr/yon_stream.hpp"),
        include_str!("yckr/yon_socket.hpp"),
        include_str!("yckr/yon_gateway.hpp"),
        include_str!("yckr/yon_relay.hpp"),
        include_str!("yckr/yon_job.hpp"),
        include_str!("yckr/yon_main.hpp"),
        include_str!("yckr/job_progress.hpp"),
        include_str!("yckr/yon_application.hpp"),
        include_str!("yckr/yon_storage.hpp"),
        include_str!("yckr/yon_remote.hpp"),
    ];

    pub fn source() -> String {
        Self::composed(Self::HOST, "")
    }

    pub fn tested() -> String {
        let harness = format!("{}{}", CppPrelude::test_harness(), Self::FAKES);
        Self::composed(Self::TEST_HOST, &harness)
    }

    fn composed(host: &str, harness: &str) -> String {
        format!(
            "{}{}{}{host}{}{}{}{}{harness}",
            CppPrelude::yon(),
            CppPrelude::MEMORY_ENTITIES,
            Self::HOST_STORAGE,
            CppPrelude::context(),
            Self::LOG,
            Self::PIECES.concat(),
            CppPrelude::services()
        )
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::super::role_tests::Roles;
    use super::super::{CppYon, CppYonRuntime};
    use std::io::Write as _;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};

    struct ProgressProgram {
        folder: tempfile::TempDir,
    }

    impl ProgressProgram {
        const VARIABLE: &'static str = "KYCKR_JOB_PROGRESS";
        const CLASS: &'static str = "class JobProgress {";
        const FRAME: &'static [u8] = br#"{"request_id":"job-1","method":"POST","route":"/"}"#;
        const WORKER_PATH: &'static str = "server/workers/Mirror.hpp";
        const REPORTING: &'static str = r#"#pragma once
#include <map>
#include <string>

class [[Job({"mostseconds":60})]] Handler {
public:
    std::map<std::string, bool> POST() {
        JobProgress::report(3, 9, "bytes", "copying");
        JobProgress::report(4, 9, "bytes", "copying");
        JobProgress::report(9, 9, "bytes", "");
        return {{"failed", false}};
    }
};
"#;
        const READING: &'static str = r#"#pragma once
#include <chrono>
#include <cstdlib>
#include <filesystem>
#include <fstream>
#include <iterator>
#include <string>
#include <vector>

class [[Job({"mostseconds":60})]] Handler {
public:
    std::vector<std::string> POST() {
        std::vector<std::string> seen;
        JobProgress::report(3, 9, "bytes", "a \"new\" copy");
        seen.push_back(written());
        JobProgress::report(4, 9, "bytes", "too soon");
        seen.push_back(written());
        std::filesystem::last_write_time(path(), std::filesystem::file_time_type::clock::now() - std::chrono::seconds(1));
        JobProgress::report(5, 9, "bytes", "\xFF");
        seen.push_back(written());
        JobProgress::report(18446744073709551615ULL, 18446744073709551615ULL, "bytes", "");
        seen.push_back(written());
        return seen;
    }

private:
    static std::string path() { return std::getenv("KYCKR_JOB_PROGRESS"); }

    static std::string written() {
        std::ifstream file(path());
        return std::string(std::istreambuf_iterator<char>(file), std::istreambuf_iterator<char>());
    }
};
"#;
        const ASKING: &'static str = r#"#pragma once
#include <map>
#include <string>

class [[Job({"mostseconds":60})]] Handler {
public:
    std::map<std::string, std::string> POST() {
        return {{"id", JobProgress::jobId()}, {"stopped", JobProgress::stopped() ? "yes" : "no"}};
    }
};
"#;
        const THROWN: &'static str = r#"std::runtime_error("The \"big\" disk is full.")"#;
        const FAILING: &'static str = r#"#pragma once
#include <stdexcept>
#include <string>

class [[Job({"mostseconds":60})]] Handler {
public:
    std::string POST() {
        throw std::runtime_error("The \"big\" disk is full.");
    }
};
"#;

        fn built(worker: &str) -> Self {
            let folder = tempfile::tempdir().expect("project");
            let lowered = CppYon::lower(Path::new(Self::WORKER_PATH), worker, folder.path())
                .expect("lowered worker");
            let source = folder.path().join("program.cpp");
            std::fs::write(&source, lowered.source).expect("program");
            let program = Self { folder };
            let built = Command::new("clang++")
                .args(["-std=c++20", "-O0", "-o"])
                .arg(program.binary())
                .arg(&source)
                .output()
                .expect("clang++");
            assert!(
                built.status.success(),
                "{}",
                String::from_utf8_lossy(&built.stderr)
            );
            program
        }

        fn binary(&self) -> PathBuf {
            self.folder
                .path()
                .join(format!("program{}", std::env::consts::EXE_SUFFIX))
        }

        fn progress(&self) -> PathBuf {
            self.folder.path().join("progress.json")
        }

        fn answer(&self, progress: Option<&Path>) -> serde_json::Value {
            let mut command = Command::new(self.binary());
            command
                .env_remove(Self::VARIABLE)
                .envs(progress.map(|path| (Self::VARIABLE, path)))
                .current_dir(self.folder.path())
                .stdin(Stdio::piped())
                .stdout(Stdio::piped());
            let mut child = command.spawn().expect("program runs");
            child
                .stdin
                .take()
                .expect("stdin")
                .write_all(Self::FRAME)
                .expect("frame");
            let output = child.wait_with_output().expect("answer");
            serde_json::from_slice(&output.stdout).expect("JSON answer")
        }

        fn stop_file(&self) -> PathBuf {
            self.folder.path().join("progress.json.stop")
        }

        fn body(answer: &serde_json::Value) -> serde_json::Value {
            serde_json::from_str(answer["body"].as_str().expect("body")).expect("body JSON")
        }

        fn files(&self) -> usize {
            std::fs::read_dir(self.folder.path())
                .expect("folder")
                .count()
        }
    }

    #[test]
    fn each_runtime_holds_the_job_progress_class_once_and_after_what_it_uses() {
        for runtime in [CppYonRuntime::source(), CppYonRuntime::tested()] {
            assert_eq!(runtime.matches(ProgressProgram::CLASS).count(), 1);
            let order = [
                "class JsonObject ",
                "class YonText {",
                "class YonJob {",
                "class YonMain {",
                ProgressProgram::CLASS,
                "using yckr::JobProgress;",
            ]
            .map(|text| runtime.find(text).expect(text));
            assert!(order.is_sorted(), "{order:?}");
        }
    }

    #[test]
    fn a_cpp_job_writes_its_progress_only_to_the_file_the_server_names() {
        if !Roles::compiler_available() {
            eprintln!("skipping: clang++ is not installed");
            return;
        }
        let program = ProgressProgram::built(ProgressProgram::REPORTING);
        let before = program.files();
        for unnamed in [None, Some(Path::new(""))] {
            let outside = program.answer(unnamed);
            assert_eq!(outside["status"], 200, "{outside}");
            assert_eq!(program.files(), before);
        }
        let path = program.progress();
        let inside = program.answer(Some(&path));
        assert_eq!(inside["status"], 200, "{inside}");
        let written = std::fs::read_to_string(&path).expect("progress file");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&written).expect("progress JSON"),
            serde_json::json!({"done": 9, "total": 9, "unit": "bytes"})
        );
        assert_eq!(program.files(), before + 1);
        let missing = program.folder.path().join("missing").join("progress.json");
        let refused = program.answer(Some(&missing));
        assert_eq!(refused["status"], 500, "{refused}");
    }

    #[test]
    fn a_cpp_job_skips_a_report_that_comes_too_soon_unless_the_work_is_done() {
        if !Roles::compiler_available() {
            eprintln!("skipping: clang++ is not installed");
            return;
        }
        let program = ProgressProgram::built(ProgressProgram::READING);
        let answer = program.answer(Some(&program.progress()));
        let seen: Vec<String> =
            serde_json::from_str(answer["body"].as_str().expect("body")).expect("body JSON");
        let seen: Vec<serde_json::Value> = seen
            .iter()
            .map(|text| serde_json::from_str(text).expect("progress JSON"))
            .collect();
        let first =
            serde_json::json!({"done": 3, "total": 9, "unit": "bytes", "text": "a \"new\" copy"});
        let later = serde_json::json!({"done": 5, "total": 9, "unit": "bytes", "text": "\u{FFFD}"});
        let done = serde_json::json!({"done": u64::MAX, "total": u64::MAX, "unit": "bytes"});
        assert_eq!(seen, [first.clone(), first, later, done]);
    }

    #[test]
    fn a_cpp_job_reads_its_id_and_an_empty_id_outside_a_job() {
        if !Roles::compiler_available() {
            eprintln!("skipping: clang++ is not installed");
            return;
        }
        let program = ProgressProgram::built(ProgressProgram::ASKING);
        let inside = program.answer(Some(&program.progress()));
        assert_eq!(ProgressProgram::body(&inside)["id"], "job-1", "{inside}");
        for unnamed in [None, Some(Path::new(""))] {
            let outside = program.answer(unnamed);
            assert_eq!(ProgressProgram::body(&outside)["id"], "", "{outside}");
        }
    }

    #[test]
    fn a_cpp_job_is_stopped_only_when_its_stop_file_exists() {
        if !Roles::compiler_available() {
            eprintln!("skipping: clang++ is not installed");
            return;
        }
        let program = ProgressProgram::built(ProgressProgram::ASKING);
        let path = program.progress();
        let running = program.answer(Some(&path));
        assert_eq!(ProgressProgram::body(&running)["stopped"], "no");
        std::fs::write(program.stop_file(), "").expect("stop file");
        let stopped = program.answer(Some(&path));
        assert_eq!(ProgressProgram::body(&stopped)["stopped"], "yes");
        let outside = program.answer(None);
        assert_eq!(ProgressProgram::body(&outside)["stopped"], "no");
    }

    #[test]
    fn a_failed_cpp_job_answers_with_the_text_of_its_error() {
        if !Roles::compiler_available() {
            eprintln!("skipping: clang++ is not installed");
            return;
        }
        let program = ProgressProgram::built(ProgressProgram::FAILING);
        let answer = program.answer(Some(&program.progress()));
        assert_eq!(answer["status"], 500, "{answer}");
        assert_eq!(answer["unhandled"], serde_json::Value::Null, "{answer}");
        assert_eq!(
            ProgressProgram::body(&answer),
            serde_json::json!({"error": "The \"big\" disk is full."})
        );
    }

    #[test]
    fn a_cpp_job_that_throws_no_exception_type_answers_with_a_fixed_text() {
        if !Roles::compiler_available() {
            eprintln!("skipping: clang++ is not installed");
            return;
        }
        let worker = ProgressProgram::FAILING.replace(ProgressProgram::THROWN, "7");
        let program = ProgressProgram::built(&worker);
        let answer = program.answer(Some(&program.progress()));
        assert_eq!(answer["status"], 500, "{answer}");
        assert_eq!(
            ProgressProgram::body(&answer)["error"],
            "The route method threw a value that is not a std::exception."
        );
    }

    #[test]
    fn a_failure_outside_a_job_keeps_the_text_of_its_error_private() {
        if !Roles::compiler_available() {
            eprintln!("skipping: clang++ is not installed");
            return;
        }
        let program = ProgressProgram::built(ProgressProgram::FAILING);
        for unnamed in [None, Some(Path::new(""))] {
            let answer = program.answer(unnamed);
            assert_eq!(answer["status"], 500, "{answer}");
            assert_eq!(answer["unhandled"], true, "{answer}");
            assert_eq!(ProgressProgram::body(&answer)["error"], "Handler failed.");
        }
    }
}
