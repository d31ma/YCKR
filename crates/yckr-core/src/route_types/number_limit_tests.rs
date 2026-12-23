use super::{ModelTable, NumberLimit, RouteTypes, Shape};
use crate::plan::{ParameterSource, RouteParameter};
use serde_json::{Value, json};

struct Edge {
    name: &'static str,
    least: Value,
    most: Value,
    below: Value,
    above: Value,
}

impl Edge {
    fn signed(name: &'static str, most: i64) -> Self {
        Self {
            name,
            least: json!(-most - 1),
            most: json!(most),
            below: json!(-most - 2),
            above: json!(most + 1),
        }
    }

    fn unsigned(name: &'static str, most: u64) -> Self {
        Self {
            name,
            least: json!(0),
            most: json!(most),
            below: json!(-1),
            above: json!(most + 1),
        }
    }

    fn widest_signed(name: &'static str) -> Self {
        Self {
            name,
            least: json!(i64::MIN),
            most: json!(i64::MAX),
            below: json!(1_u64 << 63),
            above: json!(u64::MAX),
        }
    }

    fn widest_unsigned(name: &'static str) -> Self {
        Self {
            name,
            least: json!(0),
            most: json!(u64::MAX),
            below: json!(-1),
            above: json!(i64::MIN),
        }
    }

    fn refusal(&self, path: &str) -> Result<(), String> {
        Err(format!(
            "'{path}' must be a whole number from {} to {}",
            self.least, self.most
        ))
    }
}

struct Language {
    extension: &'static str,
    model: &'static str,
    plain: Vec<Edge>,
    optional: &'static str,
    list: &'static str,
}

impl Language {
    fn table(&self) -> ModelTable {
        let mut source = self.model.to_owned();
        for (index, edge) in self.plain.iter().enumerate() {
            source = source.replace(&format!("TYPE{index};"), edge.name);
        }
        source = source
            .replace("OPTIONAL;", self.optional)
            .replace("LIST;", self.list);
        table(self.extension, &source)
    }

    fn check(&self, field: &str, value: &Value) -> Result<(), String> {
        self.table()
            .check(&sizes(), &json!({ field: value }), "body")
    }
}

fn sizes() -> Shape {
    Shape::Model(String::from("Sizes"))
}

fn table(extension: &str, source: &str) -> ModelTable {
    let path = format!("server/models/Sizes.{extension}");
    let table = ModelTable::from_files(&[(path, source.to_owned())]);
    assert!(table.is_record("Sizes"), "{extension}: {source}");
    table
}

fn whole_widths(names: [&'static str; 8]) -> Vec<Edge> {
    let mut edges = signed_widths([names[0], names[1], names[2], names[3]]);
    edges.extend([
        Edge::unsigned(names[4], u64::from(u8::MAX)),
        Edge::unsigned(names[5], u64::from(u16::MAX)),
        Edge::unsigned(names[6], u64::from(u32::MAX)),
        Edge::widest_unsigned(names[7]),
    ]);
    edges
}

fn signed_widths(names: [&'static str; 4]) -> Vec<Edge> {
    vec![
        Edge::signed(names[0], i64::from(i8::MAX)),
        Edge::signed(names[1], i64::from(i16::MAX)),
        Edge::signed(names[2], i64::from(i32::MAX)),
        Edge::widest_signed(names[3]),
    ]
}

fn assert_every_width_is_kept(language: &Language) {
    let fields = ["f0", "f1", "f2", "f3", "f4", "f5", "f6", "f7"];
    for (field, edge) in fields.iter().zip(&language.plain) {
        let label = format!("{} {}", language.extension, edge.name);
        assert_eq!(language.check(field, &edge.least), Ok(()), "{label}");
        assert_eq!(language.check(field, &edge.most), Ok(()), "{label}");
        let refusal = edge.refusal(&format!("body.{field}"));
        assert_eq!(language.check(field, &edge.below), refusal, "{label}");
        assert_eq!(language.check(field, &edge.above), refusal, "{label}");
    }
}

fn assert_optional_and_list_are_kept(language: &Language, edge: &Edge) {
    let label = language.extension;
    assert_eq!(language.check("maybe", &Value::Null), Ok(()), "{label}");
    assert_eq!(language.check("maybe", &edge.most), Ok(()), "{label}");
    assert_eq!(
        language.check("maybe", &edge.above),
        edge.refusal("body.maybe"),
        "{label}"
    );
    assert_eq!(
        language.check("many", &json!([edge.least, edge.most])),
        Ok(()),
        "{label}"
    );
    assert_eq!(
        language.check("many", &json!([1, edge.below])),
        edge.refusal("body.many[1]"),
        "{label}"
    );
}

#[test]
fn rust_fields_keep_their_width() {
    let language = Language {
        extension: "rs",
        model: "pub struct Sizes {\n    pub f0: Option<TYPE0;>,\n    pub f1: Option<TYPE1;>,\n    pub f2: Option<TYPE2;>,\n    pub f3: Option<TYPE3;>,\n    pub f4: Option<TYPE4;>,\n    pub f5: Option<TYPE5;>,\n    pub f6: Option<TYPE6;>,\n    pub f7: Option<TYPE7;>,\n    pub maybe: OPTIONAL;,\n    pub many: Option<LIST;>,\n}\n",
        plain: whole_widths(["i8", "i16", "i32", "i64", "u8", "u16", "u32", "u64"]),
        optional: "Option<u8>",
        list: "Vec<u8>",
    };
    assert_every_width_is_kept(&language);
    assert_optional_and_list_are_kept(&language, &Edge::unsigned("u8", 255));
}

#[test]
fn a_plain_rust_field_and_the_pointer_wide_types_keep_their_width() {
    let table = table(
        "rs",
        "pub struct Sizes {\n    pub count: usize,\n    pub step: isize,\n}\n",
    );
    let check = |count: Value, step: Value| {
        table.check(&sizes(), &json!({"count": count, "step": step}), "body")
    };
    assert_eq!(check(json!(u64::MAX), json!(i64::MIN)), Ok(()));
    assert_eq!(
        check(json!(-1), json!(0)),
        Edge::widest_unsigned("usize").refusal("body.count")
    );
    assert_eq!(
        check(json!(0), json!(u64::MAX)),
        Edge::widest_signed("isize").refusal("body.step")
    );
}

#[test]
fn go_fields_keep_their_width() {
    let language = Language {
        extension: "go",
        model: "package models\n\ntype Sizes struct {\n\tF0 *TYPE0; `json:\"f0\"`\n\tF1 *TYPE1; `json:\"f1\"`\n\tF2 *TYPE2; `json:\"f2\"`\n\tF3 *TYPE3; `json:\"f3\"`\n\tF4 *TYPE4; `json:\"f4\"`\n\tF5 *TYPE5; `json:\"f5\"`\n\tF6 *TYPE6; `json:\"f6\"`\n\tF7 *TYPE7; `json:\"f7\"`\n\tMaybe OPTIONAL; `json:\"maybe\"`\n\tMany LIST; `json:\"many,omitempty\"`\n}\n",
        plain: whole_widths([
            "int8", "int16", "int32", "int64", "uint8", "uint16", "uint32", "uint64",
        ]),
        optional: "*uint16",
        list: "[]uint16",
    };
    assert_every_width_is_kept(&language);
    assert_optional_and_list_are_kept(&language, &Edge::unsigned("uint16", 65_535));
}

#[test]
fn java_fields_keep_their_width() {
    for names in [
        ["byte", "short", "int", "long"],
        ["Byte", "Short", "Integer", "Long"],
    ] {
        let language = Language {
            extension: "java",
            model: "public record Sizes(Optional<TYPE0;> f0, Optional<TYPE1;> f1, Optional<TYPE2;> f2, Optional<TYPE3;> f3, OPTIONAL; maybe, Optional<LIST;> many) {}\n",
            plain: signed_widths(names),
            optional: "Optional<Short>",
            list: "List<Short>",
        };
        assert_every_width_is_kept(&language);
        assert_optional_and_list_are_kept(&language, &Edge::signed("Short", 32_767));
    }
}

#[test]
fn groovy_fields_keep_their_width() {
    let table = table(
        "groovy",
        "class Sizes {\n    byte tiny\n    int medium\n}\n",
    );
    let value = json!({"tiny": 300, "medium": 1});
    assert_eq!(
        table.check(&sizes(), &value, "body"),
        Edge::signed("byte", 127).refusal("body.tiny")
    );
}

#[test]
fn kotlin_fields_keep_their_width() {
    let language = Language {
        extension: "kt",
        model: "data class Sizes(val f0: TYPE0;?, val f1: TYPE1;?, val f2: TYPE2;?, val f3: TYPE3;?, val maybe: OPTIONAL;, val many: LIST;?)\n",
        plain: signed_widths(["Byte", "Short", "Int", "Long"]),
        optional: "Int?",
        list: "List<Int>",
    };
    assert_every_width_is_kept(&language);
    assert_optional_and_list_are_kept(&language, &Edge::signed("Int", i64::from(i32::MAX)));
}

#[test]
fn csharp_fields_keep_their_width() {
    let language = Language {
        extension: "cs",
        model: "public record Sizes(TYPE0;? f0, TYPE1;? f1, TYPE2;? f2, TYPE3;? f3, TYPE4;? f4, TYPE5;? f5, TYPE6;? f6, TYPE7;? f7, OPTIONAL; maybe, LIST;? many);\n",
        plain: whole_widths([
            "sbyte", "short", "int", "long", "byte", "ushort", "uint", "ulong",
        ]),
        optional: "uint?",
        list: "List<uint>",
    };
    assert_every_width_is_kept(&language);
    assert_optional_and_list_are_kept(&language, &Edge::unsigned("uint", u64::from(u32::MAX)));
}

#[test]
fn fsharp_fields_keep_their_width() {
    let table = table(
        "fs",
        "namespace App\n\ntype Sizes =\n    { tiny: byte\n      large: uint64\n      maybe: uint16 option }\n",
    );
    for (value, refusal) in [
        (
            json!({"tiny": 256, "large": 1}),
            Edge::unsigned("byte", 255).refusal("body.tiny"),
        ),
        (
            json!({"tiny": 1, "large": -1}),
            Edge::widest_unsigned("uint64").refusal("body.large"),
        ),
        (
            json!({"tiny": 1, "large": 1, "maybe": 65_536}),
            Edge::unsigned("uint16", 65_535).refusal("body.maybe"),
        ),
    ] {
        assert_eq!(table.check(&sizes(), &value, "body"), refusal);
    }
}

#[test]
fn cpp_fields_keep_their_width() {
    let language = Language {
        extension: "hpp",
        model: "#pragma once\n\nclass Sizes {\npublic:\n    std::optional<TYPE0;> f0;\n    std::optional<TYPE1;> f1;\n    std::optional<TYPE2;> f2;\n    std::optional<TYPE3;> f3;\n    std::optional<TYPE4;> f4;\n    std::optional<TYPE5;> f5;\n    std::optional<TYPE6;> f6;\n    std::optional<TYPE7;> f7;\n    OPTIONAL; maybe;\n    std::optional<LIST;> many;\n};\n",
        plain: whole_widths([
            "std::int8_t",
            "std::int16_t",
            "std::int32_t",
            "std::int64_t",
            "std::uint8_t",
            "std::uint16_t",
            "std::uint32_t",
            "std::uint64_t",
        ]),
        optional: "std::optional<unsigned int>",
        list: "std::vector<unsigned int>",
    };
    assert_every_width_is_kept(&language);
    assert_optional_and_list_are_kept(&language, &Edge::unsigned("", u64::from(u32::MAX)));
}

#[test]
fn languages_with_one_whole_number_of_64_bits_refuse_a_larger_one() {
    for (extension, source) in [
        (
            "php",
            "<?php\nfinal class Sizes {\n    public function __construct(public int $count) {}\n}\n",
        ),
        (
            "dart",
            "class Sizes {\n  final int count;\n  Sizes(this.count);\n}\n",
        ),
        (
            "lua",
            "---@class Sizes\n---@field count integer\nSizes = {}\n",
        ),
    ] {
        let table = table(extension, source);
        let check = |count: Value| table.check(&sizes(), &json!({ "count": count }), "body");
        assert_eq!(check(json!(i64::MAX)), Ok(()), "{extension}");
        assert_eq!(
            check(json!(1_u64 << 63)),
            Edge::widest_signed("int").refusal("body.count"),
            "{extension}"
        );
    }
}

#[test]
fn a_nested_model_and_a_list_of_models_name_the_exact_place() {
    let table = table(
        "rs",
        "pub struct Part {\n    pub level: u8,\n}\npub struct Sizes {\n    pub part: Part,\n    pub parts: Vec<Part>,\n    pub grid: Vec<Vec<i8>>,\n}\n",
    );
    for (value, refusal) in [
        (
            json!({"part": {"level": 256}, "parts": [], "grid": []}),
            Edge::unsigned("u8", 255).refusal("body.part.level"),
        ),
        (
            json!({"part": {"level": 1}, "parts": [{"level": 1}, {"level": -1}], "grid": []}),
            Edge::unsigned("u8", 255).refusal("body.parts[1].level"),
        ),
        (
            json!({"part": {"level": 1}, "parts": [], "grid": [[1], [2, -129]]}),
            Edge::signed("i8", 127).refusal("body.grid[1][1]"),
        ),
    ] {
        assert_eq!(table.check(&sizes(), &value, "body"), refusal);
    }
}

#[test]
fn a_named_number_type_keeps_its_width() {
    for (extension, source) in [
        (
            "rs",
            "pub type Small = u8;\npub struct Sizes {\n    pub size: Small,\n}\n",
        ),
        (
            "go",
            "package models\n\ntype Small uint8\n\ntype Sizes struct {\n\tSize Small `json:\"size\"`\n}\n",
        ),
        (
            "go",
            "package models\n\ntype Small = uint8\n\ntype Sizes struct {\n\tSize Small `json:\"size\"`\n}\n",
        ),
    ] {
        let table = table(extension, source);
        assert_eq!(table.check(&sizes(), &json!({"size": 255}), "body"), Ok(()));
        assert_eq!(
            table.check(&sizes(), &json!({"size": 256}), "body"),
            Edge::unsigned("u8", 255).refusal("body.size"),
            "{extension}"
        );
    }
    let kotlin = table(
        "kt",
        "typealias Small = Byte\n\ndata class Sizes(val size: Small)\n",
    );
    assert_eq!(
        kotlin.check(&sizes(), &json!({"size": 128}), "body"),
        Edge::signed("Byte", 127).refusal("body.size")
    );
}

fn count_of(table: &ModelTable, text: &str) -> Result<(), String> {
    let value: Value = serde_json::from_str(&format!("{{\"count\":{text}}}")).expect(text);
    table.check(&sizes(), &value, "body")
}

#[test]
fn a_decimal_is_not_a_whole_number() {
    let table = table("rs", "pub struct Sizes {\n    pub count: u64,\n}\n");
    for text in ["1.5", "1.0", "1e3", "-0.5"] {
        assert_eq!(
            count_of(&table, text),
            Err(String::from("'body.count' must be a whole number")),
            "{text}"
        );
    }
}

#[test]
fn a_whole_number_past_64_bits_is_refused_with_the_range_of_its_type() {
    let table = table("rs", "pub struct Sizes {\n    pub count: u64,\n}\n");
    for text in [
        "18446744073709551616",
        "-9223372036854775809",
        "123456789012345678901234567890",
    ] {
        assert_eq!(
            count_of(&table, text),
            Edge::widest_unsigned("u64").refusal("body.count"),
            "{text}"
        );
    }
}

#[test]
fn a_whole_number_that_javascript_cannot_hold_exactly_is_refused() {
    for (extension, source) in [
        ("ts", "export interface Sizes { count: bigint }\n"),
        ("ts", "export interface Sizes { count: integer }\n"),
        (
            "ts",
            "export type Small = integer;\nexport interface Sizes { count: Small }\n",
        ),
        (
            "js",
            "/**\n * @typedef {Object} Sizes\n * @property {integer} count\n */\n",
        ),
        (
            "js",
            "/** @typedef {bigint} Small */\n/**\n * @typedef {Object} Sizes\n * @property {Small} count\n */\n",
        ),
    ] {
        let table = table(extension, source);
        assert_eq!(count_of(&table, "9007199254740991"), Ok(()), "{source}");
        assert_eq!(count_of(&table, "-9007199254740991"), Ok(()), "{source}");
        let refusal = Err(String::from(
            "'body.count' must be a whole number from -9007199254740991 to 9007199254740991",
        ));
        assert_eq!(count_of(&table, "9007199254740993"), refusal, "{source}");
        assert_eq!(count_of(&table, "-9007199254740993"), refusal, "{source}");
    }
}

#[test]
fn a_documented_model_keeps_the_width_of_its_numbers() {
    let mut table = ModelTable::default();
    table.add_documented(
        "/** @typedef {integer} Small */\n/**\n * @typedef {Object} Sizes\n * @property {Small} count\n */\n",
    );
    assert_eq!(count_of(&table, "1"), Ok(()));
    assert!(count_of(&table, "9007199254740993").is_err());
}

#[test]
fn a_language_with_whole_numbers_of_any_size_takes_every_json_whole_number() {
    for (extension, source) in [
        ("py", "class Sizes:\n    count: int\n"),
        (
            "rb",
            "class Sizes\n  # @return [Integer]\n  attr_reader :count\nend\n",
        ),
    ] {
        let table = table(extension, source);
        assert_eq!(count_of(&table, "18446744073709551615"), Ok(()), "{source}");
        assert_eq!(count_of(&table, "-9223372036854775808"), Ok(()), "{source}");
    }
}

#[test]
fn a_whole_number_above_2_to_the_53_keeps_every_digit() {
    let table = table("rs", "pub struct Sizes {\n    pub count: u64,\n}\n");
    let value: Value = serde_json::from_str("{\"count\":9007199254740993}").expect("JSON");
    assert_eq!(table.check(&sizes(), &value, "body"), Ok(()));
    assert_eq!(value["count"].to_string(), "9007199254740993");
}

#[test]
fn a_number_past_the_32_bit_float_is_refused() {
    for (extension, source) in [
        ("rs", "pub struct Sizes {\n    pub ratio: f32,\n}\n"),
        (
            "go",
            "package models\n\ntype Sizes struct {\n\tRatio float32 `json:\"ratio\"`\n}\n",
        ),
        ("java", "public record Sizes(float ratio) {}\n"),
        ("groovy", "class Sizes {\n    float ratio\n}\n"),
        ("kt", "data class Sizes(val ratio: Float)\n"),
        ("cs", "public record Sizes(float ratio);\n"),
        (
            "fs",
            "namespace App\n\ntype Sizes =\n    { ratio: float32 }\n",
        ),
        (
            "hpp",
            "#pragma once\n\nclass Sizes {\npublic:\n    float ratio;\n};\n",
        ),
    ] {
        let table = table(extension, source);
        let check = |ratio: f64| table.check(&sizes(), &json!({ "ratio": ratio }), "body");
        assert_eq!(check(3.402_823_5e38), Ok(()), "{extension}");
        assert_eq!(check(-1.5), Ok(()), "{extension}");
        let refusal = Err(String::from(
            "'body.ratio' must be a number from -3.4028235e38 to 3.4028235e38",
        ));
        assert_eq!(check(1e39), refusal, "{extension}");
        assert_eq!(check(-1e39), refusal, "{extension}");
    }
}

#[test]
fn a_64_bit_float_takes_every_json_number() {
    for (extension, source) in [
        ("rs", "pub struct Sizes {\n    pub ratio: f64,\n}\n"),
        ("py", "class Sizes:\n    ratio: float\n"),
        ("ts", "export interface Sizes { ratio: number }\n"),
        (
            "fs",
            "namespace App\n\ntype Sizes =\n    { ratio: float }\n",
        ),
    ] {
        let table = table(extension, source);
        for ratio in [json!(1e39), json!(1e308), json!(9_007_199_254_740_993_u64)] {
            let value = json!({ "ratio": ratio });
            assert_eq!(table.check(&sizes(), &value, "body"), Ok(()), "{extension}");
        }
    }
}

#[test]
fn a_body_that_is_a_number_or_a_list_of_numbers_keeps_its_width() {
    let table = ModelTable::default();
    let byte = NumberLimit::of("rs", "u8");
    assert_eq!(
        table.check_limited(&Shape::Integer, byte, &json!(256), "body"),
        Edge::unsigned("u8", 255).refusal("body")
    );
    let list = Shape::List(Box::new(Shape::Integer));
    let bytes = NumberLimit::of("rs", "Vec<u8>");
    assert_eq!(
        table.check_limited(&list, bytes, &json!([1, -1]), "body"),
        Edge::unsigned("u8", 255).refusal("body[1]")
    );
    assert_eq!(
        table.check_limited(&list, bytes, &json!([0, 255]), "body"),
        Ok(())
    );
}

#[test]
fn the_written_type_of_a_javascript_parameter_comes_from_its_documentation() {
    let parameter = RouteParameter {
        source: ParameterSource::Body,
        name: String::from("count"),
        code_name: String::from("count"),
        type_text: String::from("u8"),
        shape: Shape::Integer,
    };
    let documentation = "* @param {integer} count";
    assert_eq!(
        RouteTypes::written_type("js", documentation, &parameter),
        "integer"
    );
    assert_eq!(
        RouteTypes::written_type("rs", documentation, &parameter),
        "u8"
    );
}
