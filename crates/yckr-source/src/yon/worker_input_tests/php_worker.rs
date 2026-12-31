use super::managed_worker::ManagedWorker;

pub(super) struct PhpWorker;

impl PhpWorker {
    pub(super) const WORKER: ManagedWorker = ManagedWorker {
        extension: "php",
        model: r"<?php
class Mirror {
  public function __construct(public string $name) {}
}
",
        service: r#"<?php
#[Service]
class MirrorNamesService {
  public function expected(): string { return "photos"; }
LISTENER}
"#,
        listener: r"  #[OnEvent]
  public function keep(\Models\Mirror $mirror): void {}
",
        worker: r"<?php
use Models\Mirror;

MARKER
class Handler {
  #[Needs]
  private MirrorNamesService $names;

  public function POST(PARAMETERS): string { return $this->names->expected(); }
}
",
        markers: [
            r#"#[Job({"mostseconds":60})]"#,
            r#"#[Schedule({"fixedDelaySeconds":30})]"#,
        ],
        model_only: [
            "Mirror $mirror",
            "->POST(YonModels::read(Mirror::class, $__yon_request__->arguments()[0] ?? null));",
        ],
        request_and_model: [
            "mixed $request, Mirror $mirror",
            "->POST($__yon_request__, YonModels::read(Mirror::class, $__yon_request__->arguments()[0] ?? null));",
        ],
        without_an_input: [["", "->POST();"], ["", "->POST();"]],
        timed: "->POST();",
        drain: "$events->drain();",
    };
    pub(super) const LISTENING: ManagedWorker = ManagedWorker {
        model_only: [
            "Mirror $mirror",
            "->POST(YonModels::read(Mirror::class, $request->arguments()[0] ?? null));",
        ],
        request_and_model: [
            "mixed $request, Mirror $mirror",
            "->POST($request, YonModels::read(Mirror::class, $request->arguments()[0] ?? null));",
        ],
        ..Self::WORKER
    };
    const REQUEST: &'static str = "mixed $request";

    pub(super) fn program_with_only_the_request() -> String {
        Self::WORKER.program(Self::WORKER.markers[0], Self::REQUEST, "")
    }

    pub(super) fn timed_program_with_a_model() -> String {
        Self::WORKER.program(Self::WORKER.markers[1], Self::WORKER.model_only[0], "")
    }
}
