use super::managed_worker::ManagedWorker;

pub(super) struct GoWorker;

impl GoWorker {
    const MODEL_ONLY: [&'static str; 2] =
        ["mirror Mirror", ".POST(yonArgument[Mirror](request, 0))"];
    const REQUEST_AND_MODEL: &'static str = "request *http.Request, mirror Mirror";
    pub(super) const WORKER: ManagedWorker = ManagedWorker {
        extension: "go",
        model: r#"type Mirror struct {
	Name string `json:"name"`
}
"#,
        service: r#"// @Service
type MirrorNamesService struct{}

func (service *MirrorNamesService) Expected() string {
	return "photos"
}
LISTENER"#,
        listener: r"
// @OnEvent
func (service *MirrorNamesService) Keep(mirror Mirror) {
}
",
        worker: r#"import "net/http"

// MARKER
type Handler struct {
	// @Needs
	names *MirrorNamesService
}

func (worker *Handler) POST(PARAMETERS) string {
	return worker.names.Expected()
}
"#,
        markers: [
            r#"@Job({"mostseconds":60})"#,
            r#"@Schedule({"fixedDelaySeconds":30})"#,
        ],
        model_only: Self::MODEL_ONLY,
        request_and_model: Self::MODEL_ONLY,
        without_an_input: [
            ["request *http.Request", ".POST(yonNativeRequest(request))"],
            ["", ".POST()"],
        ],
        timed: ".POST(yonNativeRequest(request))",
        drain: "events.drain()",
    };

    pub(super) fn program_with_the_request_and_a_model() -> String {
        Self::WORKER.program(Self::WORKER.markers[0], Self::REQUEST_AND_MODEL, "")
    }

    pub(super) fn refusal_of_the_request_and_a_model() -> String {
        std::panic::catch_unwind(Self::program_with_the_request_and_a_model)
            .expect_err("refused worker")
            .downcast::<String>()
            .map_or_else(|_| String::new(), |message| *message)
    }
}
