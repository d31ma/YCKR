use super::{
    Annotation, Declaration, Input, ManagedType, declared_type, matching, method_body,
    method_owner, method_signature, parameters, reject_python_static, validate_streaming_method,
};
use crate::Failure;
use crate::annotation_rules::AnnotationRulesExt;
use std::collections::BTreeSet;
use std::ops::Range;
use yckr_core::job_rule::JobRule;
use yckr_core::plan::{ParameterSource, Route, RouteParameter};
use yckr_core::python_parameters::PythonAnnotated;
use yckr_core::routing::RoutePath;

pub(super) struct MappedRoutes {
    pub routes: Vec<Route>,
    pub markers: Vec<Range<usize>>,
}

impl MappedRoutes {
    const RECEIVERS: [(&'static str, &'static str); 2] = [("py", "self"), ("rs", "&self")];
    const WORKER_METHOD: &'static str = "POST";
    const WORKER_MARKER: &'static str = "Schedule";
    const JOB_INPUT_SYNTAX: &'static str = "rb";
    const JOB_ONLY_INPUT_SYNTAXES: [&'static str; 10] = [
        "java", "kt", "cs", "js", "ts", "py", "php", "dart", "rs", "go",
    ];
    const MODEL_ALONE_SYNTAX: &'static str = "go";
    const REQUEST: &'static str = "request";
    const JOB_WORKER_SHAPE: &'static str = "A job worker that declares Needs builds its Handler like a controller, so POST must be one instance method that takes at most one model, the job input, for example `void POST(Mirror mirror)`";
    const WORKER_SHAPE: &'static str = "A worker that declares Needs builds its Handler like a controller, so POST must be one instance method that takes no parameters, for example `void POST()` and not `static void POST()`";

    pub(super) fn worker(input: &Input<'_>, managed: &ManagedType) -> Result<Route, Failure> {
        let methods = super::named_methods(input, managed, &[Self::WORKER_METHOD])?;
        let start = Self::worker_method(input, managed, &methods)?;
        let markers = MethodMarkers {
            verb: Self::WORKER_METHOD,
            written: Self::WORKER_MARKER,
            path: String::new(),
            status: None,
            stream: false,
            file_answer: None,
            outgoing_hosts: None,
            starts_job: None,
            stops_job: None,
            clears_jobs: None,
            at: start,
            documentation: RouteMarker::documentation_before(
                input,
                &Declaration {
                    annotations: Vec::new(),
                    start,
                },
            ),
        };
        let mut found = Self {
            routes: Vec::new(),
            markers: Vec::new(),
        };
        let route = found.method_route(input, start, &markers, "/")?;
        Self::check_worker_inputs(input, start, &route)?;
        Ok(Route {
            pattern: None,
            ..route
        })
    }

    fn check_worker_inputs(input: &Input<'_>, start: usize, route: &Route) -> Result<(), Failure> {
        let most = usize::from(Self::may_take_input(input)?);
        let shape = [Self::WORKER_SHAPE, Self::JOB_WORKER_SHAPE][most];
        let inputs = route
            .parameters
            .iter()
            .filter(|parameter| parameter.source != ParameterSource::Request)
            .count();
        if inputs > most {
            return Err(input.failure(start, shape));
        }
        Ok(())
    }

    fn may_take_input(input: &Input<'_>) -> Result<bool, Failure> {
        let relative = input.path.to_string_lossy().replace('\\', "/");
        let job = crate::job::Job::declared(&relative, input.source)?.is_some();
        Ok([job, Self::reads_job_input(input)].contains(&true))
    }

    fn mark_job_input(
        input: &Input<'_>,
        markers: &MethodMarkers,
        parameters: &mut [RouteParameter],
    ) {
        let worker = markers.written == Self::WORKER_MARKER;
        let reads = Self::reads_job_input(input);
        let fits = Self::fits_beside_others(input, parameters);
        if [worker, reads, fits] == [true, true, true] {
            Self::mark_unnamed_request(parameters);
        }
    }

    fn fits_beside_others(input: &Input<'_>, parameters: &[RouteParameter]) -> bool {
        [
            input.extension != Self::MODEL_ALONE_SYNTAX,
            parameters.len() == 1,
        ]
        .contains(&true)
    }

    fn reads_job_input(input: &Input<'_>) -> bool {
        let syntax = Self::JOB_ONLY_INPUT_SYNTAXES.contains(&input.extension);
        let job = [syntax, input.job] == [true, true];
        [job, input.extension == Self::JOB_INPUT_SYNTAX].contains(&true)
    }

    fn mark_unnamed_request(parameters: &mut [RouteParameter]) {
        parameters
            .iter_mut()
            .filter(|parameter| parameter.source == ParameterSource::Request)
            .filter(|parameter| parameter.code_name != Self::REQUEST)
            .for_each(|parameter| parameter.source = ParameterSource::Body);
    }

    fn worker_method(
        input: &Input<'_>,
        managed: &ManagedType,
        methods: &[usize],
    ) -> Result<usize, Failure> {
        methods
            .first()
            .copied()
            .ok_or_else(|| input.failure(managed.declaration, Self::WORKER_SHAPE))
    }

    fn base_path(input: &Input<'_>, declarations: &[Declaration]) -> Result<String, Failure> {
        declarations
            .iter()
            .flat_map(|declaration| &declaration.annotations)
            .find(|annotation| annotation.name == RouteMarker::CLASS)
            .filter(|annotation| !annotation.arguments.is_empty())
            .map_or_else(
                || Ok(String::new()),
                |annotation| RouteMarker::path_literal(input, annotation, "@RequestRoute"),
            )
    }

    fn reject_verb_named_methods(
        input: &Input<'_>,
        types: &[ManagedType],
        controller: &str,
    ) -> Result<(), Failure> {
        let Some(managed) = types
            .iter()
            .find(|managed| managed.provider.name == controller)
        else {
            return Ok(());
        };
        let first_method = super::controller_methods(input, managed)?.first().copied();
        first_method.map_or(Ok(()), |start| Self::refuse_verb_named_method(input, start))
    }

    fn refuse_verb_named_method(input: &Input<'_>, start: usize) -> Result<(), Failure> {
        let signature = method_signature(input, start)?;
        let verb = signature.name.to_ascii_lowercase();
        Err(input.failure(
            start,
            format!(
                "A method named {} no longer answers requests by its name. Mark it with @{}Route and give it a name that starts with '{verb}', for example {}Items(): @{}Route means the method answers {} requests",
                signature.name,
                RouteMarker::capitalized(&verb),
                verb,
                RouteMarker::capitalized(&verb),
                signature.name
            ),
        ))
    }

    fn add_route(
        &mut self,
        input: &Input<'_>,
        declaration: &Declaration,
        types: &[ManagedType],
        controller: &str,
        base: &str,
        seen: &mut BTreeSet<(Option<String>, String)>,
    ) -> Result<(), Failure> {
        let route = self.mapped_route(input, declaration, types, controller, base)?;
        let first_route = seen.insert((route.pattern.clone(), route.verb.clone()));
        RouteMarker::require(first_route, || {
            input.failure(
                declaration.start,
                format!(
                    "Two methods answer {} {}. Each route path and HTTP method pair needs one method",
                    route.verb,
                    RoutePath::template(route.pattern.as_deref().unwrap_or("/"))
                ),
            )
        })?;
        self.routes.push(route);
        Ok(())
    }

    fn check_route_count(&self, input: &Input<'_>) -> Result<(), Failure> {
        RouteMarker::require(!self.routes.is_empty(), || {
            input.failure(
                0,
                "A @RequestRoute controller needs at least one route method. Mark a method with @GetRoute, @PostRoute, @PutRoute, @PatchRoute, @DeleteRoute or @HeadRoute: @GetRoute means the method answers GET requests",
            )
        })?;
        RouteMarker::require(self.routes.len() <= RouteMarker::MAX_ROUTES, || {
            input.failure(0, "A controller may declare at most 64 route methods")
        })
    }

    fn mapped_route(
        &mut self,
        input: &Input<'_>,
        declaration: &Declaration,
        types: &[ManagedType],
        controller: &str,
        base: &str,
    ) -> Result<Route, Failure> {
        let markers = MethodMarkers::of_declaration(input, declaration)?;
        let start = declaration.start;
        let owner = method_owner(input, start, types)?;
        RouteMarker::require(owner == controller, || {
            input.failure(
                start,
                format!(
                    "@{} belongs on a method of the controller class, not on {owner}",
                    markers.written
                ),
            )
        })?;
        let signature = method_signature(input, start)?;
        markers.check_verb_prefix(input, start, &signature.name)?;
        let pattern = RoutePath::pattern(base, &markers.path)
            .map_err(|message| input.failure(markers.at, message))?;
        let mut route = self.method_route(input, start, &markers, &pattern)?;
        route.access = super::access_marker::AccessMarker::read(input, declaration)?;
        Ok(route)
    }

    fn method_route(
        &mut self,
        input: &Input<'_>,
        start: usize,
        markers: &MethodMarkers,
        pattern: &str,
    ) -> Result<Route, Failure> {
        let signature = method_signature(input, start)?;
        reject_python_static(input, start)?;
        let list = RouteMarker::parameter_list(input, start)?;
        let mut parameters = self.route_parameters(input, start, &list, pattern, markers)?;
        let written_returns =
            ReturnType::read(input, start, list.start - 1, list.end + 1, &signature.name);
        let documentation = markers.documentation.clone();
        let returns = ReturnType::documented(
            input.extension,
            &documentation,
            &mut parameters,
            written_returns,
        );
        let body = method_body(input, start, signature.end)?;
        markers.refuse_unmarked_stream(
            input,
            start,
            &signature.name,
            signature.generator,
            &body,
        )?;
        let streaming = markers.stream;
        validate_streaming_method(input, start, signature.end, streaming, &returns)?;
        markers.check_file_answer(input, start, &returns)?;
        super::outgoing_hosts_marker::OutgoingHostsMarker::check(
            input,
            start,
            markers.written,
            markers.outgoing_hosts.as_deref(),
            &returns,
        )?;
        super::job_marker::JobMarker::check(
            input,
            start,
            markers.written,
            [
                markers.starts_job.as_deref(),
                markers.stops_job.as_deref(),
                markers.clears_jobs.as_deref(),
            ],
            &returns,
        )?;
        let takes_request = parameters
            .iter()
            .any(|parameter| parameter.source == ParameterSource::Request);
        Ok(Route {
            verb: markers.verb.to_owned(),
            method: signature.name,
            streaming,
            socket: None,
            takes_request,
            pattern: Some(pattern.to_owned()),
            status: markers.status,
            parameters,
            returns,
            documentation,
            return_shape: yckr_core::shape::Shape::Any,
            error_responses: Vec::new(),
            dispatcher: false,
            access: yckr_core::route_access::RouteAccess::Missing,
            file_answer: markers.file_answer.clone(),
            changes_outgoing_hosts: markers.outgoing_hosts.clone(),
            starts_job: markers.starts_job.clone(),
            stops_job: markers.stops_job.clone(),
            clears_jobs: markers.clears_jobs.clone(),
        })
    }

    fn route_parameters(
        &mut self,
        input: &Input<'_>,
        start: usize,
        list: &Range<usize>,
        pattern: &str,
        markers: &MethodMarkers,
    ) -> Result<Vec<RouteParameter>, Failure> {
        let text = &input.code[list.clone()];
        let pieces = parameters(input, text, start)?;
        let mut result = Vec::new();
        let mut search = list.start;
        for (index, piece) in pieces.iter().enumerate() {
            let at = input.code[search..list.end]
                .find(piece.as_str())
                .map_or(search, |offset| search + offset);
            search = at + piece.len();
            result.extend(self.declared_parameter(input, start, index, at, piece)?);
        }
        Self::mark_job_input(input, markers, &mut result);
        super::go_worker_input::GoWorkerInput::check(input, start, &result)?;
        markers.check_parameters(input, start, &result, pattern)?;
        Ok(result)
    }

    fn declared_parameter(
        &mut self,
        input: &Input<'_>,
        start: usize,
        index: usize,
        at: usize,
        piece: &str,
    ) -> Result<Option<RouteParameter>, Failure> {
        let receiver = (index == 0)
            .then(|| Self::receiver(input.extension))
            .flatten();
        match receiver {
            Some(receiver) if piece == receiver => Ok(None),
            Some(_) => Err(input.failure(
                start,
                "Route methods are instance methods: annotated routes require an instance receiver, self in Python or &self in Rust, as the first parameter",
            )),
            None => self.route_parameter(input, at, piece).map(Some),
        }
    }

    fn receiver(extension: &str) -> Option<&'static str> {
        Self::RECEIVERS
            .iter()
            .find(|(language, _)| *language == extension)
            .map(|(_, receiver)| *receiver)
    }

    fn route_parameter(
        &mut self,
        input: &Input<'_>,
        at: usize,
        piece: &str,
    ) -> Result<RouteParameter, Failure> {
        let (parameter, erased) = Self::python_annotated(input, at, piece).map_or_else(
            || Self::marked_parameter(input, at, piece),
            |(annotated, found)| Self::python_parameter(input, at, annotated, found),
        )?;
        self.markers.extend(erased);
        Ok(parameter)
    }

    fn python_annotated(
        input: &Input<'_>,
        at: usize,
        piece: &str,
    ) -> Option<(PythonAnnotated, (ParameterSource, &'static str))> {
        let original = &input.source[at..at + piece.len()];
        let annotated = (input.extension == "py")
            .then(|| {
                PythonAnnotated::read(piece, original, at, |name| {
                    RouteMarker::source(name).is_some()
                })
            })
            .flatten()?;
        let found = RouteMarker::source(&annotated.marker)?;
        Some((annotated, found))
    }

    fn python_parameter(
        input: &Input<'_>,
        at: usize,
        annotated: PythonAnnotated,
        (source, written): (ParameterSource, &'static str),
    ) -> Result<(RouteParameter, Vec<Range<usize>>), Failure> {
        let name = annotated.argument.as_ref().map_or_else(
            || Ok(ParameterMarker::default_name(source, &annotated.name)),
            |argument| ParameterMarker::marker_name(input, at, argument, written),
        )?;
        let parameter = RouteParameter {
            source,
            name,
            code_name: annotated.name,
            type_text: annotated.type_text,
            shape: yckr_core::shape::Shape::Any,
        };
        Ok((parameter, Vec::from(annotated.erased)))
    }

    fn marked_parameter(
        input: &Input<'_>,
        at: usize,
        piece: &str,
    ) -> Result<(RouteParameter, Vec<Range<usize>>), Failure> {
        let marker = ParameterMarker::read_marker(input, at, piece)?;
        let declaration = marker
            .as_ref()
            .map_or(piece, |marker| &piece[marker.length..])
            .trim();
        let (code_name, type_text) = RouteMarker::name_and_type(input.extension, declaration)
            .ok_or_else(|| input.failure(at, format!("Cannot read the parameter '{piece}'")))?;
        let source = marker
            .as_ref()
            .map_or(ParameterSource::Request, |marker| marker.source);
        let erased = marker
            .as_ref()
            .map(|marker| at..at + marker.length)
            .into_iter()
            .collect();
        let name = marker
            .and_then(|marker| marker.name)
            .unwrap_or_else(|| ParameterMarker::default_name(source, &code_name));
        let parameter = RouteParameter {
            source,
            name,
            code_name,
            type_text,
            shape: yckr_core::shape::Shape::Any,
        };
        Ok((parameter, erased))
    }
}

pub(super) struct RouteMarker;

impl RouteMarker {
    pub(super) const CLASS: &'static str = "requestroute";
    const STATUS: &'static str = "responsestatus";
    const STREAM: &'static str = "stream";
    const MAX_ROUTES: usize = 64;
    const QUOTES: [char; 2] = ['"', '\''];
    const FILE: &'static str = "fileanswer";
    const VERBS: [(&'static str, &'static str, &'static str); 7] = [
        ("getroute", "GET", "GetRoute"),
        ("postroute", "POST", "PostRoute"),
        ("putroute", "PUT", "PutRoute"),
        ("patchroute", "PATCH", "PatchRoute"),
        ("deleteroute", "DELETE", "DeleteRoute"),
        ("headroute", "HEAD", "HeadRoute"),
        ("streamroute", "GET", "StreamRoute"),
    ];
    pub(super) const PHP_REQUEST_ADVICE: &'static str = "PHP reads the request from $_SERVER, $_GET, $_POST, $_COOKIE and php://input, and answers with http_response_code(), header() and echo, so a PHP method takes no request parameter. Remove the parameter and read the superglobals instead";
    const STREAM_ADVICE: &'static str = "@StreamRoute replaces @GetRoute and @Stream: it means the method answers GET requests with a stream of server-sent events. Write @StreamRoute alone and start the method name with 'stream', for example streamTicks. `yckr --k migrate fix --write` converts it";
    const SOURCES: [(&'static str, ParameterSource, &'static str); 8] = [
        ("frompath", ParameterSource::Path, "FromPath"),
        ("fromquery", ParameterSource::Query, "FromQuery"),
        ("frombody", ParameterSource::Body, "FromBody"),
        ("frombodyfile", ParameterSource::BodyFile, "FromBodyFile"),
        ("fromheader", ParameterSource::Header, "FromHeader"),
        ("fromcookie", ParameterSource::Cookie, "FromCookie"),
        ("fromidentity", ParameterSource::Identity, "FromIdentity"),
        ("fromjobs", ParameterSource::Jobs, "FromJobs"),
    ];
    const JOB_NAME: &'static str = "@FromJobs takes one job name in quotes, written in lowercase letters and digits, for example @FromJobs(\"mirror\")";
    const ONE_BODY_FILE: &'static str =
        "A request has one body, so only one parameter may use @FromBodyFile";
    const BODY_FILE_AND_BODY: &'static str = "A request has one body, so a method takes @FromBodyFile and @FromBody not together. Use @FromBodyFile to receive the body as a file, or @FromBody to receive it as a value";
    const BODY_FILE_WITHOUT_BODY: &'static str = "@FromBodyFile receives the request body as a file, and a GET, HEAD or stream request has no body. Use @PostRoute, @PutRoute or @PatchRoute";
    const ONE_IDENTITY: &'static str =
        "A request has one caller, so only one parameter may use @FromIdentity";
    const IDENTITY_ROUTES_ONLY: &'static str = "@FromIdentity fills a parameter of a route method marked @GetRoute, @PostRoute, @PutRoute, @PatchRoute, @DeleteRoute, @HeadRoute or @StreamRoute with the identity of the signed-in caller. Remove it here: an identity provider, a worker or a socket method does not receive the caller's identity";

    pub(super) fn is_method_marker(name: &str) -> bool {
        [
            name == Self::STATUS,
            name == Self::FILE,
            super::outgoing_hosts_marker::OutgoingHostsMarker::is_name(name),
            super::job_marker::JobMarker::is_name(name),
            Self::verb(name).is_some(),
        ]
        .contains(&true)
    }

    pub(super) fn is_name(name: &str) -> bool {
        [name == Self::CLASS, Self::is_method_marker(name)].contains(&true)
    }

    fn is_route_verb(written: &str) -> bool {
        Self::VERBS
            .iter()
            .any(|(_, _, verb_written)| *verb_written == written)
    }

    fn verb(name: &str) -> Option<(&'static str, &'static str)> {
        Self::VERBS
            .iter()
            .find(|(marker, _, _)| *marker == name)
            .map(|(_, verb, written)| (*verb, *written))
    }

    fn require(condition: bool, refusal: impl FnOnce() -> Failure) -> Result<(), Failure> {
        condition.then_some(()).ok_or_else(refusal)
    }

    fn capitalized(word: &str) -> String {
        let mut characters = word.chars();
        let first = characters.next().unwrap_or_default().to_ascii_uppercase();
        format!("{first}{}", characters.as_str())
    }

    fn refuse_client_marker(
        input: &Input<'_>,
        at: usize,
        name: &str,
    ) -> Result<Option<ParameterMarker>, Failure> {
        let normalized = name.replace('_', "").to_ascii_lowercase();
        let (instead, meaning) = match normalized.as_str() {
            "pathvariable" => ("FromPath", "the value comes from the path, like {id}"),
            "requestparam" => ("FromQuery", "the value comes from the query string"),
            "requestbody" => ("FromBody", "the value is the request body"),
            "requestheader" => ("FromHeader", "the value comes from a request header"),
            "cookievalue" => ("FromCookie", "the value comes from a cookie"),
            _ => return Ok(None),
        };
        Err(input.failure(
            at,
            format!(
                "On a controller route, @{name} is written @{instead}: it means {meaning}. @{name} belongs on @HTTPClient request methods"
            ),
        ))
    }

    pub(super) fn source(name: &str) -> Option<(ParameterSource, &'static str)> {
        let normalized = name
            .rsplit("::")
            .next()
            .unwrap_or(name)
            .replace('_', "")
            .to_ascii_lowercase();
        Self::SOURCES
            .iter()
            .find(|(marker, _, _)| *marker == normalized)
            .map(|(_, source, written)| (*source, *written))
    }

    pub(super) fn path_literal(
        input: &Input<'_>,
        annotation: &Annotation,
        written: &str,
    ) -> Result<String, Failure> {
        Self::quoted_inner(annotation.arguments.trim())
            .filter(|inner| !inner.contains(['"', '\'', '\\']))
            .map(str::to_owned)
            .ok_or_else(|| {
                input.failure(
                    annotation.span.start,
                    format!(
                        "{written} takes one path in quotes, for example {written}(\"/orders\"). The path says which URL the code answers"
                    ),
                )
            })
    }

    fn quoted_inner(text: &str) -> Option<&str> {
        let wrapped = Self::QUOTES
            .iter()
            .any(|quote| Self::is_wrapped_in(text, *quote));
        let quoted = [text.len() >= 2, wrapped] == [true, true];
        quoted.then(|| &text[1..text.len() - 1])
    }

    fn is_wrapped_in(text: &str, quote: char) -> bool {
        text.starts_with(quote) && text.ends_with(quote)
    }

    pub(super) fn documentation_before(input: &Input<'_>, declaration: &Declaration) -> String {
        match input.extension {
            "rb" => yckr_core::yard::Yard::comments_before(input.source, declaration.start),
            "js" | "php" => Self::doc_comment_before(input, declaration),
            _ => String::new(),
        }
    }

    fn doc_comment_before(input: &Input<'_>, declaration: &Declaration) -> String {
        let first = declaration
            .annotations
            .iter()
            .map(|annotation| annotation.span.start)
            .min()
            .unwrap_or(declaration.start);
        let before = input.source[..first].trim_end();
        before
            .strip_suffix("*/")
            .and_then(|body| body.rfind("/**").map(|open| body[open + 3..].to_owned()))
            .unwrap_or_default()
    }

    pub(super) fn parameter_list(input: &Input<'_>, start: usize) -> Result<Range<usize>, Failure> {
        match input.extension {
            "rb" => super::ruby::RubyMethod::parameter_list(input, start),
            _ => Self::bracketed_parameter_list(input, start),
        }
    }

    fn bracketed_parameter_list(input: &Input<'_>, start: usize) -> Result<Range<usize>, Failure> {
        let search_from = Self::parameters_search_start(input, start);
        let opening = input.code[search_from..]
            .find('(')
            .map(|at| search_from + at)
            .ok_or_else(|| input.failure(start, "A route method needs a parameter list"))?;
        let closing = matching(&input.code, opening, b'(', b')')
            .ok_or_else(|| input.failure(start, "Unbalanced route method parameters"))?;
        Ok(opening + 1..closing)
    }

    fn parameters_search_start(input: &Input<'_>, start: usize) -> usize {
        let suffix = &input.code[start..];
        match input.extension {
            "rs" => suffix
                .find("fn ")
                .map_or(start, |offset| start + offset + 3),
            "go" => Self::go_name_start(input, start),
            _ => start,
        }
    }

    fn go_name_start(input: &Input<'_>, start: usize) -> usize {
        input.code[start..]
            .find('(')
            .map(|at| start + at)
            .and_then(|opening| matching(&input.code, opening, b'(', b')'))
            .map_or(start, |closing| closing + 1)
    }

    pub(super) fn name_and_type(extension: &str, declaration: &str) -> Option<(String, String)> {
        let declaration = declaration.trim();
        match extension {
            "js" | "rb" => Self::untyped(declaration),
            "ts" | "py" | "kt" | "rs" => Self::colon_typed(declaration),
            "go" => Self::go_typed(declaration),
            "php" => Self::php_typed(declaration),
            _ => Self::type_first(declaration),
        }
    }

    fn simple_name(text: &str) -> Option<String> {
        let valid = [yckr_core::identifier::identifier(text), text == "request"].contains(&true);
        valid.then(|| text.to_owned())
    }

    fn untyped(declaration: &str) -> Option<(String, String)> {
        Self::simple_name(declaration).map(|name| (name, String::new()))
    }

    fn colon_typed(declaration: &str) -> Option<(String, String)> {
        let declaration = declaration.strip_prefix("mut ").unwrap_or(declaration);
        declaration.split_once(':').map_or_else(
            || Self::untyped(declaration),
            |(name, kind)| Self::colon_typed_pair(name, kind),
        )
    }

    fn colon_typed_pair(name: &str, kind: &str) -> Option<(String, String)> {
        let name = name.trim();
        let kind = Self::optional_kind(kind.trim(), name.ends_with('?'));
        Self::simple_name(name.trim_end_matches('?')).map(|name| (name, kind))
    }

    fn optional_kind(kind: &str, optional: bool) -> String {
        if optional {
            format!("{kind} | undefined")
        } else {
            kind.to_owned()
        }
    }

    fn go_typed(declaration: &str) -> Option<(String, String)> {
        let (name, kind) = declaration.split_once(char::is_whitespace)?;
        Self::simple_name(name).map(|name| (name, kind.trim().to_owned()))
    }

    fn php_typed(declaration: &str) -> Option<(String, String)> {
        let at = declaration.find('$')?;
        let name = declaration[at + 1..].trim();
        Self::simple_name(name).map(|name| (name, declaration[..at].trim().to_owned()))
    }

    fn type_first(declaration: &str) -> Option<(String, String)> {
        let declaration = declaration.strip_prefix("final ").unwrap_or(declaration);
        let at = declaration.rfind(char::is_whitespace)?;
        let name = declaration[at..].trim();
        Self::simple_name(name).map(|name| (name, declaration[..at].trim().to_owned()))
    }
}

pub(super) fn uses_request_route(declarations: &[Declaration]) -> bool {
    declarations.iter().any(|declaration| {
        declaration
            .annotations
            .iter()
            .any(|annotation| annotation.name == RouteMarker::CLASS)
    })
}

pub(super) fn mapped(
    input: &Input<'_>,
    declarations: &[Declaration],
    types: &[ManagedType],
    controller: &str,
) -> Result<MappedRoutes, Failure> {
    let base = MappedRoutes::base_path(input, declarations)?;
    MappedRoutes::reject_verb_named_methods(input, types, controller)?;
    let mut found = MappedRoutes {
        routes: Vec::new(),
        markers: Vec::new(),
    };
    let mut seen = BTreeSet::new();
    declarations
        .iter()
        .filter(|declaration| declared_type(input, declaration).is_none())
        .filter(|declaration| !super::errors::is_method(declaration))
        .try_for_each(|declaration| {
            found.add_route(input, declaration, types, controller, &base, &mut seen)
        })?;
    found.check_route_count(input)?;
    Ok(found)
}

pub(super) fn identity_route(
    input: &Input<'_>,
    start: usize,
    pattern: &str,
    found: &mut MappedRoutes,
) -> Result<Route, Failure> {
    let declaration = Declaration {
        annotations: Vec::new(),
        start,
    };
    let markers = MethodMarkers {
        verb: "GET",
        written: "IdentityProvider",
        path: String::new(),
        status: None,
        stream: false,
        file_answer: None,
        outgoing_hosts: None,
        starts_job: None,
        stops_job: None,
        clears_jobs: None,
        at: start,
        documentation: RouteMarker::documentation_before(input, &declaration),
    };
    found.method_route(input, start, &markers, pattern)
}

struct MethodMarkers {
    verb: &'static str,
    written: &'static str,
    path: String,
    status: Option<u16>,
    stream: bool,
    file_answer: Option<String>,
    outgoing_hosts: Option<String>,
    starts_job: Option<String>,
    stops_job: Option<String>,
    clears_jobs: Option<String>,
    at: usize,
    documentation: String,
}

impl MethodMarkers {
    fn of_declaration(input: &Input<'_>, declaration: &Declaration) -> Result<Self, Failure> {
        let mut mapping = None;
        let mut status = None;
        let mut file_answer = None;
        declaration.annotations.iter().try_for_each(|annotation| {
            Self::read_file_answer(input, annotation, &mut file_answer)
        })?;
        let outgoing_hosts =
            super::outgoing_hosts_marker::OutgoingHostsMarker::read(input, declaration)?;
        let starts_job = super::job_marker::JobMarker::starts(input, declaration)?;
        let stops_job = super::job_marker::JobMarker::stops(input, declaration)?;
        let clears_jobs = super::job_marker::JobMarker::clears(input, declaration)?;
        declaration
            .annotations
            .iter()
            .filter(|annotation| annotation.name != RouteMarker::FILE)
            .filter(|annotation| {
                !super::outgoing_hosts_marker::OutgoingHostsMarker::is_name(&annotation.name)
            })
            .filter(|annotation| !super::job_marker::JobMarker::is_name(&annotation.name))
            .try_for_each(|annotation| {
                Self::read_annotation(input, annotation, &mut mapping, &mut status)
            })?;
        let (verb, written, path) =
            mapping.ok_or_else(|| Self::missing_mapping(input, declaration))?;
        Ok(Self {
            verb,
            written,
            path,
            status,
            stream: written == "StreamRoute",
            file_answer,
            outgoing_hosts,
            starts_job,
            stops_job,
            clears_jobs,
            at: declaration.start,
            documentation: RouteMarker::documentation_before(input, declaration),
        })
    }

    fn read_annotation(
        input: &Input<'_>,
        annotation: &Annotation,
        mapping: &mut Option<(&'static str, &'static str, String)>,
        status: &mut Option<u16>,
    ) -> Result<(), Failure> {
        if annotation.name == RouteMarker::STREAM {
            Err(input.failure(annotation.span.start, RouteMarker::STREAM_ADVICE))
        } else if annotation.name == RouteMarker::STATUS {
            *status = Some(Self::status_code(input, annotation)?);
            Ok(())
        } else if super::access_marker::AccessMarker::is_name(&annotation.name) {
            Ok(())
        } else {
            Self::read_mapping(input, annotation, mapping)
        }
    }

    const FILE_ANSWER_VERBS: [&'static str; 2] = ["GetRoute", "PostRoute"];
    const FILE_PLACE: &'static str = "@FileAnswer belongs on a @GetRoute or @PostRoute method. The method returns the path of a file, and the server sends that file. Remove @FileAnswer or change the route annotation";
    const FILE_NAME: &'static str = "@FileAnswer takes the name of a folder from handlers.files in server/application.json, written in quotes, with only lowercase letters and digits, for example @FileAnswer(\"media\")";
    const FILE_RETURNS: &'static str = "A @FileAnswer method returns the path of the file as text, or text that may be empty when there is no file";
    const FILE_RETURNS_ADVICE: &'static str = "Change the return type to one of these";
    const NATIVE_FILE_ANSWERS: [(&'static str, &'static [&'static str]); 6] = [
        ("ts", &["Response"]),
        ("py", &["tuple[HTTPStatus, dict[str, str], str]"]),
        (
            "cs",
            &["HttpResponseMessage", "System.Net.Http.HttpResponseMessage"],
        ),
        ("rs", &["http::Response<Vec<u8>>", "Response<Vec<u8>>"]),
        ("dart", &["Response"]),
        (
            "go",
            &[
                "(string, error)",
                "*http.Response",
                "(*http.Response, error)",
            ],
        ),
    ];
    const TEXT_TYPES: [&'static str; 6] = ["string", "String", "str", "&str", "&'staticstr", "Str"];
    const OPTIONAL_WRAPPERS: [(&'static str, &'static str); 9] = [
        ("", ""),
        ("Option<", ">"),
        ("Optional<", ">"),
        ("Optional[", "]"),
        ("?", ""),
        ("*", ""),
        ("", "?"),
        ("", "|null"),
        ("", "|None"),
    ];

    fn read_file_answer(
        input: &Input<'_>,
        annotation: &Annotation,
        file_answer: &mut Option<String>,
    ) -> Result<(), Failure> {
        if annotation.name != RouteMarker::FILE {
            return Ok(());
        }
        let name = Self::file_answer_name(&annotation.arguments)
            .ok_or_else(|| input.failure(annotation.span.start, Self::FILE_NAME))?;
        *file_answer = Some(name);
        Ok(())
    }

    fn file_answer_name(arguments: &str) -> Option<String> {
        RouteMarker::quoted_inner(arguments.trim())
            .filter(|name| !name.is_empty())
            .filter(|name| {
                name.bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
            })
            .map(str::to_owned)
    }

    fn check_file_answer(
        &self,
        input: &Input<'_>,
        start: usize,
        returns: &str,
    ) -> Result<(), Failure> {
        if self.file_answer.is_none() {
            return Ok(());
        }
        RouteMarker::require(Self::FILE_ANSWER_VERBS.contains(&self.written), || {
            input.failure(start, Self::FILE_PLACE)
        })?;
        let accepted = Self::returns_file_answer(input.extension, returns);
        RouteMarker::require(accepted, || {
            input.failure(start, Self::file_returns_message(input.extension))
        })
    }

    fn returns_file_answer(extension: &str, returns: &str) -> bool {
        let plain = Self::without_spaces(returns).replace("|undefined", "|null");
        [
            plain.is_empty(),
            Self::is_text_type(&plain),
            Self::is_native_file_answer(extension, &plain),
        ]
        .contains(&true)
    }

    fn without_spaces(written: &str) -> String {
        written
            .chars()
            .filter(|letter| !letter.is_whitespace())
            .collect()
    }

    fn native_file_answers(extension: &str) -> &'static [&'static str] {
        Self::NATIVE_FILE_ANSWERS
            .iter()
            .find(|(written, _)| *written == extension)
            .map_or(&[], |(_, forms)| forms)
    }

    fn is_native_file_answer(extension: &str, plain: &str) -> bool {
        Self::native_file_answers(extension)
            .iter()
            .any(|form| Self::without_spaces(form) == plain)
    }

    fn file_returns_message(extension: &str) -> String {
        let forms = Self::native_file_answers(extension);
        let native = Self::native_file_sentence(forms);
        format!(
            "{}.{native} {}",
            Self::FILE_RETURNS,
            Self::FILE_RETURNS_ADVICE
        )
    }

    fn native_file_sentence(forms: &[&str]) -> String {
        if forms.is_empty() {
            return String::new();
        }
        format!(
            " In this language it may also return {}, with the path as the body",
            forms.join(" or ")
        )
    }

    fn is_text_type(written: &str) -> bool {
        Self::OPTIONAL_WRAPPERS
            .iter()
            .filter_map(|(before, after)| written.strip_prefix(before)?.strip_suffix(after))
            .any(|inner| Self::TEXT_TYPES.contains(&inner))
    }

    fn read_mapping(
        input: &Input<'_>,
        annotation: &Annotation,
        mapping: &mut Option<(&'static str, &'static str, String)>,
    ) -> Result<(), Failure> {
        let (verb, written) = RouteMarker::verb(&annotation.name).ok_or_else(|| {
            input.failure(
                annotation.span.start,
                "This annotation belongs on a type, not on a method",
            )
        })?;
        RouteMarker::require(mapping.is_none(), || {
            input.failure(
                annotation.span.start,
                "A method answers one HTTP method. Keep one of @GetRoute, @PostRoute, @PutRoute, @PatchRoute, @DeleteRoute, @HeadRoute or @StreamRoute",
            )
        })?;
        let path = Self::mapping_path(input, annotation, written)?;
        *mapping = Some((verb, written, path));
        Ok(())
    }

    fn mapping_path(
        input: &Input<'_>,
        annotation: &Annotation,
        written: &str,
    ) -> Result<String, Failure> {
        if annotation.arguments.is_empty() {
            Ok(String::new())
        } else {
            RouteMarker::path_literal(input, annotation, &format!("@{written}"))
        }
    }

    fn missing_mapping(input: &Input<'_>, declaration: &Declaration) -> Failure {
        if super::access_marker::AccessMarker::only_access(declaration) {
            input.failure(
                declaration.start,
                super::access_marker::AccessMarker::METHOD_ADVICE,
            )
        } else {
            input.failure(
                declaration.start,
                "@ResponseStatus needs a route annotation on the same method, such as @GetRoute or @PostRoute",
            )
        }
    }

    fn status_code(input: &Input<'_>, annotation: &Annotation) -> Result<u16, Failure> {
        annotation
            .arguments
            .trim()
            .parse::<u16>()
            .ok()
            .filter(|code| (200..=299).contains(code))
            .ok_or_else(|| {
                input.failure(
                    annotation.span.start,
                    "@ResponseStatus takes one success status number from 200 to 299, for example @ResponseStatus(201). It sets the status of a normal answer",
                )
            })
    }

    fn check_verb_prefix(
        &self,
        input: &Input<'_>,
        start: usize,
        name: &str,
    ) -> Result<(), Failure> {
        let verb = self.written.trim_end_matches("Route").to_ascii_lowercase();
        RouteMarker::require(Self::starts_with_verb(name, &verb), || {
            let example = Self::verb_example(input.extension, &verb);
            input.failure(
                start,
                format!(
                    "@{} means this method answers {} requests, so its name must start with '{verb}', for example {example}. Rename {name} or change the annotation",
                    self.written, self.verb
                ),
            )
        })
    }

    fn verb_example(extension: &str, verb: &str) -> String {
        match extension {
            "py" | "rs" | "rb" => format!("{verb}_items"),
            "cs" | "go" => format!("{}Items", RouteMarker::capitalized(verb)),
            _ => format!("{verb}Items"),
        }
    }

    fn starts_with_verb(name: &str, verb: &str) -> bool {
        let prefix_matches = name
            .get(..verb.len())
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(verb));
        prefix_matches
            && name[verb.len()..]
                .chars()
                .next()
                .is_none_or(Self::starts_next_word)
    }

    fn starts_next_word(next: char) -> bool {
        [
            next == '_',
            next.is_ascii_uppercase(),
            next.is_ascii_digit(),
        ]
        .contains(&true)
    }

    fn refuse_unmarked_stream(
        &self,
        input: &Input<'_>,
        start: usize,
        method: &str,
        generator_signature: bool,
        body: &Range<usize>,
    ) -> Result<(), Failure> {
        let generator = super::generator_body(input, body, start) || generator_signature;
        let unmarked = [generator, !self.stream] == [true, true];
        RouteMarker::require(!unmarked, || {
            input.failure(
                start,
                format!(
                    "{method} produces many values with yield, so it answers with a stream. {}",
                    RouteMarker::STREAM_ADVICE
                ),
            )
        })
    }

    fn check_parameters(
        &self,
        input: &Input<'_>,
        start: usize,
        parameters: &[RouteParameter],
        pattern: &str,
    ) -> Result<(), Failure> {
        self.check_php_request(input, start, parameters)?;
        parameters
            .iter()
            .try_for_each(|parameter| Self::check_parameter(input, start, parameter, pattern))?;
        let requests = Self::count_from(parameters, ParameterSource::Request);
        let bodies = Self::count_from(parameters, ParameterSource::Body);
        Self::check_job_names(input, start, parameters)?;
        self.check_identities(input, start, parameters)?;
        self.check_body_files(input, start, parameters, bodies)?;
        RouteMarker::require(requests <= 1, || {
            input.failure(
                start,
                "Mark each route parameter with @FromPath, @FromQuery, @FromBody, @FromHeader, @FromCookie or @FromIdentity. Only one parameter may be left unmarked, and it receives the whole request",
            )
        })?;
        RouteMarker::require(bodies <= 1, || {
            input.failure(
                start,
                "A request has one body, so only one parameter may use @FromBody",
            )
        })?;
        let get_body = [bodies == 1, self.verb == "GET"] == [true, true];
        RouteMarker::require(!get_body, || {
            input.failure(
                start,
                "@GetRoute means this method answers GET requests, and a GET request has no body. Remove @FromBody or use @PostRoute",
            )
        })
    }

    fn check_body_files(
        &self,
        input: &Input<'_>,
        start: usize,
        parameters: &[RouteParameter],
        bodies: usize,
    ) -> Result<(), Failure> {
        let files = Self::count_from(parameters, ParameterSource::BodyFile);
        RouteMarker::require(files <= 1, || {
            input.failure(start, RouteMarker::ONE_BODY_FILE)
        })?;
        RouteMarker::require([files, bodies] != [1, 1], || {
            input.failure(start, RouteMarker::BODY_FILE_AND_BODY)
        })?;
        let without_body = ["GET", "HEAD"].contains(&self.verb);
        RouteMarker::require([files == 1, without_body] != [true, true], || {
            input.failure(start, RouteMarker::BODY_FILE_WITHOUT_BODY)
        })
    }

    fn check_identities(
        &self,
        input: &Input<'_>,
        start: usize,
        parameters: &[RouteParameter],
    ) -> Result<(), Failure> {
        let identities = Self::count_from(parameters, ParameterSource::Identity);
        RouteMarker::require(identities <= 1, || {
            input.failure(start, RouteMarker::ONE_IDENTITY)
        })?;
        let route = RouteMarker::is_route_verb(self.written);
        RouteMarker::require([identities == 0, route].contains(&true), || {
            input.failure(start, RouteMarker::IDENTITY_ROUTES_ONLY)
        })
    }

    fn check_job_names(
        input: &Input<'_>,
        start: usize,
        parameters: &[RouteParameter],
    ) -> Result<(), Failure> {
        let named = parameters
            .iter()
            .filter(|parameter| parameter.source == ParameterSource::Jobs)
            .all(|parameter| JobRule::job_name(&format!("\"{}\"", parameter.name)).is_some());
        RouteMarker::require(named, || input.failure(start, RouteMarker::JOB_NAME))
    }

    fn count_from(parameters: &[RouteParameter], source: ParameterSource) -> usize {
        parameters
            .iter()
            .filter(|parameter| parameter.source == source)
            .count()
    }

    fn check_php_request(
        &self,
        input: &Input<'_>,
        start: usize,
        parameters: &[RouteParameter],
    ) -> Result<(), Failure> {
        let refused = [
            input.extension == "php",
            Self::count_from(parameters, ParameterSource::Request) > 0,
            !self.takes_job_input(parameters),
        ];
        RouteMarker::require(refused != [true, true, true], || {
            input.failure(start, RouteMarker::PHP_REQUEST_ADVICE)
        })
    }

    fn takes_job_input(&self, parameters: &[RouteParameter]) -> bool {
        let worker = self.written == MappedRoutes::WORKER_MARKER;
        let bodies = Self::count_from(parameters, ParameterSource::Body);
        [worker, bodies == 1] == [true, true]
    }

    fn check_parameter(
        input: &Input<'_>,
        start: usize,
        parameter: &RouteParameter,
        pattern: &str,
    ) -> Result<(), Failure> {
        if parameter.source == ParameterSource::Path {
            Self::check_path_variable(input, start, parameter, pattern)
        } else {
            Ok(())
        }
    }

    fn check_path_variable(
        input: &Input<'_>,
        start: usize,
        parameter: &RouteParameter,
        pattern: &str,
    ) -> Result<(), Failure> {
        let in_path = RoutePath::has_parameter(pattern, &parameter.name);
        RouteMarker::require(in_path, || {
            input.failure(
                start,
                format!(
                    "@FromPath means the value comes from the route path, but '{}' has no {{{}}} part. Add {{{}}} to the path or use another marker",
                    RoutePath::template(pattern),
                    parameter.name,
                    parameter.name
                ),
            )
        })
    }
}

pub(super) struct ReturnType;

impl ReturnType {
    const MODIFIERS: [&'static str; 16] = [
        "public",
        "private",
        "protected",
        "internal",
        "static",
        "async",
        "override",
        "virtual",
        "final",
        "synchronized",
        "abstract",
        "sealed",
        "open",
        "suspend",
        "default",
        "unsafe",
    ];

    pub(super) fn read(
        input: &Input<'_>,
        start: usize,
        opening: usize,
        after: usize,
        name: &str,
    ) -> String {
        match input.extension {
            "java" | "cs" | "dart" => Self::before_name(input, start, opening, name),
            "js" | "rb" => String::new(),
            "py" => Self::after_marker(input, after, "->", &[":"]),
            "rs" => Self::after_marker(input, after, "->", &["{", "where"]),
            "go" => Self::until(&input.source[after..], &["{"])
                .trim()
                .to_owned(),
            _ => Self::after_marker(input, after, ":", &["{", "=>", "="]),
        }
    }

    fn documented(
        extension: &str,
        documentation: &str,
        parameters: &mut [RouteParameter],
        written: String,
    ) -> String {
        match extension {
            "rb" => super::ruby::RubyMethod::read_types(documentation, parameters),
            "php" => yckr_core::php_doc::PhpDoc::read_types(documentation, parameters, written),
            _ => written,
        }
    }

    fn before_name(input: &Input<'_>, start: usize, opening: usize, name: &str) -> String {
        let prefix = input.source[start..opening].trim_end();
        let prefix = prefix.strip_suffix(name).unwrap_or(prefix);
        let mut words: Vec<&str> = prefix.split_whitespace().collect();
        words.retain(|word| !Self::MODIFIERS.contains(word));
        words.join(" ")
    }

    fn after_marker(input: &Input<'_>, after: usize, marker: &str, stops: &[&str]) -> String {
        input.source[after..]
            .trim_start()
            .strip_prefix(marker)
            .map(|value| Self::until(value, stops))
            .unwrap_or_default()
            .trim()
            .to_owned()
    }

    fn until<'a>(text: &'a str, stops: &[&str]) -> &'a str {
        let end = stops
            .iter()
            .filter_map(|stop| text.find(stop))
            .min()
            .unwrap_or(text.len());
        &text[..end]
    }
}

struct ParameterMarker {
    source: ParameterSource,
    name: Option<String>,
    length: usize,
}

impl ParameterMarker {
    const NAME_PUNCTUATION: [u8; 3] = *b"_-.";
    const MARKER_PUNCTUATION: [u8; 2] = *b"_:";
    const MAX_NAME: usize = 256;

    fn read_marker(input: &Input<'_>, at: usize, piece: &str) -> Result<Option<Self>, Failure> {
        let prefix = Self::prefix(input.extension);
        piece.strip_prefix(prefix).map_or(Ok(None), |rest| {
            Self::read_known_marker(input, at, piece, prefix, rest)
        })
    }

    fn prefix(extension: &str) -> &'static str {
        match extension {
            "rs" | "php" | "rb" => "#[",
            "cs" => "[",
            _ => "@",
        }
    }

    fn read_known_marker(
        input: &Input<'_>,
        at: usize,
        piece: &str,
        prefix: &str,
        rest: &str,
    ) -> Result<Option<Self>, Failure> {
        let length = rest
            .bytes()
            .take_while(|byte| Self::is_marker_byte(*byte))
            .count();
        let name = &rest[..length];
        RouteMarker::source(name).map_or_else(
            || RouteMarker::refuse_client_marker(input, at, name),
            |found| {
                Self::read_source_marker(input, at, piece, prefix, prefix.len() + length, found)
                    .map(Some)
            },
        )
    }

    fn is_marker_byte(byte: u8) -> bool {
        let punctuation = Self::MARKER_PUNCTUATION.contains(&byte);
        [byte.is_ascii_alphanumeric(), punctuation].contains(&true)
    }

    fn read_source_marker(
        input: &Input<'_>,
        at: usize,
        piece: &str,
        prefix: &str,
        name_end: usize,
        (source, written): (ParameterSource, &'static str),
    ) -> Result<Self, Failure> {
        RouteMarker::require(input.extension != "py", || {
            input.failure(
                at,
                yckr_core::annotation_rule::AnnotationRules::python_parameter(written),
            )
        })?;
        let (name, end) = Self::marker_arguments(input, at, piece, name_end, written)?;
        let length = Self::bracket_end(input, at, piece, prefix, end, written)?;
        Ok(Self {
            source,
            name,
            length,
        })
    }

    fn marker_arguments(
        input: &Input<'_>,
        at: usize,
        piece: &str,
        end: usize,
        written: &str,
    ) -> Result<(Option<String>, usize), Failure> {
        if piece[end..].starts_with('(') {
            Self::marker_argument(input, at, piece, end, written)
        } else {
            Ok((None, end))
        }
    }

    fn marker_argument(
        input: &Input<'_>,
        at: usize,
        piece: &str,
        end: usize,
        written: &str,
    ) -> Result<(Option<String>, usize), Failure> {
        let closing = matching(piece, end, b'(', b')')
            .ok_or_else(|| input.failure(at, format!("Close the arguments of @{written}")))?;
        let original = &input.source[at..at + piece.len()];
        let name = Self::marker_name(input, at, &original[end + 1..closing], written)?;
        Ok((Some(name), closing + 1))
    }

    fn bracket_end(
        input: &Input<'_>,
        at: usize,
        piece: &str,
        prefix: &str,
        end: usize,
        written: &str,
    ) -> Result<usize, Failure> {
        if prefix == "@" {
            return Ok(end);
        }
        RouteMarker::require(piece[end..].starts_with(']'), || {
            input.failure(at, format!("Close @{written} with ']'"))
        })?;
        Ok(end + 1)
    }

    fn marker_name(
        input: &Input<'_>,
        at: usize,
        text: &str,
        written: &str,
    ) -> Result<String, Failure> {
        RouteMarker::quoted_inner(text.trim())
            .filter(|inner| Self::is_marker_name(inner))
            .map(str::to_owned)
            .ok_or_else(|| {
                input.failure(
                    at,
                    format!(
                        "@{written} takes one name in quotes, for example @{written}(\"page_size\"). Without a name it uses the parameter name"
                    ),
                )
            })
    }

    fn default_name(source: ParameterSource, code_name: &str) -> String {
        if source == ParameterSource::Jobs {
            return String::new();
        }
        code_name.to_owned()
    }

    fn is_marker_name(inner: &str) -> bool {
        !inner.is_empty() && inner.len() <= Self::MAX_NAME && inner.bytes().all(Self::is_name_byte)
    }

    fn is_name_byte(byte: u8) -> bool {
        let punctuation = Self::NAME_PUNCTUATION.contains(&byte);
        [byte.is_ascii_alphanumeric(), punctuation].contains(&true)
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::MethodMarkers;
    use std::path::Path;
    use yckr_core::plan::{ParameterSource, Route};

    struct Sample;

    impl Sample {
        const CONTROLLERS: [(&'static str, &'static str); 10] = [
            (
                "js",
                "@RequestRoute(\"/orders\")\nclass OrdersController {\n  @GetRoute(\"/{id}\")\n  getOrder(@FromPath id, @FromQuery(\"view\") view) { return {} }\n}\n",
            ),
            (
                "ts",
                "@RequestRoute(\"/orders\")\nclass OrdersController {\n  @GetRoute(\"/{id}\")\n  getOrder(@FromPath id: number, @FromQuery(\"view\") view: string) { return {} }\n}\n",
            ),
            (
                "py",
                "from typing import Annotated\n\n@request_route(\"/orders\")\nclass OrdersController:\n    @get_route(\"/{id}\")\n    def get_order(self, id: Annotated[int, from_path], view: Annotated[str, from_query(\"view\")]):\n        return {}\n",
            ),
            (
                "php",
                "<?php\n#[RequestRoute(\"/orders\")]\nclass OrdersController {\n    #[GetRoute(\"/{id}\")]\n    public function getOrder(#[FromPath] int $id, #[FromQuery(\"view\")] string $view) { return []; }\n}\n",
            ),
            (
                "java",
                "@RequestRoute(\"/orders\")\nclass OrdersController {\n    @GetRoute(\"/{id}\")\n    public Object getOrder(@FromPath long id, @FromQuery(\"view\") String view) { return null; }\n}\n",
            ),
            (
                "kt",
                "@RequestRoute(\"/orders\")\nclass OrdersController {\n    @GetRoute(\"/{id}\")\n    fun getOrder(@FromPath id: Long, @FromQuery(\"view\") view: String): Any? { return null }\n}\n",
            ),
            (
                "cs",
                "[RequestRoute(\"/orders\")]\nclass OrdersController {\n    [GetRoute(\"/{id}\")]\n    public object GetOrder([FromPath] long id, [FromQuery(\"view\")] string view) { return null; }\n}\n",
            ),
            (
                "rs",
                "#[RequestRoute(\"/orders\")]\nstruct OrdersController {}\nimpl OrdersController {\n    fn new() -> Self { Self {} }\n    #[GetRoute(\"/{id}\")]\n    fn get_order(&self, #[FromPath] id: i64, #[FromQuery(\"view\")] view: String) -> Json { Json::Null }\n}\n",
            ),
            (
                "dart",
                "@RequestRoute(\"/orders\")\nclass OrdersController {\n  @GetRoute(\"/{id}\")\n  Object? getOrder(@FromPath int id, @FromQuery(\"view\") String view) {\n    return null;\n  }\n}\n",
            ),
            (
                "go",
                "// @RequestRoute(\"/orders\")\ntype OrdersController struct {\n}\n\n// @GetRoute(\"/{id}\")\nfunc (controller *OrdersController) GetOrder(\n// @FromPath\n id int64, \n// @FromQuery(\"view\")\n view string) any {\n\treturn nil\n}\n",
            ),
        ];

        fn routes(extension: &str, source: &str) -> (Vec<Route>, String) {
            let path = format!("server/controllers/OrdersController.{extension}");
            let parsed = super::super::parse(Path::new(&path), source)
                .unwrap_or_else(|failure| panic!("{extension}: {failure}"))
                .expect("controller");
            (parsed.plan.routes, parsed.source)
        }
    }

    #[test]
    fn every_yon_language_reads_route_methods_and_their_parameters() {
        for (extension, source) in Sample::CONTROLLERS {
            let (routes, stripped) = Sample::routes(extension, source);
            assert_eq!(routes.len(), 1, "{extension}");
            let route = &routes[0];
            assert_eq!(route.verb, "GET", "{extension}");
            assert_eq!(route.pattern.as_deref(), Some("/orders/_id"), "{extension}");
            assert_eq!(route.parameters.len(), 2, "{extension}");
            assert_eq!(
                route.parameters[0].source,
                ParameterSource::Path,
                "{extension}"
            );
            assert_eq!(route.parameters[0].name, "id", "{extension}");
            assert_eq!(
                route.parameters[1].source,
                ParameterSource::Query,
                "{extension}"
            );
            assert_eq!(route.parameters[1].name, "view", "{extension}");
            assert_eq!(route.parameters[1].code_name, "view", "{extension}");
            for marker in [
                "FromPath",
                "from_path",
                "FromQuery",
                "from_query",
                "GetRoute",
                "RequestRoute",
                "request_route",
                "get_route",
            ] {
                assert!(!stripped.contains(marker), "{extension}: {stripped}");
            }
        }
    }

    #[test]
    fn every_yon_language_reads_a_variable_that_takes_the_rest_of_the_path() {
        for (extension, source) in Sample::CONTROLLERS {
            let rest_source = source.replace("/{id}", "/{id...}");
            assert_ne!(rest_source, source, "{extension}");
            let (routes, _) = Sample::routes(extension, &rest_source);
            let route = &routes[0];
            assert_eq!(
                route.pattern.as_deref(),
                Some("/orders/_id..."),
                "{extension}"
            );
            assert_eq!(
                route.parameters[0].source,
                ParameterSource::Path,
                "{extension}"
            );
            assert_eq!(route.parameters[0].name, "id", "{extension}");
        }
    }

    #[test]
    fn every_yon_language_refuses_a_rest_variable_before_the_last_part() {
        for (extension, source) in Sample::CONTROLLERS {
            for path in ["/{id...}/lines", "/{id...}/{other...}"] {
                let refused_source = source.replace("/{id}", path);
                let file = format!("server/controllers/OrdersController.{extension}");
                let failure = super::super::parse(Path::new(&file), &refused_source)
                    .err()
                    .unwrap_or_else(|| panic!("{extension}: {path} was accepted"))
                    .to_string();
                assert!(
                    failure.contains("must be the last part"),
                    "{extension}: {failure}"
                );
                assert!(failure.contains("YC"), "{extension}: {failure}");
            }
        }
    }

    #[test]
    fn typed_languages_keep_the_parameter_types() {
        let expected = [
            ("ts", "number"),
            ("py", "int"),
            ("php", "int"),
            ("java", "long"),
            ("kt", "Long"),
            ("cs", "long"),
            ("rs", "i64"),
            ("dart", "int"),
            ("go", "int64"),
        ];
        for (extension, source) in Sample::CONTROLLERS {
            let Some((_, kind)) = expected.iter().find(|(language, _)| *language == extension)
            else {
                continue;
            };
            let (routes, _) = Sample::routes(extension, source);
            assert_eq!(routes[0].parameters[0].type_text, *kind, "{extension}");
        }
    }

    #[test]
    fn a_method_name_starts_with_its_verb_in_any_casing() {
        for name in ["get", "getOrder", "GetOrder", "get_order", "GET", "get2"] {
            assert!(MethodMarkers::starts_with_verb(name, "get"), "{name}");
        }
        for name in ["getter", "target", "ge", "post"] {
            assert!(!MethodMarkers::starts_with_verb(name, "get"), "{name}");
        }
    }

    struct IdentitySample;

    impl IdentitySample {
        const CONTROLLERS: [(&'static str, &'static str, &'static str); 12] = [
            (
                "js",
                "@RequestRoute(\"/me\")\nclass MeController {\n  @GetRoute\n  getMe(@FromIdentity caller) { return caller.user }\n}\n",
                "",
            ),
            (
                "ts",
                "@RequestRoute(\"/me\")\nclass MeController {\n  @GetRoute\n  getMe(@FromIdentity caller: Identity): string { return caller.user }\n}\n",
                "Identity",
            ),
            (
                "py",
                "from typing import Annotated\n\n@request_route(\"/me\")\nclass MeController:\n    @get_route\n    def get_me(self, caller: Annotated[Identity, from_identity]) -> str:\n        return caller.user\n",
                "Identity",
            ),
            (
                "php",
                "<?php\n#[RequestRoute(\"/me\")]\nclass MeController {\n    #[GetRoute]\n    public function getMe(#[FromIdentity] Identity $caller): string { return $caller->user; }\n}\n",
                "Identity",
            ),
            (
                "java",
                "@RequestRoute(\"/me\")\nclass MeController {\n    @GetRoute\n    public String getMe(@FromIdentity Identity caller) { return caller.user; }\n}\n",
                "Identity",
            ),
            (
                "groovy",
                "@RequestRoute(\"/me\")\nclass MeController {\n    @GetRoute\n    String getMe(@FromIdentity Identity caller) { return caller.user }\n}\n",
                "Identity",
            ),
            (
                "kt",
                "@RequestRoute(\"/me\")\nclass MeController {\n    @GetRoute\n    fun getMe(@FromIdentity caller: Identity): String { return caller.user }\n}\n",
                "Identity",
            ),
            (
                "cs",
                "[RequestRoute(\"/me\")]\nclass MeController {\n    [GetRoute]\n    public string GetMe([FromIdentity] Identity caller) { return caller.User; }\n}\n",
                "Identity",
            ),
            (
                "rs",
                "#[RequestRoute(\"/me\")]\nstruct MeController {}\nimpl MeController {\n    fn new() -> Self { Self {} }\n    #[GetRoute]\n    fn get_me(&self, #[FromIdentity] caller: Identity) -> String { caller.user }\n}\n",
                "Identity",
            ),
            (
                "dart",
                "@RequestRoute(\"/me\")\nclass MeController {\n  @GetRoute\n  String getMe(@FromIdentity Identity caller) {\n    return caller.user;\n  }\n}\n",
                "Identity",
            ),
            (
                "go",
                "// @RequestRoute(\"/me\")\ntype MeController struct {\n}\n\n// @GetRoute\nfunc (controller *MeController) GetMe(\n// @FromIdentity\n caller Identity) string {\n\treturn caller.User\n}\n",
                "Identity",
            ),
            (
                "rb",
                "#[RequestRoute(\"/me\")]\nclass MeController\n  # @param caller [Identity]\n  # @return [String]\n  #[GetRoute]\n  def get_me(\n    #[FromIdentity]\n    caller\n  )\n    caller.user\n  end\nend\n",
                "Identity",
            ),
        ];

        fn refusal(extension: &str, file: &str, source: &str) -> String {
            let path = format!("server/controllers/{file}.{extension}");
            match super::super::parse(Path::new(&path), source) {
                Ok(_) => panic!("{extension}: the parser accepted\n{source}"),
                Err(failure) => failure.diagnostics()[0].message.clone(),
            }
        }
    }

    #[test]
    fn every_yon_language_reads_the_identity_marker() {
        for (extension, source, type_text) in IdentitySample::CONTROLLERS {
            let path = format!("server/controllers/MeController.{extension}");
            let parsed = super::super::parse(Path::new(&path), source)
                .unwrap_or_else(|failure| panic!("{extension}: {failure}"))
                .expect("controller");
            let route = &parsed.plan.routes[0];
            assert_eq!(route.parameters.len(), 1, "{extension}");
            let parameter = &route.parameters[0];
            assert_eq!(parameter.source, ParameterSource::Identity, "{extension}");
            assert_eq!(parameter.name, "caller", "{extension}");
            assert_eq!(parameter.type_text, type_text, "{extension}");
            for marker in ["FromIdentity", "from_identity"] {
                assert!(
                    !parsed.source.contains(marker),
                    "{extension}: {}",
                    parsed.source
                );
            }
        }
    }

    #[test]
    fn a_method_takes_at_most_one_identity() {
        let source = "@RequestRoute(\"/me\")\nclass MeController {\n  @GetRoute\n  getMe(@FromIdentity first: Identity, @FromIdentity second: Identity): string { return first.user }\n}\n";
        let message = IdentitySample::refusal("ts", "MeController", source);
        assert!(
            message.contains("only one parameter may use @FromIdentity"),
            "{message}"
        );
    }

    #[test]
    fn an_identity_provider_does_not_receive_an_identity() {
        let source = "@IdentityProvider\nexport class AppIdentityProvider {\n  identify(@FromIdentity caller: Identity): Identity { return caller }\n}\n";
        let message = IdentitySample::refusal("ts", "AppIdentityProvider", source);
        assert!(
            message.contains("does not receive the caller's identity"),
            "{message}"
        );
    }

    struct MarkerSample;

    impl MarkerSample {
        const FILE_CONTROLLERS: [(&'static str, &'static str); 10] = [
            (
                "js",
                "@RequestRoute(\"/media\")\nclass MediaController {\n  @GetRoute(\"/{name}\")\n  @FileAnswer(\"media\")\n  getMedia(@FromPath name) { return name }\n}\n",
            ),
            (
                "ts",
                "@RequestRoute(\"/media\")\nclass MediaController {\n  @GetRoute(\"/{name}\")\n  @FileAnswer(\"media\")\n  getMedia(@FromPath name: string): string { return name }\n}\n",
            ),
            (
                "py",
                "from typing import Annotated\n\n@request_route(\"/media\")\nclass MediaController:\n    @get_route(\"/{name}\")\n    @file_answer(\"media\")\n    def get_media(self, name: Annotated[str, from_path]) -> str:\n        return name\n",
            ),
            (
                "php",
                "<?php\n#[RequestRoute(\"/media\")]\nclass MediaController {\n    #[GetRoute(\"/{name}\")]\n    #[FileAnswer(\"media\")]\n    public function getMedia(#[FromPath] string $name): string { return $name; }\n}\n",
            ),
            (
                "java",
                "@RequestRoute(\"/media\")\nclass MediaController {\n    @GetRoute(\"/{name}\")\n    @FileAnswer(\"media\")\n    public String getMedia(@FromPath String name) { return name; }\n}\n",
            ),
            (
                "kt",
                "@RequestRoute(\"/media\")\nclass MediaController {\n    @GetRoute(\"/{name}\")\n    @FileAnswer(\"media\")\n    fun getMedia(@FromPath name: String): String? { return name }\n}\n",
            ),
            (
                "cs",
                "[RequestRoute(\"/media\")]\nclass MediaController {\n    [GetRoute(\"/{name}\")]\n    [FileAnswer(\"media\")]\n    public string GetMedia([FromPath] string name) { return name; }\n}\n",
            ),
            (
                "rs",
                "#[RequestRoute(\"/media\")]\nstruct MediaController {}\nimpl MediaController {\n    fn new() -> Self { Self {} }\n    #[GetRoute(\"/{name}\")]\n    #[FileAnswer(\"media\")]\n    fn get_media(&self, #[FromPath] name: String) -> String { name }\n}\n",
            ),
            (
                "dart",
                "@RequestRoute(\"/media\")\nclass MediaController {\n  @GetRoute(\"/{name}\")\n  @FileAnswer(\"media\")\n  String getMedia(@FromPath String name) {\n    return name;\n  }\n}\n",
            ),
            (
                "go",
                "// @RequestRoute(\"/media\")\ntype MediaController struct {\n}\n\n// @GetRoute(\"/{name}\")\n// @FileAnswer(\"media\")\nfunc (controller *MediaController) GetMedia(\n// @FromPath\n name string) string {\n\treturn name\n}\n",
            ),
        ];

        const NATIVE_FILE_FORMS: [(&'static str, &'static str, &'static str); 8] = [
            ("ts", "): string {", "): Response {"),
            (
                "py",
                "-> str:",
                "-> tuple[HTTPStatus, dict[str, str], str]:",
            ),
            (
                "cs",
                "public string GetMedia",
                "public HttpResponseMessage GetMedia",
            ),
            ("rs", "-> String {", "-> http::Response<Vec<u8>> {"),
            ("dart", "String getMedia", "Response getMedia"),
            ("go", ") string {", ") (string, error) {"),
            ("go", ") string {", ") *http.Response {"),
            ("go", ") string {", ") (*http.Response, error) {"),
        ];

        fn file_source(extension: &str) -> String {
            let found = Self::FILE_CONTROLLERS
                .iter()
                .find(|(written, _)| *written == extension);
            found.expect("file controller").1.to_owned()
        }

        fn head_source(source: &str) -> String {
            source
                .replace("GetRoute", "HeadRoute")
                .replace("get_route", "head_route")
                .replace("getOrder", "headOrder")
                .replace("GetOrder", "HeadOrder")
                .replace("get_order", "head_order")
        }

        fn ts_media(markers: &str, method: &str) -> String {
            format!(
                "@RequestRoute(\"/media\")\nclass MediaController {{\n  {markers}\n  {method}\n}}\n"
            )
        }

        fn body_file_source(source: &str) -> String {
            source
                .replace("  @FileAnswer(\"media\")\n", "")
                .replace("    @FileAnswer(\"media\")\n", "")
                .replace("    @file_answer(\"media\")\n", "")
                .replace("    #[FileAnswer(\"media\")]\n", "")
                .replace("    [FileAnswer(\"media\")]\n", "")
                .replace("// @FileAnswer(\"media\")\n", "")
                .replace("\"/{name}\"", "\"/upload\"")
                .replace("GetRoute", "PutRoute")
                .replace("get_route", "put_route")
                .replace("getMedia", "putMedia")
                .replace("GetMedia", "PutMedia")
                .replace("get_media", "put_media")
                .replace("FromPath", "FromBodyFile")
                .replace("from_path", "from_body_file")
        }

        fn refusal(extension: &str, source: &str) -> String {
            let path = format!("server/controllers/MediaController.{extension}");
            match super::super::parse(Path::new(&path), source) {
                Err(failure) => failure.to_string(),
                Ok(_) => String::from("accepted"),
            }
        }
    }

    #[test]
    fn every_yon_language_reads_a_head_route() {
        for (extension, source) in Sample::CONTROLLERS {
            let head = MarkerSample::head_source(source);
            let (routes, stripped) = Sample::routes(extension, &head);
            assert_eq!(routes.len(), 1, "{extension}");
            assert_eq!(routes[0].verb, "HEAD", "{extension}");
            assert!(!stripped.contains("HeadRoute"), "{extension}: {stripped}");
            assert!(!stripped.contains("head_route"), "{extension}: {stripped}");
        }
    }

    #[test]
    fn a_head_route_name_starts_with_head() {
        let source = MarkerSample::ts_media(
            "@HeadRoute(\"/{name}\")",
            "getMedia(@FromPath name: string): string { return name }",
        );
        let message = MarkerSample::refusal("ts", &source);
        assert!(message.contains("must start with 'head'"), "{message}");
    }

    #[test]
    fn every_yon_language_reads_a_file_answer() {
        for (extension, source) in MarkerSample::FILE_CONTROLLERS {
            let path = format!("server/controllers/MediaController.{extension}");
            let parsed = super::super::parse(Path::new(&path), source)
                .unwrap_or_else(|failure| panic!("{extension}: {failure}"))
                .expect("controller");
            let routes = parsed.plan.routes;
            assert_eq!(routes.len(), 1, "{extension}");
            assert_eq!(
                routes[0].file_answer.as_deref(),
                Some("media"),
                "{extension}"
            );
            assert!(
                !parsed.source.contains("FileAnswer"),
                "{extension}: {}",
                parsed.source
            );
            assert!(
                !parsed.source.contains("file_answer"),
                "{extension}: {}",
                parsed.source
            );
        }
    }

    #[test]
    fn a_route_without_a_file_answer_has_none() {
        let (routes, _) = Sample::routes("ts", Sample::CONTROLLERS[1].1);
        assert_eq!(routes[0].file_answer, None);
    }

    #[test]
    fn a_post_route_may_answer_with_a_file() {
        let source = MarkerSample::ts_media(
            "@PostRoute(\"/{name}\")\n  @FileAnswer(\"media\")",
            "postMedia(@FromPath name: string): string { return name }",
        );
        let path = "server/controllers/MediaController.ts";
        let parsed = super::super::parse(Path::new(path), &source)
            .unwrap_or_else(|failure| panic!("{failure}"))
            .expect("controller");
        assert_eq!(parsed.plan.routes[0].file_answer.as_deref(), Some("media"));
    }

    #[test]
    fn a_file_answer_on_put_is_refused() {
        let source = MarkerSample::ts_media(
            "@PutRoute(\"/{name}\")\n  @FileAnswer(\"media\")",
            "putMedia(@FromPath name: string): string { return name }",
        );
        let message = MarkerSample::refusal("ts", &source);
        assert!(
            message.contains("@FileAnswer belongs on a @GetRoute or @PostRoute method"),
            "{message}"
        );
    }

    #[test]
    fn a_file_answer_on_a_stream_is_refused() {
        let source = MarkerSample::ts_media(
            "@StreamRoute(\"/{name}\")\n  @FileAnswer(\"media\")",
            "async *streamMedia(@FromPath name: string): AsyncGenerator<string> { yield name }",
        );
        let message = MarkerSample::refusal("ts", &source);
        assert!(
            message.contains("@FileAnswer belongs on a @GetRoute or @PostRoute method"),
            "{message}"
        );
    }

    #[test]
    fn a_file_answer_with_a_wrong_name_is_refused() {
        for name in ["\"Media\"", "\"my-files\"", "\"\"", ""] {
            let markers = format!("@GetRoute(\"/{{name}}\")\n  @FileAnswer({name})");
            let source = MarkerSample::ts_media(
                &markers,
                "getMedia(@FromPath name: string): string { return name }",
            );
            let message = MarkerSample::refusal("ts", &source);
            assert!(
                message.contains("lowercase letters and digits"),
                "{name}: {message}"
            );
        }
    }

    #[test]
    fn a_file_answer_with_a_wrong_return_type_is_refused() {
        let source = MarkerSample::ts_media(
            "@GetRoute(\"/{name}\")\n  @FileAnswer(\"media\")",
            "getMedia(@FromPath name: string): number { return 1 }",
        );
        let message = MarkerSample::refusal("ts", &source);
        assert!(
            message.contains("returns the path of the file as text"),
            "{message}"
        );
    }

    #[test]
    fn a_file_answer_may_return_text_that_may_be_empty() {
        for returns in ["string | null", "string | undefined"] {
            let method = format!("getMedia(@FromPath name: string): {returns} {{ return name }}");
            let source =
                MarkerSample::ts_media("@GetRoute(\"/{name}\")\n  @FileAnswer(\"media\")", &method);
            assert_eq!(
                MarkerSample::refusal("ts", &source),
                "accepted",
                "{returns}"
            );
        }
    }

    #[test]
    fn a_file_answer_may_return_the_native_answer_of_its_language() {
        for (extension, text_form, native_form) in MarkerSample::NATIVE_FILE_FORMS {
            let source = MarkerSample::file_source(extension).replace(text_form, native_form);
            assert_eq!(
                MarkerSample::refusal(extension, &source),
                "accepted",
                "{extension}: {native_form}"
            );
        }
    }

    #[test]
    fn a_go_file_answer_with_a_number_and_an_error_is_refused_with_the_go_forms() {
        let source = MarkerSample::file_source("go").replace(") string {", ") (int, error) {");
        let message = MarkerSample::refusal("go", &source);
        assert!(message.contains("(string, error)"), "{message}");
        assert!(message.contains("(*http.Response, error)"), "{message}");
    }

    #[test]
    fn a_file_answer_refusal_names_the_native_answer_of_the_language() {
        let source = MarkerSample::file_source("cs")
            .replace("public string GetMedia", "public int GetMedia");
        let message = MarkerSample::refusal("cs", &source);
        assert!(message.contains("HttpResponseMessage"), "{message}");
    }

    #[test]
    fn a_java_file_answer_refusal_names_only_text() {
        let source = MarkerSample::file_source("java")
            .replace("public String getMedia", "public int getMedia");
        let message = MarkerSample::refusal("java", &source);
        assert!(!message.contains("may also return"), "{message}");
    }

    #[test]
    fn every_yon_language_reads_a_body_file_as_text() {
        for (extension, source) in MarkerSample::FILE_CONTROLLERS {
            let body_file = MarkerSample::body_file_source(source);
            let (routes, stripped) = Sample::routes(extension, &body_file);
            assert_eq!(routes.len(), 1, "{extension}");
            assert_eq!(routes[0].verb, "PUT", "{extension}");
            assert_eq!(
                routes[0].parameters[0].source,
                ParameterSource::BodyFile,
                "{extension}"
            );
            assert!(
                !stripped.contains("FromBodyFile"),
                "{extension}: {stripped}"
            );
            assert!(
                !stripped.contains("from_body_file"),
                "{extension}: {stripped}"
            );
        }
    }

    #[test]
    fn every_yon_language_reads_a_parameter_filled_from_jobs() {
        for (extension, source) in MarkerSample::FILE_CONTROLLERS {
            let jobs = MarkerSample::body_file_source(source)
                .replace("FromBodyFile", "FromJobs(\"mirror\")")
                .replace("from_body_file", "from_jobs(\"mirror\")");
            let (routes, stripped) = Sample::routes(extension, &jobs);
            assert_eq!(routes.len(), 1, "{extension}");
            assert_eq!(
                routes[0].parameters[0].source,
                ParameterSource::Jobs,
                "{extension}"
            );
            assert_eq!(routes[0].parameters[0].name, "mirror", "{extension}");
            assert!(!stripped.contains("FromJobs"), "{extension}: {stripped}");
            assert!(!stripped.contains("from_jobs"), "{extension}: {stripped}");
        }
    }

    #[test]
    fn a_parameter_filled_from_jobs_needs_a_job_name() {
        for marker in [
            "@FromJobs",
            "@FromJobs(\"Mirror\")",
            "@FromJobs(\"\")",
            "@FromJobs(\"mirror-1\")",
        ] {
            let source = MarkerSample::ts_media(
                "@GetRoute(\"/runs\")",
                &format!("getMedia({marker} runs: string): string {{ return runs }}"),
            );
            let message = MarkerSample::refusal("ts", &source);
            assert!(
                message.contains("@FromJobs takes one"),
                "{marker}: {message}"
            );
        }
    }

    #[test]
    fn a_post_or_patch_route_may_take_a_body_file() {
        for verb in ["@PostRoute(\"/upload\")", "@PatchRoute(\"/upload\")"] {
            let method = if verb.contains("Post") {
                "postMedia"
            } else {
                "patchMedia"
            };
            let source = MarkerSample::ts_media(
                verb,
                &format!("{method}(@FromBodyFile file: string): string {{ return file }}"),
            );
            let message = MarkerSample::refusal("ts", &source);
            assert_eq!(message, "accepted", "{verb}");
        }
    }

    #[test]
    fn two_body_files_in_one_method_are_refused() {
        let source = MarkerSample::ts_media(
            "@PutRoute(\"/upload\")",
            "putMedia(@FromBodyFile first: string, @FromBodyFile second: string): string { return first }",
        );
        let message = MarkerSample::refusal("ts", &source);
        assert!(
            message.contains("only one parameter may use @FromBodyFile"),
            "{message}"
        );
    }

    #[test]
    fn a_body_file_with_a_body_is_refused() {
        let source = MarkerSample::ts_media(
            "@PutRoute(\"/upload\")",
            "putMedia(@FromBodyFile file: string, @FromBody note: string): string { return file }",
        );
        let message = MarkerSample::refusal("ts", &source);
        assert!(message.contains("@FromBodyFile and @FromBody"), "{message}");
    }

    #[test]
    fn a_body_file_on_get_head_or_a_stream_is_refused() {
        let cases = [
            (
                "@GetRoute(\"/upload\")",
                "getMedia(@FromBodyFile file: string): string { return file }",
            ),
            (
                "@HeadRoute(\"/upload\")",
                "headMedia(@FromBodyFile file: string): string { return file }",
            ),
            (
                "@StreamRoute(\"/upload\")",
                "async *streamMedia(@FromBodyFile file: string) { yield file }",
            ),
        ];
        for (verb, method) in cases {
            let source = MarkerSample::ts_media(verb, method);
            let message = MarkerSample::refusal("ts", &source);
            assert!(message.contains("has no body"), "{verb}: {message}");
        }
    }

    #[test]
    fn ruby_reads_a_body_file_as_text() {
        let source = "#[RequestRoute(\"/media\")]\nclass MediaController\n  # @param file [String]\n  # @return [String]\n  #[PutRoute(\"/upload\")]\n  def put_media(\n    #[FromBodyFile]\n    file\n  )\n    return file\n  end\nend\n";
        let (routes, stripped) = Sample::routes("rb", source);
        assert_eq!(routes[0].parameters[0].source, ParameterSource::BodyFile);
        assert_eq!(routes[0].parameters[0].type_text, "String");
        assert!(!stripped.contains("FromBodyFile"), "{stripped}");
    }

    struct OutgoingSample;

    impl OutgoingSample {
        const CONTROLLERS: [(&'static str, &'static str); 11] = [
            (
                "js",
                "@RequestRoute(\"/hosts\")\nclass HostsController {\n  @PutRoute(\"/list\")\n  @Allow(Admin)\n  @ChangesOutgoingHosts(\"buckets\")\n  putHosts(@FromBody hosts) { return hosts }\n}\n",
            ),
            (
                "ts",
                "@RequestRoute(\"/hosts\")\nclass HostsController {\n  @PutRoute(\"/list\")\n  @Allow(Admin)\n  @ChangesOutgoingHosts(\"buckets\")\n  putHosts(@FromBody hosts: OutgoingHost[]): OutgoingHost[] { return hosts }\n}\n",
            ),
            (
                "py",
                "from typing import Annotated\n\n@request_route(\"/hosts\")\nclass HostsController:\n    @put_route(\"/list\")\n    @allow(Admin)\n    @changes_outgoing_hosts(\"buckets\")\n    def put_hosts(self, hosts: Annotated[list[OutgoingHost], from_body]) -> list[OutgoingHost]:\n        return hosts\n",
            ),
            (
                "php",
                "<?php\n#[RequestRoute(\"/hosts\")]\nclass HostsController {\n    #[PutRoute(\"/list\")]\n    #[Allow(Admin::class)]\n    #[ChangesOutgoingHosts(\"buckets\")]\n    public function putHosts(#[FromBody] array $hosts): array { return $hosts; }\n}\n",
            ),
            (
                "java",
                "@RequestRoute(\"/hosts\")\nclass HostsController {\n    @PutRoute(\"/list\")\n    @Allow(Admin.class)\n    @ChangesOutgoingHosts(\"buckets\")\n    public List<OutgoingHost> putHosts(@FromBody List<OutgoingHost> hosts) { return hosts; }\n}\n",
            ),
            (
                "kt",
                "@RequestRoute(\"/hosts\")\nclass HostsController {\n    @PutRoute(\"/list\")\n    @Allow(Admin::class)\n    @ChangesOutgoingHosts(\"buckets\")\n    fun putHosts(@FromBody hosts: List<OutgoingHost>): List<OutgoingHost> { return hosts }\n}\n",
            ),
            (
                "cs",
                "[RequestRoute(\"/hosts\")]\nclass HostsController {\n    [PutRoute(\"/list\")]\n    [Allow(typeof(Admin))]\n    [ChangesOutgoingHosts(\"buckets\")]\n    public List<OutgoingHost> PutHosts([FromBody] List<OutgoingHost> hosts) { return hosts; }\n}\n",
            ),
            (
                "rs",
                "#[RequestRoute(\"/hosts\")]\nstruct HostsController {}\nimpl HostsController {\n    fn new() -> Self { Self {} }\n    #[PutRoute(\"/list\")]\n    #[Allow(Admin)]\n    #[ChangesOutgoingHosts(\"buckets\")]\n    fn put_hosts(&self, #[FromBody] hosts: Vec<OutgoingHost>) -> Vec<OutgoingHost> { hosts }\n}\n",
            ),
            (
                "dart",
                "@RequestRoute(\"/hosts\")\nclass HostsController {\n  @PutRoute(\"/list\")\n  @Allow(Admin)\n  @ChangesOutgoingHosts(\"buckets\")\n  List<OutgoingHost> putHosts(@FromBody List<OutgoingHost> hosts) {\n    return hosts;\n  }\n}\n",
            ),
            (
                "go",
                "// @RequestRoute(\"/hosts\")\ntype HostsController struct {\n}\n\n// @PutRoute(\"/list\")\n// @Allow(Admin)\n// @ChangesOutgoingHosts(\"buckets\")\nfunc (controller *HostsController) PutHosts(\n// @FromBody\n hosts []OutgoingHost) []OutgoingHost {\n\treturn hosts\n}\n",
            ),
            (
                "rb",
                "#[RequestRoute(\"/hosts\")]\nclass HostsController\n  # @param hosts [Array<OutgoingHost>]\n  # @return [Array<OutgoingHost>]\n  #[PutRoute(\"/list\")]\n  #[Allow(Admin)]\n  #[ChangesOutgoingHosts(\"buckets\")]\n  def put_hosts(\n    #[FromBody]\n    hosts\n  )\n    return hosts\n  end\nend\n",
            ),
        ];

        fn parse(extension: &str, source: &str) -> Result<(Vec<Route>, String), String> {
            let path = format!("server/controllers/HostsController.{extension}");
            match super::super::parse(Path::new(&path), source) {
                Ok(Some(parsed)) => Ok((parsed.plan.routes, parsed.source)),
                Ok(None) => Err(String::from("not a controller")),
                Err(failure) => Err(failure.to_string()),
            }
        }

        fn go() -> String {
            Self::CONTROLLERS
                .iter()
                .find(|(extension, _)| *extension == "go")
                .map(|(_, source)| (*source).to_owned())
                .unwrap_or_default()
        }

        fn ts(markers: &str, method: &str) -> String {
            format!(
                "@RequestRoute(\"/hosts\")\nclass HostsController {{\n  {markers}\n  {method}\n}}\n"
            )
        }

        fn refusal(source: &str) -> String {
            match Self::parse("ts", source) {
                Err(message) => message,
                Ok(_) => String::from("accepted"),
            }
        }
    }

    #[test]
    fn every_yon_language_reads_a_method_that_changes_outgoing_hosts() {
        for (extension, source) in OutgoingSample::CONTROLLERS {
            let (routes, stripped) = OutgoingSample::parse(extension, source)
                .unwrap_or_else(|message| panic!("{extension}: {message}"));
            assert_eq!(routes.len(), 1, "{extension}");
            assert_eq!(
                routes[0].changes_outgoing_hosts.as_deref(),
                Some("buckets"),
                "{extension}"
            );
            assert!(
                !stripped.contains("ChangesOutgoingHosts"),
                "{extension}: {stripped}"
            );
            assert!(
                !stripped.contains("changes_outgoing_hosts"),
                "{extension}: {stripped}"
            );
        }
    }

    #[test]
    fn a_go_method_may_return_the_hosts_and_an_error() {
        let source = OutgoingSample::go()
            .replace(
                " []OutgoingHost) []OutgoingHost {",
                " []OutgoingHost) ([]OutgoingHost, error) {",
            )
            .replace("return hosts\n", "return hosts, nil\n");
        let (routes, _) =
            OutgoingSample::parse("go", &source).unwrap_or_else(|message| panic!("{message}"));
        assert_eq!(routes[0].changes_outgoing_hosts.as_deref(), Some("buckets"));
    }

    #[test]
    fn a_go_method_with_text_and_an_error_is_refused_with_the_go_form() {
        let source = OutgoingSample::go().replace(
            " []OutgoingHost) []OutgoingHost {",
            " []OutgoingHost) (string, error) {",
        );
        let message = OutgoingSample::parse("go", &source)
            .err()
            .unwrap_or_default();
        assert!(message.contains("([]Model, error)"), "{message}");
    }

    #[test]
    fn a_typescript_method_with_a_go_error_form_names_no_go_form() {
        let source = OutgoingSample::ts(
            "@PutRoute(\"/list\")\n  @Allow(Admin)\n  @ChangesOutgoingHosts(\"buckets\")",
            "putHosts(@FromBody hosts: OutgoingHost[]): string { return '' }",
        );
        let message = OutgoingSample::refusal(&source);
        assert!(
            message.contains("Change the return type to a list"),
            "{message}"
        );
        assert!(!message.contains("error)"), "{message}");
    }

    #[test]
    fn a_route_without_the_marker_changes_no_outgoing_hosts() {
        let (routes, _) = Sample::routes("ts", Sample::CONTROLLERS[1].1);
        assert_eq!(routes[0].changes_outgoing_hosts, None);
    }

    #[test]
    fn the_class_allow_rule_is_enough_for_outgoing_hosts() {
        let source = "@RequestRoute(\"/hosts\")\n@Allow(Admin)\nclass HostsController {\n  @PostRoute(\"/list\")\n  @ChangesOutgoingHosts(\"buckets\")\n  postHosts(@FromBody hosts: OutgoingHost[]): Array<OutgoingHost> { return hosts }\n}\n";
        let (routes, _) =
            OutgoingSample::parse("ts", source).unwrap_or_else(|message| panic!("{message}"));
        assert_eq!(routes[0].changes_outgoing_hosts.as_deref(), Some("buckets"));
    }

    #[test]
    fn outgoing_hosts_without_allow_are_refused() {
        let cases = [
            "@PutRoute(\"/list\")",
            "@PutRoute(\"/list\")\n  @Public",
            "@PutRoute(\"/list\")\n  @SignedIn",
        ];
        for markers in cases {
            let source = OutgoingSample::ts(
                &format!("{markers}\n  @ChangesOutgoingHosts(\"buckets\")"),
                "putHosts(@FromBody hosts: OutgoingHost[]): OutgoingHost[] { return hosts }",
            );
            let message = OutgoingSample::refusal(&source);
            assert!(
                message.contains("@ChangesOutgoingHosts needs @Allow with a role"),
                "{markers}: {message}"
            );
        }
    }

    #[test]
    fn outgoing_hosts_on_get_head_or_a_stream_are_refused() {
        let cases = [
            (
                "@GetRoute(\"/list\")",
                "getHosts(): OutgoingHost[] { return [] }",
            ),
            (
                "@HeadRoute(\"/list\")",
                "headHosts(): OutgoingHost[] { return [] }",
            ),
            (
                "@StreamRoute(\"/list\")",
                "async *streamHosts(): AsyncGenerator<OutgoingHost> { yield host }",
            ),
        ];
        for (verb, method) in cases {
            let source = OutgoingSample::ts(
                &format!("{verb}\n  @Allow(Admin)\n  @ChangesOutgoingHosts(\"buckets\")"),
                method,
            );
            let message = OutgoingSample::refusal(&source);
            assert!(
                message.contains("@ChangesOutgoingHosts belongs on a @PostRoute, @PutRoute, @PatchRoute or @DeleteRoute method"),
                "{verb}: {message}"
            );
        }
    }

    #[test]
    fn outgoing_hosts_with_a_wrong_return_type_are_refused() {
        let source = OutgoingSample::ts(
            "@PutRoute(\"/list\")\n  @Allow(Admin)\n  @ChangesOutgoingHosts(\"buckets\")",
            "putHosts(@FromBody hosts: OutgoingHost[]): string { return \"\" }",
        );
        let message = OutgoingSample::refusal(&source);
        assert!(
            message.contains("returns the full new list of hosts"),
            "{message}"
        );
    }

    #[test]
    fn outgoing_hosts_without_a_group_name_are_refused() {
        for written in ["", "(\"\")", "(\"Buckets\")", "(buckets)"] {
            let source = OutgoingSample::ts(
                &format!("@PutRoute(\"/list\")\n  @Allow(Admin)\n  @ChangesOutgoingHosts{written}"),
                "putHosts(@FromBody hosts: OutgoingHost[]): OutgoingHost[] { return hosts }",
            );
            let message = OutgoingSample::refusal(&source);
            assert!(
                message.contains("takes the name of a group from outgoing.runtime"),
                "{written}: {message}"
            );
        }
    }

    struct JobSample;

    impl JobSample {
        fn swapped(source: &str, marker: &str, snake: &str) -> String {
            source
                .replace(
                    "ChangesOutgoingHosts(\"buckets\")",
                    &format!("{marker}(\"mirror\")"),
                )
                .replace(
                    "changes_outgoing_hosts(\"buckets\")",
                    &format!("{snake}(\"mirror\")"),
                )
        }

        fn refusal(markers: &str, method: &str) -> String {
            OutgoingSample::refusal(&OutgoingSample::ts(markers, method))
        }
    }

    #[test]
    fn every_yon_language_reads_a_method_that_starts_a_job() {
        for (extension, source) in OutgoingSample::CONTROLLERS {
            let written = JobSample::swapped(source, "StartsJob", "starts_job");
            let (routes, stripped) = OutgoingSample::parse(extension, &written)
                .unwrap_or_else(|message| panic!("{extension}: {message}"));
            assert_eq!(
                routes[0].starts_job.as_deref(),
                Some("mirror"),
                "{extension}"
            );
            assert_eq!(routes[0].stops_job, None, "{extension}");
            assert!(!stripped.contains("StartsJob"), "{extension}: {stripped}");
            assert!(!stripped.contains("starts_job"), "{extension}: {stripped}");
        }
    }

    #[test]
    fn a_method_that_stops_a_job_is_read_in_several_languages() {
        let cases = [
            (
                "ts",
                "@RequestRoute(\"/m\")\nclass HostsController {\n  @DeleteRoute(\"/{id}\")\n  @Allow(Admin)\n  @StopsJob(\"mirror\")\n  deleteM(@FromPath id: string): string { return id }\n}\n",
            ),
            (
                "py",
                "from typing import Annotated\n\n@request_route(\"/m\")\nclass HostsController:\n    @delete_route(\"/{id}\")\n    @allow(Admin)\n    @stops_job(\"mirror\")\n    def delete_m(self, id: Annotated[str, from_path]) -> str:\n        return id\n",
            ),
            (
                "java",
                "@RequestRoute(\"/m\")\nclass HostsController {\n    @DeleteRoute(\"/{id}\")\n    @Allow(Admin)\n    @StopsJob(\"mirror\")\n    public String deleteM(@FromPath String id) { return id; }\n}\n",
            ),
            (
                "rs",
                "#[RequestRoute(\"/m\")]\nstruct HostsController {}\nimpl HostsController {\n    fn new() -> Self { Self {} }\n    #[DeleteRoute(\"/{id}\")]\n    #[Allow(Admin)]\n    #[StopsJob(\"mirror\")]\n    fn delete_m(&self, #[FromPath] id: String) -> String { id }\n}\n",
            ),
        ];
        for (extension, source) in cases {
            let (routes, stripped) = OutgoingSample::parse(extension, source)
                .unwrap_or_else(|message| panic!("{extension}: {message}"));
            assert_eq!(
                routes[0].stops_job.as_deref(),
                Some("mirror"),
                "{extension}"
            );
            assert!(!stripped.contains("StopsJob"), "{extension}: {stripped}");
            assert!(!stripped.contains("stops_job"), "{extension}: {stripped}");
        }
    }

    #[test]
    fn every_yon_language_reads_a_method_that_clears_jobs() {
        for (extension, source) in OutgoingSample::CONTROLLERS {
            let written = JobSample::swapped(source, "ClearsJobs", "clears_jobs");
            let (routes, stripped) = OutgoingSample::parse(extension, &written)
                .unwrap_or_else(|message| panic!("{extension}: {message}"));
            assert_eq!(
                routes[0].clears_jobs.as_deref(),
                Some("mirror"),
                "{extension}"
            );
            assert_eq!(routes[0].starts_job, None, "{extension}");
            assert_eq!(routes[0].stops_job, None, "{extension}");
            assert!(!stripped.contains("ClearsJobs"), "{extension}: {stripped}");
            assert!(!stripped.contains("clears_jobs"), "{extension}: {stripped}");
        }
    }

    #[test]
    fn a_method_that_clears_jobs_may_return_nothing_or_any_value() {
        for method in [
            "deleteM(): void { }",
            "deleteM(): Mirror { return m }",
            "deleteM(): string { return \"\" }",
        ] {
            let source =
                OutgoingSample::ts("@DeleteRoute(\"/m\")\n  @ClearsJobs(\"mirror\")", method);
            let (routes, _) = OutgoingSample::parse("ts", &source)
                .unwrap_or_else(|message| panic!("{method}: {message}"));
            assert_eq!(routes[0].clears_jobs.as_deref(), Some("mirror"), "{method}");
        }
    }

    #[test]
    fn a_route_without_job_markers_has_no_job() {
        let (routes, _) = Sample::routes("ts", Sample::CONTROLLERS[1].1);
        assert_eq!(routes[0].starts_job, None);
        assert_eq!(routes[0].stops_job, None);
        assert_eq!(routes[0].clears_jobs, None);
    }

    #[test]
    fn job_markers_on_get_head_or_a_stream_are_refused() {
        let cases = [
            ("@GetRoute(\"/m\")", "getM(): Mirror { return m }"),
            ("@HeadRoute(\"/m\")", "headM(): Mirror { return m }"),
            (
                "@StreamRoute(\"/m\")",
                "async *streamM(): AsyncGenerator<Mirror> { yield m }",
            ),
        ];
        for (verb, method) in cases {
            for marker in [
                "@StartsJob(\"mirror\")",
                "@StopsJob(\"mirror\")",
                "@ClearsJobs(\"mirror\")",
            ] {
                let message = JobSample::refusal(&format!("{verb}\n  {marker}"), method);
                assert!(
                    message.contains(
                        "belong on a @PostRoute, @PutRoute, @PatchRoute or @DeleteRoute method"
                    ),
                    "{verb} {marker}: {message}"
                );
            }
        }
    }

    #[test]
    fn a_method_with_two_job_markers_is_refused() {
        for (first, second) in [
            ("StartsJob", "StopsJob"),
            ("StartsJob", "ClearsJobs"),
            ("StopsJob", "ClearsJobs"),
        ] {
            let message = JobSample::refusal(
                &format!("@PostRoute(\"/m\")\n  @{first}(\"mirror\")\n  @{second}(\"mirror\")"),
                "postM(): string { return \"\" }",
            );
            assert!(
                message.contains("Keep only one of @StartsJob, @StopsJob and @ClearsJobs"),
                "{first} {second}: {message}"
            );
        }
    }

    #[test]
    fn a_job_starter_that_returns_nothing_is_refused() {
        let message = JobSample::refusal(
            "@PostRoute(\"/m\")\n  @StartsJob(\"mirror\")",
            "postM(): void { }",
        );
        assert!(
            message.contains("returns the input of the job"),
            "{message}"
        );
    }

    #[test]
    fn a_job_stopper_that_does_not_return_text_is_refused() {
        let message = JobSample::refusal(
            "@DeleteRoute(\"/m\")\n  @StopsJob(\"mirror\")",
            "deleteM(): Mirror { return m }",
        );
        assert!(message.contains("returns the job id as text"), "{message}");
    }

    #[test]
    fn job_markers_without_a_job_name_are_refused() {
        for written in ["", "(\"\")", "(\"Mirror\")", "(mirror)"] {
            for marker in ["@StartsJob", "@StopsJob", "@ClearsJobs"] {
                let message = JobSample::refusal(
                    &format!("@PostRoute(\"/m\")\n  {marker}{written}"),
                    "postM(): string { return \"\" }",
                );
                assert!(
                    message.contains("take the name of a job in server/workers"),
                    "{marker}{written}: {message}"
                );
            }
        }
    }
}
