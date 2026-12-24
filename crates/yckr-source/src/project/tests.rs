#![allow(clippy::expect_used)]

use super::{ProjectDiscovery, ViewKind};

use std::fs;

use std::path::Path;

use tempfile::TempDir;

struct Sources;

impl Sources {
    const PYTHON_NO_CONTENT: &str = "class Handler:\n    @staticmethod\n    def POST(request):\n        return {'status': 204, 'headers': {}, 'body': ''}\n";
}

fn write_file(root: &Path, relative: &str, contents: impl AsRef<[u8]>) {
    let path = root.join(relative);
    let parent = path.parent().expect("parent");
    fs::create_dir_all(parent).expect("directory");
    fs::write(&path, contents).expect("source");
}

fn project_with_home_page(view: &str) -> TempDir {
    let root = tempfile::tempdir().expect("project");
    write_file(root.path(), "client/pages/tac.html", view);
    root
}

fn discovery_error(root: &Path) -> String {
    ProjectDiscovery::discover(root)
        .expect_err("discovery should fail")
        .to_string()
}

#[test]
fn routes_are_sorted_and_manifested() {
    let root = tempfile::tempdir().expect("project");
    write_file(root.path(), "client/pages/zeta/tac.html", "<p>Z</p>");
    write_file(root.path(), "client/pages/alpha/tac.html", "<p>A</p>");

    let project = ProjectDiscovery::discover(root.path()).expect("discovery");
    let routes = project.route_graph().routes();
    assert_eq!(routes[0].route(), "/alpha");
    assert_eq!(routes[1].route(), "/zeta");
    assert_eq!(
        routes[0].output_path(),
        Some(std::path::PathBuf::from("alpha/index.html"))
    );
    assert_eq!(project.route_graph().manifest().contract_version, 1);
    assert_eq!(project.root(), fs::canonicalize(root.path()).expect("root"));
    assert_eq!(routes[0].source_path(), Some("client/pages/alpha/tac.html"));
    assert_eq!(routes[0].view_kind(), Some(ViewKind::Tac));
    assert!(
        routes[0]
            .absolute_source_path()
            .is_some_and(std::path::Path::is_absolute)
    );
}

#[test]
fn every_shared_client_role_folder_is_captured() {
    let root = project_with_home_page("<money-panel hydrate=\"load\" />");
    write_file(
        root.path(),
        "client/components/money/panel/tac.html",
        "<main>{money.total}</main>",
    );
    for (folder, marker, name) in [
        ("services", "Service()", "MoneyService"),
        (
            "stores",
            "Store(MoneyEntity, {\"fields\":[\"id\"],\"defaultSize\":20,\"maxSize\":100})",
            "MoneyStore",
        ),
        ("clients", "HTTPClient()", "MoneyClient"),
        ("remotes", "HTTPClient()", "LedgerClient"),
        ("delegates", "Delegate()", "MoneyDelegate"),
        ("converters", "Converter()", "MoneySummaryConverter"),
        ("setups", "Setup()", "MoneySetup"),
        ("entities", "Entity()", "MoneyEntity"),
    ] {
        write_file(
            root.path(),
            &format!("client/{folder}/{name}.js"),
            format!("@{marker}\nclass {name} {{}}\n"),
        );
    }

    let project = ProjectDiscovery::discover(root.path()).expect("discovery");
    let staged = project.snapshot_root();
    for relative in [
        "client/services/MoneyService.js",
        "client/stores/MoneyStore.js",
        "client/clients/MoneyClient.js",
        "client/remotes/LedgerClient.js",
        "client/delegates/MoneyDelegate.js",
        "client/converters/MoneySummaryConverter.js",
        "client/setups/MoneySetup.js",
        "client/entities/MoneyEntity.js",
    ] {
        assert!(
            staged.join(relative).exists(),
            "{relative} was not captured"
        );
    }
}

#[test]
fn a_worker_schedules_itself_with_the_scheduled_marker() {
    let root = project_with_home_page("<main>Page</main>");
    write_file(
        root.path(),
        "server/workers/beat.py",
        format!(
            "@schedule({{\"fixedDelaySeconds\":45,\"initialDelaySeconds\":0}})\n{}",
            Sources::PYTHON_NO_CONTENT
        ),
    );

    let project = ProjectDiscovery::discover(root.path()).expect("discovery");
    let worker = project.workers().first().expect("scheduled worker");
    assert_eq!(worker.relative(), "server/workers/beat.py");
    assert_eq!(worker.every_seconds(), 45);
    assert_eq!(worker.initial_seconds(), 0);
}

#[test]
fn a_scheduled_worker_keeps_the_outgoing_host_group_that_it_changes() {
    let root = project_with_home_page("<main>Page</main>");
    write_file(
        root.path(),
        "server/workers/beat.py",
        format!(
            "@schedule({{\"fixedDelaySeconds\":45,\"changesOutgoingHosts\":\"buckets\"}})\n{}",
            Sources::PYTHON_NO_CONTENT
        ),
    );

    let project = ProjectDiscovery::discover(root.path()).expect("discovery");
    let worker = project.workers().first().expect("scheduled worker");
    assert_eq!(worker.changes_outgoing_hosts(), Some("buckets"));
}

#[test]
fn a_worker_cannot_declare_its_cadence_twice() {
    let root = project_with_home_page("<main>Page</main>");
    write_file(
        root.path(),
        "server/workers/beat.py",
        format!(
            "@schedule({{\"fixedDelaySeconds\":45}})\n{}",
            Sources::PYTHON_NO_CONTENT
        ),
    );
    write_file(
        root.path(),
        ".yckrrc",
        r#"{"workers":{"server/workers/beat.py":{"every_seconds":10}}}"#,
    );

    let rendered = discovery_error(root.path());
    assert!(rendered.contains("keep one"), "{rendered}");
}

#[test]
fn a_scheduled_worker_must_exist_in_the_captured_server_snapshot() {
    let root = project_with_home_page("<main>Page</main>");
    write_file(
        root.path(),
        ".yckrrc",
        r#"{"workers":{"server/workers/missing.py":{"every_seconds":10}}}"#,
    );

    let rendered = discovery_error(root.path());
    assert!(rendered.contains("YC2001"), "{rendered}");
    assert!(rendered.contains("server/workers/missing.py"), "{rendered}");
}

#[cfg(unix)]
#[test]
fn a_symlinked_root_middleware_is_rejected_without_following_it() {
    use std::os::unix::fs::symlink;

    let root = project_with_home_page("<main>Page</main>");
    let outside = tempfile::NamedTempFile::new().expect("outside");
    fs::write(outside.path(), "class Middleware: pass\n").expect("outside source");
    symlink(outside.path(), root.path().join("middleware.py")).expect("middleware link");

    let rendered = discovery_error(root.path());
    assert!(rendered.contains("YC1004"), "{rendered}");
    assert!(rendered.contains("middleware.py"), "{rendered}");
    assert!(!rendered.contains("Handler"), "link target was read");
}

#[test]
fn a_source_root_blocked_by_a_file_is_found_on_every_platform() {
    let root = tempfile::tempdir().expect("workspace");
    fs::write(root.path().join("client"), "not a directory").expect("blocking file");
    let rendered = discovery_error(root.path());
    assert!(
        rendered.contains(
            "Source root 'client/pages' is blocked by 'client', which is not a directory."
        ),
        "{rendered}"
    );
}

#[test]
fn invalid_static_segments_are_rejected() {
    for (segment, code) in [
        ("Not-Lower", "YC1005"),
        ("-start", "YC1005"),
        ("end-", "YC1005"),
        ("two--hyphens", "YC1005"),
        ("café", "YC1005"),
    ] {
        let root = tempfile::tempdir().expect("project");
        write_file(
            root.path(),
            &format!("client/pages/{segment}/tac.html"),
            "<p>Page</p>",
        );
        assert!(discovery_error(root.path()).contains(code));
    }
}

#[test]
fn missing_invalid_and_empty_roots_have_stable_diagnostics() {
    let root = tempfile::tempdir().expect("workspace");
    let missing = root.path().join("missing");
    assert!(discovery_error(&missing).contains("YC1001"));

    let file = root.path().join("file");
    fs::write(&file, "not a directory").expect("file");
    assert!(discovery_error(&file).contains("YC1001"));
    assert!(discovery_error(root.path()).contains("YC1002"));

    fs::write(root.path().join("client"), "not a directory").expect("source root file");
    assert!(discovery_error(root.path()).contains("YC1001"));
}

#[cfg(unix)]
#[test]
fn symlinked_sources_are_rejected() {
    use std::os::unix::fs::symlink;

    let root = tempfile::tempdir().expect("workspace");
    let outside = root.path().join("outside.html");
    fs::write(&outside, "<main>Outside</main>").expect("outside source");
    fs::create_dir_all(root.path().join("client/pages")).expect("source root");
    symlink(&outside, root.path().join("client/pages/tac.html")).expect("symlink");
    assert!(discovery_error(root.path()).contains("YC1004"));
}

#[cfg(unix)]
#[test]
fn layer_discovery_rejects_external_and_cyclic_links_without_following_them() {
    use std::os::unix::fs::symlink;

    for layer in ["services", "stores", "clients", "remotes", "helpers"] {
        let root = project_with_home_page("<main>Safe</main>");
        let outside = tempfile::tempdir().expect("outside");
        fs::write(outside.path().join("source.py"), "class XService: pass")
            .expect("outside source");
        let layer_root = root.path().join("server").join(layer);
        fs::create_dir_all(&layer_root).expect("layer root");
        symlink(outside.path(), layer_root.join("external")).expect("external link");
        symlink(&layer_root, layer_root.join("cycle")).expect("cyclic link");

        let rendered = discovery_error(root.path());
        assert!(rendered.contains("YC1004"), "{layer}: {rendered}");
        assert!(rendered.contains(&format!("server/{layer}/cycle")));
        assert!(rendered.contains(&format!("server/{layer}/external")));
        assert!(!rendered.contains("source.py"), "link target was traversed");
    }
}

#[test]
fn plain_shared_modules_are_captured_without_framework_annotation_parsing() {
    let root = project_with_home_page("<main>Safe</main>");
    write_file(
        root.path(),
        "server/shared/ZRepository.py",
        "class ZRepository: pass",
    );
    write_file(
        root.path(),
        "server/shared/ARepository.py",
        "class ARepository: pass",
    );
    for layer in ["services", "stores", "clients", "remotes", "helpers"] {
        write_file(
            root.path(),
            &format!("server/shared/{layer}/invalid.py"),
            [0xff, 0xfe],
        );
    }

    let project = ProjectDiscovery::discover(root.path()).expect("ordinary application modules");
    assert_eq!(project.route_graph().routes().len(), 1);
}

#[test]
fn a_page_directory_holds_only_its_view() {
    let root = project_with_home_page("<app-card />");
    for (relative, contents) in [
        ("client/pages/tac.js", "export default class {}"),
        ("client/pages/docs/tac.html", "<app-card />"),
        ("client/pages/docs/tac.css", "h1{}"),
        ("client/pages/docs/tac.swift", "final class Companion {}"),
        ("client/components/card/tac.html", "<p>card</p>"),
        ("client/components/card/tac.js", "export default class {}"),
        ("client/components/card/tac.css", "p{}"),
    ] {
        write_file(root.path(), relative, contents);
    }
    let failure =
        ProjectDiscovery::discover(root.path()).expect_err("page companions are rejected");
    let rendered = format!("{failure:?}");
    for path in [
        "client/pages/tac.js",
        "client/pages/docs/tac.css",
        "client/pages/docs/tac.swift",
    ] {
        assert!(rendered.contains(path), "{rendered}");
    }
    assert_eq!(
        rendered.matches("[49, 51, 48, 57]").count(),
        3,
        "{rendered}"
    );
    assert!(
        !rendered.contains("file: \"client/components"),
        "{rendered}"
    );
}

#[test]
fn retired_route_files_are_refused_with_their_new_place() {
    for (relative, expected) in [
        ("server/routes/yon.html", "is inside server/routes"),
        ("server/routes/items/yon.js", "is inside server/routes"),
        ("server/controllers/yon.js", "is a yon route file"),
        (
            "server/controllers/OPTIONS.schema.json",
            "is an OPTIONS.schema.json file",
        ),
    ] {
        let root = project_with_home_page("<main>Tac</main>");
        write_file(root.path(), relative, "export class Handler {}");
        let error = discovery_error(root.path());
        assert!(error.contains("YC1310"), "{relative}: {error}");
        assert!(error.contains(expected), "{relative}: {error}");
    }
}

#[test]
fn yon_html_is_refused_outside_the_retired_routes_folder() {
    for relative in [
        "server/yon.html",
        "server/controllers/yon.html",
        "server/shared/yon.html",
    ] {
        let root = project_with_home_page("<main>Tac</main>");
        write_file(root.path(), relative, "<main>Yon</main>");
        let error = discovery_error(root.path());
        assert!(error.contains("YC1008"), "{relative}: {error}");
        assert!(
            error.contains("Content-Type: text/html"),
            "{relative}: {error}"
        );
    }
}

#[test]
fn dynamic_route_segments_are_discovered_with_their_parameters() {
    let root = tempfile::tempdir().expect("project");
    for (path, body) in [
        ("client/pages/tac.html", "<main>home</main>"),
        ("client/pages/items/_id/tac.html", "<main>item</main>"),
        (
            "client/pages/items/_id/reviews/_review/tac.html",
            "<main>r</main>",
        ),
    ] {
        write_file(root.path(), path, body);
    }
    let project = ProjectDiscovery::discover(root.path()).expect("discover");
    let routes = project.route_graph().routes();
    let find_route = |route: &str| {
        routes
            .iter()
            .find(|node| node.route() == route)
            .expect("route")
    };

    let item = find_route("/items/_id");
    assert!(item.is_dynamic());
    assert_eq!(item.parameters(), vec![String::from("id")]);
    assert!(item.output_path().is_none());

    let nested = find_route("/items/_id/reviews/_review");
    assert_eq!(
        nested.parameters(),
        vec![String::from("id"), String::from("review")]
    );

    let home = find_route("/");
    assert!(!home.is_dynamic());
    assert!(home.parameters().is_empty());
    assert!(home.output_path().is_some());
}

#[test]
fn invalid_dynamic_segments_fail_closed() {
    for path in [
        "client/pages/_/tac.html",
        "client/pages/_1id/tac.html",
        "client/pages/_Id/tac.html",
        "client/pages/_id/_id/tac.html",
        "client/pages/_path.../tac.html",
    ] {
        let root = tempfile::tempdir().expect("project");
        write_file(root.path(), path, "<main>x</main>");
        let error = ProjectDiscovery::discover(root.path())
            .err()
            .unwrap_or_else(|| panic!("{path} was accepted"));
        assert!(
            error.to_string().contains("YC1006") || error.to_string().contains("YC1005"),
            "{path}: {error}"
        );
    }
}

#[test]
fn middleware_and_worker_schedules_share_one_ordered_owned_snapshot() {
    let root = project_with_home_page("<main>Page</main>");
    write_file(
        root.path(),
        "middleware.py",
        "class Middleware:\n    @staticmethod\n    def before(request):\n        return {'status': 204, 'headers': {}, 'body': ''}\n",
    );
    write_file(
        root.path(),
        "server/workers/zeta.py",
        Sources::PYTHON_NO_CONTENT,
    );
    write_file(
        root.path(),
        "server/workers/alpha.py",
        Sources::PYTHON_NO_CONTENT,
    );
    write_file(
        root.path(),
        crate::interpreters::Workers::CONFIG_PATH,
        r#"{"workers":{"server/workers/zeta.py":{"every_seconds":20},"server/workers/alpha.py":{"every_seconds":10}}}"#,
    );

    let project = ProjectDiscovery::discover(root.path()).expect("discovery");
    let schedules = project
        .workers()
        .iter()
        .map(|worker| (worker.relative(), worker.every_seconds()))
        .collect::<Vec<_>>();
    assert_eq!(
        schedules,
        [
            ("server/workers/alpha.py", 10),
            ("server/workers/zeta.py", 20),
        ]
    );
    let execution_root = project
        .middleware()
        .expect("middleware")
        .source_root()
        .path();
    assert!(
        project
            .workers()
            .iter()
            .all(|worker| worker.source().source_root().path() == execution_root)
    );
    let sources = project
        .invocation_sources()
        .map(|source| source.relative_path())
        .collect::<Vec<_>>();
    assert_eq!(
        sources,
        [
            "middleware.py",
            "server/workers/alpha.py",
            "server/workers/zeta.py",
        ]
    );
    assert_eq!(execution_root, project.snapshot_root());
}

#[test]
fn controller_routes_and_pages_are_manifested_canonically() {
    let root = tempfile::tempdir().expect("project");
    for (relative, contents) in [
        (
            "server/controllers/ApiController.py",
            "@request_route(\"/api\")\n@public\nclass ApiController:\n    @get_route\n    def get_api(self):\n        return {}\n",
        ),
        ("client/pages/products/tac.html", "<main>Products</main>"),
        (
            "server/controllers/ProductsController.py",
            "@request_route(\"/products\")\n@public\nclass ProductsController:\n    @get_route\n    def get_products(self):\n        return []\n",
        ),
        (
            "server/controllers/ProductsWriteController.js",
            "@RequestRoute(\"/products\")\n@Public\nclass ProductsWriteController {\n  @PostRoute\n  postProduct() { return {} }\n}\n",
        ),
    ] {
        write_file(root.path(), relative, contents);
    }

    let project = ProjectDiscovery::discover(root.path()).expect("discovery");
    let routes = project.route_graph().routes();
    assert_eq!(routes.len(), 2);
    assert_eq!(routes[0].route(), "/api");
    assert!(routes[0].source_path().is_none());
    assert_eq!(routes[0].handlers().len(), 1);
    assert_eq!(routes[1].route(), "/products");
    assert_eq!(routes[1].handlers().len(), 2);
    assert_eq!(
        routes[1].handlers()[0].source_path(),
        "server/controllers/ProductsController.py"
    );
    assert_eq!(
        routes[1].handlers()[1].language(),
        crate::handler_declaration::HandlerLanguage::JavaScript
    );

    let manifest = project.route_graph().manifest();
    assert_eq!(manifest.routes[0].kind, yckr_contracts::RouteKind::Api);
    assert_eq!(manifest.routes[0].methods.len(), 3);
    assert_eq!(manifest.routes[1].kind, yckr_contracts::RouteKind::Page);
    assert_eq!(manifest.routes[1].methods.len(), 4);
    assert_eq!(manifest.routes[1].handlers[0].runtime, "python.v1");
}

#[test]
fn an_error_file_with_a_reserved_name_is_reported_once() {
    let root = tempfile::tempdir().expect("project");
    for (relative, contents) in [
        (
            "server/errors/RequestRejected.ts",
            "export class RequestRejected extends Error {\n}\n",
        ),
        (
            "server/controllers/ObjectsController.ts",
            "@RequestRoute(\"/objects\")\n@Public\nclass ObjectsController {\n  @GetRoute\n  getObject(): string {\n    return \"a\";\n  }\n}\n",
        ),
    ] {
        write_file(root.path(), relative, contents);
    }
    let failure = ProjectDiscovery::discover(root.path()).expect_err("reserved name");
    let reserved = failure
        .diagnostics()
        .iter()
        .filter(|diagnostic| diagnostic.code.number() == 1310)
        .count();
    assert_eq!(reserved, 1, "{failure}");
}

#[test]
fn a_python_identity_provider_gets_its_needs_fields() {
    for marker in ["", "@needs(SessionService)\n"] {
        assert!(has_python_identity_provider(marker), "{marker}");
    }
}

fn has_python_identity_provider(marker: &str) -> bool {
    let provider = format!(
        "from typing import Annotated\nfrom models import Identity\n\n\n@identity_provider\n{marker}class SessionIdentityProvider:\n    session_service: Annotated[SessionService, needs]\n\n    def identify(self, request: YonRequest) -> Identity | None:\n        return Identity(self.session_service.name(), [])\n"
    );
    let root = tempfile::tempdir().expect("project");
    for (relative, contents) in [
        (
            "server/models/Identity.py",
            "from dataclasses import dataclass\n\n\n@dataclass\nclass Identity:\n    user: str\n    roles: list[str]\n",
        ),
        (
            "server/services/SessionService.py",
            "@service\nclass SessionService:\n    def name(self) -> str:\n        return \"ann\"\n",
        ),
        (
            "server/controllers/SessionIdentityProvider.py",
            provider.as_str(),
        ),
        (
            "server/controllers/ObjectsController.py",
            "@request_route(\"/objects\")\n@signed_in\nclass ObjectsController:\n    @get_route\n    def get_object(self) -> str:\n        return \"a\"\n",
        ),
    ] {
        write_file(root.path(), relative, contents);
    }
    let project = ProjectDiscovery::discover(root.path()).expect("identity provider");
    project.identity_provider().is_some()
}

#[test]
fn a_rest_variable_is_listed_by_its_plain_name() {
    let root = tempfile::tempdir().expect("project");
    write_file(
        root.path(),
        "server/controllers/FilesController.py",
        "from typing import Annotated\n\n@request_route(\"/files\")\n@public\nclass FilesController:\n    @get_route(\"/{path...}\")\n    def get_file(self, path: Annotated[str, from_path]):\n        return {}\n",
    );
    let project = ProjectDiscovery::discover(root.path()).expect("discovery");
    let route = &project.route_graph().routes()[0];
    assert_eq!(route.route(), "/files/_path...");
    assert_eq!(route.parameters(), ["path"]);
    assert!(route.is_dynamic());
}

#[cfg(unix)]
#[test]
fn opened_project_discovery_ignores_planted_views_and_routes() {
    use cap_std::ambient_authority;
    use cap_std::fs::Dir;
    use std::os::unix::fs::symlink;

    let workspace = tempfile::tempdir().expect("workspace");
    let root = workspace.path().join("project");
    for (relative, contents) in [
        ("client/pages/owned/tac.html", "<main>owned-view</main>"),
        (
            "server/controllers/OwnedController.py",
            "@request_route(\"/owned\")\n@public\nclass OwnedController:\n    @get_route\n    def get_owned(self):\n        return {'origin': 'owned-py'}\n",
        ),
        (
            "server/controllers/OwnedWriteController.js",
            "@RequestRoute(\"/owned\")\n@Public\nclass OwnedWriteController {\n  @PostRoute\n  postOwned() { return { origin: 'owned-js' } }\n}\n",
        ),
    ] {
        write_file(&root, relative, contents);
    }
    let canonical = fs::canonicalize(&root).expect("canonical root");
    let opened = Dir::open_ambient_dir(&canonical, ambient_authority()).expect("project handle");

    let retained = workspace.path().join("retained-project");
    fs::rename(&root, &retained).expect("move authored root after opening");
    let planted = tempfile::tempdir().expect("planted root");
    for (relative, contents) in [
        (
            "client/pages/canary/tac.html",
            "<main>external-canary-view</main>",
        ),
        (
            "server/controllers/CanaryController.py",
            "@request_route(\"/canary\")\n@public\nclass CanaryController:\n    @get_route\n    def get_canary(self):\n        return {}\n",
        ),
        (
            "server/controllers/OwnedController.py",
            "@request_route(\"/owned\")\n@public\nclass OwnedController:\n    @get_route\n    def get_owned(self):\n        return {'origin': 'planted-py'}\n",
        ),
        (
            "server/controllers/OwnedWriteController.js",
            "@RequestRoute(\"/owned\")\n@Public\nclass OwnedWriteController {\n  @PostRoute\n  postOwned() { return { origin: 'planted-js' } }\n}\n",
        ),
    ] {
        write_file(planted.path(), relative, contents);
    }
    symlink(planted.path(), &root).expect("replace ambient project root");

    let project = ProjectDiscovery::discover_opened(canonical, &opened, None).expect("snapshot");
    let routes = project.route_graph().routes();
    assert_eq!(routes.len(), 1);
    assert_eq!(routes[0].route(), "/owned");
    assert_eq!(
        routes[0].view_bytes(),
        Some(b"<main>owned-view</main>".as_slice())
    );
    assert_eq!(routes[0].handlers().len(), 2);
    for handler in routes[0].handlers() {
        let staged = String::from_utf8_lossy(handler.source().source_bytes());
        assert!(staged.contains("owned-"), "{staged}");
        assert!(!staged.contains("planted"), "{staged}");
    }
    let rendered = format!("{project:?}");
    assert!(!rendered.contains("canary"), "planted project was observed");
}

struct AccessProject;

impl AccessProject {
    const ROLE_ADMIN: &str = "server/roles/Admin.js";
    const ORDERS: &str = "server/controllers/OrdersController.js";
    const GUARDED_ORDERS: &str = "server/controllers/OrdersController.py";
    const GUARDED_ORDERS_SOURCE: &str = "@request_route(\"/orders\")\n@signed_in\nclass OrdersController:\n    @get_route\n    @public\n    def get_orders(self):\n        return {\"list\": \"public\"}\n\n    @delete_route\n    @allow(Admin)\n    def delete_orders(self):\n        return {\"deleted\": True}\n";
    const IDENTITY: &str = "server/controllers/AppIdentityProvider.js";
    const IDENTITY_SOURCE: &str = "@IdentityProvider\nexport class AppIdentityProvider {\n  identify(@FromHeader(\"x-test-user\") user, @FromHeader(\"x-test-roles\") roles) {\n    return { user, roles: roles.split(\",\") };\n  }\n}\n";

    fn base() -> TempDir {
        let root = project_with_home_page("<test-view1 />");
        write_file(
            root.path(),
            "client/components/test/view1/tac.html",
            "<main aria-label=\"Home\"><h1>Home</h1></main>",
        );
        write_file(
            root.path(),
            Self::ROLE_ADMIN,
            "export default class Admin {}\n",
        );
        write_file(
            root.path(),
            "server/roles/Editor.js",
            "export default class Editor {}\n",
        );
        root
    }

    fn guarded() -> TempDir {
        let root = Self::base();
        write_file(
            root.path(),
            Self::GUARDED_ORDERS,
            Self::GUARDED_ORDERS_SOURCE,
        );
        write_file(root.path(), Self::IDENTITY, Self::IDENTITY_SOURCE);
        root
    }
}

#[test]
fn a_route_without_an_access_rule_is_refused() {
    let root = AccessProject::base();
    write_file(
        root.path(),
        AccessProject::ORDERS,
        "@RequestRoute(\"/orders\")\nexport class OrdersController {\n  @GetRoute\n  getOrders() {\n    return [];\n  }\n}\n",
    );
    let refusal = discovery_error(root.path());
    assert!(refusal.contains("YC1322"), "{refusal}");
    assert!(
        refusal.contains(
            "The route GET /orders in 'server/controllers/OrdersController.js' does not say who may call it"
        ),
        "{refusal}"
    );
}

#[test]
fn a_signed_in_route_without_an_identity_provider_is_refused() {
    let root = AccessProject::base();
    write_file(
        root.path(),
        AccessProject::GUARDED_ORDERS,
        AccessProject::GUARDED_ORDERS_SOURCE,
    );
    let refusal = discovery_error(root.path());
    assert!(refusal.contains("YC1323"), "{refusal}");
    assert!(refusal.contains("no @IdentityProvider class"), "{refusal}");
}

#[test]
fn an_identity_provider_with_an_error_is_named_as_the_cause() {
    let root = AccessProject::guarded();
    write_file(
        root.path(),
        AccessProject::IDENTITY,
        &AccessProject::IDENTITY_SOURCE.replace("identify(", "findUser("),
    );
    let refusal = discovery_error(root.path());
    assert!(
        refusal.contains("exactly one method named identify"),
        "{refusal}"
    );
    assert!(refusal.contains("YC1323"), "{refusal}");
    assert!(
        refusal.contains(
            "the @IdentityProvider class in 'server/controllers/AppIdentityProvider.js' has an error"
        ),
        "{refusal}"
    );
    assert!(!refusal.contains("no @IdentityProvider class"), "{refusal}");
}

#[test]
fn an_unknown_role_type_is_refused() {
    let root = AccessProject::guarded();
    fs::remove_file(root.path().join(AccessProject::ROLE_ADMIN)).expect("remove role");
    let refusal = discovery_error(root.path());
    assert!(
        refusal.contains("names the role Admin, but server/roles has no type named Admin"),
        "{refusal}"
    );
}

#[test]
fn a_second_identity_provider_is_refused() {
    let root = AccessProject::guarded();
    write_file(
        root.path(),
        "server/controllers/OtherIdentityProvider.js",
        "@IdentityProvider\nexport class OtherIdentityProvider {\n  identify(request) {\n    return null;\n  }\n}\n",
    );
    let refusal = discovery_error(root.path());
    assert!(refusal.contains("YC1323"), "{refusal}");
    assert!(
        refusal.contains("A project has one identity provider"),
        "{refusal}"
    );
}

#[test]
fn access_markers_are_checked_where_they_are_written() {
    let root = AccessProject::base();
    write_file(
        root.path(),
        AccessProject::ORDERS,
        "@RequestRoute(\"/orders\")\n@Public\n@SignedIn\nexport class OrdersController {\n  @GetRoute\n  getOrders() {\n    return [];\n  }\n}\n",
    );
    let refusal = discovery_error(root.path());
    assert!(refusal.contains("cannot be on the same class"), "{refusal}");
}

#[test]
fn invalid_provider_graph_fails_without_running_application_code() {
    let root = tempfile::tempdir().expect("project");
    write_file(
        root.path(),
        "server/controllers/ItemsController.js",
        "@RequestRoute(\"/\")\n@Public\n@Needs(Missing)\nclass ItemsController {\n  static _loaded = (() => { throw new Error('discovery executed application code'); })();\n  constructor(missing) { this.missing = missing; }\n  @GetRoute()\n  get() { return []; }\n}\n",
    );
    let failure = discovery_error(root.path());
    assert!(
        failure.contains("Unresolved dependency Missing"),
        "{failure}"
    );
    assert!(
        !failure.contains("discovery executed application code"),
        "{failure}"
    );
    assert!(!root.path().join("dist").exists());
}

struct JobSources;

impl JobSources {
    const WORKER: &str = "@job({\"mostseconds\":60})\nclass Handler:\n    @staticmethod\n    def POST(request):\n        return {'status': 204, 'headers': {}, 'body': ''}\n";
    const LUA_WORKER: &str = "-- @Job({\"mostseconds\":60})\n---@class Handler\nHandler = {}\n\n---@return nil\nfunction Handler.POST()\nend\n";

    const TYPED_WORKER: &str = "@Job({\"mostseconds\":60})\nclass Handler { static POST(mirror: Mirror) { return {}; } }\n";

    fn write_models(root: &std::path::Path) {
        write_file(
            root,
            "server/models/Mirror.ts",
            "export interface Mirror {\n  name: string;\n}\n",
        );
        write_file(
            root,
            "server/models/Order.ts",
            "export interface Order {\n  count: number;\n}\n",
        );
    }

    fn starter(returns: &str) -> String {
        format!(
            "@RequestRoute(\"/mirrors\")\n@Public\nclass MirrorsController {{\n  @PostRoute(\"/run\")\n  @StartsJob(\"mirror\")\n  postMirror(): {returns} {{ return {{}} as {returns} }}\n}}\n"
        )
    }

    fn javascript_starter(documentation: &str) -> String {
        format!(
            "@RequestRoute(\"/mirrors\")\n@Public\nexport class MirrorsController {{\n{documentation}  @PostRoute(\"/run\")\n  @StartsJob(\"mirror\")\n  postMirror() {{ return {{}} }}\n}}\n"
        )
    }

    fn clearer(job: &str) -> String {
        format!(
            "@RequestRoute(\"/runs\")\n@Public\nclass RunsController {{\n  @DeleteRoute\n  @ClearsJobs(\"{job}\")\n  deleteRuns() {{ return null }}\n}}\n"
        )
    }

    fn controller(marker: &str) -> String {
        format!(
            "@RequestRoute(\"/runs\")\n@Public\nclass RunsController {{\n  @GetRoute\n  getRuns(@FromJobs(\"{marker}\") runs) {{ return {{}} }}\n}}\n"
        )
    }
}

#[test]
fn a_job_worker_is_listed_as_a_job_and_not_as_a_timed_worker() {
    let root = project_with_home_page("<main>Page</main>");
    write_file(root.path(), "server/workers/mirror.py", JobSources::WORKER);

    let project = ProjectDiscovery::discover(root.path()).expect("discovery");
    let names: Vec<&str> = project
        .jobs()
        .iter()
        .map(super::DeclaredJob::name)
        .collect();
    assert_eq!(names, ["mirror"]);
    assert_eq!(project.jobs()[0].relative(), "server/workers/mirror.py");
    assert_eq!(project.jobs()[0].job().most_seconds, 60);
    assert!(project.workers().is_empty());
}

#[test]
fn a_lua_job_worker_is_listed_as_a_job() {
    let root = project_with_home_page("<main>Page</main>");
    write_file(
        root.path(),
        "server/workers/mirror.lua",
        JobSources::LUA_WORKER,
    );

    let project = ProjectDiscovery::discover(root.path()).expect("discovery");
    assert_eq!(project.jobs().len(), 1);
    assert!(project.workers().is_empty());
}

#[test]
fn a_job_worker_source_is_compiled_with_the_other_handlers() {
    let root = project_with_home_page("<main>Page</main>");
    write_file(root.path(), "server/workers/mirror.py", JobSources::WORKER);

    let project = ProjectDiscovery::discover(root.path()).expect("discovery");
    let job_source = project.jobs()[0].source();
    assert!(
        project
            .invocation_sources()
            .any(|source| std::sync::Arc::ptr_eq(source, job_source))
    );
}

#[test]
fn a_job_worker_cannot_also_have_a_yckrrc_interval() {
    let root = project_with_home_page("<main>Page</main>");
    write_file(root.path(), "server/workers/mirror.py", JobSources::WORKER);
    write_file(
        root.path(),
        ".yckrrc",
        r#"{"workers":{"server/workers/mirror.py":{"every_seconds":10}}}"#,
    );

    let rendered = discovery_error(root.path());
    assert!(rendered.contains("YC1504"), "{rendered}");
    assert!(rendered.contains("server/workers/mirror.py"), "{rendered}");
}

#[test]
fn a_route_may_read_a_declared_job() {
    let root = project_with_home_page("<main>Page</main>");
    write_file(root.path(), "server/workers/mirror.py", JobSources::WORKER);
    write_file(
        root.path(),
        "server/controllers/RunsController.js",
        JobSources::controller("mirror"),
    );

    let project = ProjectDiscovery::discover(root.path()).expect("discovery");
    assert_eq!(project.jobs().len(), 1);
}

#[test]
fn a_route_that_reads_an_unknown_job_is_refused() {
    let root = project_with_home_page("<main>Page</main>");
    write_file(root.path(), "server/workers/mirror.py", JobSources::WORKER);
    write_file(
        root.path(),
        "server/controllers/RunsController.js",
        JobSources::controller("ghost"),
    );

    let rendered = discovery_error(root.path());
    assert!(rendered.contains("YC1504"), "{rendered}");
    assert!(rendered.contains("'ghost'"), "{rendered}");
}

#[test]
fn a_route_that_clears_a_declared_job_is_accepted() {
    let root = project_with_home_page("<main>Page</main>");
    write_file(root.path(), "server/workers/mirror.py", JobSources::WORKER);
    write_file(
        root.path(),
        "server/controllers/RunsController.js",
        JobSources::clearer("mirror"),
    );

    let project = ProjectDiscovery::discover(root.path()).expect("discovery");
    assert_eq!(project.jobs().len(), 1);
}

#[test]
fn a_route_that_clears_an_unknown_job_is_refused() {
    let root = project_with_home_page("<main>Page</main>");
    write_file(root.path(), "server/workers/mirror.py", JobSources::WORKER);
    write_file(
        root.path(),
        "server/controllers/RunsController.js",
        JobSources::clearer("ghost"),
    );

    let rendered = discovery_error(root.path());
    assert!(rendered.contains("YC1504"), "{rendered}");
    assert!(rendered.contains("'ghost'"), "{rendered}");
}

#[test]
fn a_job_worker_lists_the_type_its_post_takes() {
    let root = project_with_home_page("<main>Page</main>");
    write_file(
        root.path(),
        "server/workers/mirror.ts",
        JobSources::TYPED_WORKER,
    );

    let project = ProjectDiscovery::discover(root.path()).expect("discovery");
    assert_eq!(project.jobs()[0].input(), Some("Mirror"));
}

#[test]
fn a_starter_that_returns_the_job_input_type_is_accepted() {
    let root = project_with_home_page("<main>Page</main>");
    JobSources::write_models(root.path());
    write_file(
        root.path(),
        "server/workers/mirror.ts",
        JobSources::TYPED_WORKER,
    );
    write_file(
        root.path(),
        "server/controllers/MirrorsController.ts",
        JobSources::starter("Mirror"),
    );

    let project = ProjectDiscovery::discover(root.path()).expect("discovery");
    assert_eq!(project.jobs().len(), 1);
}

#[test]
fn a_javascript_starter_with_a_jsdoc_returns_type_is_accepted() {
    let root = project_with_home_page("<main>Page</main>");
    JobSources::write_models(root.path());
    write_file(
        root.path(),
        "server/workers/mirror.ts",
        JobSources::TYPED_WORKER,
    );
    write_file(
        root.path(),
        "server/controllers/MirrorsController.js",
        JobSources::javascript_starter("  /**\n   * @returns {Mirror}\n   */\n"),
    );

    let project = ProjectDiscovery::discover(root.path()).expect("discovery");
    assert_eq!(project.jobs().len(), 1);
}

#[test]
fn a_javascript_starter_with_no_return_type_says_what_to_write() {
    let root = project_with_home_page("<main>Page</main>");
    JobSources::write_models(root.path());
    write_file(
        root.path(),
        "server/workers/mirror.ts",
        JobSources::TYPED_WORKER,
    );
    write_file(
        root.path(),
        "server/controllers/MirrorsController.js",
        JobSources::javascript_starter(""),
    );

    let rendered = discovery_error(root.path());
    assert!(rendered.contains("YC1504"), "{rendered}");
    assert!(!rendered.contains("with a ,"), "{rendered}");
    assert!(rendered.contains("@returns {Mirror}"), "{rendered}");
}

#[test]
fn a_starter_that_returns_another_type_than_the_job_input_is_refused() {
    let root = project_with_home_page("<main>Page</main>");
    JobSources::write_models(root.path());
    write_file(
        root.path(),
        "server/workers/mirror.ts",
        JobSources::TYPED_WORKER,
    );
    write_file(
        root.path(),
        "server/controllers/MirrorsController.ts",
        JobSources::starter("Order"),
    );

    let rendered = discovery_error(root.path());
    assert!(rendered.contains("YC1504"), "{rendered}");
    assert!(rendered.contains("Order"), "{rendered}");
    assert!(rendered.contains("Mirror"), "{rendered}");
}

#[test]
fn a_starter_for_a_job_that_takes_no_input_is_refused() {
    let root = project_with_home_page("<main>Page</main>");
    JobSources::write_models(root.path());
    write_file(root.path(), "server/workers/mirror.py", JobSources::WORKER);
    write_file(
        root.path(),
        "server/controllers/MirrorsController.ts",
        JobSources::starter("Mirror"),
    );

    let rendered = discovery_error(root.path());
    assert!(rendered.contains("takes no input"), "{rendered}");
}

#[test]
fn a_worker_without_a_job_marker_cannot_take_an_input() {
    let root = project_with_home_page("<main>Page</main>");
    write_file(
        root.path(),
        "server/workers/beat.py",
        "class Handler:\n    @staticmethod\n    def POST(request, mirror: Mirror):\n        return {'status': 204, 'headers': {}, 'body': ''}\n",
    );
    write_file(
        root.path(),
        ".yckrrc",
        r#"{"workers":{"server/workers/beat.py":{"every_seconds":10}}}"#,
    );

    let rendered = discovery_error(root.path());
    assert!(rendered.contains("YC1504"), "{rendered}");
    assert!(rendered.contains("no @Job marker"), "{rendered}");
}

#[test]
fn a_view_html_page_is_discovered_like_a_tac_html_page() {
    let root = tempfile::tempdir().expect("project");
    write_file(root.path(), "client/pages/docs/view.html", "<p>D</p>");
    write_file(root.path(), "client/pages/old/tac.html", "<p>O</p>");
    let project = ProjectDiscovery::discover(root.path()).expect("discovery");
    let routes = project.route_graph().routes();
    assert_eq!(routes[0].route(), "/docs");
    assert_eq!(routes[0].source_path(), Some("client/pages/docs/view.html"));
    assert_eq!(routes[1].source_path(), Some("client/pages/old/tac.html"));
}

#[test]
fn a_page_folder_with_both_view_names_is_refused() {
    let root = tempfile::tempdir().expect("project");
    write_file(root.path(), "client/pages/docs/view.html", "<p>D</p>");
    write_file(root.path(), "client/pages/docs/tac.html", "<p>D</p>");
    let rendered = discovery_error(root.path());
    assert!(
        rendered.contains("client/pages/docs/tac.html"),
        "{rendered}"
    );
    assert!(
        rendered.contains("client/pages/docs/view.html"),
        "{rendered}"
    );
    assert!(rendered.contains("Keep view.html"), "{rendered}");
}

#[test]
fn a_view_companion_beside_a_page_is_refused_and_names_view_html() {
    let root = tempfile::tempdir().expect("project");
    write_file(root.path(), "client/pages/view.html", "<p>H</p>");
    write_file(root.path(), "client/pages/view.css", "p{}");
    let rendered = discovery_error(root.path());
    assert!(rendered.contains("client/pages/view.css"), "{rendered}");
    assert!(rendered.contains("holds only view.html"), "{rendered}");
}

#[test]
fn an_unknown_view_companion_names_the_client_companions() {
    let root = tempfile::tempdir().expect("project");
    write_file(root.path(), "client/pages/view.html", "<p>H</p>");
    write_file(root.path(), "client/pages/docs/view.vue", "<p>V</p>");
    let rendered = discovery_error(root.path());
    assert!(
        rendered.contains("client/pages/docs/view.vue"),
        "{rendered}"
    );
    assert!(
        rendered.contains("Supported Client companions are view.css"),
        "{rendered}"
    );
}

#[test]
fn an_empty_project_asks_for_a_view_html_page() {
    let root = tempfile::tempdir().expect("project");
    fs::create_dir_all(root.path().join("client/pages")).expect("pages");
    fs::create_dir_all(root.path().join("server/controllers")).expect("controllers");
    let rendered = discovery_error(root.path());
    assert!(rendered.contains("client/pages/view.html"), "{rendered}");
}

#[test]
fn every_companion_has_a_view_name_with_the_same_kind() {
    for extension in ["css", "js", "ts", "rs", "swift", "kt", "cs"] {
        let old = super::companion_kind(&format!("tac.{extension}"));
        let new = super::companion_kind(&format!("view.{extension}"));
        assert!(new.is_some(), "{extension}");
        assert_eq!(old, new, "{extension}");
    }
}

struct StartingWorker;

impl StartingWorker {
    const SCHEDULE: &str = "@Schedule({\"fixedDelaySeconds\":30})";

    fn typescript(schedule: &str, returns: &str) -> String {
        format!(
            "{schedule}\nclass Handler {{\n  @StartsJob(\"mirror\")\n  static POST(): {returns} {{ return null; }}\n}}\n"
        )
    }

    fn project(starter: &str) -> tempfile::TempDir {
        let root = project_with_home_page("<main>Page</main>");
        JobSources::write_models(root.path());
        write_file(root.path(), "server/workers/beat.ts", starter);
        root
    }

    fn with_job(starter: &str) -> tempfile::TempDir {
        let root = Self::project(starter);
        write_file(
            root.path(),
            "server/workers/mirror.ts",
            JobSources::TYPED_WORKER,
        );
        root
    }
}

#[test]
fn a_scheduled_worker_that_returns_the_job_input_or_nothing_is_accepted() {
    let starter = StartingWorker::typescript(StartingWorker::SCHEDULE, "Mirror | null");
    let root = StartingWorker::with_job(&starter);
    let project = ProjectDiscovery::discover(root.path()).expect("discovery");
    let job_names: Vec<Option<&str>> = project
        .workers()
        .iter()
        .map(super::ScheduledWorker::starts_job)
        .collect();
    assert_eq!(job_names, [Some("mirror")]);
}

#[test]
fn a_scheduled_worker_that_starts_an_unknown_job_is_refused() {
    let starter = StartingWorker::typescript(StartingWorker::SCHEDULE, "Mirror | null");
    let root = StartingWorker::project(&starter);
    let rendered = discovery_error(root.path());
    assert!(rendered.contains("YC1505"), "{rendered}");
    assert!(rendered.contains("'mirror'"), "{rendered}");
}

#[test]
fn a_scheduled_worker_that_returns_another_type_than_the_job_input_is_refused() {
    let starter = StartingWorker::typescript(StartingWorker::SCHEDULE, "Order | null");
    let root = StartingWorker::with_job(&starter);
    let rendered = discovery_error(root.path());
    assert!(rendered.contains("YC1505"), "{rendered}");
    assert!(rendered.contains("Order"), "{rendered}");
    assert!(rendered.contains("takes a Mirror"), "{rendered}");
}

#[test]
fn a_scheduled_worker_that_starts_a_job_without_an_input_is_refused() {
    let starter = StartingWorker::typescript(StartingWorker::SCHEDULE, "Mirror");
    let root = StartingWorker::project(&starter);
    write_file(root.path(), "server/workers/mirror.py", JobSources::WORKER);
    let rendered = discovery_error(root.path());
    assert!(rendered.contains("YC1505"), "{rendered}");
    assert!(rendered.contains("takes no input"), "{rendered}");
}

#[test]
fn a_scheduled_worker_that_starts_a_job_and_changes_outgoing_hosts_is_refused() {
    let schedule = "@Schedule({\"fixedDelaySeconds\":30,\"changesOutgoingHosts\":\"buckets\"})";
    let root = StartingWorker::with_job(&StartingWorker::typescript(schedule, "Mirror"));
    let rendered = discovery_error(root.path());
    assert!(rendered.contains("YC1505"), "{rendered}");
    assert!(rendered.contains("changesOutgoingHosts"), "{rendered}");
}

#[test]
fn a_worker_that_starts_a_job_needs_the_schedule_marker() {
    let starter = StartingWorker::typescript("", "Mirror");
    let root = StartingWorker::with_job(&starter);
    write_file(
        root.path(),
        ".yckrrc",
        r#"{"workers":{"server/workers/beat.ts":{"every_seconds":10}}}"#,
    );
    let rendered = discovery_error(root.path());
    assert!(rendered.contains("YC2015"), "{rendered}");
    assert!(rendered.contains("@Schedule"), "{rendered}");
}

#[test]
fn a_job_that_starts_with_the_server_takes_no_input() {
    let root = project_with_home_page("<main>Page</main>");
    write_file(
        root.path(),
        "server/workers/mirror.ts",
        JobSources::TYPED_WORKER.replace(
            "{\"mostseconds\":60}",
            "{\"mostseconds\":60,\"startwithserver\":true}",
        ),
    );
    let rendered = discovery_error(root.path());
    assert!(rendered.contains("YC1504"), "{rendered}");
    assert!(rendered.contains("takes no input"), "{rendered}");
}

#[test]
fn a_job_without_an_input_may_start_with_the_server() {
    let root = project_with_home_page("<main>Page</main>");
    write_file(
        root.path(),
        "server/workers/mirror.py",
        JobSources::WORKER.replace(
            "{\"mostseconds\":60}",
            "{\"mostseconds\":60,\"startwithserver\":true,\"restartafterseconds\":30}",
        ),
    );
    let found = ProjectDiscovery::discover(root.path()).map(|project| project.jobs().len());
    assert_eq!(found.map_err(|failure| failure.to_string()), Ok(1));
}

struct GoStarter;

impl GoStarter {
    const JOB: &str = "// @Job({\"mostseconds\":60})\ntype Handler struct{}\n\nfunc (Handler) POST(mirror Mirror) { }\n";
    const MIRROR: &str = "package main\n\ntype Mirror struct {\n\tName string `json:\"name\"`\n}\n";
    const ORDER: &str = "package main\n\ntype Order struct {\n\tCount int `json:\"count\"`\n}\n";
    const ROUTE_FORMS: &str = "In Go the method returns Model or (Model, error)";
    const WORKER_FORMS: &str =
        "In Go, POST returns Model, *Model, (Model, error) or (*Model, error)";

    fn route(returns: &str) -> tempfile::TempDir {
        let root = Self::project();
        let source = format!(
            "// @RequestRoute(\"/mirrors\")\n// @Public\ntype MirrorsController struct {{\n}}\n\n// @PostRoute(\"/run\")\n// @StartsJob(\"mirror\")\nfunc (controller *MirrorsController) PostMirror() {returns} {{\n\tpanic(\"not run\")\n}}\n"
        );
        write_file(
            root.path(),
            "server/controllers/MirrorsController.go",
            source,
        );
        root
    }

    fn worker(returns: &str) -> tempfile::TempDir {
        let root = Self::project();
        let source = format!(
            "// @Schedule({{\"fixedDelaySeconds\":30}})\ntype Handler struct{{}}\n\n// @StartsJob(\"mirror\")\nfunc (Handler) POST() {returns} {{ panic(\"not run\") }}\n"
        );
        write_file(root.path(), "server/workers/beat.go", source);
        root
    }

    fn project() -> tempfile::TempDir {
        let root = project_with_home_page("<main>Page</main>");
        write_file(root.path(), "server/models/Mirror.go", Self::MIRROR);
        write_file(root.path(), "server/models/Order.go", Self::ORDER);
        write_file(root.path(), "server/workers/mirror.go", Self::JOB);
        root
    }

    fn jobs(root: &tempfile::TempDir) -> Result<usize, String> {
        ProjectDiscovery::discover(root.path())
            .map(|project| project.jobs().len())
            .map_err(|failure| failure.to_string())
    }
}

#[test]
fn a_go_starter_may_return_the_job_input_and_an_error() {
    for returns in [
        "Mirror",
        "(Mirror, error)",
        "( Mirror ,error )",
        "(Mirror,\n\terror)",
    ] {
        let root = GoStarter::route(returns);
        assert_eq!(GoStarter::jobs(&root), Ok(1), "{returns}");
    }
}

#[test]
fn a_go_starter_keeps_the_written_error_in_its_route() {
    let root = GoStarter::route("(Mirror, error)");
    let project = ProjectDiscovery::discover(root.path()).expect("discovery");
    let written: Vec<(Option<&str>, &str)> = project
        .route_graph()
        .routes()
        .iter()
        .flat_map(super::RouteNode::handlers)
        .flat_map(|handler| handler.source().routes())
        .map(|route| (route.starts_job.as_deref(), route.returns.as_str()))
        .collect();
    assert_eq!(written, [(Some("mirror"), "(Mirror, error)")]);
}

#[test]
fn a_go_starter_with_another_form_is_refused_with_the_go_forms() {
    for returns in [
        "(Order, error)",
        "([]Mirror, error)",
        "(string, error)",
        "(*Mirror, error)",
        "*Mirror",
        "error",
    ] {
        let rendered = discovery_error(GoStarter::route(returns).path());
        assert!(rendered.contains("YC1504"), "{returns}: {rendered}");
        assert!(rendered.contains(returns), "{returns}: {rendered}");
        assert!(rendered.contains("takes a Mirror"), "{returns}: {rendered}");
        assert!(
            rendered.contains(GoStarter::ROUTE_FORMS),
            "{returns}: {rendered}"
        );
    }
}

#[test]
fn a_go_starter_with_other_values_than_a_model_and_an_error_is_refused() {
    for returns in [
        "(Mirror, string)",
        "(Mirror, int, error)",
        "(error, Mirror)",
    ] {
        let rendered = discovery_error(GoStarter::route(returns).path());
        assert!(
            rendered.contains("A Go route returns one value, or a value and an error"),
            "{returns}: {rendered}"
        );
    }
}

#[test]
fn a_typescript_starter_with_another_type_names_no_go_form() {
    let root = project_with_home_page("<main>Page</main>");
    JobSources::write_models(root.path());
    write_file(
        root.path(),
        "server/workers/mirror.ts",
        JobSources::TYPED_WORKER,
    );
    write_file(
        root.path(),
        "server/controllers/MirrorsController.ts",
        JobSources::starter("Order"),
    );
    let rendered = discovery_error(root.path());
    assert!(rendered.contains("YC1504"), "{rendered}");
    assert!(!rendered.contains("In Go"), "{rendered}");
}

#[test]
fn a_go_scheduled_worker_may_return_the_job_input_and_an_error() {
    for returns in ["Mirror", "*Mirror", "(Mirror, error)", "(*Mirror, error)"] {
        let root = GoStarter::worker(returns);
        assert_eq!(GoStarter::jobs(&root), Ok(1), "{returns}");
    }
}

#[test]
fn a_go_scheduled_worker_with_another_form_is_refused_with_the_go_forms() {
    for returns in ["(Order, error)", "(Mirror, string)", "(Mirror, int, error)"] {
        let rendered = discovery_error(GoStarter::worker(returns).path());
        assert!(rendered.contains("YC1505"), "{returns}: {rendered}");
        assert!(rendered.contains("takes a Mirror"), "{returns}: {rendered}");
        assert!(
            rendered.contains(GoStarter::WORKER_FORMS),
            "{returns}: {rendered}"
        );
    }
}
