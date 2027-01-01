use super::managed_worker::ManagedWorker;

pub(super) struct PythonWorker;

impl PythonWorker {
    pub(super) const WORKER: ManagedWorker = ManagedWorker {
        extension: "py",
        model: r"from dataclasses import dataclass


@dataclass
class Mirror:
    name: str
",
        service: r#"@service
class MirrorNamesService:
    def expected(self) -> str:
        return "photos"
LISTENER"#,
        listener: r"
    @on_event
    def keep(self, mirror: Mirror):
        pass
",
        worker: r"from typing import Annotated


MARKER
class Handler:
    names: Annotated[MirrorNamesService, needs]

    def POST(PARAMETERS) -> str:
        return self.names.expected()
",
        markers: [
            r#"@job({"mostseconds":60})"#,
            r#"@schedule({"fixedDelaySeconds":30})"#,
        ],
        model_only: [
            "self, mirror: Mirror",
            r#".POST(YonModels.read(Mirror, (__yon_request__.get("arguments") or [None])[0]))"#,
        ],
        request_and_model: [
            "self, request, mirror: Mirror",
            r#".POST(YonHttp.request(__yon_request__), YonModels.read(Mirror, (__yon_request__.get("arguments") or [None])[0]))"#,
        ],
        without_an_input: [
            ["self, request", ".POST(YonHttp.request(__yon_request__))"],
            ["self", ".POST()"],
        ],
        timed: ".POST(YonHttp.request(__yon_request__))",
        drain: "await events.drain()",
    };
    pub(super) const LISTENING: ManagedWorker = ManagedWorker {
        model_only: [
            "self, mirror: Mirror",
            r#".POST(YonModels.read(Mirror, (request.get("arguments") or [None])[0]))"#,
        ],
        request_and_model: [
            "self, request, mirror: Mirror",
            r#".POST(YonHttp.request(request), YonModels.read(Mirror, (request.get("arguments") or [None])[0]))"#,
        ],
        without_an_input: [
            ["self, request", ".POST(YonHttp.request(request))"],
            ["self", ".POST()"],
        ],
        ..Self::WORKER
    };
}
