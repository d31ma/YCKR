#![allow(clippy::expect_used)]

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub(super) struct PageProject;

impl PageProject {
    const OWNER: &'static str = "00000000-0000-4000-8000-00000000000";
    const HOST: &'static str = r#"
#line 1 "tachyon-page-host.cpp"
tachyon::json::JsonNode& tachyonPageNotes() {
    static tachyon::json::JsonNode notes = tachyon::json::JsonArray();
    return notes;
}
extern "C" {
void tac_host_emit(const char* text, int length) { std::fprintf(stderr, "event %.*s\n", length, text); }
double tac_host_monotonic_ms() { static double ticks = 0; ticks += 1; return ticks; }
char* tac_host_storage(const char* text, int length) {
    static std::map<std::string, tachyon::json::JsonNode> entries;
    tachyon::json::JsonNode request = tachyon::json::JsonNode::parse(std::string_view(text, length));
    std::fprintf(stderr, "storage %s\n", request.toJsonString().c_str());
    std::string operation = request["op"].getValue<std::string>();
    if (operation == "entity") {
        tachyon::json::JsonObject answer;
        answer["value"] = tachyon::TacMemoryEntities::execute(request["command"]);
        std::string written = answer.toJsonString();
        char* copied = static_cast<char*>(std::malloc(written.size() + 1));
        std::memcpy(copied, written.c_str(), written.size() + 1);
        return copied;
    }
    std::string key = request["cache"].toJsonString() + request["key"].toJsonString();
    tachyon::json::JsonObject answer;
    if (operation == "cache.get") {
        tachyon::json::JsonObject entry;
        auto found = entries.find(key);
        entry["hit"] = found != entries.end();
        if (found != entries.end()) {
            entry["value"] = found->second["value"];
            entry["expiresAt"] = found->second["expiresAt"];
        }
        answer["value"] = entry;
    } else if (operation == "cache.set") {
        entries[key] = request;
        answer["value"] = nullptr;
    } else if (operation == "cache.delete") {
        entries.erase(key);
        answer["value"] = nullptr;
    } else {
        answer["error"] = "no such storage request";
    }
    std::string written = answer.toJsonString();
    char* copied = static_cast<char*>(std::malloc(written.size() + 1));
    std::memcpy(copied, written.c_str(), written.size() + 1);
    return copied;
}
char* tac_host_web(const char*, int) { return nullptr; }
double tac_host_epoch_ms() { return tachyonPageClock; }
void tac_host_http_start(std::uint32_t ticket, const char* text, int length) {
    tachyonPageNotes().add(tachyon::json::JsonNode("http " + std::to_string(ticket) + " " + std::string(text, length)));
}
void tac_host_task_done(std::uint32_t task, const char* text, int length) {
    tachyonPageNotes().add(tachyon::json::JsonNode("done " + std::to_string(task) + " " + std::string(text, length)));
}
void tac_host_http_cancel(std::uint32_t) {}
void tac_host_socket_start(std::uint32_t ticket, const char* owner, int ownerLength, const char* text, int length) {
    tachyonPageNotes().add(tachyon::json::JsonNode("socket " + std::to_string(ticket) + " " + std::string(owner, ownerLength) + " " + std::string(text, length)));
}
}
int main() {
    std::string line;
    while (std::getline(std::cin, line)) {
        if (line.rfind("clock ", 0) == 0) {
            tachyonPageClock = std::stod(line.substr(6));
            continue;
        }
        if (line.rfind("settle ", 0) == 0) {
            std::size_t space = line.find(' ', 7);
            std::string answer = line.substr(space + 1);
            tac_http_settle(static_cast<std::uint32_t>(std::stoul(line.substr(7, space - 7))), answer.c_str(), static_cast<int>(answer.size()));
            continue;
        }
        if (line.rfind("describe ", 0) == 0) {
            std::printf("%s\n", tachyon::TacProgram::services()[line.substr(9)].metadata.toJsonString().c_str());
            continue;
        }
        if (line == "notes") {
            std::printf("%s\n", tachyonPageNotes().toJsonString().c_str());
            tachyonPageNotes() = tachyon::json::JsonArray();
            continue;
        }
        char* answer = tac_native_invoke(line.c_str());
        std::printf("%s\n", answer);
        tac_native_free(answer);
    }
    return 0;
}
"#;

    pub(super) fn has_compiler() -> bool {
        let found = Command::new(super::CppCompilers::test_compiler())
            .arg("--version")
            .output()
            .is_ok_and(|output| output.status.success());
        crate::required_toolchain::RequiredToolchain::checked("the C++ test compiler", found)
    }

    pub(super) fn write(root: &Path, files: &[(&str, &str)]) {
        for (relative, source) in files {
            let path = root.join(relative);
            std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
            std::fs::write(path, source).expect("file");
        }
    }

    fn owner(number: usize) -> String {
        format!("{}{number}", Self::OWNER)
    }

    pub(super) fn init(service: &str, owner: usize, props: &Value) -> Value {
        json!({"op": "init", "route": "web", "service": service, "owner": Self::owner(owner), "props": props})
    }

    fn get(service: &str, owner: usize, name: &str) -> Value {
        json!({"op": "get", "route": "web", "service": service, "owner": Self::owner(owner), "name": name})
    }

    pub(super) fn call(service: &str, owner: usize, name: &str, args: &Value) -> Value {
        json!({"op": "call", "route": "web", "service": service, "owner": Self::owner(owner), "name": name, "args": args})
    }

    fn program(root: &Path, services: &[(&str, &str)]) -> String {
        let chosen: Vec<(String, String, PathBuf)> = services
            .iter()
            .map(|(instance, class)| {
                (
                    (*instance).to_owned(),
                    (*class).to_owned(),
                    root.join(format!("client/services/{class}.hpp")),
                )
            })
            .collect();
        super::CppProgram::read(root, &chosen)
            .expect("program")
            .web_source()
    }

    fn answers(root: &Path, services: &[(&str, &str)], requests: &[Value]) -> Vec<Value> {
        let lines: Vec<String> = requests.iter().map(Value::to_string).collect();
        Self::answered_lines(root, services, &lines)
    }

    pub(super) fn answered_lines(
        root: &Path,
        services: &[(&str, &str)],
        lines: &[String],
    ) -> Vec<Value> {
        let source = format!(
            "#include <iostream>\nstatic double tachyonPageClock = 0;\n{}{}{}",
            Self::program(root, services),
            super::CppPrelude::MEMORY_ENTITIES,
            Self::HOST
        );
        let staged = tempfile::tempdir().expect("staged");
        std::fs::write(staged.path().join("page.cpp"), source).expect("source");
        let compiled = Command::new(super::CppCompilers::test_compiler())
            .args([
                "-std=c++20",
                "-O0",
                "-w",
                "-fno-color-diagnostics",
                "page.cpp",
                "-o",
                "page",
            ])
            .current_dir(staged.path())
            .output()
            .expect("compiler");
        assert!(
            compiled.status.success(),
            "{}",
            String::from_utf8_lossy(&compiled.stderr)
        );
        let mut child = Command::new(staged.path().join("page"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("page");
        let input = format!("{}\n", lines.join("\n"));
        std::io::Write::write_all(&mut child.stdin.take().expect("stdin"), input.as_bytes())
            .expect("requests");
        let output = child.wait_with_output().expect("answers");
        assert!(
            output.status.success(),
            "the page program stopped with {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(|line| serde_json::from_str(line).expect("answer"))
            .collect()
    }

    fn text_notes(notes: &Value) -> Vec<&str> {
        notes
            .as_array()
            .expect("notes")
            .iter()
            .filter_map(Value::as_str)
            .collect()
    }

    fn sent_requests(notes: &[&str]) -> Vec<Value> {
        notes
            .iter()
            .filter_map(|note| note.strip_prefix("http "))
            .filter_map(|note| note.split_once(' '))
            .map(|(_, text)| serde_json::from_str(text).expect("request"))
            .collect()
    }
}

#[test]
fn the_page_program_answers_its_bridge_requests_natively() {
    if !PageProject::has_compiler() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    PageProject::write(
        root.path(),
        &[(
            "client/services/TallyService.hpp",
            "class [[Service]] TallyService {\npublic:\n    int count = 0;\n    void add(int amount) { count += amount; }\n};\n",
        )],
    );
    let services = [("tally", "TallyService")];
    let answers = PageProject::answers(
        root.path(),
        &services,
        &[
            PageProject::init("tally", 1, &json!({})),
            PageProject::call("tally", 1, "add", &json!([2])),
            PageProject::init("tally", 2, &json!({})),
            PageProject::get("tally", 2, "count"),
        ],
    );
    assert_eq!(answers[3]["value"], 2, "{answers:?}");
}

#[test]
fn a_prototype_service_gives_each_component_its_own_object() {
    if !PageProject::has_compiler() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    PageProject::write(
        root.path(),
        &[
            (
                "client/services/TallyService.hpp",
                "class [[Service, Lifetime({\"value\":\"prototype\"})]] TallyService {\npublic:\n    int count = 0;\n    void add(int amount) { count += amount; }\n};\n",
            ),
            (
                "client/services/BoardService.hpp",
                "class [[Service]] BoardService {\npublic:\n    [[Needs]] TallyService& tally;\n    int read() { return tally.count; }\n    void add() { tally.add(5); }\n};\n",
            ),
        ],
    );
    let services = [("tally", "TallyService"), ("board", "BoardService")];
    let answers = PageProject::answers(
        root.path(),
        &services,
        &[
            PageProject::init("tally", 1, &json!({})),
            PageProject::call("tally", 1, "add", &json!([2])),
            PageProject::init("tally", 2, &json!({})),
            PageProject::get("tally", 2, "count"),
            PageProject::get("tally", 1, "count"),
            PageProject::init("board", 3, &json!({})),
            PageProject::call("board", 3, "add", &json!([])),
            PageProject::call("board", 3, "read", &json!([])),
            PageProject::get("tally", 1, "count"),
        ],
    );
    assert_eq!(answers[3]["value"], 0, "{answers:?}");
    assert_eq!(answers[4]["value"], 2, "{answers:?}");
    assert_eq!(answers[7]["value"], 5, "{answers:?}");
    assert_eq!(answers[8]["value"], 2, "{answers:?}");
}

#[test]
fn needs_all_fills_props_and_collaborators_for_each_component() {
    if !PageProject::has_compiler() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    PageProject::write(
        root.path(),
        &[
            (
                "client/services/TallyService.hpp",
                "class [[Service]] TallyService {\npublic:\n    int count = 3;\n};\n",
            ),
            (
                "client/services/LabelService.hpp",
                "#include <string>\nclass [[Service, NeedsAll]] LabelService {\npublic:\n    std::string title;\n    int startAt;\n    TallyService& tally;\n    int clicks = 0;\n    std::string shown() { return title + \":\" + std::to_string(startAt + tally.count + clicks); }\nprivate:\n    std::string hidden;\n};\n",
            ),
        ],
    );
    let services = [("label", "LabelService")];
    let answers = PageProject::answers(
        root.path(),
        &services,
        &[
            PageProject::init(
                "label",
                1,
                &json!({"title": "A", "startAt": 1, "hidden": "x", "clicks": 9}),
            ),
            PageProject::init("label", 2, &json!({"title": "B", "startAt": 10})),
            PageProject::call("label", 1, "shown", &json!([])),
            PageProject::call("label", 2, "shown", &json!([])),
            PageProject::init("label", 3, &json!({"title": 4})),
        ],
    );
    assert_eq!(answers[2]["value"], "A:4", "{answers:?}");
    assert_eq!(answers[3]["value"], "B:13", "{answers:?}");
    assert!(answers[4]["error"].is_string(), "{answers:?}");
}

#[test]
fn named_chooses_the_service_that_fills_a_base_class_field() {
    if !PageProject::has_compiler() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    PageProject::write(
        root.path(),
        &[
            (
                "client/models/Greeter.hpp",
                "#include <string>\nclass Greeter {\npublic:\n    virtual ~Greeter() = default;\n    virtual std::string greet() = 0;\n};\n",
            ),
            (
                "client/services/LoudGreeterService.hpp",
                "class [[Service]] LoudGreeterService : public Greeter {\npublic:\n    std::string greet() override { return \"HI\"; }\n};\n",
            ),
            (
                "client/services/WelcomeService.hpp",
                "class [[Service]] WelcomeService {\npublic:\n    [[Needs, Named(\"LoudGreeterService\")]] Greeter& greeter;\n    std::string welcome() { return greeter.greet(); }\n};\n",
            ),
        ],
    );
    let services = [("welcome", "WelcomeService")];
    let answers = PageProject::answers(
        root.path(),
        &services,
        &[
            PageProject::init("welcome", 1, &json!({})),
            PageProject::call("welcome", 1, "welcome", &json!([])),
        ],
    );
    assert_eq!(answers[1]["value"], "HI", "{answers:?}");
}

#[test]
fn a_checked_argument_is_refused_before_the_method_runs() {
    if !PageProject::has_compiler() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    PageProject::write(
        root.path(),
        &[
            (
                "client/models/SignUp.hpp",
                "#include <optional>\n#include <string>\n#include <vector>\nstruct [[Checked]] SignUp {\n    [[NotEmpty, Length({\"max\":8})]] std::string name;\n    [[Required]] std::optional<std::string> email;\n    [[Min(18), Max(130)]] int age = 0;\n    [[Length({\"min\":1})]] std::vector<std::string> tags;\n    [[Min(0)]] std::optional<double> score;\n};\n",
            ),
            (
                "client/services/JoinService.hpp",
                "class [[Service]] JoinService {\npublic:\n    int joined = 0;\n    int join([[Check]] const SignUp& form) { joined += 1; return form.age; }\n};\n",
            ),
        ],
    );
    let good = json!({"name": "Ada", "email": "a@b.c", "age": 36, "tags": ["x"]});
    let with = |key: &str, value: Value| {
        let mut form = good.clone();
        form[key] = value;
        PageProject::call("join", 1, "join", &json!([form]))
    };
    let mut missing_email = good.clone();
    missing_email.as_object_mut().expect("form").remove("email");
    let answers = PageProject::answers(
        root.path(),
        &[("join", "JoinService")],
        &[
            PageProject::init("join", 1, &json!({})),
            PageProject::call("join", 1, "join", &json!([good])),
            with("name", json!(" \u{a0}")),
            with("name", json!("Ada Lovelace")),
            PageProject::call("join", 1, "join", &json!([missing_email])),
            with("age", json!(17)),
            with("age", json!(131)),
            with("tags", json!([])),
            with("score", json!(-1)),
            with("score", json!(2.5)),
            PageProject::get("join", 1, "joined"),
        ],
    );
    assert_eq!(answers[1]["value"], 36, "{answers:?}");
    let failed: Vec<&str> = answers[2..9]
        .iter()
        .map(|answer| answer["error"].as_str().unwrap_or_default())
        .collect();
    assert_eq!(
        failed,
        [
            "Behavior validation failed: name.notBlank.",
            "Behavior validation failed: name.size.",
            "Behavior validation failed: email.notNull.",
            "Behavior validation failed: age.min.",
            "Behavior validation failed: age.max.",
            "Behavior validation failed: tags.size.",
            "Behavior validation failed: score.min.",
        ],
        "{answers:?}"
    );
    assert_eq!(answers[2]["code"], "validation", "{answers:?}");
    assert_eq!(answers[9]["value"], 36, "{answers:?}");
    assert_eq!(answers[10]["value"], 2, "{answers:?}");
}

#[test]
fn a_converter_fills_a_model_and_a_json_value_from_its_plan() {
    if !PageProject::has_compiler() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    PageProject::write(
        root.path(),
        &[
            (
                "client/models/Detail.hpp",
                "struct Detail {\n    std::string id;\n};\n",
            ),
            (
                "client/models/Label.hpp",
                "struct Label {\n    std::string text;\n    int size = 0;\n};\n",
            ),
            (
                "client/models/Badge.hpp",
                "struct Badge {\n    std::string text;\n};\n",
            ),
            (
                "client/models/Product.hpp",
                "struct Product {\n    std::string name;\n    int price = 0;\n    Detail detail;\n    std::optional<std::string> note;\n    std::vector<Label> labels;\n};\n",
            ),
            (
                "client/models/Summary.hpp",
                "struct Summary {\n    std::string name;\n    double price = 0;\n    std::string productId;\n    std::string kind;\n    std::optional<std::string> note;\n    std::vector<Badge> labels;\n};\n",
            ),
            (
                "client/converters/ProductConverter.hpp",
                "class [[Converter]] ProductConverter {\npublic:\n    [[Convert({\"fields\":[{\"source\":\"detail.id\",\"target\":\"productId\"},{\"target\":\"kind\",\"constant\":\"product\"}]})]]\n    Summary toSummary(const Product& product);\n    [[Convert({\"fields\":[{\"source\":\"a.b\",\"target\":\"value\"},{\"source\":\"a.missing\",\"target\":\"gone\"},{\"target\":\"fixed\",\"constant\":3}]})]]\n    tachyon::json::JsonNode reshape(const tachyon::json::JsonNode& input);\n};\n",
            ),
            (
                "client/services/ShopService.hpp",
                "class [[Service]] ShopService {\npublic:\n    [[Needs]] ProductConverter& converter;\n    std::string summary() {\n        Product product{\"Lamp\", 12, Detail{\"p-7\"}, std::nullopt, {Label{\"new\", 2}}};\n        return tachyon::json::JsonSerializer::serialize(converter.toSummary(product));\n    }\n    std::string reshaped() {\n        return converter.reshape(tachyon::json::JsonNode::parse(R\"({\"a\":{\"b\":[1,2]}})\")).toJsonString();\n    }\n};\n",
            ),
        ],
    );
    let services = [("shop", "ShopService")];
    let answers = PageProject::answers(
        root.path(),
        &services,
        &[
            PageProject::init("shop", 1, &json!({})),
            PageProject::call("shop", 1, "summary", &json!([])),
            PageProject::call("shop", 1, "reshaped", &json!([])),
        ],
    );
    let summary: Value =
        serde_json::from_str(answers[1]["value"].as_str().expect("summary")).expect("json");
    assert_eq!(
        summary,
        json!({"name": "Lamp", "price": 12, "productId": "p-7", "kind": "product", "note": null, "labels": [{"text": "new"}]}),
        "{answers:?}"
    );
    let reshaped: Value =
        serde_json::from_str(answers[2]["value"].as_str().expect("reshaped")).expect("json");
    assert_eq!(
        reshaped,
        json!({"value": [1, 2], "gone": null, "fixed": 3}),
        "{answers:?}"
    );
}

#[test]
fn a_helper_does_part_of_a_service_s_work() {
    if !PageProject::has_compiler() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    PageProject::write(
        root.path(),
        &[
            (
                "client/delegates/RateDelegate.hpp",
                "class [[Delegate]] RateDelegate {\npublic:\n    int rate = 3;\n};\n",
            ),
            (
                "client/delegates/PriceDelegate.hpp",
                "class [[Delegate]] PriceDelegate {\npublic:\n    [[Needs]] RateDelegate& rates;\n    int price(int count) { return count * rates.rate; }\n};\n",
            ),
            (
                "client/services/CartService.hpp",
                "class [[Service]] CartService {\npublic:\n    [[Needs]] PriceDelegate& prices;\n    int total(int count) { return prices.price(count); }\n};\n",
            ),
        ],
    );
    let services = [("cart", "CartService")];
    let answers = PageProject::answers(
        root.path(),
        &services,
        &[
            PageProject::init("cart", 1, &json!({})),
            PageProject::call("cart", 1, "total", &json!([4])),
        ],
    );
    assert_eq!(answers[1]["value"], 12, "{answers:?}");
}

#[test]
fn a_delegate_overrides_and_overloads_its_base_service_by_signature() {
    if !PageProject::has_compiler() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let files = [
        (
            "client/services/TaxService.hpp",
            "#include <string>\nclass [[Service]] TaxService {\npublic:\n    int rate(std::string region) { return 2; }\n    int total(int count) { return count * 10; }\n};\n",
        ),
        (
            "client/delegates/TaxDelegate.hpp",
            "#include <string>\nclass [[Delegate]] TaxDelegate {\npublic:\n    [[Needs]] TaxService& taxService;\n    int rate(std::string region) { return taxService.rate(region) * 2; }\n    int total(int count, int extra) { return count * 10 + extra; }\n};\n",
        ),
        (
            "client/services/QuoteService.hpp",
            "class [[Service]] QuoteService {\npublic:\n    [[Needs]] TaxDelegate& taxDelegate;\n    int rate() { return taxDelegate.rate(\"north\"); }\n    int total() { return taxDelegate.total(3); }\n    int extra() { return taxDelegate.total(3, 4); }\n};\n",
        ),
    ];
    for (relative, text) in crate::delegate_forwards::DelegateForwards::staged_project(&files) {
        PageProject::write(root.path(), &[(relative, text.as_str())]);
    }
    let services = [("quote", "QuoteService"), ("tax", "TaxService")];
    let answers = PageProject::answers(
        root.path(),
        &services,
        &[
            PageProject::init("quote", 1, &json!({})),
            PageProject::call("quote", 1, "rate", &json!([])),
            PageProject::call("quote", 1, "total", &json!([])),
            PageProject::call("quote", 1, "extra", &json!([])),
        ],
    );
    let quoted: Vec<&Value> = answers[1..].iter().map(|answer| &answer["value"]).collect();
    assert_eq!(quoted, [&json!(4), &json!(30), &json!(34)], "{answers:?}");
}

#[test]
fn behavior_markers_wrap_a_synchronous_method() {
    if !PageProject::has_compiler() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    PageProject::write(
        root.path(),
        &[
            (
                "client/models/Page.hpp",
                "struct Page {\n    int page = 0;\n    std::optional<int> size;\n    std::vector<std::string> sort;\n};\n",
            ),
            (
                "client/services/PriceService.hpp",
                "class [[Service, CacheSettings({\"name\":\"prices\",\"ttlMs\":60000,\"maxBytes\":65536,\"maxEntries\":100})]] PriceService {\npublic:\n    int calls = 0;\n    int failures = 2;\n    [[Cached]] int price([[CacheKey]] int item, int ignored) { calls += 1; return item * 10 + calls; }\n    [[UpdateCache({\"method\":\"price\"})]] int reprice(int item) { return item * 100; }\n    [[ClearCache({\"method\":\"price\"})]] void forget(int item) {}\n    [[Retry({\"maxRetries\":3})]] int flaky() {\n        if (failures > 0) {\n            failures -= 1;\n            throw std::runtime_error(\"try again\");\n        }\n        return 7;\n    }\n    [[MaxAtOnce({\"limit\":1,\"policy\":\"reject\"})]] int nested(int depth) { return depth == 0 ? 0 : nested(depth - 1); }\n    int pageSize([[PageDefaults({\"defaultSize\":20,\"maxSize\":100,\"sort\":[\"id\"]})]] const Page& page) { return page.size.value_or(-1); }\n};\n",
            ),
        ],
    );
    let services = [("prices", "PriceService")];
    let answers = PageProject::answers(
        root.path(),
        &services,
        &[
            PageProject::init("prices", 1, &json!({})),
            PageProject::call("prices", 1, "price", &json!([2, 0])),
            PageProject::call("prices", 1, "price", &json!([2, 9])),
            PageProject::call("prices", 1, "reprice", &json!([2])),
            PageProject::call("prices", 1, "price", &json!([2, 0])),
            PageProject::call("prices", 1, "forget", &json!([2])),
            PageProject::call("prices", 1, "price", &json!([2, 0])),
            PageProject::call("prices", 1, "flaky", &json!([])),
            PageProject::call("prices", 1, "nested", &json!([1])),
            PageProject::call("prices", 1, "pageSize", &json!([{}])),
            PageProject::call("prices", 1, "pageSize", &json!([{"size": 500}])),
        ],
    );
    let values: Vec<Value> = answers
        .iter()
        .map(|answer| answer["value"].clone())
        .collect();
    assert_eq!(
        values[1..8],
        [
            json!(21),
            json!(21),
            json!(200),
            json!(200),
            Value::Null,
            json!(22),
            json!(7)
        ],
        "{answers:?}"
    );
    assert_eq!(answers[8]["code"], "capacity", "{answers:?}");
    assert_eq!(answers[9]["value"], 20, "{answers:?}");
    assert_eq!(answers[10]["code"], "invalid", "{answers:?}");
}

#[test]
fn a_store_saves_and_finds_entities_and_all_or_nothing_rolls_back() {
    if !PageProject::has_compiler() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    PageProject::write(
        root.path(),
        &[
            (
                "client/entities/NoteEntity.hpp",
                "struct [[Entity({\"adapter\":\"indexeddb\"}), Table(\"notes\")]] NoteEntity {\n    [[Id]] std::string id;\n    std::string text;\n    int stars = 0;\n};\n",
            ),
            (
                "client/stores/NoteStore.hpp",
                "class [[Store(NoteEntity, {\"fields\":[\"id\",\"text\",\"stars\"],\"defaultSize\":2,\"maxSize\":10})]] NoteStore : public tachyon::Repository<NoteEntity, std::string> {\npublic:\n    std::vector<NoteEntity> findByText(const std::string& text);\n    long long countByStarsGreaterThan(int stars);\n    bool existsByText(const std::string& text);\n    [[Query({\"operation\":\"find\",\"where\":[{\"field\":\"stars\",\"operator\":\"gte\",\"argument\":0}],\"orderBy\":[{\"field\":\"stars\",\"direction\":\"desc\"}]})]] std::vector<NoteEntity> starred(int least, [[PageDefaults]] tachyon::json::JsonNode page);\n};\n",
            ),
            (
                "client/services/NotesService.hpp",
                "class [[Service]] NotesService {\npublic:\n    [[Needs]] NoteStore& notes;\n    std::string save(std::string id, std::string text, int stars) { return notes.save(NoteEntity{id, text, stars}).text; }\n    std::string one(std::string id) { auto found = notes.findById(id); return found ? found->text : std::string(\"none\"); }\n    int listed() { return static_cast<int>(notes.findAll().size()); }\n    int byText(std::string text) { return static_cast<int>(notes.findByText(text).size()); }\n    long long starredOver(int stars) { return notes.countByStarsGreaterThan(stars); }\n    std::string best(int least) { auto rows = notes.starred(least, tachyon::json::JsonObject()); return rows.empty() ? std::string() : rows.front().id; }\n    long long forget(std::string id) { return notes.deleteById(id); }\n    [[AllOrNothing({\"adapter\":\"indexeddb\"})]] int refuse(std::string id) { notes.save(NoteEntity{id, \"draft\", 0}); throw std::runtime_error(\"refused\"); }\n    bool drafted() { return notes.existsByText(\"draft\"); }\n};\n",
            ),
        ],
    );
    let services = [("notes", "NotesService")];
    let answers = PageProject::answers(
        root.path(),
        &services,
        &[
            PageProject::init("notes", 1, &json!({})),
            PageProject::call("notes", 1, "save", &json!(["a", "first", 1])),
            PageProject::call("notes", 1, "save", &json!(["b", "second", 5])),
            PageProject::call("notes", 1, "save", &json!(["c", "second", 3])),
            PageProject::call("notes", 1, "one", &json!(["b"])),
            PageProject::call("notes", 1, "one", &json!(["z"])),
            PageProject::call("notes", 1, "listed", &json!([])),
            PageProject::call("notes", 1, "byText", &json!(["second"])),
            PageProject::call("notes", 1, "starredOver", &json!([2])),
            PageProject::call("notes", 1, "best", &json!([2])),
            PageProject::call("notes", 1, "forget", &json!(["a"])),
            PageProject::call("notes", 1, "refuse", &json!(["d"])),
            PageProject::call("notes", 1, "drafted", &json!([])),
            PageProject::call("notes", 1, "byText", &json!(["first"])),
        ],
    );
    let values: Vec<Value> = answers
        .iter()
        .map(|answer| answer["value"].clone())
        .collect();
    assert_eq!(
        values[1..11],
        [
            json!("first"),
            json!("second"),
            json!("second"),
            json!("second"),
            json!("none"),
            json!(2),
            json!(2),
            json!(2),
            json!("b"),
            json!(1)
        ],
        "{answers:?}"
    );
    assert!(answers[11].get("value").is_none(), "{answers:?}");
    assert_eq!(values[12], json!(false), "{answers:?}");
    assert_eq!(values[13], json!(0), "{answers:?}");
}

#[test]
fn settings_and_setting_bind_an_explicit_snapshot() {
    if !PageProject::has_compiler() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    PageProject::write(
        root.path(),
        &[
            (
                "client/models/ShopSettings.hpp",
                "struct [[Settings({\"path\":\"shop\",\"names\":{\"pageSize\":\"size\"}})]] ShopSettings {\n    [[Min(1)]] [[Max(50)]] int pageSize = 20;\n    std::string title = \"Shop\";\n    bool open = true;\n};\n",
            ),
            (
                "client/models/Endpoint.hpp",
                "struct Endpoint {\n    [[Setting(\"${tac.shop.host:localhost}\")]] std::string host;\n    [[Setting({\"path\":\"tac.shop.retries\",\"type\":\"integer\",\"default\":2,\"min\":0,\"max\":5})]] int retries = 0;\n    std::string untouched = \"kept\";\n};\n",
            ),
            (
                "client/services/ShopService.hpp",
                "class [[Service]] ShopService {\npublic:\n    int size(tachyon::json::JsonNode application) { return tachyon::Behaviors::properties<ShopSettings>(application).pageSize; }\n    std::string title(std::string size) { return tachyon::Behaviors::properties<ShopSettings>(std::map<std::string, std::string>{{\"shop.size\", size}}).title; }\n    std::string endpoint(tachyon::json::JsonNode application) { Endpoint bound = tachyon::Behaviors::values<Endpoint>(application); return bound.host + \":\" + std::to_string(bound.retries) + \":\" + bound.untouched; }\n};\n",
            ),
        ],
    );
    let services = [("shop", "ShopService")];
    let answers = PageProject::answers(
        root.path(),
        &services,
        &[
            PageProject::init("shop", 1, &json!({})),
            PageProject::call("shop", 1, "size", &json!([{"tac": {"shop": {"size": 30}}}])),
            PageProject::call("shop", 1, "size", &json!([{"tac": {}}])),
            PageProject::call("shop", 1, "size", &json!([{"tac": {"shop": {"size": 99}}}])),
            PageProject::call("shop", 1, "title", &json!(["7"])),
            PageProject::call("shop", 1, "title", &json!(["7.5"])),
            PageProject::call(
                "shop",
                1,
                "endpoint",
                &json!([{"tac": {"shop": {"host": "example.org"}}}]),
            ),
            PageProject::call(
                "shop",
                1,
                "endpoint",
                &json!([{"tac": {"shop": {"retries": 9}}}]),
            ),
        ],
    );
    let values: Vec<Value> = answers
        .iter()
        .map(|answer| answer["value"].clone())
        .collect();
    assert_eq!(values[1..3], [json!(30), json!(20)], "{answers:?}");
    assert_eq!(
        answers[3]["code"], "configuration-properties",
        "{answers:?}"
    );
    assert_eq!(values[4], json!("Shop"), "{answers:?}");
    assert_eq!(
        answers[5]["code"], "configuration-properties",
        "{answers:?}"
    );
    assert_eq!(values[6], json!("example.org:2:kept"), "{answers:?}");
    assert_eq!(
        answers[7]["code"], "configuration-properties",
        "{answers:?}"
    );
}

#[test]
fn a_page_service_opens_one_setup_for_its_selection() {
    if !PageProject::has_compiler() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let opening = "    std::string open(std::vector<std::string> profiles, std::string enabled) {\n        BehaviorOptions options;\n        options.partition = \"catalog\";\n        options.profiles = profiles;\n        options.properties[\"cache.enabled\"] = enabled;\n        options.properties[\"catalog.size\"] = \"7\";\n        try {\n            behaviors = Behaviors::create<CatalogSetup>(options);\n            return \"open\";\n        } catch (const tachyon::TacCodedError& problem) {\n            return problem.code();\n        }\n    }\n";
    let catalog = format!(
        "class [[Service]] CatalogService {{\npublic:\n    BehaviorContext behaviors;\n{opening}    int size() {{ return behaviors.properties<CatalogSettings>().size; }}\n    int configured() {{ return CatalogSetup::configured(); }}\n}};\n"
    );
    let shelf = format!(
        "class [[Service]] ShelfService {{\npublic:\n    BehaviorContext behaviors;\n{opening}}};\n"
    );
    PageProject::write(
        root.path(),
        &[
            (
                "client/models/CatalogSettings.hpp",
                "struct [[Settings({\"path\":\"catalog\"})]] CatalogSettings {\n    [[Min(1)]] [[Max(10)]] int size = 2;\n};\n",
            ),
            (
                "client/setups/CatalogSetup.hpp",
                "class [[Setup, WhenProfile(\"test\"), WhenSetting({\"name\":\"cache.enabled\",\"havingValue\":\"true\",\"matchIfMissing\":false})]] CatalogSetup {\npublic:\n    static int& configured() {\n        static int count = 0;\n        return count;\n    }\n\n    static BehaviorAdapters configure(const BehaviorExecution&) {\n        configured() += 1;\n        return {};\n    }\n};\n",
            ),
            ("client/services/CatalogService.hpp", catalog.as_str()),
            ("client/services/ShelfService.hpp", shelf.as_str()),
        ],
    );
    let services = [("catalog", "CatalogService"), ("shelf", "ShelfService")];
    let answers = PageProject::answers(
        root.path(),
        &services,
        &[
            PageProject::init("catalog", 1, &json!({})),
            PageProject::call("catalog", 1, "open", &json!([[], "true"])),
            PageProject::call("catalog", 1, "open", &json!([["test"], "false"])),
            PageProject::call("catalog", 1, "open", &json!([["test"], "true"])),
            PageProject::call("catalog", 1, "size", &json!([])),
            PageProject::init("shelf", 2, &json!({})),
            PageProject::call("shelf", 2, "open", &json!([["test"], "true"])),
            PageProject::call("catalog", 1, "configured", &json!([])),
        ],
    );
    let values: Vec<Value> = answers
        .iter()
        .map(|answer| answer["value"].clone())
        .collect();
    assert_eq!(
        values[1..5],
        [
            json!("inactive-configuration"),
            json!("inactive-configuration"),
            json!("open"),
            json!(7)
        ],
        "{answers:?}"
    );
    assert_eq!(values[6..8], [json!("open"), json!(1)], "{answers:?}");
}

#[test]
fn a_socket_client_sends_through_the_page_and_reports_its_code() {
    if !PageProject::has_compiler() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    PageProject::write(
        root.path(),
        &[
            (
                "client/models/ChatMessage.hpp",
                "#include <string>\nstruct ChatMessage {\n    std::string text;\n};\n",
            ),
            (
                "client/remotes/ChatClient.hpp",
                "class [[HTTPClient(\"/chat\")]] ChatClient {\npublic:\n    [[SocketRequest]] void receive(const ChatMessage& message);\n};\n",
            ),
            (
                "client/services/ChatService.hpp",
                "class [[Service]] ChatService {\npublic:\n    [[Needs]] ChatClient& chat;\n    Task<void> say(std::string text) { co_await chat.send(ChatMessage{text}); }\n    Task<void> sayTooMuch() { co_await chat.send(ChatMessage{std::string(393206, 'x')}); }\n};\n",
            ),
        ],
    );
    let owner = PageProject::owner(1);
    let lines = [
        PageProject::init("chat", 1, &json!({})).to_string(),
        PageProject::call("chat", 1, "say", &json!(["hi"])).to_string(),
        String::from("notes"),
        String::from("settle 1 {\"value\":null}"),
        PageProject::call("chat", 1, "say", &json!(["again"])).to_string(),
        String::from("settle 2 {\"error\":{\"code\":\"HTTP_NETWORK\"}}"),
        PageProject::call("chat", 1, "sayTooMuch", &json!([])).to_string(),
        String::from("notes"),
    ];
    let answers = PageProject::answered_lines(root.path(), &[("chat", "ChatService")], &lines);
    assert_eq!(
        answers[0]["value"]["streams"],
        json!([{"client": "ChatClient", "path": "/chat", "event": "ChatMessage", "socket": true, "models": {"ChatMessage": {"open": false, "fields": {"text": "!string"}}}}]),
        "{answers:?}"
    );
    assert_eq!(answers[1]["task"], 1, "{answers:?}");
    assert_eq!(
        answers[2],
        json!([format!(
            "socket 1 {owner} {{\"client\":\"ChatClient\",\"message\":{{\"text\":\"hi\"}}}}"
        )]),
        "{answers:?}"
    );
    let notes = answers[5].as_array().expect("notes");
    assert_eq!(notes[0], "done 1 {\"value\":null}", "{answers:?}");
    assert!(
        notes[1]
            .as_str()
            .is_some_and(|note| note.starts_with("socket 2 ")),
        "{answers:?}"
    );
    assert_eq!(
        notes[2],
        "done 2 {\"error\":\"The socket message was not sent.\",\"code\":\"HTTP_NETWORK\"}",
        "{answers:?}"
    );
    assert_eq!(
        notes[3],
        "done 3 {\"error\":\"A socket message is JSON of at most 393216 bytes. Send less data in one message.\",\"code\":\"HTTP_BODY\"}",
        "{answers:?}"
    );
}

#[test]
fn a_client_uses_its_setup_adapter_and_cached_tasks_ask_the_page_once() {
    if !PageProject::has_compiler() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    PageProject::write(
        root.path(),
        &[
            (
                "client/models/Greeting.hpp",
                "#include <string>\nstruct Greeting {\n    std::string message;\n};\n",
            ),
            (
                "client/remotes/GreetingClient.hpp",
                "class [[HTTPClient(\"/api\"), CacheSettings({\"name\":\"greetings\",\"ttlMs\":60000,\"maxBytes\":4096,\"maxEntries\":8})]] GreetingClient {\npublic:\n    [[Cached]] [[GetRequest(\"/greeting\")]] Task<Greeting> read();\n    [[ClearCache({\"method\":\"read\"})]] [[PostRequest(\"/clear\")]] Task<Greeting> clear();\n};\n",
            ),
            (
                "client/remotes/OverrideClient.hpp",
                "class [[HTTPClient(\"/api\")]] OverrideClient {\npublic:\n    [[GetRequest(\"/never\")]] Task<Greeting> read();\n};\n",
            ),
            (
                "client/setups/GreetingSetup.hpp",
                "class [[Setup]] GreetingSetup {\npublic:\n    static BehaviorAdapters configure(const BehaviorExecution&) {\n        return {};\n    }\n};\n",
            ),
            (
                "client/setups/OverrideSetup.hpp",
                "class [[Setup]] OverrideSetup {\npublic:\n    static BehaviorAdapters configure(const BehaviorExecution& execution) {\n        BehaviorAdapters adapters;\n        std::string partition = execution.partition;\n        adapters.http[\"override\"] = [partition](const tachyon::http::HttpRequestMessage& request) {\n            tachyon::json::JsonObject answer;\n            answer[\"message\"] = \"Custom adapter wins for \" + request.requestUri + \" in \" + partition;\n            return tachyon::json::JsonNode(answer);\n        };\n        return adapters;\n    }\n};\n",
            ),
            (
                "client/services/GreetingService.hpp",
                "class [[Service, CacheSettings({\"name\":\"doubles\",\"ttlMs\":60000,\"maxBytes\":4096,\"maxEntries\":8})]] GreetingService {\npublic:\n    [[Needs]] GreetingClient& greetingClient;\n    [[Needs]] OverrideClient& overrideClient;\n    std::string message;\n    std::string custom;\n    int attempts = 0;\n    int doublings = 0;\n\n    Task<void> ask() {\n        Greeting greeting = co_await greetingClient.read();\n        message = greeting.message;\n    }\n\n    Task<void> clear() {\n        co_await greetingClient.clear();\n    }\n\n    Task<void> askCustom() {\n        Greeting greeting = co_await overrideClient.read();\n        custom = greeting.message;\n    }\n\n    [[Retry({\"maxRetries\":3})]] Task<int> steady() {\n        attempts += 1;\n        if (attempts < 3) {\n            throw std::runtime_error(\"not yet\");\n        }\n        co_return attempts;\n    }\n\n    [[Cached]] Task<int> doubled([[CacheKey]] int value) {\n        doublings += 1;\n        co_return value * 2 + doublings;\n    }\n};\n",
            ),
        ],
    );
    let lines = [
        PageProject::init("greeting", 1, &json!({})).to_string(),
        PageProject::call("greeting", 1, "ask", &json!([])).to_string(),
        String::from("notes"),
        String::from("settle 1 {\"value\":{\"message\":\"Hello from Yon\"}}"),
        PageProject::call("greeting", 1, "ask", &json!([])).to_string(),
        PageProject::call("greeting", 1, "clear", &json!([])).to_string(),
        String::from("settle 2 {\"value\":{\"message\":\"cleared\"}}"),
        PageProject::call("greeting", 1, "ask", &json!([])).to_string(),
        String::from("notes"),
        String::from("settle 3 {\"value\":{\"message\":\"Hello again\"}}"),
        PageProject::call("greeting", 1, "askCustom", &json!([])).to_string(),
        PageProject::call("greeting", 1, "steady", &json!([])).to_string(),
        PageProject::call("greeting", 1, "doubled", &json!([2])).to_string(),
        PageProject::call("greeting", 1, "doubled", &json!([2])).to_string(),
        PageProject::get("greeting", 1, "message").to_string(),
        PageProject::get("greeting", 1, "custom").to_string(),
        String::from("notes"),
    ];
    let answers =
        PageProject::answered_lines(root.path(), &[("greeting", "GreetingService")], &lines);
    let first = PageProject::sent_requests(&PageProject::text_notes(&answers[2]));
    let sent = &first[0];
    assert_eq!(sent["path"], "/api/greeting", "{answers:?}");
    assert_eq!(
        [&sent["publicRead"], &sent["revalidate"]],
        [&json!(true), &json!(false)],
        "{answers:?}"
    );
    let middle = PageProject::text_notes(&answers[6]);
    assert!(middle.contains(&"done 1 {\"value\":null}"), "{middle:?}");
    assert!(middle.contains(&"done 2 {\"value\":null}"), "{middle:?}");
    let requests = PageProject::sent_requests(&middle);
    assert_eq!(requests.len(), 2, "{middle:?}");
    assert_eq!(
        [&requests[0]["path"], &requests[0]["publicRead"]],
        [&json!("/api/clear"), &json!(false)],
        "{middle:?}"
    );
    assert_eq!(
        [&requests[1]["path"], &requests[1]["revalidate"]],
        [&json!("/api/greeting"), &json!(true)],
        "{middle:?}"
    );
    assert_eq!(answers[11]["value"], "Hello again", "{answers:?}");
    assert_eq!(
        answers[12]["value"], "Custom adapter wins for /api/never in override",
        "{answers:?}"
    );
    let last = PageProject::text_notes(&answers[13]);
    assert!(PageProject::sent_requests(&last).is_empty(), "{last:?}");
    assert!(last.contains(&"done 6 {\"value\":3}"), "{last:?}");
    assert!(last.contains(&"done 7 {\"value\":5}"), "{last:?}");
    assert!(last.contains(&"done 8 {\"value\":5}"), "{last:?}");
}

#[test]
fn a_store_uses_the_entity_adapter_of_its_setup() {
    if !PageProject::has_compiler() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    PageProject::write(
        root.path(),
        &[
            (
                "client/entities/LedgerEntity.hpp",
                "struct [[Entity({\"adapter\":\"ledger\"}), Table(\"entries\")]] LedgerEntity {\n    [[Id]] std::string id;\n    int amount = 0;\n};\n",
            ),
            (
                "client/stores/LedgerStore.hpp",
                "class [[Store(LedgerEntity, {\"fields\":[\"id\",\"amount\"],\"defaultSize\":5,\"maxSize\":10})]] LedgerStore : public tachyon::Repository<LedgerEntity, std::string> {\npublic:\n    std::vector<LedgerEntity> findByAmount(int amount);\n};\n",
            ),
            (
                "client/setups/LedgerSetup.hpp",
                "class [[Setup]] LedgerSetup {\npublic:\n    static std::string& log() {\n        static std::string text;\n        return text;\n    }\n\n    static bool& refusing() {\n        static bool refused = false;\n        return refused;\n    }\n\n    static BehaviorAdapters configure(const BehaviorExecution&) {\n        BehaviorAdapters adapters;\n        adapters.entities[\"ledger\"] = [](const tachyon::json::JsonNode& command, const BehaviorExecution& execution) -> tachyon::json::JsonNode {\n            static std::map<std::string, tachyon::json::JsonNode> rows;\n            std::string operation = command[\"operation\"].getValue<std::string>();\n            log() += operation + \"@\" + execution.partition + \";\";\n            if (operation == \"transaction\") {\n                log() += command[\"action\"].getValue<std::string>() + \";\";\n                return tachyon::json::JsonNode(std::string(\"t1\"));\n            }\n            if (operation == \"save\") {\n                rows[command[\"value\"][\"id\"].getValue<std::string>()] = command[\"value\"];\n                return command[\"value\"];\n            }\n            tachyon::json::JsonArray found;\n            std::string wanted = command[\"query\"][\"where\"][std::size_t{0}][\"value\"].toJsonString();\n            for (const auto& [id, row] : rows) {\n                if (row[\"amount\"].toJsonString() == wanted) {\n                    found.add(row);\n                }\n            }\n            return found;\n        };\n        adapters.authorizeEntity = [](const tachyon::json::JsonNode&, const BehaviorExecution&) {\n            return !refusing();\n        };\n        return adapters;\n    }\n};\n",
            ),
            (
                "client/services/LedgerService.hpp",
                "class [[Service]] LedgerService {\npublic:\n    [[Needs]] LedgerStore& ledger;\n    int add(std::string id, int amount) { return ledger.save(LedgerEntity{id, amount}).amount; }\n    int matching(int amount) { return static_cast<int>(ledger.findByAmount(amount).size()); }\n    void refuse(bool refused) { LedgerSetup::refusing() = refused; }\n    [[AllOrNothing({\"adapter\":\"ledger\"})]] int undone(std::string id) {\n        ledger.save(LedgerEntity{id, 1});\n        throw std::runtime_error(\"undone\");\n    }\n    std::string log() { return LedgerSetup::log(); }\n};\n",
            ),
        ],
    );
    let answers = PageProject::answers(
        root.path(),
        &[("ledger", "LedgerService")],
        &[
            PageProject::init("ledger", 1, &json!({})),
            PageProject::call("ledger", 1, "add", &json!(["a", 5])),
            PageProject::call("ledger", 1, "add", &json!(["b", 5])),
            PageProject::call("ledger", 1, "add", &json!(["c", 7])),
            PageProject::call("ledger", 1, "matching", &json!([5])),
            PageProject::call("ledger", 1, "refuse", &json!([true])),
            PageProject::call("ledger", 1, "matching", &json!([5])),
            PageProject::call("ledger", 1, "undone", &json!(["d"])),
            PageProject::call("ledger", 1, "log", &json!([])),
        ],
    );
    let values: Vec<Value> = answers
        .iter()
        .map(|answer| answer["value"].clone())
        .collect();
    assert_eq!(
        values[1..5],
        [json!(5), json!(5), json!(7), json!(2)],
        "{answers:?}"
    );
    assert_eq!(answers[6]["code"], "unauthorized", "{answers:?}");
    assert!(answers[7].get("value").is_none(), "{answers:?}");
    assert_eq!(
        values[8],
        "save@ledger;save@ledger;save@ledger;query@ledger;transaction@ledger;begin;save@ledger;transaction@ledger;rollback;",
        "{answers:?}"
    );
}
