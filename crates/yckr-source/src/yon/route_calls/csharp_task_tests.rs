use crate::fsharp_source::FsharpYon;
use std::path::Path;

struct TaskRoutes {
    path: &'static str,
    controller: &'static str,
}

impl TaskRoutes {
    const CALLS: [&'static str; 5] = [
        "return YonModels.Answer(Finished(controller.GetItem()));",
        "return YonModels.Answer(Finished(controller.GetNothing()));",
        "return YonModels.Answer(Finished(controller.GetReadyItem()));",
        "return YonModels.Answer(Finished(controller.GetReadyNothing()));",
        "return YonModels.Answer(Finished(controller.GetPlain()));",
    ];
    const WAITS: [&'static str; 5] = [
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

[RequestRoute("/objects")]
[Public]
class ObjectsController
{
    [GetRoute]
    public async Task<Item> GetItem() { await Task.Yield(); return new Item("photos"); }

    [GetRoute("/nothing")]
    public async Task GetNothing() { await Task.Yield(); }

    [GetRoute("/ready")]
    public async ValueTask<Item> GetReadyItem() { await Task.Yield(); return new Item("photos"); }

    [GetRoute("/ready/nothing")]
    public async ValueTask GetReadyNothing() { await Task.Yield(); }

    [GetRoute("/plain")]
    public Item GetPlain() { return new Item("photos"); }
}
"#,
    };

    const FSHARP: Self = Self {
        path: "server/controllers/ObjectsController.fs",
        controller: r#"open System.Threading.Tasks
open Models

[<RequestRoute("/objects")>]
[<Public>]
type ObjectsController() =
    [<GetRoute>]
    member this.GetItem() : Task<Item> =
        task {
            do! Task.Yield()
            return { Name = "photos" }
        }

    [<GetRoute("/nothing")>]
    member this.GetNothing() : Task =
        task { do! Task.Yield() }

    [<GetRoute("/ready")>]
    member this.GetReadyItem() : ValueTask<Item> = ValueTask<Item>({ Name = "photos" })

    [<GetRoute("/ready/nothing")>]
    member this.GetReadyNothing() : ValueTask = ValueTask.CompletedTask

    [<GetRoute("/plain")>]
    member this.GetPlain() : Item = { Name = "photos" }
"#,
    };

    fn assert_wait_for_their_answer(&self, program: &str) {
        for part in Self::CALLS.iter().chain(&Self::WAITS) {
            assert!(program.contains(part), "{}: {part}\n{program}", self.path);
        }
    }
}

#[test]
fn a_csharp_route_waits_for_its_task_before_it_answers() {
    let routes = TaskRoutes::CSHARP;
    let lowered = crate::yon::lower_with_routes(Path::new(routes.path), routes.controller, None);
    let program = lowered.expect("C# routes").expect("C# program").source;
    routes.assert_wait_for_their_answer(&program);
}

#[test]
fn an_fsharp_route_waits_for_its_task_before_it_answers() {
    let routes = TaskRoutes::FSHARP;
    let lowered = FsharpYon::lower(Path::new(routes.path), routes.controller, None);
    let program = lowered.expect("F# routes").expect("F# program").source;
    routes.assert_wait_for_their_answer(&program);
}
