use super::WorkerJobStart;
use std::path::Path;

struct Workers;

impl Workers {
    const EVERY: [(&'static str, &'static str); 24] = [
        (
            "go",
            "// @Schedule({\"fixedDelaySeconds\":30})\ntype Handler struct{}\n\n// @StartsJob(\"mirror\")\nfunc (Handler) POST() (*Mirror, error) { return nil, nil }\n",
        ),
        (
            "go",
            "// @Schedule({\"fixedDelaySeconds\":30})\ntype Handler struct{}\n\n// @StartsJob(\"mirror\")\nfunc (worker *Handler) POST() *Mirror {\n\treturn nil\n}\n",
        ),
        (
            "ts",
            "@Schedule({\"fixedDelaySeconds\":30})\nexport class Handler {\n  @StartsJob(\"mirror\")\n  static POST(): Mirror | null { return null }\n}\n",
        ),
        (
            "js",
            "@Schedule({\"fixedDelaySeconds\":30})\nexport class Handler {\n  /** @returns {Mirror | null} */\n  @StartsJob(\"mirror\")\n  static POST() { return null }\n}\n",
        ),
        (
            "js",
            "@Schedule({\"fixedDelaySeconds\":30})\nexport class Handler {\n  @StartsJob(\"mirror\")\n  /**\n   * @returns {Mirror}\n   */\n  static POST() { return null }\n}\n",
        ),
        (
            "py",
            "@schedule({\"fixedDelaySeconds\":30})\nclass Handler:\n    @staticmethod\n    @starts_job(\"mirror\")\n    def POST(request) -> Mirror | None:\n        return None\n",
        ),
        (
            "py",
            "@schedule({\"fixedDelaySeconds\":30})\nclass Handler:\n    @StartsJob(\"mirror\")\n    @staticmethod\n    def POST() -> Optional[Mirror]:\n        return None\n",
        ),
        (
            "php",
            "<?php\n#[Schedule({\"fixedDelaySeconds\":30})]\nclass Handler {\n    #[StartsJob(\"mirror\")]\n    public static function POST(): ?Mirror { return null; }\n}\n",
        ),
        (
            "php",
            "<?php\n#[Schedule({\"fixedDelaySeconds\":30})]\nclass Handler {\n    /** @return Mirror|null */\n    #[StartsJob(\"mirror\")]\n    public static function POST() { return null; }\n}\n",
        ),
        (
            "java",
            "@Schedule({\"fixedDelaySeconds\":30})\nclass Handler {\n    @StartsJob(\"mirror\")\n    static Mirror POST() { return null; }\n}\n",
        ),
        (
            "groovy",
            "@Schedule({\"fixedDelaySeconds\":30})\nclass Handler {\n    @StartsJob(\"mirror\")\n    static Mirror POST() { null }\n}\n",
        ),
        (
            "kt",
            "@Schedule({\"fixedDelaySeconds\":30})\nobject Handler {\n    @StartsJob(\"mirror\")\n    fun POST(): Mirror? = null\n}\n",
        ),
        (
            "cs",
            "[Schedule({\"fixedDelaySeconds\":30})]\npublic static class Handler {\n    [StartsJob(\"mirror\")]\n    public static Mirror? POST() { return null; }\n}\n",
        ),
        (
            "fs",
            "[<Schedule({\"fixedDelaySeconds\":30})>]\ntype Handler() =\n    [<StartsJob(\"mirror\")>]\n    static member POST() : Mirror option = None\n",
        ),
        (
            "rs",
            "#[Schedule({\"fixedDelaySeconds\":30})]\nstruct Handler {}\nimpl Handler {\n    #[StartsJob(\"mirror\")]\n    fn POST() -> Option<Mirror> { None }\n}\n",
        ),
        (
            "rs",
            "#[Schedule({\"fixedDelaySeconds\":30})]\nstruct Handler {}\nimpl Handler {\n    #[StartsJob(\"mirror\")]\n    fn POST() -> Mirror { Mirror {} }\n}\n",
        ),
        (
            "dart",
            "@Schedule({\"fixedDelaySeconds\":30})\nclass Handler {\n  @StartsJob(\"mirror\")\n  Mirror? POST() { return null; }\n}\n",
        ),
        (
            "rb",
            "#[Schedule({\"fixedDelaySeconds\":30})]\nclass Handler\n  # @return [Mirror, nil]\n  #[StartsJob(\"mirror\")]\n  def self.POST\n    nil\n  end\nend\n",
        ),
        (
            "rb",
            "#[Schedule({\"fixedDelaySeconds\":30})]\nclass Handler\n  #[StartsJob(\"mirror\")]\n  # @return [Mirror]\n  def self.POST(request)\n    nil\n  end\nend\n",
        ),
        (
            "lua",
            "-- @Schedule({\"fixedDelaySeconds\":30})\n---@class Handler\nHandler = {}\n\n-- @StartsJob(\"mirror\")\n---@return Mirror|nil\nfunction Handler.POST()\n  return nil\nend\n",
        ),
        (
            "lua",
            "-- @Schedule({\"fixedDelaySeconds\":30})\n---@class Handler\nHandler = {}\n\n---@return Mirror?\n-- @StartsJob(\"mirror\")\nfunction Handler.POST()\n  return nil\nend\n",
        ),
        (
            "lua",
            "-- @Schedule({\"fixedDelaySeconds\":30})\n---@class Handler\nHandler = {}\n\n-- @StartsJob(\"mirror\")\n---@return Mirror\nfunction Handler.POST()\n  return nil\nend\n",
        ),
        (
            "hpp",
            "class [[Schedule({\"fixedDelaySeconds\":30})]] Handler {\npublic:\n    [[StartsJob(\"mirror\")]]\n    std::optional<Mirror> POST() { return std::nullopt; }\n};\n",
        ),
        (
            "hpp",
            "#pragma once\n\nclass [[Schedule({\"fixedDelaySeconds\":30})]] Handler {\npublic:\n    [[StartsJob(\"mirror\")]] Mirror POST() { return {}; }\n};\n",
        ),
    ];

    fn relative(extension: &str) -> String {
        format!("server/workers/beat.{extension}")
    }

    fn read(extension: &str, source: &str) -> Result<Option<(String, String)>, String> {
        WorkerJobStart::declared(&Self::relative(extension), source)
            .map(|found| found.map(|start| (start.job().to_owned(), start.input().to_owned())))
            .map_err(|failure| failure.to_string())
    }

    fn go(before_method: &str, method: &str) -> String {
        format!(
            "// @Schedule({{\"fixedDelaySeconds\":30}})\ntype Handler struct{{}}\n\n{before_method}\n{method}\n"
        )
    }
}

#[test]
fn every_language_names_the_job_and_its_input() {
    for (extension, source) in Workers::EVERY {
        assert_eq!(
            Workers::read(extension, source),
            Ok(Some((String::from("mirror"), String::from("Mirror")))),
            "{extension}: {source}"
        );
    }
}

#[test]
fn a_worker_without_the_marker_starts_no_job() {
    let source = Workers::go(
        "// StartsJob(\"mirror\") is not here",
        "func (Handler) POST() {}",
    );
    assert_eq!(Workers::read("go", &source), Ok(None));
    assert_eq!(
        WorkerJobStart::erased(Path::new("server/workers/beat.go"), &source),
        None
    );
}

#[test]
fn a_wrong_marker_is_refused() {
    let post = "func (Handler) POST() *Mirror { return nil }";
    let cases = [
        (Workers::go("// @StartsJob(\"Mirror\")", post), "lowercase"),
        (Workers::go("// @StartsJob(mirror)", post), "lowercase"),
        (
            Workers::go("// @StartsJob(\"mirror\")\n// @StartsJob(\"other\")", post),
            "one job",
        ),
        (
            Workers::go(
                "// @StartsJob(\"mirror\")\nfunc (Handler) other() *Mirror { return nil }",
                post,
            ),
            "directly on the POST",
        ),
        (
            Workers::go("// @StartsJob(\"mirror\")", "func (Handler) POST() { }"),
            "written return type",
        ),
    ];
    for (source, expected) in cases {
        let refusal = Workers::read("go", &source).expect_err(&source);
        assert!(refusal.contains("YC1505"), "{refusal}");
        assert!(refusal.contains(expected), "{source}: {refusal}");
    }
}

#[test]
fn a_python_marker_on_another_method_is_refused() {
    let source = "@schedule({\"fixedDelaySeconds\":30})\nclass Handler:\n    @starts_job(\"mirror\")\n    def other() -> Mirror:\n        return None\n    def POST() -> Mirror:\n        return None\n";
    let refusal = Workers::read("py", source).expect_err("refused");
    assert!(refusal.contains("directly on the POST"), "{refusal}");
}

#[test]
fn a_marker_that_shares_its_line_or_has_a_namespace_is_refused() {
    let shared = "@Schedule({\"fixedDelaySeconds\":30})\nclass Handler { @StartsJob(\"mirror\") static Mirror POST() { return null; } }\n";
    let named = "#[Schedule({\"fixedDelaySeconds\":30})]\nstruct Handler {}\nimpl Handler {\n    #[yon::StartsJob(\"mirror\")]\n    fn POST() -> Mirror { Mirror {} }\n}\n";
    for (extension, source) in [("java", shared), ("rs", named)] {
        let refusal = Workers::read(extension, source).expect_err(extension);
        assert!(refusal.contains("own line"), "{extension}: {refusal}");
    }
}

#[test]
fn a_cpp_marker_on_another_method_is_refused() {
    let source = "class [[Schedule({\"fixedDelaySeconds\":30})]] Handler {\npublic:\n    [[StartsJob(\"mirror\")]] Mirror other() { return {}; }\n    Mirror POST() { return {}; }\n};\n";
    let refusal = Workers::read("hpp", source).expect_err("refused");
    assert!(refusal.contains("YC1505"), "{refusal}");
    assert!(refusal.contains("directly on the POST"), "{refusal}");
}

#[test]
fn the_marker_is_erased_without_moving_the_source() {
    for (extension, source) in Workers::EVERY {
        let relative = Workers::relative(extension);
        let erased = WorkerJobStart::erased(Path::new(&relative), source);
        let expected = extension != "hpp";
        assert_eq!(erased.is_some(), expected, "{extension}");
        let text = erased.unwrap_or_else(|| source.to_owned());
        assert_eq!(text.len(), source.len(), "{extension}");
        assert_eq!(text.lines().count(), source.lines().count(), "{extension}");
        let marked = [text.contains("@StartsJob"), text.contains("@starts_job")];
        assert_eq!(marked, [false, false], "{extension}: {text}");
    }
}

#[test]
fn a_controller_keeps_its_marker() {
    let source = "class MirrorsController {\n  @PostRoute\n  @StartsJob(\"mirror\")\n  postMirror(): Mirror { return null }\n}\n";
    let path = Path::new("server/controllers/MirrorsController.ts");
    assert_eq!(WorkerJobStart::erased(path, source), None);
}

#[test]
fn every_language_lowers_the_worker_without_the_marker() {
    let root = tempfile::tempdir().expect("models root");
    for (extension, source) in Workers::EVERY {
        let relative = Workers::relative(extension);
        let (lowered, _, _) = crate::handler_declaration::lower_annotation_entry(
            root.path(),
            Path::new(&relative),
            source,
            &relative,
            false,
        )
        .unwrap_or_else(|failure| panic!("{relative}: {failure}"));
        assert_eq!(lowered.is_none(), extension == "lua", "{relative}");
        let lowered = lowered.unwrap_or_default();
        let marked = ["@StartsJob", "@starts_job", "[StartsJob", "<StartsJob"]
            .iter()
            .any(|marker| lowered.contains(marker));
        assert!(!marked, "{relative}: {lowered}");
    }
}
