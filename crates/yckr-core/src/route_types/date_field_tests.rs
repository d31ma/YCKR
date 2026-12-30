use super::{ModelTable, RouteTypes};
use crate::plan::{ParameterSource, Route, RouteParameter};
use serde_json::{Value, json};

struct DateFields;

impl DateFields {
    const MODEL: &'static str = "import datetime as clock\nfrom dataclasses import dataclass\nfrom datetime import date, datetime, time\n\n\n@dataclass\nclass Visit:\n    begins: datetime\n    day: date\n    opens: time\n    ends: clock.datetime | None = None\n    holidays: list[date] = ()\n";

    fn project(folder: &str) -> tempfile::TempDir {
        let root = tempfile::tempdir().expect("project");
        let models = root.path().join(folder);
        std::fs::create_dir_all(&models).expect("models");
        std::fs::write(models.join("Visit.py"), Self::MODEL).expect("model");
        root
    }

    fn table() -> ModelTable {
        ModelTable::read(Self::project("server/models").path(), "py").expect("server models")
    }

    fn visit(name: &str, value: &Value) -> Value {
        let mut visit =
            json!({"begins": "2026-12-29T18:22:30Z", "day": "2026-12-29", "opens": "08:30"});
        visit[name] = value.clone();
        visit
    }

    fn checked(name: &str, value: &Value) -> Result<(), String> {
        let shape = crate::shape::Shape::Model(String::from("Visit"));
        Self::table().check(&shape, &Self::visit(name, value), "body")
    }
}

#[test]
fn a_python_server_model_may_hold_dates() {
    assert_eq!(DateFields::table().check_all(), Ok(()));
    let mut routes = [Route {
        method: String::from("postVisit"),
        returns: String::from("list[datetime]"),
        parameters: vec![RouteParameter {
            source: ParameterSource::Body,
            name: String::from("visit"),
            code_name: String::from("visit"),
            type_text: String::from("Visit"),
            shape: crate::shape::Shape::Any,
        }],
        ..Route::default()
    }];
    let root = DateFields::project("server/models");
    let resolved = RouteTypes::resolve("py", root.path(), "", &mut routes);
    assert!(resolved.is_ok(), "{:?}", resolved.err());
}

#[test]
fn iso_text_is_accepted_for_every_date_field() {
    let cases = [
        ("begins", json!("2026-12-29T18:22:30.123456+01:00")),
        ("day", json!("2024-02-29")),
        ("opens", json!("08:30:15")),
        ("ends", Value::Null),
        ("ends", json!("2026-12-29T19:00:00")),
        ("holidays", json!(["2026-12-25", "2027-01-01"])),
    ];
    for (name, value) in cases {
        assert_eq!(DateFields::checked(name, &value), Ok(()), "{name}: {value}");
    }
}

#[test]
fn a_wrong_date_is_refused_with_the_field_and_an_example() {
    let date_time = "a date and time in ISO 8601 text, such as 2026-12-29T18:22:30Z";
    let date = "a date in ISO 8601 text, such as 2026-12-29";
    let time = "a time in ISO 8601 text, such as 18:22:30";
    let cases = [
        (
            "begins",
            json!("tomorrow"),
            format!("'body.begins' must be {date_time}"),
        ),
        (
            "begins",
            json!(1_798_568_550),
            format!("'body.begins' must be {date_time}"),
        ),
        (
            "day",
            json!("2026-02-30"),
            format!("'body.day' must be {date}"),
        ),
        (
            "opens",
            json!("25:00"),
            format!("'body.opens' must be {time}"),
        ),
        (
            "ends",
            json!("2026-12-29"),
            format!("'body.ends' must be {date_time}"),
        ),
    ];
    for (name, value, expected) in cases {
        assert_eq!(
            DateFields::checked(name, &value),
            Err(expected),
            "{name}: {value}"
        );
    }
}

#[test]
fn the_schema_names_the_format_of_a_date() {
    let schemas = DateFields::table().model_schemas();
    let fields = &schemas["Visit"]["properties"];
    assert_eq!(
        fields["begins"],
        json!({"type": "string", "format": "date-time"})
    );
    assert_eq!(fields["day"], json!({"type": "string", "format": "date"}));
    assert_eq!(fields["opens"], json!({"type": "string", "format": "time"}));
}

#[test]
fn a_python_page_model_still_refuses_a_date() {
    let root = DateFields::project("client/models");
    let table = ModelTable::read_realm(root.path(), "client", "py").expect("client models");
    let refused = table.check_all().expect_err("a date in a page model");
    assert!(refused.contains("'datetime' is not a model"), "{refused}");
}

#[test]
fn an_event_model_of_the_server_may_hold_dates() {
    let root = DateFields::project("server/models");
    let table = ModelTable::read_realm(root.path(), "server", "py").expect("server models");
    let described = table.event_models("Visit");
    assert!(described.is_ok(), "{:?}", described.err());
}
