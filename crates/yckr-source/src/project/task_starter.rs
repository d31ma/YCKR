use crate::project::{Project, ProjectDiscovery, RouteNode, ScheduledWorker};
use std::fs;

pub(super) struct TaskStarter {
    pub(super) extension: &'static str,
    pub(super) mirror: &'static str,
    pub(super) order: &'static str,
    pub(super) job: &'static str,
    pub(super) place: &'static str,
    pub(super) starter: &'static str,
    pub(super) accepted: &'static [&'static str],
    pub(super) refused: &'static [&'static str],
    pub(super) code: &'static str,
    pub(super) reason: &'static str,
    pub(super) forms: &'static str,
}

impl TaskStarter {
    const RETURNS: &'static str = "RETURNS";
    const REASON: &'static str = "takes a Mirror";

    pub(super) const CSHARP: Self = Self {
        extension: "cs",
        mirror: "public record Mirror(string Name);\n",
        order: "public record Order(int Count);\n",
        job: "[Job({\"mostseconds\":60})]\npublic static class Handler {\n    public static void POST(Mirror mirror) {}\n}\n",
        place: "workers/beat",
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
        code: "YC1505",
        reason: Self::REASON,
        forms: "In C#, POST returns Model, Model?, Task<Model?> or ValueTask<Model?>",
    };

    pub(super) const FSHARP: Self = Self {
        extension: "fs",
        mirror: "type Mirror = { Name: string }\n",
        order: "type Order = { Count: int }\n",
        job: "[<Job({\"mostseconds\":60})>]\ntype Handler() =\n    static member POST(mirror: Mirror) : unit = ()\n",
        place: "workers/beat",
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
        code: "YC1505",
        reason: Self::REASON,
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
                path(self.place),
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
            .map(|project| Self::started_jobs(&project))
            .map_err(|failure| failure.to_string())
    }

    fn started_jobs(project: &Project) -> Vec<String> {
        let workers = project
            .workers()
            .iter()
            .filter_map(ScheduledWorker::starts_job);
        let routes = project
            .route_graph()
            .routes()
            .iter()
            .flat_map(RouteNode::handlers)
            .flat_map(|handler| handler.source().routes())
            .filter_map(|route| route.starts_job.as_deref().or(route.stops_job.as_deref()));
        workers.chain(routes).map(str::to_owned).collect()
    }

    pub(super) fn assert_accepts_its_forms(&self) {
        let mirror = Ok(vec![String::from("mirror")]);
        let wrong: Vec<_> = self
            .accepted
            .iter()
            .map(|returns| (*returns, self.started(returns)))
            .filter(|(_, started)| *started != mirror)
            .collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    pub(super) fn assert_refuses_other_forms(&self) {
        for returns in self.refused {
            let rendered = self.started(returns).expect_err(returns);
            assert!(rendered.contains(self.code), "{returns}: {rendered}");
            assert!(rendered.contains(self.reason), "{returns}: {rendered}");
            assert!(rendered.contains(self.forms), "{returns}: {rendered}");
        }
    }
}
