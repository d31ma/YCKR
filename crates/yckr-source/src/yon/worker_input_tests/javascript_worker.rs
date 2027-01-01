use super::managed_worker::ManagedWorker;

pub(super) struct JavascriptWorker;

impl JavascriptWorker {
    pub(super) const WORKER: ManagedWorker = ManagedWorker {
        extension: "js",
        model: r"/**
 * @typedef {Object} Mirror
 * @property {string} name
 */
export {}
",
        service: r#"@Service
export default class MirrorNamesService {
  /** @returns {string} */
  expected() { return "photos"; }
LISTENER}
"#,
        listener: r"  /** @param {Mirror} mirror */
  @OnEvent
  keep(mirror) {}
",
        worker: r"MARKER
export class Handler {
  /** @type {MirrorNamesService} */
  @Needs
  mirrorNamesService;

  /**
   * @param {Mirror} mirror
   * @returns {string}
   */
  POST(PARAMETERS) { return this.mirrorNamesService.expected(); }
}
",
        markers: [
            r#"@Job({"mostseconds":60})"#,
            r#"@Schedule({"fixedDelaySeconds":30})"#,
        ],
        model_only: ["mirror", ".POST(__yon_request__.arguments?.[0]);"],
        request_and_model: [
            "request, mirror",
            ".POST(YonHttp.request(__yon_request__), __yon_request__.arguments?.[0]);",
        ],
        without_an_input: [
            ["request", ".POST(YonHttp.request(__yon_request__));"],
            ["", ".POST();"],
        ],
        timed: ".POST(YonHttp.request(__yon_request__));",
        drain: "await events.drain();",
    };
    pub(super) const LISTENING: ManagedWorker = ManagedWorker {
        model_only: ["mirror", ".POST(request.arguments?.[0]);"],
        request_and_model: [
            "request, mirror",
            ".POST(YonHttp.request(request), request.arguments?.[0]);",
        ],
        without_an_input: [
            ["request", ".POST(YonHttp.request(request));"],
            ["", ".POST();"],
        ],
        ..Self::WORKER
    };
}
