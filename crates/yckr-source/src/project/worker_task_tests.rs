use crate::project::ProjectDiscovery;
use std::fs;

struct TaskStarter {
    extension: &'static str,
    mirror: &'static str,
    order: &'static str,
    job: &'static str,
    starter: &'static str,
    accepted: &'static [&'static str],
    refused: &'static [&'static str],
    forms: &'static str,
}

impl TaskStarter {
    const RETURNS: &'static str = "RETURNS";

    const CSHARP: Self = Self {
        extension: "cs",
        mirror: "public record Mirror(string Name);\n",
        order: "public record Order(int Count);\n",
        job: "[Job({\"mostseconds\":60})]\npublic static class Handler {\n    public static void POST(Mirror mirror) {}\n}\n",
        starter: "using System.Threading.Tasks;\n\n[Schedule({\"fixedDelaySeconds\":30})]\npublic static class Handler {\n    [StartsJob(\"mirror\")]\n    public static RETURNS POST() { throw new System.Exception(); }\n}\n",
        accepted: &[
            "Mirror",
            "Mirror?",
            "Task<Mirror>",
            "Task<Mirror?>",
            "async Task<Mirror?>",
            "System.Threading.Tasks.Task<Mirror?>",
            "ValueTask<Mirror>",
            "ValueTask<Mirror?>",
            "async ValueTask<Mirror?>",
            "System.Threading.Tasks.ValueTask<Mirror?>",
        ],
        refused: &[
            "Task",
            "ValueTask",
            "Task<Order?>",
            "ValueTask<Order?>",
            "Task<Mirror[]>",
            "Task<Task<Mirror>>",
        ],
        forms: "In C#, POST returns Model, Model?, Task<Model?> or ValueTask<Model?>",
    };

    const FSHARP: Self = Self {
        extension: "fs",
        mirror: "type Mirror = { Name: string }\n",
        order: "type Order = { Count: int }\n",
        job: "[<Job({\"mostseconds\":60})>]\ntype Handler() =\n    static member POST(mirror: Mirror) : unit = ()\n",
        starter: "open System.Threading.Tasks\n\n[<Schedule({\"fixedDelaySeconds\":30})>]\ntype Handler() =\n    [<StartsJob(\"mirror\")>]\n    static member POST() : RETURNS = failwith \"not run\"\n",
        accepted: &[
            "Mirror",
            "Mirror option",
            "Task<Mirror>",
            "Task<Mirror option>",
            "Task<Option<Mirror>>",
            "System.Threading.Tasks.Task<Mirror option>",
            "ValueTask<Mirror>",
            "ValueTask<Mirror option>",
            "System.Threading.Tasks.ValueTask<Mirror option>",
        ],
        refused: &[
            "Task",
            "ValueTask",
            "Task<Order option>",
            "ValueTask<Order option>",
            "Task<Mirror list>",
            "Task<Task<Mirror>>",
        ],
        forms: "In F#, POST returns Model, Model option, Task<Model option> or ValueTask<Model option>",
    };

    fn files(&self, returns: &str) -> [(String, String); 5] {
        let path = |place: &str| format!("server/{place}.{}", self.extension);
        [
            (
                String::from("client/pages/tac.html"),
                String::from("<main>Page</main>"),
            ),
            (path("models/Mirror"), self.mirror.to_owned()),
            (path("models/Order"), self.order.to_owned()),
            (path("workers/mirror"), self.job.to_owned()),
            (
                path("workers/beat"),
                self.starter.replace(Self::RETURNS, returns),
            ),
        ]
    }

    fn started(&self, returns: &str) -> Result<Vec<String>, String> {
        let root = tempfile::tempdir().expect("project");
        for (relative, text) in self.files(returns) {
            let path = root.path().join(relative);
            fs::create_dir_all(path.parent().expect("parent")).expect("folder");
            fs::write(path, text).expect("source");
        }
        ProjectDiscovery::discover(root.path())
            .map(|project| {
                project
                    .workers()
                    .iter()
                    .filter_map(|worker| worker.starts_job().map(str::to_owned))
                    .collect()
            })
            .map_err(|failure| failure.to_string())
    }

    fn assert_accepts_its_forms(&self) {
        for returns in self.accepted {
            let started = self.started(returns);
            assert_eq!(started, Ok(vec![String::from("mirror")]), "{returns}");
        }
    }

    fn assert_refuses_other_forms(&self) {
        for returns in self.refused {
            let rendered = self.started(returns).expect_err(returns);
            assert!(rendered.contains("YC1505"), "{returns}: {rendered}");
            assert!(rendered.contains("takes a Mirror"), "{returns}: {rendered}");
            assert!(rendered.contains(self.forms), "{returns}: {rendered}");
        }
    }
}

#[test]
fn a_csharp_scheduled_worker_may_return_a_task_of_the_job_input() {
    TaskStarter::CSHARP.assert_accepts_its_forms();
}

#[test]
fn an_fsharp_scheduled_worker_may_return_a_task_of_the_job_input() {
    TaskStarter::FSHARP.assert_accepts_its_forms();
}

#[test]
fn a_csharp_scheduled_worker_with_another_task_is_refused() {
    TaskStarter::CSHARP.assert_refuses_other_forms();
}

#[test]
fn an_fsharp_scheduled_worker_with_another_task_is_refused() {
    TaskStarter::FSHARP.assert_refuses_other_forms();
}
