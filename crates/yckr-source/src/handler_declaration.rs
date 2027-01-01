use crate::Failure;
use crate::model_sources::ModelSources;
use crate::yon_cpp::CppYon;
use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::io::Write as _;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use yckr_core::failure::{diagnostic, source_span};
use yckr_core::type_place_finder::TypePlaceFinder;
use yckr_core::type_refusal::TypeRefusal;

#[cfg(test)]
#[allow(clippy::expect_used)]
mod worker_start_tests;

pub struct DeclaredHandler {
    project_root: PathBuf,
    relative_path: String,
    absolute_path: PathBuf,
    relative_source: PathBuf,
    streaming_methods: BTreeSet<String>,
    routes: Arc<[yckr_core::plan::Route]>,
    models: Arc<crate::route_types::ModelTable>,
    language: HandlerLanguage,
    source_bytes: Arc<[u8]>,
    source_root: Arc<OwnedSourceRoot>,
    topics: Arc<crate::events::TopicUse>,
    program: String,
    lowered: Option<String>,
    annotation_entry: bool,
    server_models: Arc<ModelSources>,
}

impl fmt::Debug for DeclaredHandler {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DeclaredHandler")
            .field("project_root", &self.project_root)
            .field("relative_path", &self.relative_path)
            .field("absolute_path", &self.absolute_path)
            .field("streaming_methods", &self.streaming_methods)
            .field("routes", &self.routes)
            .field("models", &self.models)
            .field("language", &self.language)
            .field("source_bytes", &"<owned>")
            .field("source_root", &"<owned>")
            .field("topics", &self.topics)
            .finish_non_exhaustive()
    }
}

impl PartialEq for DeclaredHandler {
    fn eq(&self, other: &Self) -> bool {
        self.project_root == other.project_root
            && self.relative_path == other.relative_path
            && self.absolute_path == other.absolute_path
            && self.language == other.language
            && self.source_bytes == other.source_bytes
    }
}

impl Eq for DeclaredHandler {}

impl DeclaredHandler {
    pub const MAX_SOURCE_BYTES: u64 = 1024 * 1024;

    pub fn source_root(&self) -> &Arc<OwnedSourceRoot> {
        &self.source_root
    }

    pub fn relative_source(&self) -> &Path {
        &self.relative_source
    }

    pub fn project_root(&self) -> &Path {
        &self.project_root
    }

    pub fn program(&self) -> &str {
        &self.program
    }

    pub fn lowered(&self) -> Option<&str> {
        self.lowered.as_deref()
    }

    pub fn source_bytes(&self) -> &[u8] {
        &self.source_bytes
    }

    pub const fn annotation_entry(&self) -> bool {
        self.annotation_entry
    }

    pub fn server_models(&self) -> &ModelSources {
        &self.server_models
    }

    pub fn streams(&self, name: &str) -> bool {
        self.streaming_methods.contains(name)
    }

    pub fn topics(&self) -> &crate::events::TopicUse {
        &self.topics
    }

    pub fn gateway_unit(
        project_root: &Path,
        unit: &Path,
        assembled: String,
        source_root: &Arc<OwnedSourceRoot>,
        models: ModelSources,
        language: HandlerLanguage,
    ) -> Self {
        Self {
            project_root: project_root.to_path_buf(),
            relative_path: portable(unit),
            absolute_path: project_root.join(unit),
            relative_source: unit.to_path_buf(),
            streaming_methods: BTreeSet::new(),
            routes: Arc::from(Vec::new()),
            models: Arc::default(),
            language,
            source_bytes: Arc::from(assembled.into_bytes()),
            source_root: Arc::clone(source_root),
            topics: Arc::default(),
            program: String::new(),
            lowered: None,
            annotation_entry: false,
            server_models: Arc::new(models),
        }
    }

    #[must_use]
    pub fn relative_path(&self) -> &str {
        &self.relative_path
    }

    #[must_use]
    pub fn absolute_path(&self) -> &Path {
        &self.absolute_path
    }

    #[must_use]
    pub const fn language(&self) -> HandlerLanguage {
        self.language
    }

    pub fn routes(&self) -> &[yckr_core::plan::Route] {
        &self.routes
    }

    pub fn models(&self) -> &crate::route_types::ModelTable {
        &self.models
    }

    pub fn declare(
        project_root: PathBuf,
        relative_source: &Path,
        bytes: Vec<u8>,
        source_root: Arc<OwnedSourceRoot>,
    ) -> Result<Self, Failure> {
        let relative_source = validate_relative_source(relative_source)?;
        let portable = portable(relative_source);
        let contents = validated_source_text(&bytes, &portable)?;
        let job_reader = needs_job_reader(relative_source, &portable, contents);
        let job_input = job_reader
            .then(|| job_input_function(relative_source, &portable, contents))
            .flatten();
        let start_writer = needs_start_writer(relative_source, &portable, contents);
        let middleware = is_middleware(relative_source);
        if middleware {
            crate::annotation_layout::validate(relative_source, contents)?;
        }
        let go = relative_source
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("go"));
        let annotation_entry = !middleware && crate::convention::is_yon_language(relative_source);
        let assembled =
            if annotation_entry && !yckr_core::cpp_source::CppSource::is_cpp(relative_source) {
                crate::annotation_modules::assemble(
                    source_root.path(),
                    relative_source,
                    contents,
                    "yon",
                )?
            } else {
                None
            };
        let receives_models = annotation_entry || middleware || go;
        let models = server_models(source_root.path(), relative_source, receives_models)?;
        let metadata = models.metadata();
        let has_modules = assembled.is_some();
        let written = contents.to_owned();
        let bytes = assembled.map_or(bytes, String::into_bytes);
        let contents = std::str::from_utf8(&bytes)
            .map_err(|_| invalid_source(&portable, "Handler source must be valid UTF-8."))?;
        let program = if annotation_entry {
            metadata.assembled(relative_source, contents)?
        } else {
            contents.to_owned()
        };
        let (lowered, mut routes, topics) = if annotation_entry {
            lower_annotation_entry(
                source_root.path(),
                relative_source,
                &program,
                &portable,
                has_modules,
            )
            .map_err(|failure| failure.counted_in(&program).placed_in(&portable, &written))?
        } else {
            CppYon::middleware(middleware, relative_source, &program, source_root.path())?
        };
        let route_types = route_models(source_root.path(), relative_source, &program, &mut routes)
            .map_err(|refusal| {
                route_type_failure(source_root.path(), &portable, &written, &refusal)
            })?;
        let lowered = lowered.or_else(|| job_reader.then(|| program.clone()));
        let needs_readers = !routes.is_empty() || job_reader || start_writer;
        let lowered =
            with_model_converters(lowered, source_root.path(), relative_source, needs_readers)?;
        let lowered = with_job_input(lowered, job_input.as_deref());
        let lowered = lowered
            .map(|source| metadata.without_declarations(relative_source, &source))
            .transpose()?;
        let codecs = needs_readers
            || lowered
                .as_deref()
                .is_some_and(|lowered| lowered.contains("__YonEvents"));
        let lowered = with_models(lowered, &program, &models, codecs);
        let streaming_methods = crate::convention::streaming_methods(relative_source, &program);
        supported_extension(relative_source, &portable)?;
        Ok(Self {
            absolute_path: project_root.join(relative_source),
            project_root,
            relative_path: portable,
            relative_source: relative_source.to_path_buf(),
            streaming_methods,
            routes: Arc::from(routes),
            models: Arc::new(route_types),
            language: declared_language(relative_source),
            source_bytes: Arc::from(bytes),
            source_root,
            topics: Arc::new(topics),
            program,
            lowered,
            annotation_entry,
            server_models: Arc::new(models),
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HandlerLanguage {
    JavaScript,
    Python,
    Ruby,
    TypeScript,
    Direct,
}

impl HandlerLanguage {
    #[must_use]
    pub const fn adapter(self) -> &'static str {
        match self {
            Self::JavaScript => "javascript.v1",
            Self::Python => "python.v1",
            Self::Ruby => "ruby.v1",
            Self::TypeScript | Self::Direct => "direct.v1",
        }
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::JavaScript => "javascript",
            Self::Python => "python",
            Self::Ruby => "ruby",
            Self::TypeScript => "typescript",
            Self::Direct => "direct",
        }
    }
}

pub struct RuntimeWorkspace {
    directory: tempfile::TempDir,
}

impl RuntimeWorkspace {
    pub fn new(portable: &str) -> Result<Arc<Self>, Failure> {
        tempfile::Builder::new()
            .prefix("yckr-handler-runtime-")
            .tempdir()
            .map(|directory| Arc::new(Self { directory }))
            .map_err(|error| {
                invalid_source(
                    portable,
                    &format!("Cannot create runtime workspace: {error}"),
                )
            })
    }

    pub fn path(&self) -> &Path {
        self.directory.path()
    }
}

impl fmt::Debug for RuntimeWorkspace {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("RuntimeWorkspace(<owned>)")
    }
}

pub struct OwnedSourceRoot {
    workspace: Arc<RuntimeWorkspace>,
}

impl OwnedSourceRoot {
    pub fn new_project(portable: &str) -> Result<Arc<Self>, Failure> {
        RuntimeWorkspace::new(portable).map(|workspace| Arc::new(Self { workspace }))
    }

    pub fn stage(&self, relative: &Path, bytes: &[u8], portable: &str) -> Result<(), Failure> {
        let destination = self.workspace.path().join(relative);
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent).map_err(|error| {
                invalid_source(portable, &format!("Cannot create source snapshot: {error}"))
            })?;
        }
        write_compiler_file(&destination, bytes, portable)
    }

    pub fn path(&self) -> &Path {
        self.workspace.path()
    }
}

impl fmt::Debug for OwnedSourceRoot {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("OwnedSourceRoot(<owned>)")
    }
}

pub type LoweredEntry = (
    Option<String>,
    Vec<yckr_core::plan::Route>,
    crate::events::TopicUse,
);

pub fn lower_annotation_entry(
    models_root: &Path,
    relative_source: &Path,
    contents: &str,
    portable: &str,
    has_modules: bool,
) -> Result<LoweredEntry, Failure> {
    reject_shebang(contents, portable)?;
    let erased = crate::worker_job_start::WorkerJobStart::erased(relative_source, contents);
    let contents = erased.as_deref().unwrap_or(contents);
    let worker = crate::yon::WorkerRoot::renamed(relative_source, contents)?;
    let contents = worker.as_deref().unwrap_or(contents);
    crate::convention::check_handler(relative_source, contents)?;
    lower_annotated_source(models_root, relative_source, contents, has_modules)
}

pub fn lower_annotated_source(
    models_root: &Path,
    relative_source: &Path,
    contents: &str,
    has_modules: bool,
) -> Result<LoweredEntry, Failure> {
    let lowered = if yckr_core::fsharp_syntax::is_fsharp(relative_source) {
        crate::fsharp_source::FsharpYon::lower(relative_source, contents, Some(models_root))?
    } else if yckr_core::lua_syntax::is_lua(relative_source) {
        crate::lua_source::LuaYon::lower(relative_source, contents, Some(models_root))?
    } else if yckr_core::cpp_source::CppSource::is_cpp(relative_source) {
        Some(crate::yon_cpp::CppYon::lower(
            relative_source,
            contents,
            models_root,
        )?)
    } else {
        crate::yon::lower_with_routes(relative_source, contents, Some(models_root))?
    };
    if let Some(lowered) = lowered {
        return Ok((Some(lowered.source), lowered.routes, lowered.topics));
    }
    if has_modules {
        return Ok((
            Some(contents.to_owned()),
            Vec::new(),
            crate::events::TopicUse::default(),
        ));
    }
    Ok((None, Vec::new(), crate::events::TopicUse::default()))
}

pub fn reject_shebang(contents: &str, portable: &str) -> Result<(), Failure> {
    if !contents.starts_with("#!") {
        return Ok(());
    }
    let first_line_length = contents.lines().next().map_or(0, str::len);
    Err(Failure::one(diagnostic(
        Failure::yckr_code(2003),
        format!("Handler source '{portable}' begins with a shebang."),
        Some(String::from(
            "Yon owns the runtime for every supported language. Delete the first line; \
             executable bits and self-selected interpreters are not handler APIs.",
        )),
        source_span(portable, 0, first_line_length),
    )))
}

pub fn server_models(
    source_root: &Path,
    relative_source: &Path,
    receives_models: bool,
) -> Result<ModelSources, Failure> {
    if !receives_models {
        return Ok(ModelSources::none());
    }
    let extension = lowercase_extension(relative_source);
    ModelSources::read(source_root, "server", &extension)
}

pub fn lowercase_extension(source: &Path) -> String {
    source
        .extension()
        .map(|value| value.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

pub fn route_models(
    root: &Path,
    relative_source: &Path,
    contents: &str,
    routes: &mut [yckr_core::plan::Route],
) -> Result<crate::route_types::ModelTable, TypeRefusal> {
    if routes.is_empty() {
        return Ok(crate::route_types::ModelTable::default());
    }
    let extension = lowercase_extension(relative_source);
    crate::route_types::RouteTypes::resolve(&extension, root, contents, routes)
}

fn route_type_failure(
    root: &Path,
    portable: &str,
    written: &str,
    refusal: &TypeRefusal,
) -> Failure {
    let model = refusal.place.model_file.as_deref();
    let file = model.unwrap_or(portable);
    let source = model.map_or_else(
        || written.to_owned(),
        |path| std::fs::read_to_string(root.join(path)).unwrap_or_default(),
    );
    let extension = lowercase_extension(Path::new(file));
    let place = TypePlaceFinder::find(&extension, &source, &refusal.place).unwrap_or_default();
    Failure::one(diagnostic(
        Failure::yckr_code(2015),
        format!("Cannot read the route types in '{portable}': {refusal}"),
        Some(String::from(
            "Route parameters and return values use text, numbers, true or false, lists, or models from server/models/ (ADR 0048).",
        )),
        source_span(file, place.start, place.end),
    ))
}

pub fn needs_job_reader(relative_source: &Path, portable: &str, contents: &str) -> bool {
    let generated = matches!(
        lowercase_extension(relative_source).as_str(),
        "rs" | "dart" | "rb" | "lua"
    );
    generated && takes_job_input(relative_source, portable, contents)
}

fn needs_start_writer(relative_source: &Path, portable: &str, contents: &str) -> bool {
    let generated = matches!(lowercase_extension(relative_source).as_str(), "rs" | "dart");
    generated
        && crate::yon::WorkerRoot::is_worker(relative_source)
        && matches!(
            crate::worker_job_start::WorkerJobStart::declared(portable, contents),
            Ok(Some(_))
        )
}

pub fn takes_job_input(relative_source: &Path, portable: &str, contents: &str) -> bool {
    crate::yon::WorkerRoot::is_worker(relative_source)
        && matches!(crate::job::Job::declared(portable, contents), Ok(Some(_)))
        && !matches!(
            crate::job_input::JobInput::declared(portable, contents),
            Ok(None)
        )
}

pub fn job_input_function(
    relative_source: &Path,
    portable: &str,
    contents: &str,
) -> Option<String> {
    let written = crate::job_input::JobInput::declared(portable, contents)
        .ok()
        .flatten()?;
    match lowercase_extension(relative_source).as_str() {
        "rb" => Some(crate::yon::route_calls::RouteCalls::ruby_job_input(
            &written,
        )),
        "lua" => Some(crate::lua_source::LuaSource::job_input(&written)),
        _ => None,
    }
}

pub fn with_job_input(lowered: Option<String>, function: Option<&str>) -> Option<String> {
    lowered.map(|program| program + function.unwrap_or_default())
}

pub fn with_model_converters(
    lowered: Option<String>,
    root: &Path,
    relative_source: &Path,
    needs_readers: bool,
) -> Result<Option<String>, Failure> {
    let Some(program) = lowered else {
        return Ok(None);
    };
    let has_events = program.contains("__YonEvents");
    if !needs_readers && !has_events {
        return Ok(Some(program));
    }
    let extension = lowercase_extension(relative_source);
    let converters = crate::route_types::Converters::program_text(&extension, root)
        .map_err(|message| invalid_source(&portable(relative_source), &message))?;
    let imports = crate::route_types::Converters::program_imports(&extension, root)
        .map_err(|message| invalid_source(&portable(relative_source), &message))?;
    Ok(Some(format!("{imports}{program}\n{converters}")))
}

pub fn with_models(
    lowered: Option<String>,
    contents: &str,
    models: &ModelSources,
    codecs: bool,
) -> Option<String> {
    if !models.changes_program_text() {
        return lowered;
    }
    let program = lowered.as_deref().unwrap_or(contents);
    Some(models.add_to_yon_program(program, codecs))
}

pub fn is_middleware(source: &Path) -> bool {
    let at_project_root = source
        .parent()
        .is_none_or(|parent| parent.as_os_str().is_empty());
    if !at_project_root {
        return false;
    }
    source
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with("middleware."))
}

pub fn validated_source_text<'source>(
    bytes: &'source [u8],
    portable: &str,
) -> Result<&'source str, Failure> {
    if bytes.len() as u64 > DeclaredHandler::MAX_SOURCE_BYTES {
        return Err(invalid_source(
            portable,
            "Handler source exceeds the 1 MiB Phase 2 limit.",
        ));
    }
    if bytes.contains(&0) {
        return Err(invalid_source(
            portable,
            "Handler source contains a NUL byte.",
        ));
    }
    std::str::from_utf8(bytes)
        .map_err(|_| invalid_source(portable, "Handler source must be valid UTF-8."))
}

pub fn invalid_source(path: &str, message: &str) -> Failure {
    Failure::one(diagnostic(
        Failure::yckr_code(2004),
        format!("{message} Source: '{path}'."),
        Some(String::from(
            "Use a regular, UTF-8, project-contained source no larger than 1 MiB.",
        )),
        source_span(path, 0, path.len()),
    ))
}

pub fn validate_relative_source(source: &Path) -> Result<&Path, Failure> {
    if !is_safe_relative_source(source) {
        return Err(Failure::one(diagnostic(
            Failure::yckr_code(2002),
            format!(
                "Handler source '{}' is not a safe project-relative route path.",
                source.display()
            ),
            Some(String::from(
                "Use server/controllers/**, server/workers/**, server/tests/**, or a root middleware source.",
            )),
            None,
        )));
    }
    Ok(source)
}

pub fn is_safe_relative_source(source: &Path) -> bool {
    if source.as_os_str().is_empty() || source.is_absolute() {
        return false;
    }
    for component in source.components() {
        let Component::Normal(value) = component else {
            return false;
        };
        if value.to_str().is_none() {
            return false;
        }
    }
    source.starts_with("server/controllers")
        || source.starts_with("server/workers")
        || source.starts_with("server/tests")
        || is_middleware(source)
}

pub fn portable(path: &Path) -> String {
    let mut parts = Vec::new();
    for component in path.components() {
        if let Component::Normal(value) = component
            && let Some(text) = value.to_str()
        {
            parts.push(text);
        }
    }
    parts.join("/")
}

pub fn supported_extension<'a>(
    source: &'a Path,
    portable: &str,
) -> Result<Option<&'a str>, Failure> {
    let name = source.file_name().and_then(|name| name.to_str());
    if matches!(
        name,
        Some("yon.js" | "middleware.js" | "yon.py" | "middleware.py")
    ) {
        return Ok(None);
    }
    let Some(extension) = name.and_then(source_extension) else {
        return Err(no_adapter(portable, "has no file extension to resolve"));
    };
    let supported = crate::convention::YonConvention::EXTENSIONS
        .iter()
        .any(|supported| supported.eq_ignore_ascii_case(extension));
    if !supported {
        return Err(unsupported_language(portable, extension));
    }
    Ok(Some(extension))
}

pub fn no_adapter(portable: &str, reason: &str) -> Failure {
    Failure::one(diagnostic(
        Failure::yckr_code(2003),
        format!("Handler source '{portable}' {reason}."),
        Some(format!(
            "Use one of the framework-owned route names: {known}. Reach a program in any \
             other language with an explicit relay(...) call.",
            known = known_extensions(),
        )),
        source_span(portable, 0, portable.len()),
    ))
}

pub fn unsupported_language(portable: &str, extension: &str) -> Failure {
    Failure::one(diagnostic(
        Failure::yckr_code(2003),
        format!("Handler source '{portable}' is written in a language Yon does not run."),
        Some(format!(
            "Yon runs {known}; '.{extension}' is not one of its framework-owned handler languages. \
             Call another program explicitly through relay(...) from a supported Handler.",
            known = known_extensions()
        )),
        None,
    ))
}

pub fn known_extensions() -> String {
    let mut names = Vec::new();
    for extension in crate::convention::YonConvention::EXTENSIONS {
        names.push(format!("yon.{extension}"));
    }
    names.join(", ")
}

pub fn declared_language(source: &Path) -> HandlerLanguage {
    let name = source.file_name().and_then(|name| name.to_str());
    match name {
        Some("yon.js" | "middleware.js") => HandlerLanguage::JavaScript,
        Some("yon.py" | "middleware.py") => HandlerLanguage::Python,
        _ => name
            .and_then(source_extension)
            .and_then(interpreted_extension)
            .unwrap_or(HandlerLanguage::Direct),
    }
}

pub fn interpreted_extension(extension: &str) -> Option<HandlerLanguage> {
    if extension.eq_ignore_ascii_case("js") {
        return Some(HandlerLanguage::JavaScript);
    }
    if extension.eq_ignore_ascii_case("py") {
        return Some(HandlerLanguage::Python);
    }
    if extension.eq_ignore_ascii_case("rb") {
        return Some(HandlerLanguage::Ruby);
    }
    if extension.eq_ignore_ascii_case("ts") {
        return Some(HandlerLanguage::TypeScript);
    }
    None
}

pub fn source_extension(name: &str) -> Option<&str> {
    let (_, extension) = name.rsplit_once('.')?;
    if extension.is_empty() || !extension.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return None;
    }
    Some(extension)
}

pub fn write_compiler_file(path: &Path, bytes: &[u8], portable: &str) -> Result<(), Failure> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| {
            invalid_source(
                portable,
                &format!("Cannot create owned compiler file: {error}"),
            )
        })?;
    file.write_all(bytes)
        .and_then(|()| file.flush())
        .and_then(|()| file.sync_all())
        .map_err(|error| {
            invalid_source(
                portable,
                &format!("Cannot durably write compiler file: {error}"),
            )
        })?;
    Ok(())
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::{
        DeclaredHandler, OwnedSourceRoot, RuntimeWorkspace, lower_annotation_entry, server_models,
        with_models,
    };
    use crate::Failure;
    use std::path::PathBuf;
    use std::sync::Arc;

    #[test]
    fn the_runtime_workspace_folder_carries_the_tool_name() {
        let workspace = RuntimeWorkspace::new("server/controllers/status.js").expect("workspace");
        let folder = workspace.path().file_name().expect("folder name");
        let name = folder.to_string_lossy();
        assert!(name.starts_with("yckr-handler-runtime-"), "{name}");
    }

    struct WorkerLanguage {
        extension: &'static str,
        model: &'static str,
        job: &'static str,
        plain_job: &'static str,
        reader: &'static str,
    }

    impl WorkerLanguage {
        const EVERY: [Self; 4] = [
            Self {
                extension: "rs",
                model: "pub struct Mirror {\n    pub name: String,\n}\n",
                job: "#[Job({\"mostseconds\":60})]\nstruct Handler {}\nimpl Handler {\n    fn POST(&self, mirror: Mirror) -> Json { Json::Null }\n}\n",
                plain_job: "#[Job({\"mostseconds\":60})]\nstruct Handler {}\nimpl Handler {\n    fn POST(&self) -> Json { Json::Null }\n}\n",
                reader: "impl YonRead for Mirror {",
            },
            Self {
                extension: "dart",
                model: "class Mirror {\n  final String name;\n  Mirror(this.name);\n}\n",
                job: "@Job({\"mostseconds\":60})\nclass Handler {\n  Object? POST(Mirror mirror) { return null; }\n}\n",
                plain_job: "@Job({\"mostseconds\":60})\nclass Handler {\n  Object? POST() { return null; }\n}\n",
                reader: "Mirror __yon_read_Mirror(Object? value)",
            },
            Self {
                extension: "rb",
                model: "class Mirror\n  # @return [Array<Mirror>]\n  attr_accessor :parts\nend\n",
                job: "#[Job({\"mostseconds\":60})]\nclass Handler\n  # @param mirror [Mirror]\n  def self.POST(mirror)\n    nil\n  end\nend\n",
                plain_job: "#[Job({\"mostseconds\":60})]\nclass Handler\n  def self.POST\n    nil\n  end\nend\n",
                reader: "Mirror => { \"parts\" => [Mirror] }",
            },
            Self {
                extension: "lua",
                model: "---@class Mirror\nMirror = {\n  ---@type string\n  name = \"\",\n}\n",
                job: "-- @Job({\"mostseconds\":60})\n---@class Handler\nHandler = {}\n\n---@param mirror Mirror\n---@return nil\nfunction Handler.POST(mirror)\nend\n",
                plain_job: "-- @Job({\"mostseconds\":60})\n---@class Handler\nHandler = {}\n\n---@return nil\nfunction Handler.POST()\nend\n",
                reader: "YonModels.field_types[Mirror]",
            },
        ];

        const RUBY: usize = 2;
        const LUA: usize = 3;
        const INPUT_FUNCTIONS: [(usize, &'static str); 2] = [
            (
                Self::RUBY,
                "module YonGenerated\n  def self.job_input(value)\n    YonModels.read(Mirror, value, YonGenerated.field_types)\n  end\nend\n",
            ),
            (
                Self::LUA,
                "YonGenerated = YonGenerated or {}\n\nfunction YonGenerated.job_input(value)\n  return YonModels.read({ model = Mirror }, value)\nend\n",
            ),
        ];

        fn worker(&self) -> PathBuf {
            PathBuf::from(format!("server/workers/mirror.{}", self.extension))
        }

        fn source_root(&self) -> Result<Arc<OwnedSourceRoot>, Failure> {
            let root = OwnedSourceRoot::new_project("mirror")?;
            let model = PathBuf::from(format!("server/models/Mirror.{}", self.extension));
            root.stage(&model, self.model.as_bytes(), "mirror")?;
            Ok(root)
        }

        fn program(&self, source: &str) -> Result<Option<String>, Failure> {
            let relative = self.worker();
            let root = self.source_root()?;
            root.stage(&relative, source.as_bytes(), "mirror")?;
            let project = root.path().to_path_buf();
            DeclaredHandler::declare(project, &relative, source.as_bytes().to_vec(), root)
                .map(|declared| declared.lowered().map(str::to_owned))
        }

        fn program_without_readers(&self, source: &str) -> Result<Option<String>, Failure> {
            let root = self.source_root()?;
            let relative = self.worker();
            let name = relative.to_string_lossy();
            let (lowered, _, _) =
                lower_annotation_entry(root.path(), &relative, source, &name, false)?;
            let models = server_models(root.path(), &relative, true)?;
            Ok(with_models(lowered, source, &models, false))
        }
    }

    #[test]
    fn a_job_worker_with_an_input_holds_the_reader_of_its_model() {
        let missing: Vec<(&str, Option<String>)> = WorkerLanguage::EVERY
            .iter()
            .map(|language| {
                (
                    language.extension,
                    language.program(language.job).expect(language.extension),
                )
            })
            .zip(&WorkerLanguage::EVERY)
            .filter(|((_, program), language)| {
                !program
                    .as_deref()
                    .is_some_and(|text| text.contains(language.reader))
            })
            .map(|(found, _)| found)
            .collect();
        assert!(missing.is_empty(), "{missing:#?}");
    }

    #[test]
    fn a_ruby_or_lua_job_worker_holds_one_function_that_reads_its_input() {
        for (language, function) in WorkerLanguage::INPUT_FUNCTIONS {
            let language = &WorkerLanguage::EVERY[language];
            let program = language
                .program(language.job)
                .expect(language.extension)
                .expect(language.extension);
            assert_eq!(program.matches("job_input").count(), 1, "{program}");
            assert!(program.contains(function), "{program}");
        }
    }

    #[test]
    fn a_lua_job_input_becomes_its_model() {
        let language = &WorkerLanguage::EVERY[WorkerLanguage::LUA];
        let program = language
            .program(language.job)
            .expect("program")
            .expect("lowered");
        let Some(printed) = crate::lua_source::LuaProgram::printed(&[
            include_str!("lua_source/lua_json.lua"),
            &program,
            "local mirror = YonGenerated.job_input({ name = \"photos\" })\nprint(getmetatable(mirror) == Mirror, mirror.name)\n",
        ]) else {
            return;
        };
        assert!(printed.contains("true\tphotos"), "{printed}");
    }

    #[test]
    fn a_job_worker_without_an_input_keeps_its_program() {
        for language in WorkerLanguage::EVERY {
            let program = language
                .program(language.plain_job)
                .expect(language.extension);
            let before = language
                .program_without_readers(language.plain_job)
                .expect(language.extension);
            assert_eq!(program, before, "{}", language.extension);
        }
    }

    #[test]
    fn a_worker_that_is_no_job_keeps_its_program() {
        let language = &WorkerLanguage::EVERY[0];
        let source = language.job.replace("#[Job({\"mostseconds\":60})]\n", "");
        let program = language.program(&source).expect("program");
        let before = language
            .program_without_readers(&source)
            .expect("program before");
        assert_eq!(program, before);
    }
}
