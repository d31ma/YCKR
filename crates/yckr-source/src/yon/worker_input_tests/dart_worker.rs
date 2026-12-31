use super::managed_worker::ManagedWorker;

pub(super) struct DartWorker;

impl DartWorker {
    pub(super) const WORKER: ManagedWorker = ManagedWorker {
        extension: "dart",
        model: r"class Mirror {
  final String name;
  const Mirror(this.name);
}
",
        service: r#"@Service
class MirrorNamesService {
  String expected() { return "photos"; }
LISTENER}
"#,
        listener: r"  @OnEvent
  void keep(Mirror mirror) {}
",
        worker: r"import 'package:shelf/shelf.dart';
import 'models/Mirror.dart';

MARKER
class Handler {
  @Needs
  final MirrorNamesService names;

  String POST(PARAMETERS) { return names.expected(); }
}
",
        markers: [
            r#"@Job({"mostseconds":60})"#,
            r#"@Schedule({"fixedDelaySeconds":30})"#,
        ],
        model_only: [
            "Mirror mirror",
            ".POST(__yon_read_Mirror((request.arguments().isEmpty ? null : request.arguments().first)));",
        ],
        request_and_model: [
            "Request request, Mirror mirror",
            ".POST(_yonShelfRequest(request), __yon_read_Mirror((request.arguments().isEmpty ? null : request.arguments().first)));",
        ],
        without_an_input: [
            ["Request request", ".POST(_yonShelfRequest(request));"],
            ["", ".POST();"],
        ],
        timed: ".POST(_yonShelfRequest(request));",
        drain: "await events.drain();",
    };
}
