use super::WorkerCase;
use super::csharp_worker::CsharpWorker;
use super::fsharp_worker::FsharpWorker;
use super::managed_worker::ManagedWorker;

pub(super) struct TaskWorker {
    worker: ManagedWorker,
    methods: [&'static str; 4],
}

impl TaskWorker {
    const PARTS: [&'static str; 6] = [
        ".POST(); var finished = __EventContainer.Finished(result); events.Drain(); return finished;",
        "static object Finished(object result) => result;",
        "static object Finished(System.Threading.Tasks.Task running) { running.GetAwaiter().GetResult(); return null; }",
        "static object Finished<T>(System.Threading.Tasks.Task<T> running) => running.GetAwaiter().GetResult();",
        "static object Finished(System.Threading.Tasks.ValueTask running) { running.GetAwaiter().GetResult(); return null; }",
        "static object Finished<T>(System.Threading.Tasks.ValueTask<T> running) => running.GetAwaiter().GetResult();",
    ];

    pub(super) const CSHARP: Self = Self {
        worker: ManagedWorker {
            worker: r"using System.Threading.Tasks;

MARKER
class Handler
{
    [Needs]
    MirrorNamesService _names;

    public async PARAMETERS }
}
",
            ..CsharpWorker::WORKER
        },
        methods: [
            "Task<string> POST() { await Task.Yield(); return _names.Expected();",
            "Task POST() { await Task.Yield(); _names.Expected();",
            "ValueTask<string> POST() { await Task.Yield(); return _names.Expected();",
            "ValueTask POST() { await Task.Yield(); _names.Expected();",
        ],
    };

    pub(super) const FSHARP: Self = Self {
        worker: ManagedWorker {
            worker: r"open System.Threading.Tasks

MARKER
type Handler(names: MirrorNamesService) =
    member this.POST() : PARAMETERS
",
            ..FsharpWorker::WORKER
        },
        methods: [
            "Task<string> = task { return names.Expected() }",
            "Task = task { names.Expected() |> ignore }",
            "ValueTask<string> = ValueTask<string>(names.Expected())",
            "ValueTask = ValueTask.CompletedTask",
        ],
    };

    pub(super) fn assert_finishes_before_its_events_are_sent(&self) {
        let worker = &self.worker;
        for method in self.methods {
            let program = worker.program(worker.markers[0], method, worker.listener);
            for part in Self::PARTS {
                WorkerCase::assert_calls(&program, part);
            }
        }
    }
}
