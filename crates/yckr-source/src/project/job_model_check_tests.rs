use super::ProjectDiscovery;
use std::path::Path;

struct ModelProject;

impl ModelProject {
    const PAGE: [&'static str; 2] = ["client/pages/view.html", "<main>Page</main>"];
    const RUBY: &'static str = "server/workers/mirror.rb";
    const LUA: &'static str = "server/workers/mirror.lua";
    const RUBY_MODEL: [&'static str; 2] = [
        "server/models/Mirror.rb",
        "class Mirror\n  # @return [String]\n  attr_accessor :name\nend\n",
    ];
    const LUA_MODEL: [&'static str; 2] = [
        "server/models/Mirror.lua",
        "---@class Mirror\nMirror = {\n  ---@type string\n  name = \"\",\n}\n",
    ];
    const JAVA_STARTER: [[&'static str; 2]; 2] = [
        [
            "server/models/Mirror.java",
            "public record Mirror(String name) {}\n",
        ],
        [
            "server/controllers/MirrorsController.java",
            "@RequestRoute(\"/mirrors\")\n@Public\nclass MirrorsController {\n    @PostRoute(\"/run\")\n    @StartsJob(\"mirror\")\n    Mirror postMirror() {\n        return new Mirror(\"photos\");\n    }\n}\n",
        ],
    ];

    fn ruby_worker(kind: &str) -> String {
        format!(
            "#[Job({{\"mostseconds\":60}})]\nclass Handler\n  # @param mirror [{kind}]\n  def self.POST(mirror)\n    nil\n  end\nend\n"
        )
    }

    fn lua_worker(kind: &str) -> String {
        format!(
            "-- @Job({{\"mostseconds\":60}})\n---@class Handler\nHandler = {{}}\n\n---@param mirror {kind}\n---@return nil\nfunction Handler.POST(mirror)\nend\n"
        )
    }

    fn started(files: &[[&str; 2]]) -> Result<usize, String> {
        let root = tempfile::tempdir().expect("project");
        for [relative, contents] in [&[Self::PAGE], files].concat() {
            Self::write(&root.path().join(relative), contents);
        }
        ProjectDiscovery::discover(root.path())
            .map(|project| project.jobs().len())
            .map_err(|failure| failure.to_string())
    }

    fn write(path: &Path, contents: &str) {
        std::fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        std::fs::write(path, contents).expect("source");
    }

    fn assert_refused(relative: &str, files: &[[&str; 2]]) {
        let refused = Self::started(files).expect_err(relative);
        for part in [
            "YC2015",
            relative,
            "'Mirror' is not a model",
            "server/models/",
        ] {
            assert!(refused.contains(part), "{part}: {refused}");
        }
    }
}

#[test]
fn a_ruby_job_whose_input_is_not_a_model_is_refused() {
    let worker = ModelProject::ruby_worker("Mirror");
    ModelProject::assert_refused(ModelProject::RUBY, &[[ModelProject::RUBY, &worker]]);
}

#[test]
fn a_lua_job_whose_input_is_not_a_model_is_refused() {
    let worker = ModelProject::lua_worker("Mirror");
    ModelProject::assert_refused(ModelProject::LUA, &[[ModelProject::LUA, &worker]]);
}

#[test]
fn a_list_of_a_type_that_is_not_a_model_is_refused() {
    let ruby = ModelProject::ruby_worker("Array<Mirror>");
    let lua = ModelProject::lua_worker("Mirror[]");
    ModelProject::assert_refused(ModelProject::RUBY, &[[ModelProject::RUBY, &ruby]]);
    ModelProject::assert_refused(ModelProject::LUA, &[[ModelProject::LUA, &lua]]);
}

#[test]
fn a_model_of_another_language_does_not_serve_a_ruby_or_lua_job() {
    let [model, starter] = ModelProject::JAVA_STARTER;
    let ruby = ModelProject::ruby_worker("Mirror");
    let lua = ModelProject::lua_worker("Mirror");
    ModelProject::assert_refused(
        ModelProject::RUBY,
        &[model, starter, [ModelProject::RUBY, &ruby]],
    );
    ModelProject::assert_refused(
        ModelProject::LUA,
        &[model, starter, [ModelProject::LUA, &lua]],
    );
}

#[test]
fn a_ruby_or_lua_job_with_a_model_or_a_plain_type_starts() {
    for kind in [
        "Mirror",
        "Array<Mirror>",
        "Mirror, nil",
        "String",
        "Hash",
        "Object",
    ] {
        let worker = ModelProject::ruby_worker(kind);
        let started =
            ModelProject::started(&[ModelProject::RUBY_MODEL, [ModelProject::RUBY, &worker]]);
        assert_eq!(started, Ok(1), "{kind}");
    }
    for kind in ["Mirror", "Mirror[]", "Mirror?", "string", "table", "any"] {
        let worker = ModelProject::lua_worker(kind);
        let started =
            ModelProject::started(&[ModelProject::LUA_MODEL, [ModelProject::LUA, &worker]]);
        assert_eq!(started, Ok(1), "{kind}");
    }
}
