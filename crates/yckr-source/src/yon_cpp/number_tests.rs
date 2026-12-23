use super::role_tests::Roles;
use crate::tac_cpp::CppPrelude;

struct NumberProgram;

impl NumberProgram {
    const TEXT: &'static str = r#"
using yckr::json::JsonNode;

template <typename T>
std::string readAs(const char* text) {
    try {
        return JsonNode(JsonNode::parse(text).getValue<T>()).toJsonString();
    } catch (const yckr::json::JsonException&) {
        return "refused";
    }
}

int main() {
    yckr::json::JsonObject answer;
    answer["above 2^53"] = readAs<std::uint64_t>("9007199254740993");
    answer["most unsigned"] = readAs<std::uint64_t>("18446744073709551615");
    answer["past unsigned"] = readAs<std::uint64_t>("18446744073709551616");
    answer["unsigned below zero"] = readAs<std::uint64_t>("-1");
    answer["most signed"] = readAs<std::int64_t>("9223372036854775807");
    answer["past signed"] = readAs<std::int64_t>("9223372036854775808");
    answer["least signed"] = readAs<std::int64_t>("-9223372036854775808");
    answer["below signed"] = readAs<std::int64_t>("-9223372036854775809");
    answer["least byte"] = readAs<std::int8_t>("-128");
    answer["below byte"] = readAs<std::int8_t>("-129");
    answer["past byte"] = readAs<std::uint8_t>("256");
    answer["written as a decimal"] = readAs<int>("5.0");
    answer["fraction"] = readAs<int>("5.5");
    answer["float"] = readAs<double>("1.5");
    answer["whole as float"] = readAs<double>("3");
    answer["unread"] = JsonNode::parse("[9007199254740993,-9007199254740993,1.5,-0]").toJsonString();
    answer["same"] = JsonNode::parse("5") == JsonNode::parse("5.0");
    answer["different"] = JsonNode::parse("9007199254740993") == JsonNode::parse("9007199254740992");
    std::cout << answer.toJsonString();
}
"#;
}

#[test]
fn a_whole_number_keeps_every_digit_or_is_refused() {
    if !Roles::compiler_available() {
        eprintln!("skipping: clang++ is not installed");
        return;
    }
    let program = format!(
        "#include <iostream>\n{}{}",
        CppPrelude::yon(),
        NumberProgram::TEXT
    );
    let (answer, _) = Roles::run(&program, "");
    assert_eq!(
        answer,
        serde_json::json!({
            "above 2^53": "9007199254740993",
            "most unsigned": "18446744073709551615",
            "past unsigned": "refused",
            "unsigned below zero": "refused",
            "most signed": "9223372036854775807",
            "past signed": "refused",
            "least signed": "-9223372036854775808",
            "below signed": "refused",
            "least byte": "-128",
            "below byte": "refused",
            "past byte": "refused",
            "written as a decimal": "5",
            "fraction": "refused",
            "float": "1.5",
            "whole as float": "3",
            "unread": "[9007199254740993,-9007199254740993,1.5,-0]",
            "same": true,
            "different": false,
        })
    );
}
