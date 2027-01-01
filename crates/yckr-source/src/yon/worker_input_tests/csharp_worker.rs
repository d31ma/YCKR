use super::managed_worker::ManagedWorker;
use super::void_worker::VoidWorker;

pub(super) struct CsharpWorker;

impl CsharpWorker {
    pub(super) const WORKER: ManagedWorker = ManagedWorker {
        extension: "cs",
        model: r"public record Mirror(string Name);
",
        service: r#"[Service]
class MirrorNamesService
{
    public string Expected() { return "photos"; }
LISTENER}
"#,
        listener: r"    [OnEvent]
    public void Keep(Mirror mirror) {}
",
        worker: r"using System.Net.Http;

MARKER
class Handler
{
    [Needs]
    MirrorNamesService _names;

    public string POST(PARAMETERS) { return _names.Expected(); }
}
",
        markers: [
            r#"[Job({"mostseconds":60})]"#,
            r#"[Schedule({"fixedDelaySeconds":30})]"#,
        ],
        model_only: [
            "Mirror mirror",
            ".POST(YonModels.Argument<Mirror>(request.Arguments(), 0));",
        ],
        request_and_model: [
            "HttpRequestMessage request, Mirror mirror",
            ".POST(YonHttp.Request(request), YonModels.Argument<Mirror>(request.Arguments(), 0));",
        ],
        without_an_input: [
            [
                "HttpRequestMessage request",
                ".POST(YonHttp.Request(request));",
            ],
            ["", ".POST();"],
        ],
        timed: ".POST(YonHttp.Request(request));",
        drain: "events.Drain();",
    };
    pub(super) const WITHOUT_AN_ANSWER: VoidWorker = VoidWorker {
        worker: ManagedWorker {
            worker: r"using System.Net.Http;

MARKER
class Handler
{
    [Needs]
    MirrorNamesService _names;

    public void POST(PARAMETERS) { _names.Expected(); }
}
",
            ..Self::WORKER
        },
        direct: ".POST(YonHttp.Request(request));\n        return null;",
        listening: ".POST(YonHttp.Request(request)); events.Drain(); return null;",
    };
}
