use super::WorkerCase;
use super::managed_worker::ManagedWorker;

pub(super) struct KotlinWorker;

impl KotlinWorker {
    pub(super) const WORKER: ManagedWorker = ManagedWorker {
        extension: "kt",
        model: r"data class Mirror(val name: String)
",
        service: r#"@Service
class MirrorNamesService {
    fun expected(): String = "photos"
LISTENER}
"#,
        listener: r"    @OnEvent
    fun keep(mirror: Mirror) {}
",
        worker: r"import com.sun.net.httpserver.HttpExchange

MARKER
class Handler {
    @Needs
    val names: MirrorNamesService

    fun POST(PARAMETERS): String = names.expected()
}
",
        markers: [
            r#"@Job({"mostseconds":60})"#,
            r#"@Schedule({"fixedDelaySeconds":30})"#,
        ],
        model_only: [
            "mirror: Mirror",
            r#".POST(YonModels.argument(YonWork::class.java, "POST", 1, 0, request.arguments().getOrNull(0)) as Mirror)"#,
        ],
        request_and_model: [
            "request: HttpExchange, mirror: Mirror",
            r#".POST(Yon.exchange(request), YonModels.argument(YonWork::class.java, "POST", 2, 1, request.arguments().getOrNull(0)) as Mirror)"#,
        ],
        without_an_input: [
            ["request: HttpExchange", ".POST(Yon.exchange(request))"],
            ["", ".POST()"],
        ],
        timed: ".POST(Yon.exchange(request))",
        drain: "events.drain()",
    };
    const WITHOUT_AN_ANSWER: ManagedWorker = ManagedWorker {
        worker: r"MARKER
class Handler {
    @Needs
    val names: MirrorNamesService

    fun POST(PARAMETERS) { names.expected() }
}
",
        ..Self::WORKER
    };
    const ANSWER: &'static str = "return if (result === kotlin.Unit) null else result";

    pub(super) fn assert_answers_null_for_unit() {
        let worker = Self::WITHOUT_AN_ANSWER;
        for marker in worker.markers {
            for listener in ["", worker.listener] {
                let program = worker.program(marker, "", listener);
                WorkerCase::assert_calls(&program, "val result: Any? = c");
                WorkerCase::assert_calls(&program, Self::ANSWER);
            }
        }
    }
}
