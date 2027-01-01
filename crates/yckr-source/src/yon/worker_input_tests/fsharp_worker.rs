use super::managed_worker::ManagedWorker;
use super::void_worker::VoidWorker;

pub(super) struct FsharpWorker;

impl FsharpWorker {
    pub(super) const WORKER: ManagedWorker = ManagedWorker {
        extension: "fs",
        model: r"type Mirror = { Name: string }
",
        service: r#"[<Service>]
type MirrorNamesService() =
    member this.Expected() : string = "photos"
LISTENER"#,
        listener: r"
    [<OnEvent>]
    member this.Keep(mirror: Mirror) : unit = ()
",
        worker: r"open System.Net.Http

MARKER
type Handler(names: MirrorNamesService) =
    member this.POST(PARAMETERS) : string = names.Expected()
",
        markers: [
            r#"[<Job({"mostseconds":60})>]"#,
            r#"[<Schedule({"fixedDelaySeconds":30})>]"#,
        ],
        model_only: [
            "mirror: Mirror",
            ".POST(YonModels.Argument<Mirror>(request.Arguments(), 0));",
        ],
        request_and_model: [
            "request: HttpRequestMessage, mirror: Mirror",
            ".POST(YonHttp.Request(request), YonModels.Argument<Mirror>(request.Arguments(), 0));",
        ],
        without_an_input: [
            [
                "request: HttpRequestMessage",
                ".POST(YonHttp.Request(request));",
            ],
            ["", ".POST();"],
        ],
        timed: ".POST(YonHttp.Request(request));",
        drain: "events.Drain();",
    };
    pub(super) const WITHOUT_AN_ANSWER: VoidWorker = VoidWorker {
        worker: ManagedWorker {
            worker: r"open System.Net.Http

MARKER
type Handler(names: MirrorNamesService) =
    member this.POST(PARAMETERS) : unit = names.Expected() |> ignore
",
            ..Self::WORKER
        },
        direct: ".POST(YonHttp.Request(request));\n        return null;",
        listening: ".POST(YonHttp.Request(request)); events.Drain(); return null;",
    };
}
