use super::WorkerCase;
use super::managed_worker::ManagedWorker;

pub(super) struct TypescriptWorker;

impl TypescriptWorker {
    pub(super) const WORKER: ManagedWorker = ManagedWorker {
        extension: "ts",
        model: r"export interface Mirror {
  name: string;
}
",
        service: r#"@Service
export default class MirrorNamesService {
  expected(): string { return "photos"; }
LISTENER}
"#,
        listener: r"  @OnEvent
  keep(mirror: Mirror) {}
",
        worker: r"MARKER
export class Handler {
  @Needs
  names!: MirrorNamesService;

  POST(PARAMETERS): string { return this.names.expected(); }
}
",
        markers: [
            r#"@Job({"mostseconds":60})"#,
            r#"@Schedule({"fixedDelaySeconds":30})"#,
        ],
        model_only: ["mirror: Mirror", ".POST(__yon_request__.arguments?.[0]);"],
        request_and_model: [
            "request: Request, mirror: Mirror",
            ".POST((globalThis as any).YonHttp.request(__yon_request__), __yon_request__.arguments?.[0]);",
        ],
        without_an_input: [
            [
                "request: Request",
                ".POST((globalThis as any).YonHttp.request(__yon_request__));",
            ],
            ["", ".POST();"],
        ],
        timed: ".POST((globalThis as any).YonHttp.request(__yon_request__));",
        drain: "await events.drain();",
    };
    pub(super) const LISTENING: ManagedWorker = ManagedWorker {
        model_only: ["mirror: Mirror", ".POST(request.arguments?.[0]);"],
        request_and_model: [
            "request: Request, mirror: Mirror",
            ".POST(YonHttp.request(request), request.arguments?.[0]);",
        ],
        without_an_input: [
            ["request: Request", ".POST(YonHttp.request(request));"],
            ["", ".POST();"],
        ],
        ..Self::WORKER
    };
    const OPEN_FRAME: &'static str = "static POST(__yon_request__: any)";

    pub(super) fn assert_reads_an_open_frame() {
        for [parameters, _] in [Self::WORKER.model_only, Self::WORKER.request_and_model] {
            let program = Self::WORKER.program(Self::WORKER.markers[0], parameters, "");
            WorkerCase::assert_calls(&program, Self::OPEN_FRAME);
        }
    }
}
