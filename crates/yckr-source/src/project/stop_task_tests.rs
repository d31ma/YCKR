use super::task_starter::TaskStarter;

struct StopRoute;

impl StopRoute {
    const PLACE: &'static str = "controllers/MirrorsController";
    const CODE: &'static str = "YC2015";
    const REASON: &'static str = "returns the job id as text";
    const FORMS: &'static str = "Change the return type to text";

    const CSHARP: TaskStarter = TaskStarter {
        place: Self::PLACE,
        starter: "using System.Threading.Tasks;\n\n[RequestRoute(\"/mirrors\")]\n[Public]\nclass MirrorsController\n{\n    [PostRoute(\"/stop\")]\n    [StopsJob(\"mirror\")]\n    public RETURNS PostStop() { throw new System.Exception(); }\n}\n",
        accepted: &[
            "string",
            "string?",
            "Task<string>",
            "async Task<string>",
            "Task<string?>",
            "System.Threading.Tasks.Task<string>",
            "ValueTask<string>",
            "async ValueTask<string>",
            "System.Threading.Tasks.ValueTask<string>",
        ],
        refused: &[
            "Mirror",
            "Task",
            "ValueTask",
            "Task<int>",
            "ValueTask<Mirror>",
            "Task<string[]>",
            "Task<Task<string>>",
        ],
        code: Self::CODE,
        reason: Self::REASON,
        forms: Self::FORMS,
        ..TaskStarter::CSHARP
    };

    const FSHARP: TaskStarter = TaskStarter {
        place: Self::PLACE,
        starter: "open System.Threading.Tasks\n\n[<RequestRoute(\"/mirrors\")>]\n[<Public>]\ntype MirrorsController() =\n    [<PostRoute(\"/stop\")>]\n    [<StopsJob(\"mirror\")>]\n    member this.PostStop() : RETURNS = failwith \"not run\"\n",
        accepted: &[
            "string",
            "Task<string>",
            "System.Threading.Tasks.Task<string>",
            "ValueTask<string>",
            "System.Threading.Tasks.ValueTask<string>",
        ],
        refused: &[
            "Mirror",
            "string option",
            "Task",
            "ValueTask",
            "Task<int>",
            "Task<string option>",
            "Task<string list>",
            "Task<Task<string>>",
        ],
        code: Self::CODE,
        reason: Self::REASON,
        forms: Self::FORMS,
        ..TaskStarter::FSHARP
    };
}

#[test]
fn a_csharp_route_may_return_a_task_of_the_job_id() {
    StopRoute::CSHARP.assert_accepts_its_forms();
}

#[test]
fn an_fsharp_route_may_return_a_task_of_the_job_id() {
    StopRoute::FSHARP.assert_accepts_its_forms();
}

#[test]
fn a_csharp_route_that_stops_a_job_with_another_task_is_refused() {
    StopRoute::CSHARP.assert_refuses_other_forms();
}

#[test]
fn an_fsharp_route_that_stops_a_job_with_another_task_is_refused() {
    StopRoute::FSHARP.assert_refuses_other_forms();
}
