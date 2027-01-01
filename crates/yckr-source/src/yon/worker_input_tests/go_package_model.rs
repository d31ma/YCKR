use super::go_worker::GoWorker;
use super::managed_worker::ManagedWorker;
use yckr_core::go_source::GoFile;

struct GoPackageModel;

impl GoPackageModel {
    const WORKER: ManagedWorker = ManagedWorker {
        worker: r#"import "example.com/shop/catalog"

// MARKER
type Handler struct {
	// @Needs
	names *MirrorNamesService
}

func (worker *Handler) POST(PARAMETERS) string {
	return worker.names.Expected()
}
"#,
        ..GoWorker::WORKER
    };
    const JSON_WORKER: ManagedWorker = ManagedWorker {
        worker: r#"import "encoding/json"

// MARKER
type Handler struct {
	// @Needs
	names *MirrorNamesService
}

func (worker *Handler) POST(PARAMETERS) string {
	return worker.names.Expected()
}
"#,
        ..GoWorker::WORKER
    };
    const INPUT: &'static str = "mirror catalog.Mirror";
    const CALL: &'static str = ".POST(yonArgument[catalog.Mirror](request, 0))";
    const IMPORT: &'static str = "import catalog \"example.com/shop/catalog\"\n";

    fn part(worker: &ManagedWorker, parameters: &str, listener: &str, name: &str) -> String {
        let program = worker.program(worker.markers[0], parameters, listener);
        GoFile::split(&program)
            .into_iter()
            .find(|file| file.name == name)
            .map(|file| file.text)
            .expect(name)
    }

    fn assert_imports_once(part: &str) {
        assert!(part.contains(Self::CALL), "{part}");
        assert_eq!(part.matches(Self::IMPORT).count(), 1, "{part}");
        assert!(
            part.trim_start().starts_with("package main\nimport "),
            "{part}"
        );
    }
}

#[test]
fn a_go_job_worker_imports_the_package_of_its_model() {
    let part = GoPackageModel::part(
        &GoPackageModel::WORKER,
        GoPackageModel::INPUT,
        "",
        "container",
    );
    GoPackageModel::assert_imports_once(&part);
}

#[test]
fn a_go_job_worker_whose_service_listens_to_events_imports_the_package_of_its_model() {
    let part = GoPackageModel::part(
        &GoPackageModel::WORKER,
        GoPackageModel::INPUT,
        GoWorker::WORKER.listener,
        "events",
    );
    GoPackageModel::assert_imports_once(&part);
}

#[test]
fn a_go_job_worker_imports_no_package_twice_beside_a_listener() {
    let part = GoPackageModel::part(
        &GoPackageModel::JSON_WORKER,
        "mirror json.RawMessage",
        GoWorker::WORKER.listener,
        "events",
    );
    assert_eq!(part.matches("\"encoding/json\"").count(), 1, "{part}");
}

#[test]
fn a_go_job_worker_with_a_model_of_its_own_program_gets_no_import() {
    let part = GoPackageModel::part(&GoWorker::WORKER, "mirror Mirror", "", "container");
    assert!(!part.contains("import "), "{part}");
}
