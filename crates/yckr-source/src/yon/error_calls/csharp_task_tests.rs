use crate::fsharp_source::FsharpYon;
use std::path::Path;

struct TaskErrors {
    path: &'static str,
    controller: &'static str,
}

impl TaskErrors {
    const CLASS: &'static str = "static class __YonErrors {";
    const CLASS_END: &'static str = "\n}\n";
    const PARTS: [&'static str; 9] = [
        "return Answer(Finished(handler0.Full((DiskFull) error)), 409);",
        "return Answer(Finished(handler0.Slow((DiskSlow) error)), 410);",
        "return Answer(Finished(handler0.Gone((DiskGone) error)), 411);",
        "return Answer(Finished(handler0.Busy((DiskBusy) error)), 412);",
        "static object Finished(object result) => result;",
        "static object Finished(System.Threading.Tasks.Task running) { running.GetAwaiter().GetResult(); return null; }",
        "static object Finished<T>(System.Threading.Tasks.Task<T> running) => running.GetAwaiter().GetResult();",
        "static object Finished(System.Threading.Tasks.ValueTask running) { running.GetAwaiter().GetResult(); return null; }",
        "static object Finished<T>(System.Threading.Tasks.ValueTask<T> running) => running.GetAwaiter().GetResult();",
    ];

    const CSHARP: Self = Self {
        path: "server/controllers/ObjectsController.cs",
        controller: r#"using System.Threading.Tasks;
using Models;

class DiskFull : System.Exception {}
class DiskSlow : System.Exception {}
class DiskGone : System.Exception {}
class DiskBusy : System.Exception {}

[ErrorHandler]
class DiskErrorHandler
{
    [HandlesError]
    [ResponseStatus(409)]
    public async Task<Item> Full(DiskFull failure) { await Task.Yield(); return new Item("full"); }

    [HandlesError]
    [ResponseStatus(410)]
    public async ValueTask<Item> Slow(DiskSlow failure) { await Task.Yield(); return new Item("slow"); }

    [HandlesError]
    [ResponseStatus(411)]
    public async Task Gone(DiskGone failure) { await Task.Yield(); }

    [HandlesError]
    [ResponseStatus(412)]
    public Item Busy(DiskBusy failure) { return new Item("busy"); }
}

[RequestRoute("/objects")]
[Public]
class ObjectsController
{
    [GetRoute]
    public Item GetItem() { throw new DiskFull(); }
}
"#,
    };

    const FSHARP: Self = Self {
        path: "server/controllers/ObjectsController.fs",
        controller: r#"open System.Threading.Tasks
open Models

type DiskFull() =
    inherit System.Exception()

type DiskSlow() =
    inherit System.Exception()

type DiskGone() =
    inherit System.Exception()

type DiskBusy() =
    inherit System.Exception()

[<ErrorHandler>]
type DiskErrorHandler() =
    [<HandlesError>]
    [<ResponseStatus(409)>]
    member this.Full(failure: DiskFull) : Task<Item> =
        task {
            do! Task.Yield()
            return { Name = "full" }
        }

    [<HandlesError>]
    [<ResponseStatus(410)>]
    member this.Slow(failure: DiskSlow) : ValueTask<Item> = ValueTask<Item>({ Name = "slow" })

    [<HandlesError>]
    [<ResponseStatus(411)>]
    member this.Gone(failure: DiskGone) : Task =
        task { do! Task.Yield() }

    [<HandlesError>]
    [<ResponseStatus(412)>]
    member this.Busy(failure: DiskBusy) : Item = { Name = "busy" }

[<RequestRoute("/objects")>]
[<Public>]
type ObjectsController() =
    [<GetRoute>]
    member this.GetItem() : Item = raise (DiskFull())
"#,
    };

    fn assert_wait_for_their_answer(&self, program: &str) {
        let (_, rest) = program.split_once(Self::CLASS).expect("error class");
        let (class, _) = rest.split_once(Self::CLASS_END).expect("error class end");
        for part in Self::PARTS {
            assert!(class.contains(part), "{}: {part}\n{class}", self.path);
        }
    }
}

#[test]
fn a_csharp_error_method_finishes_its_task_before_it_answers() {
    let errors = TaskErrors::CSHARP;
    let lowered = crate::yon::lower_with_routes(Path::new(errors.path), errors.controller, None);
    let program = lowered.expect("C# errors").expect("C# program").source;
    errors.assert_wait_for_their_answer(&program);
}

#[test]
fn an_fsharp_error_method_finishes_its_task_before_it_answers() {
    let errors = TaskErrors::FSHARP;
    let lowered = FsharpYon::lower(Path::new(errors.path), errors.controller, None);
    let program = lowered.expect("F# errors").expect("F# program").source;
    errors.assert_wait_for_their_answer(&program);
}
