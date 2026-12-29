use super::ProjectDiscovery;
use std::path::Path;

struct PlaceProject;

impl PlaceProject {
    const PAGE: [&'static str; 2] = ["client/pages/view.html", "<main>Page</main>"];
    const TYPESCRIPT: &'static str = "server/controllers/OrdersController.ts";
    const SERVICE: [&'static str; 2] = [
        "server/services/OrdersService.ts",
        "@Service\nexport class OrdersService {\n  // Another program keeps the orders.\n}\n",
    ];

    fn refused(files: &[[&str; 2]]) -> String {
        let root = tempfile::tempdir().expect("project");
        for [relative, contents] in [&[Self::PAGE], files].concat() {
            Self::write(&root.path().join(relative), contents);
        }
        ProjectDiscovery::discover(root.path())
            .expect_err("a refused project")
            .to_string()
    }

    fn write(path: &Path, contents: &str) {
        std::fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        std::fs::write(path, contents).expect("source");
    }

    fn assert_place(files: &[[&str; 2]], place: &str) {
        let refused = Self::refused(files);
        assert!(refused.contains("YC2015"), "{refused}");
        assert!(
            refused.contains(&format!("  --> {place}\n")),
            "{place}: {refused}"
        );
    }
}

#[test]
fn a_wrong_return_type_is_placed_at_the_type() {
    let controller = "@RequestRoute(\"/orders\")\n@Public\nclass OrdersController:\n    @GetRoute\n    def getOrders(self) -> list[MissingOrder]:\n        return []\n";
    let path = "server/controllers/OrdersController.py";
    PlaceProject::assert_place(&[[path, controller]], &format!("{path}:5:33"));
}

#[test]
fn a_wrong_parameter_type_is_placed_in_its_own_method() {
    let controller = "@RequestRoute(\"/orders\")\n@Public\nclass OrdersController {\n    @GetRoute\n    String getOrder() {\n        return \"MissingOrder order\";\n    }\n\n    @PostRoute(\"/new\")\n    String postOrder(@FromBody MissingOrder order) {\n        return \"new\";\n    }\n}\n";
    let path = "server/controllers/OrdersController.java";
    PlaceProject::assert_place(&[[path, controller]], &format!("{path}:10:32"));
}

#[test]
fn a_wrong_documented_type_is_placed_in_the_comment() {
    let controller = "@RequestRoute(\"/orders\")\n@Public\nexport class OrdersController {\n  /** @returns {string} */\n  @GetRoute\n  getOrders() {\n    return 'orders';\n  }\n\n  /**\n   * @param {MissingOrder} order\n   * @returns {string}\n   */\n  @PostRoute(\"/new\")\n  postOrder(@FromBody order) {\n    return 'new';\n  }\n}\n";
    let path = "server/controllers/OrdersController.js";
    PlaceProject::assert_place(&[[path, controller]], &format!("{path}:11:14"));
}

#[test]
fn a_wrong_model_field_is_placed_in_the_model_file() {
    let controller = "@RequestRoute(\"/orders\")\n@Public\nclass OrdersController:\n    @GetRoute\n    def getOrders(self) -> list[Order]:\n        return []\n";
    let model = "from dataclasses import dataclass\n\n\n@dataclass\nclass Order:\n    # placed holds a MissingDay\n    name: str\n    placed: MissingDay\n";
    let path = "server/models/Order.py";
    let files = [
        ["server/controllers/OrdersController.py", controller],
        [path, model],
    ];
    PlaceProject::assert_place(&files, &format!("{path}:8:13"));
}

#[test]
fn a_wrong_type_is_placed_in_the_controller_when_a_service_is_joined() {
    let controller = "@RequestRoute(\"/orders\")\n@Public\nexport class OrdersController {\n  @GetRoute\n  getOrders(): MissingOrder[] {\n    return [];\n  }\n}\n";
    let path = PlaceProject::TYPESCRIPT;
    let files = [[path, controller], PlaceProject::SERVICE];
    PlaceProject::assert_place(&files, &format!("{path}:5:16"));
}

#[test]
fn a_wrong_route_is_placed_in_the_controller_when_a_service_is_joined() {
    let controller = "@RequestRoute(\"/orders\")\n@Public\nexport class OrdersController {\n  @GetRoute(\"/new/\")\n  getNew(): string {\n    return 'new';\n  }\n\n  @GetRoute(\"/last\")\n  getLast(): string {\n    return 'the last order of the day, with all its lines and its total';\n  }\n}\n";
    let path = PlaceProject::TYPESCRIPT;
    let place = format!("{path}:5:3");
    PlaceProject::assert_place(&[[path, controller]], &place);
    PlaceProject::assert_place(&[[path, controller], PlaceProject::SERVICE], &place);
}
