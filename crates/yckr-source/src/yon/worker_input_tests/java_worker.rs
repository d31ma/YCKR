use super::managed_worker::ManagedWorker;
use super::void_worker::VoidWorker;

pub(super) struct JavaWorker;

impl JavaWorker {
    pub(super) const WORKER: ManagedWorker = ManagedWorker {
        extension: "java",
        model: r"record Mirror(String name) {}
",
        service: r#"@Service
class MirrorNamesService {
    String expected() { return "photos"; }
LISTENER}
"#,
        listener: r"    @OnEvent
    void keep(Mirror mirror) {}
",
        worker: r"import com.sun.net.httpserver.HttpExchange;

MARKER
class Handler {
    @Needs
    MirrorNamesService names;

    String POST(PARAMETERS) { return names.expected(); }
}
",
        markers: [
            r#"@Job({"mostseconds":60})"#,
            r#"@Schedule({"fixedDelaySeconds":30})"#,
        ],
        model_only: [
            "Mirror mirror",
            r#".POST((Mirror) YonModels.argument(YonWork.class, "POST", 1, 0, request.arguments().isEmpty() ? null : request.arguments().get(0)));"#,
        ],
        request_and_model: [
            "HttpExchange request, Mirror mirror",
            r#".POST(Yon.exchange(request), (Mirror) YonModels.argument(YonWork.class, "POST", 2, 1, request.arguments().isEmpty() ? null : request.arguments().get(0)));"#,
        ],
        without_an_input: [
            ["HttpExchange request", ".POST(Yon.exchange(request));"],
            ["", ".POST();"],
        ],
        timed: ".POST(Yon.exchange(request));",
        drain: "events.drain();",
    };
    pub(super) const WITHOUT_AN_ANSWER: VoidWorker = VoidWorker {
        worker: ManagedWorker {
            worker: r"import com.sun.net.httpserver.HttpExchange;

MARKER
class Handler {
    @Needs
    MirrorNamesService names;

    void POST(PARAMETERS) { names.expected(); }
}
",
            ..Self::WORKER
        },
        direct: ".POST(Yon.exchange(request));\n        return null;",
        listening: ".POST(Yon.exchange(request)); events.drain(); return null;",
    };
}
