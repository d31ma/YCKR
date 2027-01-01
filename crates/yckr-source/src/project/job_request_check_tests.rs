use super::ProjectDiscovery;
use std::path::Path;

struct RequestWorker {
    relative: &'static str,
    source: &'static str,
    parameter: [&'static str; 2],
    kind: &'static str,
}

impl RequestWorker {
    const PARAMETER: &'static str = "PARAMETER";
    const PAGE: [&'static str; 2] = ["client/pages/view.html", "<main>Page</main>"];
    const JAVA: Self = Self {
        relative: "server/workers/mirror.java",
        source: "import com.sun.net.httpserver.HttpExchange;\n\n@Job({\"mostseconds\":60})\nclass Handler {\n    static Object POST(PARAMETER) { return null; }\n}\n",
        parameter: ["HttpExchange exchange", "HttpExchange request"],
        kind: "HttpExchange",
    };
    const GROOVY: Self = Self {
        relative: "server/workers/mirror.groovy",
        source: "import com.sun.net.httpserver.HttpExchange\n\n@Job({\"mostseconds\":60})\nclass Handler {\n    static Object POST(PARAMETER) { return null }\n}\n",
        parameter: ["HttpExchange exchange", "HttpExchange request"],
        kind: "HttpExchange",
    };
    const KOTLIN: Self = Self {
        relative: "server/workers/mirror.kt",
        source: "import com.sun.net.httpserver.HttpExchange\n\n@Job({\"mostseconds\":60})\nobject Handler {\n    fun POST(PARAMETER): Any? = null\n}\n",
        parameter: ["exchange: HttpExchange", "request: HttpExchange"],
        kind: "HttpExchange",
    };
    const CSHARP: Self = Self {
        relative: "server/workers/mirror.cs",
        source: "using System.Net.Http;\n\n[Job({\"mostseconds\":60})]\nstatic class Handler\n{\n    public static object POST(PARAMETER) => null;\n}\n",
        parameter: ["HttpRequestMessage message", "HttpRequestMessage request"],
        kind: "HttpRequestMessage",
    };
    const FSHARP: Self = Self {
        relative: "server/workers/mirror.fs",
        source: "open System.Net.Http\n\n[<Job({\"mostseconds\":60})>]\ntype Handler() =\n    static member POST(PARAMETER) : obj = null\n",
        parameter: ["message: HttpRequestMessage", "request: HttpRequestMessage"],
        kind: "HttpRequestMessage",
    };
    const TYPESCRIPT: Self = Self {
        relative: "server/workers/mirror.ts",
        source: "@Job({\"mostseconds\":60})\nexport class Handler {\n  static POST(PARAMETER) { return {}; }\n}\n",
        parameter: ["incoming: Request", "request: Request"],
        kind: "Request",
    };
    const PYTHON: Self = Self {
        relative: "server/workers/mirror.py",
        source: "from urllib.request import Request\n\n\n@job({\"mostseconds\":60})\nclass Handler:\n    @staticmethod\n    def POST(PARAMETER):\n        return {}\n",
        parameter: ["incoming: Request", "request: Request"],
        kind: "Request",
    };
    const PYTHON_MODULE: Self = Self {
        relative: "server/workers/mirror.py",
        source: "import urllib.request\n\n\n@job({\"mostseconds\":60})\nclass Handler:\n    @staticmethod\n    def POST(PARAMETER):\n        return {}\n",
        parameter: [
            "incoming: urllib.request.Request",
            "request: urllib.request.Request",
        ],
        kind: "Request",
    };
    const DART: Self = Self {
        relative: "server/workers/mirror.dart",
        source: "import 'package:shelf/shelf.dart';\n\n@Job({\"mostseconds\":60})\nclass Handler {\n  Object? POST(PARAMETER) => null;\n}\n",
        parameter: ["Request incoming", "Request request"],
        kind: "Request",
    };
    const RUST: Self = Self {
        relative: "server/workers/mirror.rs",
        source: "#[Job({\"mostseconds\":60})]\nstruct Handler;\nimpl Handler {\n    fn POST(PARAMETER) -> Json { Json::Null }\n}\n",
        parameter: [
            "incoming: &http::Request<Vec<u8>>",
            "request: &http::Request<Vec<u8>>",
        ],
        kind: "Request",
    };
    const RUST_MODULE: Self = Self {
        parameter: [
            "incoming: &http::request::Request<Vec<u8>>",
            "request: &http::request::Request<Vec<u8>>",
        ],
        ..Self::RUST
    };
    const GO: Self = Self {
        relative: "server/workers/mirror.go",
        source: "import \"net/http\"\n\n// @Job({\"mostseconds\":60})\ntype Handler struct{}\n\nfunc (Handler) POST(PARAMETER) any { return nil }\n",
        parameter: ["incoming *http.Request", "request *http.Request"],
        kind: "Request",
    };
    const EVERY: [Self; 12] = [
        Self::JAVA,
        Self::GROOVY,
        Self::KOTLIN,
        Self::CSHARP,
        Self::FSHARP,
        Self::TYPESCRIPT,
        Self::PYTHON,
        Self::PYTHON_MODULE,
        Self::DART,
        Self::RUST,
        Self::RUST_MODULE,
        Self::GO,
    ];
    const MODEL: [&'static str; 2] = [
        "server/models/Request.ts",
        "export interface Request {\n  name: string;\n}\n",
    ];

    fn started(&self, parameter: &str, files: &[[&str; 2]]) -> Result<usize, String> {
        let root = tempfile::tempdir().expect("project");
        let worker = self.source.replace(Self::PARAMETER, parameter);
        for [relative, contents] in [&[Self::PAGE, [self.relative, &worker]], files].concat() {
            Self::write(&root.path().join(relative), contents);
        }
        ProjectDiscovery::discover(root.path())
            .map(|project| project.jobs().len())
            .map_err(|failure| failure.to_string())
    }

    fn write(path: &Path, contents: &str) {
        std::fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        std::fs::write(path, contents).expect("source");
    }
}

#[test]
fn a_job_worker_that_gives_the_request_another_name_is_refused() {
    for worker in RequestWorker::EVERY {
        let refused = worker
            .started(worker.parameter[0], &[])
            .expect_err(worker.relative);
        for part in ["YC1504", worker.relative, worker.kind, "`request`"] {
            assert!(refused.contains(part), "{part}: {refused}");
        }
    }
}

#[test]
fn a_job_worker_that_names_the_request_starts() {
    for worker in RequestWorker::EVERY {
        let started = worker.started(worker.parameter[1], &[]);
        assert_eq!(started, Ok(1), "{}", worker.relative);
    }
}

#[test]
fn a_worker_without_a_job_marker_is_refused_for_both_ways_to_write_the_type() {
    for worker in [RequestWorker::PYTHON, RequestWorker::PYTHON_MODULE] {
        let plain = RequestWorker {
            source: worker
                .source
                .split_once("@job({\"mostseconds\":60})\n")
                .expect("marker")
                .1,
            ..worker
        };
        let refused = plain
            .started(plain.parameter[0], &[])
            .expect_err(plain.parameter[0]);
        assert!(refused.contains("no @Job marker"), "{refused}");
        assert_eq!(plain.started(plain.parameter[1], &[]), Ok(0));
    }
}

#[test]
fn a_model_with_the_name_of_a_request_type_is_a_job_input() {
    let worker = RequestWorker::TYPESCRIPT;
    let started = worker.started(worker.parameter[0], &[RequestWorker::MODEL]);
    assert_eq!(started, Ok(1));
}
