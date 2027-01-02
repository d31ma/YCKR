use crate::check_place::CheckPlace;
use crate::iso_text::IsoText;
pub use crate::model::{Model, ModelField, Record};
pub use crate::number_limit::NumberLimit;
use crate::plan::{ParameterSource, Route, RouteParameter};
use crate::python_dates::PythonDates;
pub use crate::shape::Shape;
use crate::type_place::TypePlace;
use crate::type_refusal::TypeRefusal;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[cfg(test)]
#[allow(clippy::expect_used)]
mod date_field_tests;
pub mod mapping_models;
pub mod model_files;
#[cfg(test)]
mod number_limit_tests;
pub mod rust_model_traversal;
pub mod rust_tac_models;
pub use rust_tac_models::RustTacModels;

pub use crate::php_doc::PhpDoc;
pub use crate::type_text::TypeText;
pub use crate::web_event_models::WebEventModels;
pub use crate::web_event_sender::WebEventSender;
pub use crate::web_event_sources::WebEventSources;
pub use crate::whole_number_range::WholeNumberRange;
pub use mapping_models::MappingModels;
pub use model_files::RustField;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModelTable {
    pub models: BTreeMap<String, Model>,
    pub paths: BTreeMap<String, String>,
    pub topics: BTreeSet<String>,
    pub alias_limits: BTreeMap<String, NumberLimit>,
}

impl ModelTable {
    pub const MAX_DEPTH: usize = 32;
    pub const REQUEST_BOUND: [&'static str; 5] =
        ["Request", "Context", "FileHeader", "File", "Form"];
    const SERVER: &'static str = "server";
    pub const REQUEST_BOUND_HINT: &'static str = ". A request, its context or an uploaded file is not JSON data, so it cannot be a model field (ADR 0043): read it from the native request parameter of the route method, or keep the field out of JSON (in Go, tag it `json:\"-\"`)";

    pub fn read(root: &Path, extension: &str) -> Result<Self, String> {
        Self::read_realm(root, Self::SERVER, extension)
    }

    pub fn read_realm(root: &Path, realm: &str, extension: &str) -> Result<Self, String> {
        let mut files = Vec::new();
        for language in crate::dotnet_model_languages::dotnet_model_languages(extension) {
            files.extend(model_files::ModelFolder::read_realm(root, realm, language)?);
        }
        let table = Self::from_files(&files);
        Ok(if realm == Self::SERVER {
            table.with_dates(extension)
        } else {
            table
        })
    }

    fn with_dates(mut self, extension: &str) -> Self {
        self.models = self
            .models
            .into_iter()
            .map(|(name, model)| (name, PythonDates::in_model(extension, model)))
            .collect();
        self
    }

    pub fn from_files(files: &[(String, String)]) -> Self {
        let mut table = Self::default();
        for (path, source) in files {
            let blanked = crate::topics::Topics::blanked(source);
            let language = model_files::ModelFolder::language(path);
            let models = model_files::ModelParser::models(language, &blanked);
            let declared: Vec<String> = models.iter().map(|(name, _)| name.clone()).collect();
            table
                .topics
                .extend(crate::topics::Topics::named(source, &declared));
            table
                .alias_limits
                .extend(model_files::AliasLimits::read(language, &blanked));
            for (name, model) in models {
                table.paths.insert(name.clone(), path.clone());
                table.models.insert(name, model);
            }
        }
        table.join_bases();
        table
    }

    pub fn join_bases(&mut self) {
        let names: Vec<String> = self.models.keys().cloned().collect();
        for name in names {
            if let Some(Model::Record(record)) = self.models.get(&name) {
                let joined = self.joined(record, 0);
                self.models.insert(name, Model::Record(joined));
            }
        }
    }

    fn joined(&self, record: &Record, depth: usize) -> Record {
        let mut joined = Record {
            bases: Vec::new(),
            ..record.clone()
        };
        for base in &record.bases {
            match self.models.get(base) {
                Some(Model::Record(parent)) if depth < Self::MAX_DEPTH => {
                    let parent = self.joined(parent, depth + 1);
                    joined.open |= parent.open;
                    if joined.unreadable.is_none() {
                        joined.unreadable = parent.unreadable;
                    }
                    for field in parent.fields {
                        if !joined.fields.iter().any(|own| own.name == field.name) {
                            joined.fields.push(field);
                        }
                    }
                }
                _ => joined.open = true,
            }
        }
        joined
    }

    pub fn add_documented(&mut self, source: &str) {
        let models = model_files::ModelParser::jsdoc_models(source);
        let declared: Vec<String> = models.iter().map(|(name, _)| name.clone()).collect();
        self.topics
            .extend(crate::topics::Topics::named(source, &declared));
        self.alias_limits
            .extend(model_files::AliasLimits::read("js", source));
        for (name, model) in models {
            self.models.insert(name, model);
        }
    }

    pub fn add_web_events(&mut self) {
        let own = self.declared_web_event_names();
        self.models.extend(WebEventModels::models_except(&own));
    }

    pub fn add_web_event(&mut self, name: &str) {
        let own = self.declared_web_event_names();
        self.models.extend(
            WebEventModels::models_except(&own)
                .into_iter()
                .filter(|(model, _)| model == name),
        );
    }

    pub fn declared_web_event_names(&self) -> Vec<String> {
        let mut declared = WebEventModels::names();
        declared.retain(|name| self.models.contains_key(name));
        declared
    }

    pub fn declared_names(extension: &str, source: &str) -> Vec<String> {
        Self::declared_models(extension, source)
            .into_iter()
            .map(|(name, _)| name)
            .collect()
    }

    pub fn declared_models(extension: &str, source: &str) -> Vec<(String, Model)> {
        let blanked = crate::topics::Topics::blanked(source);
        model_files::ModelParser::models(extension, &blanked)
    }

    pub fn rust_model_fields(source: &str) -> Vec<(String, Vec<RustField>)> {
        model_files::ModelParser::rust_model_fields(source)
    }

    pub fn topic_names(&self) -> Vec<String> {
        self.topics
            .iter()
            .filter(|name| self.is_record(name))
            .cloned()
            .collect()
    }

    pub fn contains(&self, name: &str) -> bool {
        self.models.contains_key(name)
    }

    pub fn record_names(&self) -> Vec<String> {
        let mut names = Vec::new();
        for (name, model) in &self.models {
            if matches!(model, Model::Record(_)) {
                names.push(name.clone());
            }
        }
        names
    }

    pub fn is_record(&self, name: &str) -> bool {
        matches!(self.models.get(name), Some(Model::Record(_)))
    }

    pub fn event_models(&self, name: &str) -> Result<Value, String> {
        if !self.is_record(name) {
            return Err(format!(
                "'{name}' is not a model. Declare it in the models folder as a class, record or struct with fields"
            ));
        }
        self.check_readable(&Shape::Model(name.to_owned()))?;
        let mut described = Map::new();
        let mut waiting = vec![name.to_owned()];
        while let Some(next) = waiting.pop() {
            if described.contains_key(&next) {
                continue;
            }
            let Some(Model::Record(record)) = self.models.get(&next) else {
                continue;
            };
            let mut fields = Map::new();
            for field in &record.fields {
                let mut text = self.shape_text(&field.shape, &mut waiting, 0);
                if field.required && !field.shape.is_optional() {
                    text.insert(0, '!');
                }
                fields.insert(field.name.clone(), Value::String(text));
            }
            described.insert(next, json!({"open": record.open, "fields": fields}));
        }
        Ok(Value::Object(described))
    }

    pub fn shape_description(&self, shape: &Shape, described: &mut Map<String, Value>) -> String {
        let mut waiting = Vec::new();
        let text = self.shape_text(shape, &mut waiting, 0);
        described.extend(self.models_of(&waiting));
        text
    }

    fn models_of(&self, names: &[String]) -> Map<String, Value> {
        names
            .iter()
            .flat_map(|name| self.model_entries(name))
            .collect()
    }

    fn model_entries(&self, name: &str) -> Map<String, Value> {
        self.event_models(name)
            .ok()
            .and_then(|described| described.as_object().cloned())
            .unwrap_or_default()
    }

    fn shape_text(&self, shape: &Shape, waiting: &mut Vec<String>, depth: usize) -> String {
        if depth > Self::MAX_DEPTH {
            return String::from("any");
        }
        match shape {
            Shape::Any => String::from("any"),
            Shape::Text | Shape::DateTime | Shape::Date | Shape::Time => String::from("string"),
            Shape::Integer => String::from("integer"),
            Shape::Number => String::from("number"),
            Shape::Boolean => String::from("boolean"),
            Shape::Optional(inner) => format!("?{}", self.shape_text(inner, waiting, depth + 1)),
            Shape::List(item) => format!("[]{}", self.shape_text(item, waiting, depth + 1)),
            Shape::Model(name) => match self.models.get(name) {
                Some(Model::Record(_)) => {
                    waiting.push(name.clone());
                    name.clone()
                }
                Some(Model::Alias(alias)) => self.shape_text(alias, waiting, depth + 1),
                None => String::from("any"),
            },
        }
    }

    pub fn check_names(&self, shape: &Shape) -> Result<(), String> {
        match shape {
            Shape::List(inner) | Shape::Optional(inner) => self.check_names(inner),
            Shape::Model(name) if !self.contains(name) => Err(format!(
                "'{name}' is not a model. Declare it in server/models/, or use text, a number, true or false, or a list{}",
                Self::request_bound_hint(name)
            )),
            _ => Ok(()),
        }
    }

    fn request_bound_hint(name: &str) -> &'static str {
        Self::REQUEST_BOUND
            .iter()
            .find(|bound| **bound == name)
            .map_or("", |_| Self::REQUEST_BOUND_HINT)
    }

    pub fn check_all(&self) -> Result<(), String> {
        self.check_declared().map_err(|refusal| refusal.message)
    }

    pub fn check_declared(&self) -> Result<(), TypeRefusal> {
        self.models
            .iter()
            .flat_map(|(name, model)| {
                Self::members(model)
                    .into_iter()
                    .map(move |(member, shape)| (name, member, shape))
            })
            .try_for_each(|(name, member, shape)| {
                self.check_names(shape)
                    .map_err(|message| self.model_refusal(name, member, shape, &message))
            })
    }

    fn members(model: &Model) -> Vec<(&str, &Shape)> {
        match model {
            Model::Record(record) => record
                .fields
                .iter()
                .map(|field| (field.name.as_str(), &field.shape))
                .collect(),
            Model::Alias(shape) => vec![("", shape)],
        }
    }

    fn model_refusal(&self, name: &str, member: &str, shape: &Shape, message: &str) -> TypeRefusal {
        let file = self.paths.get(name);
        let source = file.map_or_else(String::new, |path| format!(" in '{path}'"));
        let written = self.unknown_name(shape).unwrap_or_default();
        TypeRefusal {
            message: format!("Model '{name}'{source}: {message}"),
            place: Box::new(TypePlace::model(file.cloned(), name, member, written)),
        }
    }

    fn method_refusal(
        &self,
        extension: &str,
        [method, member, text]: [&str; 3],
        message: String,
    ) -> TypeRefusal {
        let shape = TypeText::shape(extension, text).ok();
        let unknown = shape.as_ref().and_then(|shape| self.unknown_name(shape));
        TypeRefusal {
            message,
            place: Box::new(TypePlace::method(method, member, unknown.unwrap_or(text))),
        }
    }

    fn unknown_name<'a>(&self, shape: &'a Shape) -> Option<&'a str> {
        match shape {
            Shape::List(inner) | Shape::Optional(inner) => self.unknown_name(inner),
            Shape::Model(name) if !self.contains(name) => Some(name),
            _ => None,
        }
    }

    pub fn check_readable(&self, shape: &Shape) -> Result<(), String> {
        let mut seen = Vec::new();
        self.check_readable_at(shape, &mut seen)
    }

    fn check_readable_at(&self, shape: &Shape, seen: &mut Vec<String>) -> Result<(), String> {
        match shape {
            Shape::List(inner) | Shape::Optional(inner) => self.check_readable_at(inner, seen),
            Shape::Model(name) if !seen.contains(name) => {
                seen.push(name.clone());
                let Some(Model::Record(record)) = self.models.get(name) else {
                    return Ok(());
                };
                if let Some(problem) = &record.unreadable {
                    return Err(format!(
                        "Model '{name}' cannot be read from a request: {problem}"
                    ));
                }
                for field in &record.fields {
                    self.check_readable_at(&field.shape, seen)?;
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    pub fn check(&self, shape: &Shape, value: &Value, path: &str) -> Result<(), String> {
        self.check_limited(shape, None, value, path)
    }

    pub fn check_limited(
        &self,
        shape: &Shape,
        limit: Option<NumberLimit>,
        value: &Value,
        path: &str,
    ) -> Result<(), String> {
        self.check_at_depth(shape, value, &CheckPlace::root(path, limit))
    }

    fn check_at_depth(
        &self,
        shape: &Shape,
        value: &Value,
        place: &CheckPlace,
    ) -> Result<(), String> {
        let path = &place.path;
        if place.depth > Self::MAX_DEPTH {
            return Err(format!("'{path}' is nested too deeply"));
        }
        let fits = match shape {
            Shape::Any => true,
            Shape::Text => value.is_string(),
            Shape::Integer => value.is_i64() || value.is_u64(),
            Shape::Number => value.is_number(),
            Shape::Boolean => value.is_boolean(),
            Shape::DateTime => value.as_str().is_some_and(IsoText::is_date_time),
            Shape::Date => value.as_str().is_some_and(IsoText::is_date),
            Shape::Time => value.as_str().is_some_and(IsoText::is_time),
            Shape::Optional(inner) => {
                return if value.is_null() {
                    Ok(())
                } else {
                    self.check_at_depth(inner, value, &place.deeper())
                };
            }
            Shape::List(item) => return self.check_list(item, value, place),
            Shape::Model(name) => return self.check_model(name, value, place),
        };
        Self::expected(shape, value, place, fits).map_or(Ok(()), |expected| {
            Err(format!("'{path}' must be {expected}"))
        })
    }

    fn expected(shape: &Shape, value: &Value, place: &CheckPlace, fits: bool) -> Option<String> {
        place
            .limit
            .and_then(|limit| limit.expected(shape, value))
            .or_else(|| (!fits).then(|| shape.plain_name()))
    }

    fn check_list(&self, item: &Shape, value: &Value, place: &CheckPlace) -> Result<(), String> {
        let Some(items) = value.as_array() else {
            return Err(format!("'{}' must be a list", place.path));
        };
        for (index, item_value) in items.iter().enumerate() {
            self.check_at_depth(item, item_value, &place.item(index))?;
        }
        Ok(())
    }

    fn check_model(&self, name: &str, value: &Value, place: &CheckPlace) -> Result<(), String> {
        let path = &place.path;
        let Some(model) = self.models.get(name) else {
            return Ok(());
        };
        let record = match model {
            Model::Alias(shape) => {
                let limit = self.alias_limits.get(name).copied();
                return self.check_at_depth(shape, value, &place.alias(limit));
            }
            Model::Record(record) => record,
        };
        let Some(object) = value.as_object() else {
            return Err(format!("'{path}' must be a {name} object"));
        };
        for key in object.keys() {
            if !record.open && !record.fields.iter().any(|field| field.name == *key) {
                return Err(format!("'{path}' contains a field not declared in {name}"));
            }
        }
        for field in &record.fields {
            let child = place.field(field);
            match object.get(&field.name) {
                Some(field_value) => {
                    self.check_at_depth(&field.shape, field_value, &child)?;
                }
                None if field.required && !field.shape.is_optional() => {
                    return Err(format!("'{}' is required", child.path));
                }
                None => {}
            }
        }
        Ok(())
    }

    pub fn schema(shape: &Shape) -> Value {
        match shape {
            Shape::Any => json!({}),
            Shape::Text => json!({"type": "string"}),
            Shape::Integer => json!({"type": "integer"}),
            Shape::Number => json!({"type": "number"}),
            Shape::Boolean => json!({"type": "boolean"}),
            Shape::DateTime => json!({"type": "string", "format": "date-time"}),
            Shape::Date => json!({"type": "string", "format": "date"}),
            Shape::Time => json!({"type": "string", "format": "time"}),
            Shape::List(item) => json!({"type": "array", "items": Self::schema(item)}),
            Shape::Optional(inner) => json!({"anyOf": [Self::schema(inner), {"type": "null"}]}),
            Shape::Model(name) => json!({"$ref": format!("#/models/{name}")}),
        }
    }

    pub fn model_schemas(&self) -> Value {
        let mut schemas = Map::new();
        for (name, model) in &self.models {
            schemas.insert(name.clone(), Self::model_schema(model));
        }
        Value::Object(schemas)
    }

    fn model_schema(model: &Model) -> Value {
        let record = match model {
            Model::Alias(shape) => return Self::schema(shape),
            Model::Record(record) => record,
        };
        let mut properties = Map::new();
        let mut required = Vec::new();
        for field in &record.fields {
            properties.insert(field.name.clone(), Self::schema(&field.shape));
            if field.required && !field.shape.is_optional() {
                required.push(Value::String(field.name.clone()));
            }
        }
        let mut schema = json!({"type": "object", "properties": properties, "required": required});
        if !record.open {
            schema["additionalProperties"] = Value::Bool(false);
        }
        schema
    }
}

pub struct TextValue;

impl TextValue {
    pub fn convert(shape: &Shape, text: &str) -> Option<Value> {
        match shape.inner() {
            Shape::Integer => text.parse::<i64>().ok().map(Value::from),
            Shape::Number => text
                .parse::<f64>()
                .ok()
                .filter(|number| number.is_finite())
                .map(Value::from),
            Shape::Boolean => match text {
                "true" => Some(Value::Bool(true)),
                "false" => Some(Value::Bool(false)),
                _ => None,
            },
            Shape::DateTime => Self::checked_text(text, IsoText::is_date_time),
            Shape::Date => Self::checked_text(text, IsoText::is_date),
            Shape::Time => Self::checked_text(text, IsoText::is_time),
            Shape::List(_) | Shape::Model(_) => None,
            _ => Some(Value::String(text.to_owned())),
        }
    }

    fn checked_text(text: &str, is_right: fn(&str) -> bool) -> Option<Value> {
        is_right(text).then(|| Value::String(text.to_owned()))
    }

    pub fn plain_name(shape: &Shape) -> String {
        shape.inner().plain_name()
    }
}

pub struct RouteTypes;

impl RouteTypes {
    pub fn resolve(
        extension: &str,
        root: &Path,
        source: &str,
        routes: &mut [Route],
    ) -> Result<ModelTable, TypeRefusal> {
        let mut models = ModelTable::read(root, extension)?;
        if extension == "js" {
            models.add_documented(source);
        }
        models.check_declared()?;
        let extension = crate::groovy_source::GroovySource::syntax(extension);
        let extension = crate::fsharp_syntax::syntax(extension);
        let extension = crate::lua_syntax::syntax(extension);
        for route in routes.iter_mut() {
            Self::resolve_route(extension, &models, route)?;
        }
        Ok(models)
    }

    fn resolve_route(
        extension: &str,
        models: &ModelTable,
        route: &mut Route,
    ) -> Result<(), TypeRefusal> {
        for parameter in &mut route.parameters {
            if parameter.source == ParameterSource::Request {
                continue;
            }
            let text = Self::written_type(extension, &route.documentation, parameter);
            let written = [&route.method, &parameter.code_name, &text].map(String::as_str);
            let shape = Self::parameter_shape(extension, models, parameter.source, written)
                .map_err(|message| models.method_refusal(extension, written, message))?;
            parameter.shape = shape;
        }
        if route.socket.is_some() {
            return Self::check_socket_message(route).map_err(|message| {
                models.method_refusal(extension, [&route.method, "", ""], message)
            });
        }
        if route.streaming {
            return Ok(());
        }
        let text = if extension == "js" {
            Self::documented_type(&route.documentation, "@returns", "")
        } else {
            route.returns.clone()
        };
        route.return_shape = Self::shape(extension, models, &text).map_err(|message| {
            let message = format!("The return type of {}: {message}", route.method);
            models.method_refusal(extension, [&route.method, "", &text], message)
        })?;
        for error in &mut route.error_responses {
            let text = if extension == "js" {
                Self::documented_type(&error.documentation, "@returns", "")
            } else {
                error.returns.clone()
            };
            error.return_shape = Self::shape(extension, models, &text)
                .map_err(|message| format!("The response for {}: {message}", error.error_type))?;
        }
        Ok(())
    }

    fn parameter_shape(
        extension: &str,
        models: &ModelTable,
        source: ParameterSource,
        [method, name, text]: [&str; 3],
    ) -> Result<Shape, String> {
        let named = |message| format!("The parameter '{name}' of {method}: {message}");
        let shape = Self::shape(extension, models, text).map_err(named)?;
        Self::check_place(source, name, &shape)?;
        if [ParameterSource::Body, ParameterSource::Identity].contains(&source) {
            models.check_readable(&shape).map_err(named)?;
        }
        Ok(shape)
    }

    pub fn written_type(
        extension: &str,
        documentation: &str,
        parameter: &RouteParameter,
    ) -> String {
        if extension == "js" {
            return Self::documented_type(documentation, "@param", &parameter.code_name);
        }
        parameter.type_text.clone()
    }

    fn shape(extension: &str, models: &ModelTable, text: &str) -> Result<Shape, String> {
        let shape = PythonDates::in_shape(extension, TypeText::shape(extension, text)?);
        models.check_names(&shape)?;
        Ok(shape)
    }

    fn check_socket_message(route: &Route) -> Result<(), String> {
        let modelled = route
            .parameters
            .iter()
            .all(|parameter| matches!(parameter.shape.inner(), Shape::Model(_)));
        if modelled {
            return Ok(());
        }
        Err(format!(
            "The message parameter of {} needs a model from server/models/, such as ChatMessage, so yckr can check each message",
            route.method
        ))
    }

    fn check_place(source: ParameterSource, name: &str, shape: &Shape) -> Result<(), String> {
        match source {
            ParameterSource::Body => return Ok(()),
            ParameterSource::Identity => return Self::check_identity_model(name, shape),
            ParameterSource::BodyFile => return Self::check_body_file_text(name, shape),
            ParameterSource::Jobs => return Self::check_jobs_list(name, shape),
            _ => {}
        }
        let inner = shape.inner();
        let scalar = matches!(inner, Shape::Any) || Self::is_one_text_value(inner);
        let query_list = source == ParameterSource::Query
            && matches!(inner, Shape::List(item) if Self::is_one_text_value(item));
        if scalar || query_list {
            return Ok(());
        }
        Err(format!(
            "The parameter '{name}' reads text from the request, so its type must be text, a number, or true or false. Use @FromBody for an object or a list"
        ))
    }

    const fn is_one_text_value(shape: &Shape) -> bool {
        matches!(
            shape,
            Shape::Text
                | Shape::Integer
                | Shape::Number
                | Shape::Boolean
                | Shape::DateTime
                | Shape::Date
                | Shape::Time
        )
    }

    fn check_body_file_text(name: &str, shape: &Shape) -> Result<(), String> {
        let text = matches!(shape, Shape::Any | Shape::Text);
        text.then_some(()).ok_or_else(|| {
            format!(
                "The parameter '{name}' uses @FromBodyFile, so it receives the full path of the file that holds the request body. Its type must be text"
            )
        })
    }

    fn check_jobs_list(name: &str, shape: &Shape) -> Result<(), String> {
        let listed = matches!(shape, Shape::Any)
            | matches!(shape, Shape::List(item) if matches!(**item, Shape::Model(_)));
        listed.then_some(()).ok_or_else(|| {
            format!(
                "The parameter '{name}' uses @FromJobs, so it receives the list of runs of the job. Leave it untyped, or type it as a list of the job's model, such as a list of Run"
            )
        })
    }

    fn check_identity_model(name: &str, shape: &Shape) -> Result<(), String> {
        let modelled = matches!(shape, Shape::Model(_));
        modelled.then_some(()).ok_or_else(|| {
            format!(
                "The parameter '{name}' receives the identity of the signed-in caller, so its type must be a model from server/models/ whose fields are the fields your identity provider returns, such as Identity with user and roles"
            )
        })
    }

    pub fn documented_type(documentation: &str, tag: &str, name: &str) -> String {
        for line in documentation.lines() {
            let line = line.trim().trim_start_matches('*').trim();
            let Some(rest) = line.strip_prefix(tag).or_else(|| {
                (tag == "@returns")
                    .then(|| line.strip_prefix("@return"))
                    .flatten()
            }) else {
                continue;
            };
            let rest = rest.trim();
            let Some(after_brace) = rest.strip_prefix('{') else {
                continue;
            };
            let Some(close) = after_brace.rfind('}') else {
                continue;
            };
            let kind = after_brace[..close].trim();
            let written = after_brace[close + 1..]
                .split_whitespace()
                .next()
                .unwrap_or("");
            if name.is_empty() {
                return kind.to_owned();
            }
            let optional = written.starts_with('[');
            let written = written
                .trim_start_matches('[')
                .trim_end_matches(']')
                .split('=')
                .next()
                .unwrap_or("");
            if written == name {
                if optional {
                    return format!("?{kind}");
                }
                return kind.to_owned();
            }
        }
        String::new()
    }
}

#[cfg(test)]
mod body_file_tests {
    use super::RouteTypes;
    use crate::plan::ParameterSource;
    use crate::shape::Shape;

    #[test]
    fn a_body_file_takes_text() {
        let text = RouteTypes::check_place(ParameterSource::BodyFile, "file", &Shape::Text);
        assert_eq!(text, Ok(()));
    }

    #[test]
    fn a_body_file_that_is_not_text_is_refused() {
        for shape in [Shape::Integer, Shape::Boolean] {
            let message = RouteTypes::check_place(ParameterSource::BodyFile, "file", &shape)
                .expect_err("refused");
            assert!(message.contains("@FromBodyFile"), "{message}");
        }
    }
}

#[cfg(test)]
mod jobs_tests {
    use super::RouteTypes;
    use crate::plan::ParameterSource;
    use crate::shape::Shape;

    fn checked(shape: &Shape) -> Result<(), String> {
        RouteTypes::check_place(ParameterSource::Jobs, "runs", shape)
    }

    #[test]
    fn an_untyped_jobs_parameter_is_accepted() {
        assert_eq!(checked(&Shape::Any), Ok(()));
    }

    #[test]
    fn a_jobs_parameter_typed_as_a_list_of_models_is_accepted() {
        let runs = Shape::List(Box::new(Shape::Model(String::from("Run"))));
        assert_eq!(checked(&runs), Ok(()));
    }

    #[test]
    fn a_jobs_parameter_typed_as_text_is_refused_with_a_list_hint() {
        let message = checked(&Shape::Text).expect_err("refused");
        assert!(message.contains("@FromJobs"), "{message}");
        assert!(message.contains("list"), "{message}");
    }

    #[test]
    fn a_jobs_parameter_typed_as_one_model_is_refused() {
        let message = checked(&Shape::Model(String::from("Run"))).expect_err("refused");
        assert!(message.contains("@FromJobs"), "{message}");
    }

    #[test]
    fn a_jobs_parameter_typed_as_a_list_of_text_is_refused() {
        let texts = Shape::List(Box::new(Shape::Text));
        assert!(checked(&texts).is_err());
    }
}
