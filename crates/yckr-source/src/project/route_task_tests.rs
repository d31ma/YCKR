use super::task_starter::TaskStarter;

struct TaskRoute;

impl TaskRoute {
    const PLACE: &'static str = "controllers/MirrorsController";
    const CODE: &'static str = "YC1504";

    const CSHARP: TaskStarter = TaskStarter {
        place: Self::PLACE,
        starter: "using System.Threading.Tasks;\n\n[RequestRoute(\"/mirrors\")]\n[Public]\nclass MirrorsController\n{\n    [PostRoute(\"/run\")]\n    [StartsJob(\"mirror\")]\n    public RETURNS PostMirror() { throw new System.Exception(); }\n}\n",
        accepted: &[
            "Mirror",
            "Task<Mirror>",
            "async Task<Mirror>",
            "System.Threading.Tasks.Task<Mirror>",
            "ValueTask<Mirror>",
            "async ValueTask<Mirror>",
            "System.Threading.Tasks.ValueTask<Mirror>",
        ],
        refused: &[
            "Mirror?",
            "Task<Mirror?>",
            "ValueTask<Mirror?>",
            "ValueTask",
            "Task<Order>",
            "Task<Mirror[]>",
            "Task<Task<Mirror>>",
        ],
        code: Self::CODE,
        forms: "In C# the method returns Model, Task<Model> or ValueTask<Model>. A route that throws an error starts no job.",
        ..TaskStarter::CSHARP
    };

    const FSHARP: TaskStarter = TaskStarter {
        place: Self::PLACE,
        starter: "open System.Threading.Tasks\n\n[<RequestRoute(\"/mirrors\")>]\n[<Public>]\ntype MirrorsController() =\n    [<PostRoute(\"/run\")>]\n    [<StartsJob(\"mirror\")>]\n    member this.PostMirror() : RETURNS = failwith \"not run\"\n",
        accepted: &[
            "Mirror",
            "Task<Mirror>",
            "System.Threading.Tasks.Task<Mirror>",
            "ValueTask<Mirror>",
            "System.Threading.Tasks.ValueTask<Mirror>",
        ],
        refused: &[
            "Mirror option",
            "Task<Mirror option>",
            "ValueTask<Mirror option>",
            "ValueTask",
            "Task<Order>",
            "Task<Mirror list>",
            "Task<Task<Mirror>>",
        ],
        code: Self::CODE,
        forms: "In F# the method returns Model, Task<Model> or ValueTask<Model>. A route that throws an error starts no job.",
        ..TaskStarter::FSHARP
    };
}

#[test]
fn a_csharp_route_may_return_a_task_of_the_job_input() {
    TaskRoute::CSHARP.assert_accepts_its_forms();
}

#[test]
fn an_fsharp_route_may_return_a_task_of_the_job_input() {
    TaskRoute::FSHARP.assert_accepts_its_forms();
}

#[test]
fn a_csharp_route_with_another_task_is_refused() {
    TaskRoute::CSHARP.assert_refuses_other_forms();
}

#[test]
fn an_fsharp_route_with_another_task_is_refused() {
    TaskRoute::FSHARP.assert_refuses_other_forms();
}
