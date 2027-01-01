use super::{DeclaredHandler, OwnedSourceRoot};
use crate::required_toolchain::RequiredToolchain;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;

struct WorkerStart {
    extension: &'static str,
    model: &'static str,
    worker: &'static str,
    full: &'static str,
    empty: &'static str,
    writer: &'static str,
}

impl WorkerStart {
    const RUST: Self = Self {
        extension: "rs",
        model: "pub struct Mirror {\n    pub name: String,\n}\n",
        worker: "use crate::models::Mirror;\n\n#[Schedule({\"fixedDelaySeconds\":30})]\nstruct Handler {}\nimpl Handler {\n    #[StartsJob(\"mirror\")]\n    fn POST() -> Option<Mirror> { __ANSWER__ }\n}\n",
        full: "Some(Mirror { name: String::from(\"photos\") })",
        empty: "None",
        writer: "impl From<Mirror> for Json {",
    };
    const DART: Self = Self {
        extension: "dart",
        model: "class Mirror {\n  final String name;\n  Mirror(this.name);\n}\n",
        worker: "import 'models/Mirror.dart';\n\n@Schedule({\"fixedDelaySeconds\":30})\nclass Handler {\n  @StartsJob(\"mirror\")\n  Mirror? POST() { return __ANSWER__; }\n}\n",
        full: "Mirror('photos')",
        empty: "null",
        writer: "Object? __yon_json(Object? value) {",
    };
    const EVERY: [Self; 2] = [Self::RUST, Self::DART];
    const MARKER: &'static str = "StartsJob(\"mirror\")";
    const RUST_RUNTIME: &'static str = include_str!("../../tests/fixtures/rust_worker_start.rs");
    const DART_IMPORT: &'static str = "import 'dart:convert';\n";
    const DART_MAIN: &'static str =
        "\nvoid main() { print(jsonEncode(__yon_json(Handler().POST()))); }\n";

    fn source(&self, answer: &str) -> String {
        self.worker.replace("__ANSWER__", answer)
    }

    fn plain_source(&self) -> String {
        self.source(self.empty)
            .lines()
            .filter(|line| !line.contains(Self::MARKER))
            .map(|line| format!("{line}\n"))
            .collect()
    }

    fn root(&self) -> Arc<OwnedSourceRoot> {
        let root = OwnedSourceRoot::new_project("beat").expect("root");
        let model = format!("server/models/Mirror.{}", self.extension);
        root.stage(Path::new(&model), self.model.as_bytes(), "beat")
            .expect("model");
        root
    }

    fn program(&self, source: &str, root: &Arc<OwnedSourceRoot>) -> String {
        let relative = format!("server/workers/beat.{}", self.extension);
        root.stage(Path::new(&relative), source.as_bytes(), "beat")
            .expect("worker");
        DeclaredHandler::declare(
            root.path().to_path_buf(),
            Path::new(&relative),
            source.as_bytes().to_vec(),
            Arc::clone(root),
        )
        .expect(self.extension)
        .lowered()
        .expect("lowered")
        .to_owned()
    }

    fn rust_answer(answer: &str) -> String {
        let root = Self::RUST.root();
        let program = Self::RUST.program(&Self::RUST.source(answer), &root);
        let source = root.path().join("beat.rs");
        let executable = root
            .path()
            .join(format!("beat{}", std::env::consts::EXE_SUFFIX));
        std::fs::write(&source, format!("{}{program}", Self::RUST_RUNTIME)).expect("source");
        Self::output(
            Command::new("rustc")
                .args(["--edition", "2024", "-A", "warnings"])
                .arg(&source)
                .arg("-o")
                .arg(&executable),
        );
        Self::output(&mut Command::new(&executable))
    }

    fn dart_answer(answer: &str) -> String {
        let root = Self::DART.root();
        let program = Self::DART.program(&Self::DART.source(answer), &root);
        let source = root.path().join("server/beat.dart");
        let text = format!("{}{program}{}", Self::DART_IMPORT, Self::DART_MAIN);
        std::fs::write(&source, text).expect("source");
        Self::output(Command::new("dart").arg("run").arg(&source))
    }

    fn has_dart() -> bool {
        let found = Command::new("dart")
            .arg("--version")
            .output()
            .is_ok_and(|output| output.status.success());
        RequiredToolchain::checked("dart", found)
    }

    fn output(command: &mut Command) -> String {
        let output = command.output().expect("command");
        let problems = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{problems}");
        String::from_utf8(output.stdout)
            .expect("text")
            .trim()
            .to_owned()
    }
}

#[test]
fn a_worker_that_starts_a_job_holds_the_writer_of_its_model() {
    for language in WorkerStart::EVERY {
        let program = language.program(&language.source(language.full), &language.root());
        assert!(program.contains(language.writer), "{program}");
        assert!(!program.contains(WorkerStart::MARKER), "{program}");
    }
}

#[test]
fn a_worker_that_starts_no_job_holds_no_writer() {
    for language in WorkerStart::EVERY {
        let program = language.program(&language.plain_source(), &language.root());
        assert!(!program.contains(language.writer), "{program}");
    }
}

#[test]
fn a_rust_worker_answers_with_its_model_or_nothing() {
    let full = WorkerStart::rust_answer(WorkerStart::RUST.full);
    assert_eq!(full, "{\"name\":\"photos\"}");
    assert_eq!(WorkerStart::rust_answer(WorkerStart::RUST.empty), "null");
}

#[test]
fn a_dart_worker_answers_with_its_model_or_nothing() {
    if !WorkerStart::has_dart() {
        return;
    }
    let full = WorkerStart::dart_answer(WorkerStart::DART.full);
    assert_eq!(full, "{\"name\":\"photos\"}");
    assert_eq!(WorkerStart::dart_answer(WorkerStart::DART.empty), "null");
}
