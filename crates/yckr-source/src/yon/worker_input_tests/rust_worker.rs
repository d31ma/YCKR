use super::WorkerCase;
use super::managed_worker::ManagedWorker;

pub(super) struct RustWorker;

impl RustWorker {
    pub(super) const WORKER: ManagedWorker = ManagedWorker {
        extension: "rs",
        model: r"pub struct Mirror {
    pub name: String,
}
",
        service: r#"#[Service]
struct MirrorNamesService {}
impl MirrorNamesService {
    fn new() -> Self {
        Self {}
    }

    fn expected(&self) -> String {
        String::from("photos")
    }
LISTENER}
"#,
        listener: r"
    #[OnEvent]
    fn keep(&self, mirror: crate::models::Mirror) {
        let _ = mirror;
    }
",
        worker: r"use crate::models::Mirror;

MARKER
struct Handler {
    #[Needs]
    names: std::sync::Arc<MirrorNamesService>,
}
impl Handler {
    fn POST(PARAMETERS) -> String {
        self.names.expected()
    }
}
",
        markers: [
            r#"#[Job({"mostseconds":60})]"#,
            r#"#[Schedule({"fixedDelaySeconds":30})]"#,
        ],
        model_only: [
            "&self, mirror: Mirror",
            ".POST(YonRead::read(&request.arguments().first().cloned().unwrap_or(Json::Null)))",
        ],
        request_and_model: [
            "&self, request: &http::Request<Vec<u8>>, mirror: Mirror",
            ".POST(&yon_native_request(request), YonRead::read(&request.arguments().first().cloned().unwrap_or(Json::Null)))",
        ],
        without_an_input: [
            [
                "&self, request: &http::Request<Vec<u8>>",
                ".POST(&yon_native_request(request))",
            ],
            ["&self", ".POST()"],
        ],
        timed: ".POST(&yon_native_request(request))",
        drain: "events.drain();",
    };
    const NAMED_FRAME: &'static str = "fn POST(request: &__YonFrame)";

    pub(super) fn assert_names_the_frame_it_reads() {
        let program = Self::WORKER.program(Self::WORKER.markers[0], Self::WORKER.model_only[0], "");
        WorkerCase::assert_calls(&program, Self::NAMED_FRAME);
    }
}
