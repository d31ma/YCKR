use super::{CppYon, CppYonController, CppYonErrors, CppYonModels};
use crate::route_types::{Model, TypeText};
use std::path::Path;
use yckr_core::plan::ParameterSource;
use yckr_core::route_access::RouteAccess;
use yckr_core::shape::Shape;

struct Sample;

impl Sample {
    const PATH: &'static str = "server/controllers/OrderController.hpp";
    const CONTROLLER: &'static str = r#"#pragma once
#include <string>

class [[RequestRoute("/orders")]] [[SignedIn]] OrderController {
public:
    [[GetRoute("/{id}")]] [[Public]]
    Order getOrder([[FromPath]] int id, [[FromQuery("view")]] const std::string& view) {
        return Order{};
    }

    [[PostRoute]] [[Allow(Admin, Editor)]]
    void postOrder([[FromBody]] const Order& order, [[FromHeader("X-Tenant")]] std::string tenant) {}

private:
    [[DeleteRoute("/{id}")]]
    std::optional<Order> deleteOrder([[FromPath]] long id) { return std::nullopt; }
};
"#;

    fn read(source: &str) -> Result<CppYonController, crate::Failure> {
        CppYonController::read(Path::new(Self::PATH), source)
    }

    fn refusal(from: &str, to: &str) -> String {
        let source = Self::CONTROLLER.replace(from, to);
        assert_ne!(source, Self::CONTROLLER, "the sample changes");
        Self::read(&source)
            .err()
            .expect("the controller is refused")
            .to_string()
    }
}

#[test]
fn a_controller_lists_its_routes_with_their_parameters_and_access() {
    let controller = Sample::read(Sample::CONTROLLER).expect("controller");
    let routes = &controller.routes;
    assert_eq!(routes.len(), 3);
    assert_eq!(routes[0].verb, "GET");
    assert_eq!(routes[0].method, "getOrder");
    assert_eq!(routes[0].pattern.as_deref(), Some("/orders/_id"));
    assert_eq!(routes[0].returns, "Order");
    assert_eq!(routes[0].access, RouteAccess::Public);
    assert_eq!(routes[0].parameters[0].source, ParameterSource::Path);
    assert_eq!(routes[0].parameters[0].type_text, "int");
    assert_eq!(routes[0].parameters[1].source, ParameterSource::Query);
    assert_eq!(routes[0].parameters[1].type_text, "std::string");
    assert_eq!(routes[1].pattern.as_deref(), Some("/orders"));
    assert_eq!(routes[1].returns, "void");
    assert_eq!(
        routes[1].access,
        RouteAccess::Allow(vec![String::from("Admin"), String::from("Editor")])
    );
    assert_eq!(routes[1].parameters[1].name, "X-Tenant");
    assert_eq!(routes[1].parameters[1].code_name, "tenant");
    assert_eq!(routes[2].verb, "DELETE");
    assert_eq!(routes[2].access, RouteAccess::SignedIn);
}

#[test]
fn the_program_dispatches_each_route_and_lets_it_reach_private_methods() {
    let root = tempfile::tempdir().expect("root");
    let lowered =
        CppYon::lower(Path::new(Sample::PATH), Sample::CONTROLLER, root.path()).expect("lowered");
    let program = lowered.source;
    assert!(program.contains("friend class ::yckr::yon::YonNeeds; friend class YckrRoutes;"));
    assert!(program.contains("#line 1 \"server/controllers/OrderController.hpp\""));
    assert!(program.contains(
        "if (verb == \"GET\" && route == \"/orders/_id\") {\n            auto result = controller.getOrder(frame.argument<int>(0), frame.argument<std::string>(1));\n            invocation.drain();\n            return yckr::yon::YonAnswer::of(result);"
    ));
    assert!(program.contains(
        "controller.postOrder(frame.argument<Order>(0), frame.argument<std::string>(1));\n            invocation.drain();\n            return yckr::yon::YonAnswer::empty(204);"
    ));
    assert!(
        program
            .contains("OrderController& controller = yckr::yon::YonNeeds::of<OrderController>();")
    );
    assert!(program.contains("return yckr::yon::YonMain::run<YckrRoutes>();"));
    assert!(!program.contains("[[GetRoute"));
    assert!(!program.contains("#pragma once"));
    assert_eq!(lowered.routes.len(), 3);
}

#[test]
fn route_methods_follow_the_shared_route_rules() {
    let cases = [
        (
            "Order getOrder([[FromPath]] int id",
            "static Order getOrder([[FromPath]] int id",
            "is static",
        ),
        ("Order getOrder(", "Order findOrder(", "starts with 'get'"),
        (
            "[[FromPath]] int id, [[FromQuery",
            "int id, [[FromQuery",
            "[[FromPath]], [[FromQuery]]",
        ),
        (
            "[[PostRoute]] [[Allow(Admin, Editor)]]\n    void postOrder(",
            "[[GetRoute(\"/new\")]] [[Allow(Admin, Editor)]]\n    void getNew(",
            "a GET request has no body",
        ),
        (
            "[[DeleteRoute(\"/{id}\")]]",
            "[[DeleteRoute]]",
            "has no {id} part",
        ),
        (
            "[[RequestRoute(\"/orders\")]]",
            "[[RequestRoute(/orders)]]",
            "takes one path in quotes",
        ),
        (
            "[[DeleteRoute(\"/{id}\")]]\n    std::optional<Order> deleteOrder(",
            "[[GetRoute(\"/{id}\")]]\n    std::optional<Order> getAgain(",
            "Two methods answer",
        ),
        (
            "[[FromQuery(\"view\")]]",
            "[[FromQuery(\"a b\")]]",
            "takes one name in quotes",
        ),
        (
            "[[FromPath]] long id)",
            "[[FromPath]] long id = 1)",
            "cannot have a default value",
        ),
    ];
    for (from, to, expected) in cases {
        let failure = Sample::refusal(from, to);
        assert!(failure.contains(expected), "{to}: {failure}");
    }
}

#[test]
fn a_cpp_route_reads_one_identity_parameter() {
    let source = Sample::CONTROLLER.replace(
        "void postOrder([[FromBody]] const Order& order,",
        "void postOrder([[FromIdentity]] const Identity& caller, [[FromBody]] const Order& order,",
    );
    let controller = Sample::read(&source).expect("controller");
    let caller = &controller.routes[1].parameters[0];
    assert_eq!(caller.source, ParameterSource::Identity);
    assert_eq!(caller.type_text, "Identity");
    assert_eq!(caller.code_name, "caller");
    let twice = Sample::refusal(
        "[[FromBody]] const Order& order,",
        "[[FromIdentity]] const Identity& first, [[FromIdentity]] const Identity& second,",
    );
    assert!(twice.contains("[[FromIdentity]]"), "{twice}");
    let provider = "#pragma once\n\nclass [[IdentityProvider]] AppIdentityProvider {\npublic:\n    std::optional<Identity> identify([[FromIdentity]] const Identity& caller) {\n        return std::nullopt;\n    }\n};\n";
    let path = Path::new("server/controllers/AppIdentityProvider.hpp");
    let failure = CppYonController::read(path, provider)
        .err()
        .expect("the identity provider is refused")
        .to_string();
    assert!(failure.contains("[[FromIdentity]]"), "{failure}");
}

#[test]
fn a_browser_only_marker_is_refused_in_yon_code() {
    let failure = Sample::refusal("[[Public]]\n", "[[Public]] [[LocalState]]\n");
    assert!(failure.contains("YC1308"), "{failure}");
    assert!(
        failure.contains("[[LocalState]] is not used in Yon code"),
        "{failure}"
    );
}

#[test]
fn a_route_takes_a_response_status_and_the_whole_request() {
    let source = Sample::CONTROLLER.replace(
        "[[PostRoute]] [[Allow(Admin, Editor)]]\n    void postOrder(",
        "[[PostRoute]] [[Allow(Admin, Editor)]] [[ResponseStatus(201)]]\n    void postOrder(const yckr::http::HttpRequestMessage& request, ",
    );
    let controller = Sample::read(&source).expect("controller");
    let posted = &controller.routes[1];
    assert_eq!(posted.status, Some(201));
    assert!(posted.takes_request);
    assert_eq!(posted.parameters[0].source, ParameterSource::Request);
    assert_eq!(posted.parameters[1].source, ParameterSource::Body);
    let cases = [
        (
            "[[ResponseStatus(201)]]",
            "[[ResponseStatus(404)]]",
            "from 200 to 299",
        ),
        (
            "const yckr::http::HttpRequestMessage& request, ",
            "const yckr::http::HttpRequestMessage& request, yckr::http::HttpRequestMessage again, ",
            "Only one parameter may be left unmarked",
        ),
    ];
    for (from, to, expected) in cases {
        let refused = source.replace(from, to);
        let failure = Sample::read(&refused)
            .err()
            .expect("the controller is refused")
            .to_string();
        assert!(failure.contains(expected), "{to}: {failure}");
    }
}

#[test]
fn a_variable_that_takes_the_rest_of_the_path_is_the_last_part() {
    let source = Sample::CONTROLLER.replace("/{id}", "/{id...}");
    let controller = Sample::read(&source).expect("controller");
    let route = &controller.routes[0];
    assert_eq!(route.pattern.as_deref(), Some("/orders/_id..."));
    assert_eq!(route.parameters[0].source, ParameterSource::Path);
    assert_eq!(route.parameters[0].name, "id");
    let refusal = Sample::refusal("/{id}", "/{id...}/lines");
    assert!(refusal.contains("must be the last part"), "{refusal}");
}

#[test]
fn an_identity_provider_answers_the_identity_route() {
    let source = "#pragma once\n\nclass [[IdentityProvider]] AppIdentityProvider {\npublic:\n    std::optional<Identity> identify([[FromHeader(\"authorization\")]] std::optional<std::string> token) {\n        return std::nullopt;\n    }\n};\n";
    let path = Path::new("server/controllers/AppIdentityProvider.hpp");
    let provider = CppYonController::read(path, source).expect("identity provider");
    assert_eq!(provider.routes.len(), 1);
    assert_eq!(provider.routes[0].verb, "GET");
    assert_eq!(provider.routes[0].method, "identify");
    assert_eq!(
        provider.routes[0].pattern.as_deref(),
        Some("/.tachyon/identity")
    );
    assert!(!provider.handles_errors());
    let cases = [
        (
            "class [[IdentityProvider]]",
            "class [[IdentityProvider]] [[Public]]",
            "belongs in a class marked [[RequestRoute]]",
        ),
        (
            "identify(",
            "findUser(",
            "exactly one method named identify",
        ),
    ];
    for (from, to, expected) in cases {
        let failure = CppYonController::read(path, &source.replace(from, to))
            .err()
            .expect("the identity provider is refused")
            .to_string();
        assert!(failure.contains(expected), "{to}: {failure}");
    }
}

#[test]
fn a_cpp_model_becomes_a_route_record() {
    let models = CppYonModels::read(
        "struct Order {\n    std::string item;\n    int count = 1;\n    std::optional<std::string> note;\n    std::vector<Line> lines;\n    static int made;\n};\n",
    );
    let Some((name, Model::Record(record))) = models.first() else {
        panic!("a record model: {models:?}");
    };
    assert_eq!(name, "Order");
    let fields: Vec<(&str, bool)> = record
        .fields
        .iter()
        .map(|field| (field.name.as_str(), field.required))
        .collect();
    assert_eq!(
        fields,
        [
            ("item", true),
            ("count", false),
            ("note", false),
            ("lines", true)
        ]
    );
    assert_eq!(
        record.fields[3].shape,
        Shape::List(Box::new(Shape::Model(String::from("Line"))))
    );
    let models = CppYonModels::read("enum class Size { Small, Large };\n");
    assert_eq!(models, [(String::from("Size"), Model::Alias(Shape::Text))]);
}

#[test]
fn cpp_type_names_have_route_shapes() {
    let cases = [
        ("int", Shape::Integer),
        ("long long", Shape::Integer),
        ("std::int64_t", Shape::Integer),
        ("double", Shape::Number),
        ("bool", Shape::Boolean),
        ("std::string", Shape::Text),
        ("void", Shape::Any),
        ("yckr::json::JsonNode", Shape::Any),
        ("std::map<std::string, int>", Shape::Any),
        (
            "std::optional<int>",
            Shape::Optional(Box::new(Shape::Integer)),
        ),
        (
            "std::vector<Order>",
            Shape::List(Box::new(Shape::Model(String::from("Order")))),
        ),
    ];
    for (text, shape) in cases {
        assert_eq!(TypeText::shape("hpp", text), Ok(shape), "{text}");
    }
}

#[test]
fn cpp_types_without_a_json_codec_have_no_route_shape() {
    for text in [
        "std::set<int>",
        "std::deque<int>",
        "std::list<int>",
        "std::string_view",
        "std::unordered_map<std::string, int>",
        "yckr::json::JsonObject",
    ] {
        let shape = TypeText::shape("hpp", text);
        assert!(
            matches!(shape, Err(_) | Ok(Shape::Model(_))),
            "{text}: {shape:?}"
        );
    }
}

#[test]
fn a_cpp_head_route_answers_head() {
    let source = Sample::CONTROLLER.replace(
        "[[GetRoute(\"/{id}\")]] [[Public]]\n    Order getOrder(",
        "[[HeadRoute(\"/{id}\")]] [[Public]]\n    Order headOrder(",
    );
    let controller = Sample::read(&source).expect("controller");
    assert_eq!(controller.routes[0].verb, "HEAD");
    assert_eq!(controller.routes[0].method, "headOrder");
}

#[test]
fn a_cpp_route_reads_a_file_answer() {
    let source = Sample::CONTROLLER.replace(
        "[[GetRoute(\"/{id}\")]] [[Public]]\n    Order getOrder(",
        "[[GetRoute(\"/{id}\")]] [[Public]] [[FileAnswer(\"media\")]]\n    std::optional<std::string> getOrder(",
    );
    let controller = Sample::read(&source).expect("controller");
    assert_eq!(controller.routes[0].file_answer.as_deref(), Some("media"));
    assert_eq!(controller.routes[1].file_answer, None);
}

#[test]
fn a_cpp_post_route_may_answer_with_a_file() {
    let source = Sample::CONTROLLER.replace(
        "[[PostRoute]] [[Allow(Admin, Editor)]]\n    void postOrder(",
        "[[PostRoute]] [[Allow(Admin, Editor)]] [[FileAnswer(\"exports\")]]\n    std::string postOrder(",
    );
    let controller = Sample::read(&source).expect("controller");
    assert_eq!(controller.routes[1].file_answer.as_deref(), Some("exports"));
}

#[test]
fn a_cpp_file_answer_is_refused_in_the_wrong_place_or_shape() {
    let cases = [
        (
            "[[DeleteRoute(\"/{id}\")]]\n    std::optional<Order> deleteOrder(",
            "[[DeleteRoute(\"/{id}\")]] [[FileAnswer(\"media\")]]\n    std::string deleteOrder(",
            "[[FileAnswer]] needs [[GetRoute]] or [[PostRoute]] on the same method",
        ),
        (
            "[[GetRoute(\"/{id}\")]] [[Public]]\n    Order getOrder(",
            "[[GetRoute(\"/{id}\")]] [[Public]] [[FileAnswer(\"Media\")]]\n    std::string getOrder(",
            "lowercase letters and digits",
        ),
        (
            "[[GetRoute(\"/{id}\")]] [[Public]]\n    Order getOrder(",
            "[[GetRoute(\"/{id}\")]] [[Public]] [[FileAnswer]]\n    std::string getOrder(",
            "needs its arguments",
        ),
        (
            "[[GetRoute(\"/{id}\")]] [[Public]]\n    Order getOrder(",
            "[[GetRoute(\"/{id}\")]] [[Public]] [[FileAnswer(\"media\")]]\n    Order getOrder(",
            "returns the path of the file as text",
        ),
    ];
    for (from, to, expected) in cases {
        let failure = Sample::refusal(from, to);
        assert!(failure.contains(expected), "{to}: {failure}");
    }
}

#[test]
fn a_cpp_route_reads_a_body_file_as_text() {
    let source = Sample::CONTROLLER.replace(
        "void postOrder([[FromBody]] const Order& order,",
        "void postOrder([[FromBodyFile]] const std::string& order,",
    );
    let controller = Sample::read(&source).expect("controller");
    let parameter = &controller.routes[1].parameters[0];
    assert_eq!(parameter.source, ParameterSource::BodyFile);
    assert_eq!(parameter.type_text, "std::string");
}

#[test]
fn a_cpp_route_reads_a_parameter_filled_from_jobs() {
    let source = Sample::CONTROLLER.replace(
        "Order getOrder([[FromPath]] int id,",
        "Order getOrder([[FromPath]] int id, [[FromJobs(\"mirror\")]] std::string runs,",
    );
    let controller = Sample::read(&source).expect("controller");
    let parameter = &controller.routes[0].parameters[1];
    assert_eq!(parameter.source, ParameterSource::Jobs);
    assert_eq!(parameter.name, "mirror");
}

#[test]
fn a_cpp_parameter_filled_from_jobs_needs_a_job_name() {
    for marker in [
        "[[FromJobs]]",
        "[[FromJobs(\"Mirror\")]]",
        "[[FromJobs(mirror)]]",
    ] {
        let to = format!("Order getOrder([[FromPath]] int id, {marker} std::string runs,");
        let message = Sample::refusal("Order getOrder([[FromPath]] int id,", &to);
        assert!(
            message.contains("[[FromJobs(\"mirror\")]]"),
            "{to}: {message}"
        );
    }
}

#[test]
fn a_cpp_body_file_is_refused_in_the_wrong_place_or_shape() {
    let cases = [
        (
            "void postOrder([[FromBody]] const Order& order,",
            "void postOrder([[FromBodyFile]] std::string first, [[FromBodyFile]] std::string order,",
        ),
        (
            "void postOrder([[FromBody]] const Order& order,",
            "void postOrder([[FromBodyFile]] std::string file, [[FromBody]] const Order& order,",
        ),
        (
            "void postOrder([[FromBody]] const Order& order,",
            "void postOrder([[FromBodyFile]] const Order& order,",
        ),
        (
            "Order getOrder([[FromPath]] int id,",
            "Order getOrder([[FromPath]] int id, [[FromBodyFile]] std::string file,",
        ),
    ];
    for (from, to) in cases {
        let message = Sample::refusal(from, to);
        assert!(message.contains("[[FromBodyFile]]"), "{to}: {message}");
    }
}

#[test]
fn a_cpp_route_reads_a_method_that_changes_outgoing_hosts() {
    let source = Sample::CONTROLLER.replace(
        "[[PostRoute]] [[Allow(Admin, Editor)]]\n    void postOrder(",
        "[[PostRoute]] [[Allow(Admin, Editor)]] [[ChangesOutgoingHosts(\"buckets\")]]\n    std::vector<OutgoingHost> postOrder(",
    );
    let controller = Sample::read(&source).expect("controller");
    assert_eq!(
        controller.routes[1].changes_outgoing_hosts.as_deref(),
        Some("buckets")
    );
    assert_eq!(controller.routes[0].changes_outgoing_hosts, None);
}

#[test]
fn a_cpp_outgoing_hosts_marker_is_refused_in_the_wrong_place_or_shape() {
    let cases = [
        (
            "[[GetRoute(\"/{id}\")]] [[Public]]\n    Order getOrder(",
            "[[GetRoute(\"/{id}\")]] [[Allow(Admin)]] [[ChangesOutgoingHosts(\"buckets\")]]\n    std::vector<OutgoingHost> getOrder(",
            "[[ChangesOutgoingHosts]] needs [[PostRoute]] or [[PutRoute]] or [[PatchRoute]] or [[DeleteRoute]] on the same method",
        ),
        (
            "[[PostRoute]] [[Allow(Admin, Editor)]]\n    void postOrder(",
            "[[PostRoute]] [[Public]] [[ChangesOutgoingHosts(\"buckets\")]]\n    std::vector<OutgoingHost> postOrder(",
            "[[ChangesOutgoingHosts]] needs [[Allow]] with a role",
        ),
        (
            "[[PostRoute]] [[Allow(Admin, Editor)]]\n    void postOrder(",
            "[[PostRoute]] [[Allow(Admin, Editor)]] [[ChangesOutgoingHosts(\"buckets\")]]\n    std::string postOrder(",
            "returns the full new list of hosts",
        ),
        (
            "[[PostRoute]] [[Allow(Admin, Editor)]]\n    void postOrder(",
            "[[PostRoute]] [[Allow(Admin, Editor)]] [[ChangesOutgoingHosts(\"Buckets\")]]\n    std::vector<OutgoingHost> postOrder(",
            "takes the name of a group from outgoing.runtime",
        ),
    ];
    for (from, to, expected) in cases {
        let failure = Sample::refusal(from, to);
        assert!(failure.contains(expected), "{to}: {failure}");
    }
}

#[test]
fn a_cpp_route_reads_methods_that_start_and_stop_a_job() {
    let started = Sample::CONTROLLER.replace(
        "[[PostRoute]] [[Allow(Admin, Editor)]]\n    void postOrder(",
        "[[PostRoute]] [[Allow(Admin, Editor)]] [[StartsJob(\"mirror\")]]\n    MirrorInput postOrder(",
    );
    let controller = Sample::read(&started).expect("controller");
    assert_eq!(controller.routes[1].starts_job.as_deref(), Some("mirror"));
    assert_eq!(controller.routes[1].stops_job, None);
    assert_eq!(controller.routes[0].starts_job, None);
    let stopped = Sample::CONTROLLER.replace(
        "[[PostRoute]] [[Allow(Admin, Editor)]]\n    void postOrder(",
        "[[PostRoute]] [[Allow(Admin, Editor)]] [[StopsJob(\"mirror\")]]\n    std::string postOrder(",
    );
    let controller = Sample::read(&stopped).expect("controller");
    assert_eq!(controller.routes[1].stops_job.as_deref(), Some("mirror"));
}

#[test]
fn a_cpp_route_reads_a_method_that_clears_jobs() {
    let cleared = Sample::CONTROLLER.replace(
        "[[PostRoute]] [[Allow(Admin, Editor)]]\n    void postOrder(",
        "[[PostRoute]] [[Allow(Admin, Editor)]] [[ClearsJobs(\"mirror\")]]\n    void postOrder(",
    );
    let controller = Sample::read(&cleared).expect("controller");
    assert_eq!(controller.routes[1].clears_jobs.as_deref(), Some("mirror"));
    assert_eq!(controller.routes[1].stops_job, None);
    assert_eq!(controller.routes[0].clears_jobs, None);
}

#[test]
fn a_cpp_job_marker_is_refused_in_the_wrong_place_or_shape() {
    let post = "[[PostRoute]] [[Allow(Admin, Editor)]]\n    void postOrder(";
    let cases = [
        (
            "[[GetRoute(\"/{id}\")]] [[Public]]\n    Order getOrder(",
            "[[GetRoute(\"/{id}\")]] [[Public]] [[StartsJob(\"mirror\")]]\n    MirrorInput getOrder(",
            "[[StartsJob]] needs [[PostRoute]] or [[PutRoute]] or [[PatchRoute]] or [[DeleteRoute]] on the same method",
        ),
        (
            post,
            "[[PostRoute]] [[StartsJob(\"mirror\")]] [[StopsJob(\"mirror\")]]\n    std::string postOrder(",
            "StopsJob",
        ),
        (
            post,
            "[[PostRoute]] [[StartsJob(\"mirror\")]]\n    void postOrder(",
            "returns the input of the job",
        ),
        (
            post,
            "[[PostRoute]] [[StopsJob(\"mirror\")]]\n    MirrorInput postOrder(",
            "returns the job id as text",
        ),
        (
            post,
            "[[PostRoute]] [[StartsJob(\"Mirror\")]]\n    MirrorInput postOrder(",
            "take the name of a job in server/workers",
        ),
        (
            "[[GetRoute(\"/{id}\")]] [[Public]]\n    Order getOrder(",
            "[[GetRoute(\"/{id}\")]] [[Public]] [[ClearsJobs(\"mirror\")]]\n    Order getOrder(",
            "[[ClearsJobs]] needs [[PostRoute]] or [[PutRoute]] or [[PatchRoute]] or [[DeleteRoute]] on the same method",
        ),
        (
            post,
            "[[PostRoute]] [[StartsJob(\"mirror\")]] [[ClearsJobs(\"mirror\")]]\n    MirrorInput postOrder(",
            "ClearsJobs",
        ),
        (
            post,
            "[[PostRoute]] [[StopsJob(\"mirror\")]] [[ClearsJobs(\"mirror\")]]\n    std::string postOrder(",
            "ClearsJobs",
        ),
        (
            post,
            "[[PostRoute]] [[ClearsJobs(\"Mirror\")]]\n    void postOrder(",
            "take the name of a job in server/workers",
        ),
    ];
    for (from, to, expected) in cases {
        let failure = Sample::refusal(from, to);
        assert!(failure.contains(expected), "{to}: {failure}");
    }
}

#[test]
fn a_cpp_error_method_refuses_a_list_of_error_types_for_now() {
    let root = tempfile::tempdir().expect("root");
    let errors = root.path().join("server/errors");
    let controllers = root.path().join("server/controllers");
    std::fs::create_dir_all(&errors).expect("errors folder");
    std::fs::create_dir_all(&controllers).expect("controllers folder");
    std::fs::write(
        errors.join("PriceMissing.hpp"),
        "#pragma once\n#include <stdexcept>\n\nclass PriceMissing : public std::runtime_error {\npublic:\n    using std::runtime_error::runtime_error;\n};\n",
    )
    .expect("error type");
    std::fs::write(
        controllers.join("PriceErrors.hpp"),
        "#pragma once\n#include <string>\n\nclass [[ErrorHandler]] PriceErrors {\npublic:\n    [[HandlesError(PriceMissing, PriceLocked)]] [[ResponseStatus(404)]]\n    std::string missing(const std::exception& error) { return error.what(); }\n};\n",
    )
    .expect("handler");
    let failure = CppYonErrors::every(root.path())
        .err()
        .expect("the list is refused")
        .to_string();
    assert!(failure.contains("C++ does not take a list"), "{failure}");
}
