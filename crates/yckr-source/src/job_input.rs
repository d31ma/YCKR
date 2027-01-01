use crate::Failure;
use crate::job_input_type::JobInputType;
use yckr_core::failure::{diagnostic, source_span};

pub struct JobInput;

impl JobInput {
    const METHOD: &'static str = "POST";
    const CODE: u16 = 1504;
    const RECEIVERS: [&'static str; 2] = ["self", "this"];
    const REQUEST: &'static str = "request";
    const REQUEST_MODULES: [&'static str; 3] = ["request.", "request::", "request\\"];
    const LATE_REQUEST: &'static str = "A job worker's POST takes `request` first, then the job input, for example `def POST(request, mirror: Mirror)`; a parameter before `request` is not allowed";
    const TOO_MANY: &'static str =
        "A job worker's POST takes at most one model, the job input, after an optional `request`";
    const UNTYPED: &'static str = "A job worker's POST input needs a written type, for example `def POST(request, mirror: Mirror)`; in JavaScript write `@param {Mirror} mirror`, in Ruby write `# @param mirror [Mirror]`";

    pub fn declared(relative: &str, source: &str) -> Result<Option<String>, Failure> {
        let cpp = yckr_core::cpp_source::CppSource::is_cpp(std::path::Path::new(relative));
        Self::routed(cpp, relative, source)
    }

    fn routed(cpp: bool, relative: &str, source: &str) -> Result<Option<String>, Failure> {
        if cpp {
            return crate::yon_cpp::CppYonWorker::job_input(relative, source);
        }
        Self::declared_outside_cpp(relative, source)
    }

    fn declared_outside_cpp(relative: &str, source: &str) -> Result<Option<String>, Failure> {
        crate::lua_source::LuaView::of(std::path::Path::new(relative), source).map_or_else(
            || Self::declared_in_text(relative, source, source),
            |view| Self::declared_in_lua(&view, source),
        )
    }

    fn declared_in_lua(
        view: &crate::lua_source::LuaView,
        documents: &str,
    ) -> Result<Option<String>, Failure> {
        let shadow = view.path().to_string_lossy().replace('\\', "/");
        Self::declared_in_text(&shadow, view.text(), documents)
            .map_err(|failure| view.failure(&failure))
    }

    fn declared_in_text(
        relative: &str,
        source: &str,
        documents: &str,
    ) -> Result<Option<String>, Failure> {
        let language = Self::language(relative);
        let code = Self::code(language, source);
        let Some((at, list)) = Self::post_parameters(&code) else {
            return Ok(None);
        };
        let parameters = Self::parameters(&list);
        Self::refuse_late_request(relative, at, &parameters)?;
        let inputs = Self::inputs(parameters);
        Self::refuse_many(relative, at, &inputs)?;
        let types = JobInputType::new(language, documents, code[..at].matches('\n').count());
        inputs
            .first()
            .map(|written| Self::typed(relative, at, &types, written))
            .transpose()
    }

    fn language(relative: &str) -> &str {
        relative.rsplit_once('.').map_or("", |(_, value)| value)
    }

    fn code(language: &str, source: &str) -> String {
        let mask = yckr_core::lexical::code_mask(language, source);
        crate::own_line_marker::OwnLineMarker::visible_code(source, &mask.code)
    }

    fn post_parameters(code: &str) -> Option<(usize, String)> {
        let at = Self::post_at(code)?;
        let opening = at + code[at..].find('(')?;
        let closing = Self::closing(code, opening)?;
        Some((at, code[opening + 1..closing].to_owned()))
    }

    fn post_at(code: &str) -> Option<usize> {
        code.match_indices(Self::METHOD)
            .map(|(at, _)| at)
            .find(|at| Self::is_call_name(code, *at))
    }

    fn is_call_name(code: &str, at: usize) -> bool {
        let before = code[..at].chars().next_back().unwrap_or(' ');
        let after = code[at + Self::METHOD.len()..].trim_start();
        let standalone = !before.is_ascii_alphanumeric() && before != '_';
        [standalone, after.starts_with('(')] == [true, true]
    }

    fn closing(code: &str, opening: usize) -> Option<usize> {
        let mut depth = 0_i32;
        for (index, byte) in code.bytes().enumerate().skip(opening) {
            depth += Self::depth_change(byte);
            if depth == 0 {
                return Some(index);
            }
        }
        None
    }

    fn depth_change(byte: u8) -> i32 {
        match byte {
            b'(' => 1,
            b')' => -1,
            _ => 0,
        }
    }

    fn parameters(list: &str) -> Vec<String> {
        Self::split(list)
            .into_iter()
            .filter(|written| !Self::names_any(written, &Self::RECEIVERS))
            .collect()
    }

    fn refuse_late_request(
        relative: &str,
        at: usize,
        parameters: &[String],
    ) -> Result<(), Failure> {
        let late = parameters
            .iter()
            .skip(1)
            .any(|written| Self::names_the_request(written));
        if late {
            return Err(Self::failure(relative, at, Self::LATE_REQUEST));
        }
        Ok(())
    }

    fn inputs(parameters: Vec<String>) -> Vec<String> {
        parameters
            .into_iter()
            .filter(|written| !Self::names_the_request(written))
            .collect()
    }

    fn split(list: &str) -> Vec<String> {
        let mut parts = Vec::new();
        let mut depth = 0_i32;
        let mut start = 0;
        for (index, byte) in list.bytes().enumerate() {
            depth += Self::nesting_change(byte);
            if [byte == b',', depth == 0] == [true, true] {
                parts.push(list[start..index].trim().to_owned());
                start = index + 1;
            }
        }
        parts.push(list[start..].trim().to_owned());
        parts.into_iter().filter(|part| !part.is_empty()).collect()
    }

    fn nesting_change(byte: u8) -> i32 {
        match byte {
            b'(' | b'[' | b'{' | b'<' => 1,
            b')' | b']' | b'}' | b'>' => -1,
            _ => 0,
        }
    }

    fn names_the_request(written: &str) -> bool {
        let without_modules = Self::REQUEST_MODULES
            .iter()
            .fold(written.to_owned(), |text, module| text.replace(module, ""));
        Self::names_any(&without_modules, &[Self::REQUEST])
    }

    fn names_any(written: &str, names: &[&str]) -> bool {
        Self::words(written).any(|word| names.contains(&word))
    }

    fn words(written: &str) -> impl Iterator<Item = &str> {
        written
            .split(|character: char| !character.is_ascii_alphanumeric() && character != '_')
            .filter(|word| !word.is_empty())
    }

    fn refuse_many(relative: &str, at: usize, inputs: &[String]) -> Result<(), Failure> {
        if inputs.len() > 1 {
            return Err(Self::failure(relative, at, Self::TOO_MANY));
        }
        Ok(())
    }

    fn typed(
        relative: &str,
        at: usize,
        types: &JobInputType<'_>,
        written: &str,
    ) -> Result<String, Failure> {
        types
            .read(written)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| Self::failure(relative, at, Self::UNTYPED))
    }

    fn failure(relative: &str, at: usize, message: &str) -> Failure {
        Failure::one(diagnostic(
            Failure::yckr_code(Self::CODE),
            message,
            None,
            source_span(relative, at, Self::METHOD.len()),
        ))
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::JobInput;

    struct RubyWorker;

    impl RubyWorker {
        fn input(post: &str) -> Result<Option<String>, String> {
            let source = format!(
                "#[Job({{\"mostseconds\":60}})]\nclass Handler\n{post}    nil\n  end\nend\n"
            );
            JobInput::declared("server/workers/mirror.rb", &source)
                .map_err(|failure| failure.to_string())
        }
    }

    fn input(relative: &str, source: &str) -> Result<Option<String>, String> {
        JobInput::declared(relative, source).map_err(|failure| format!("{relative}: {failure:?}"))
    }

    #[test]
    fn a_job_post_with_one_model_names_its_type_in_every_language() {
        let cases = [
            (
                "server/workers/mirror.py",
                "@job({\"mostseconds\":60})\nclass Handler:\n    @staticmethod\n    def POST(request, mirror: Mirror):\n        return {}\n",
            ),
            (
                "server/workers/mirror.ts",
                "@Job({\"mostseconds\":60})\nclass Handler { static POST(mirror: Mirror) { return {}; } }\n",
            ),
            (
                "server/workers/mirror.js",
                "@Job({\"mostseconds\":60})\nclass Handler {\n  /** @param {Mirror} mirror */\n  static POST(request, mirror) { return {}; }\n}\n",
            ),
            (
                "server/workers/mirror.java",
                "@Job({\"mostseconds\":60})\nclass Handler { static Object POST(Mirror mirror) { return null; } }\n",
            ),
            (
                "server/workers/mirror.go",
                "// @Job({\"mostseconds\":60})\ntype Handler struct{}\n\nfunc (Handler) POST(mirror Mirror) any { return nil }\n",
            ),
            (
                "server/workers/mirror.rs",
                "#[Job({\"mostseconds\":60})]\nstruct Handler {}\nimpl Handler { fn POST(&self, mirror: Mirror) -> Json { Json::null() } }\n",
            ),
            (
                "server/workers/mirror.php",
                "#[Job({\"mostseconds\":60})]\nclass Handler { public static function POST($request, Mirror $mirror) { return []; } }\n",
            ),
            (
                "server/workers/mirror.cpp",
                "class [[Job({\"mostseconds\":60})]] Handler { public: void POST(Mirror mirror) {} };\n",
            ),
        ];
        let found: Vec<Result<Option<String>, String>> = cases
            .iter()
            .map(|(relative, source)| input(relative, source))
            .collect();
        assert_eq!(found, vec![Ok(Some(String::from("Mirror"))); cases.len()]);
    }

    #[test]
    fn a_module_named_request_is_not_the_request_parameter() {
        let cases = [
            (
                "server/workers/mirror.py",
                "class Handler:\n    @staticmethod\n    def POST(incoming: urllib.request.Request):\n        return {}\n",
                Some("urllib.request.Request"),
            ),
            (
                "server/workers/mirror.py",
                "class Handler:\n    @staticmethod\n    def POST(request, mirror: shop.request.Mirror):\n        return {}\n",
                Some("shop.request.Mirror"),
            ),
            (
                "server/workers/mirror.py",
                "class Handler:\n    @staticmethod\n    def POST(request: urllib.request.Request):\n        return {}\n",
                None,
            ),
            (
                "server/workers/mirror.rs",
                "struct Handler;\nimpl Handler { fn POST(incoming: http::request::Parts) {} }\n",
                Some("http::request::Parts"),
            ),
            (
                "server/workers/mirror.rs",
                "struct Handler;\nimpl Handler { fn POST(request: http::request::Parts) {} }\n",
                None,
            ),
        ];
        for (relative, source, expected) in cases {
            assert_eq!(
                input(relative, source),
                Ok(expected.map(String::from)),
                "{source}"
            );
        }
    }

    #[test]
    fn a_job_post_without_a_model_has_no_input() {
        let found = input(
            "server/workers/mirror.py",
            "@job({\"mostseconds\":60})\nclass Handler:\n    @staticmethod\n    def POST(request):\n        return {}\n",
        );
        assert_eq!(found, Ok(None));
    }

    #[test]
    fn a_lua_job_post_reads_its_documented_type() {
        let found = input(
            "server/workers/mirror.lua",
            "-- @Job({\"mostseconds\":60})\n---@class Handler\nHandler = {}\n\n---@param mirror Mirror\n---@return nil\nfunction Handler.POST(mirror)\nend\n",
        );
        assert_eq!(found, Ok(Some(String::from("Mirror"))));
    }

    #[test]
    fn a_ruby_job_post_reads_its_documented_type() {
        let documented = [
            "  # @param mirror [Mirror]\n  def self.POST(mirror)\n",
            "  # @param [Mirror] mirror\n  def self.POST(mirror)\n",
            "  # @param request [Object]\n  # @param mirror [Mirror]\n  # @return [Hash]\n  def self.POST(request, mirror)\n",
            "  # @param mirror [Mirror]\n  def self.POST(mirror = nil)\n",
            "  # @param mirror [Order]\n  def self.other(mirror)\n  end\n\n  # @param mirror [Mirror]\n  def self.POST(mirror)\n",
            "  été = \"é\"\n  # @param mirror [Mirror]\n  def self.POST(mirror)\n",
        ];
        let found = documented.map(RubyWorker::input);
        assert_eq!(
            found,
            documented.map(|_| Ok(Some(String::from("Mirror")))),
            "{documented:#?}"
        );
    }

    #[test]
    fn a_ruby_job_post_without_its_comment_is_refused() {
        let undocumented = [
            "  def self.POST(mirror)\n",
            "  def self.POST(mirror = nil)\n",
            "  # @param other [Mirror]\n  def self.POST(mirror)\n",
            "  # @param mirror [Mirror]\n  def self.other(mirror)\n  end\n\n  def self.POST(mirror)\n",
        ];
        for post in undocumented {
            let refused = RubyWorker::input(post).expect_err(post);
            assert!(refused.contains("YC1504"), "{post}: {refused}");
            assert!(
                refused.contains("# @param mirror [Mirror]"),
                "{post}: {refused}"
            );
        }
    }

    #[test]
    fn a_ruby_worker_that_takes_only_the_request_has_no_input() {
        let found = RubyWorker::input("  # @param request [Object]\n  def self.POST(request)\n");
        assert_eq!(found, Ok(None));
    }

    #[test]
    fn a_job_post_with_two_models_is_refused() {
        let typescript = JobInput::declared(
            "server/workers/mirror.ts",
            "@Job({\"mostseconds\":60})\nclass Handler { static POST(a: Mirror, b: Mirror) { return {}; } }\n",
        );
        let cpp = JobInput::declared(
            "server/workers/mirror.cpp",
            "class [[Job({\"mostseconds\":60})]] Handler { public: void POST(Mirror a, Mirror b) {} };\n",
        );
        let rendered = [typescript, cpp].map(|found| format!("{found:?}"));
        assert!(
            rendered
                .iter()
                .all(|text| text.contains("at most one model")),
            "{rendered:?}"
        );
    }

    #[test]
    fn a_typed_parameter_before_request_is_refused() {
        let found = input(
            "server/workers/mirror.py",
            "@job({\"mostseconds\":60})\nclass Handler:\n    @staticmethod\n    def POST(mirror: Mirror, request):\n        return {}\n",
        );
        assert!(
            format!("{found:?}").contains("before `request`"),
            "{found:?}"
        );
    }

    #[test]
    fn an_untyped_job_input_is_refused() {
        let found = JobInput::declared(
            "server/workers/mirror.js",
            "@Job({\"mostseconds\":60})\nclass Handler { static POST(request, mirror) { return {}; } }\n",
        );
        assert!(
            format!("{found:?}").contains("needs a written type"),
            "{found:?}"
        );
    }
}
