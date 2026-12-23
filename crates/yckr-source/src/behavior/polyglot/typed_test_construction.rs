use super::super::testing::Unit;
use super::service_planner::ServicePlanner;
use super::service_step::ServiceStep;
use super::test_clients::TestClients;
use super::typed_test_fakes::TypedTestFakes;
use super::{Module, Type};

pub(super) struct TypedTestConstruction;

impl TypedTestConstruction {
    const NO_SETUP: &'static str = "Test.construct needs an active test setup.";
    const CLIENT_LANGUAGES: [&'static str; 3] = ["kt", "swift", "cs"];

    pub(super) fn members(module: &Module, owner: &Type, unit: &Unit, language: &str) -> String {
        Self::compose(module, owner, unit, language)
    }

    fn compose(module: &Module, owner: &Type, unit: &Unit, language: &str) -> String {
        let fakes = TypedTestFakes::new(owner, unit, Self::kind);
        let planner = ServicePlanner::new(module, fakes, |kind| Some(Self::kind(kind)));
        let cases = Self::cases(module, &planner, language);
        Self::source(&cases, language)
    }

    fn source(cases: &str, language: &str) -> String {
        match language {
            "cs" => format!(
                "\npublic T construct<T>() where T : class {{\n\
             if (this.behaviors == null) throw new System.InvalidOperationException(\"Test.construct needs an active test setup.\");\n\
             {cases}\
             throw new System.ArgumentException(\"Test.construct needs a class with a declared Needs constructor.\");\n\
             }}\n\
             private T __tachyonAssignedFake<T>(T value, string message) {{\n\
             if (value is null) throw new System.InvalidOperationException(message);\n\
             return value;\n\
             }}\n"
            ),
            "swift" => format!(
                "\nstruct ConstructFailure: Error, CustomStringConvertible {{ let description: String }}\n\
             func construct<T>(_ type: T.Type = T.self) throws -> T {{\n\
             guard behaviors != nil else {{ throw ConstructFailure(description: \"Test.construct needs an active test setup.\") }}\n\
             {cases}\
             throw ConstructFailure(description: \"Test.construct needs a class with a declared Needs constructor.\")\n\
             }}\n\
             private func __tachyonAssignedFake<V>(_ value: V?, _ message: String) throws -> V {{\n\
             guard let value else {{ throw ConstructFailure(description: message) }}\n\
             return value\n\
             }}\n"
            ),
            _ => format!(
                "\nfun <T : Any> construct(type: kotlin.reflect.KClass<T>): T {{\n\
             check(behaviors != null) {{ \"Test.construct needs an active test setup.\" }}\n\
             {cases}\
             throw IllegalArgumentException(\"Test.construct needs a class with a declared Needs constructor.\")\n\
             }}\n"
            ),
        }
    }

    fn cases(module: &Module, planner: &ServicePlanner<'_>, language: &str) -> String {
        module
            .types
            .iter()
            .filter(|target| target.constructor.is_some())
            .map(|target| Self::factory(module, target, planner, language))
            .collect()
    }

    fn factory(
        module: &Module,
        target: &Type,
        planner: &ServicePlanner<'_>,
        language: &str,
    ) -> String {
        let action = planner.steps(target).map_or_else(
            |error| Self::refusal(&error, language),
            |steps| Self::written(module, &steps, language),
        );
        Self::selection(&target.name, &action, language)
    }

    fn written(module: &Module, steps: &[ServiceStep], language: &str) -> String {
        ServiceStep::written(
            steps,
            |local, step| {
                let values = Self::arguments(module, step, language);
                Self::local(local, &step.service.name, &values, language)
            },
            |step| {
                let values = Self::arguments(module, step, language);
                Self::creation(&step.service.name, &values, language)
            },
        )
    }

    fn local(local: &str, name: &str, values: &str, language: &str) -> String {
        match language {
            "cs" => format!("var {local} = new {name}({values});\n"),
            "swift" => format!("let {local} = {name}({values})\n"),
            _ => format!("val {local} = {name}({values})\n"),
        }
    }

    fn refusal(error: &str, language: &str) -> String {
        let message = Self::quoted(error, language);
        Self::refusal_source(&message, language)
    }

    fn refusal_source(message: &str, language: &str) -> String {
        match language {
            "cs" => format!("throw new System.InvalidOperationException({message});"),
            "swift" => format!("throw ConstructFailure(description: {message})"),
            _ => format!("throw IllegalStateException({message});"),
        }
    }

    fn creation(name: &str, values: &str, language: &str) -> String {
        match language {
            "cs" => format!(
                "return new {name}({values}) as T ?? throw new System.InvalidOperationException(\"Test.construct type mismatch.\");"
            ),
            "swift" => format!("return {name}({values}) as! T"),
            _ => format!("return type.java.cast({name}({values}))"),
        }
    }

    fn selection(name: &str, action: &str, language: &str) -> String {
        match language {
            "cs" => format!("if (typeof(T) == typeof({name})) {{ {action} }}\n"),
            "swift" => format!("if T.self == {name}.self {{ {action} }}\n"),
            _ => format!("if (type == {name}::class) {{ {action} }}\n"),
        }
    }

    fn arguments(module: &Module, step: &ServiceStep, language: &str) -> String {
        step.arguments
            .iter()
            .map(|argument| {
                let value =
                    argument.value(|name| Self::fake(module, &step.service, name, language));
                Self::labeled(&argument.field, value, language)
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn fake(module: &Module, target: &Type, name: &str, language: &str) -> String {
        Self::client(module, target, name, language)
            .unwrap_or_else(|| Self::assigned(name, language))
    }

    fn labeled(name: &str, value: String, language: &str) -> String {
        match language {
            "swift" => format!("{name}: {value}"),
            _ => value,
        }
    }

    fn client(module: &Module, target: &Type, name: &str, language: &str) -> Option<String> {
        let kind = target
            .fields
            .iter()
            .find(|field| field.name == name)
            .map(|field| Self::kind(&field.type_source))
            .filter(|kind| {
                [
                    Self::CLIENT_LANGUAGES.contains(&language),
                    TestClients::is_client(module, kind),
                ] == [true; 2]
            })?;
        let message = Self::quoted(Self::NO_SETUP, language);
        Some(Self::client_source(name, kind, &message, language))
    }

    fn client_source(name: &str, kind: &str, message: &str, language: &str) -> String {
        match language {
            "swift" => format!("self.{name} ?? {kind}(behaviors!)"),
            "cs" => format!("(this.{name} ?? new {kind}(this.behaviors))"),
            _ => format!("(this.{name} ?: {kind}(checkNotNull(this.behaviors) {{ {message} }}))"),
        }
    }

    fn assigned(name: &str, language: &str) -> String {
        let message = Self::quoted(
            &format!("Test.construct needs an assigned Fake named {name}."),
            language,
        );
        Self::assigned_source(name, &message, language)
    }

    fn assigned_source(name: &str, message: &str, language: &str) -> String {
        match language {
            "cs" => format!("this.__tachyonAssignedFake(this.{name}, {message})"),
            "swift" => format!("try self.__tachyonAssignedFake(self.{name}, {message})"),
            _ => format!("checkNotNull(this.{name}) {{ {message} }}"),
        }
    }

    fn kind(source: &str) -> &str {
        source.trim().trim_end_matches('?')
    }

    fn quoted(text: &str, language: &str) -> String {
        let quoted = serde_json::Value::String(text.to_owned()).to_string();
        match language {
            "kt" => quoted.replace('$', "\\$"),
            _ => quoted,
        }
    }
}
