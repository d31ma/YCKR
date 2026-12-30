use crate::model::{Model, ModelField, Record};
use crate::shape::Shape;

pub struct PythonDates;

impl PythonDates {
    const LANGUAGE: &'static str = "py";

    #[must_use]
    pub fn in_shape(extension: &str, shape: Shape) -> Shape {
        if extension == Self::LANGUAGE {
            return Self::read(shape);
        }
        shape
    }

    #[must_use]
    pub fn in_model(extension: &str, model: Model) -> Model {
        if extension == Self::LANGUAGE {
            return Self::read_model(model);
        }
        model
    }

    fn read_model(model: Model) -> Model {
        match model {
            Model::Record(record) => Model::Record(Self::read_record(record)),
            Model::Alias(shape) => Model::Alias(Self::read(shape)),
        }
    }

    fn read_record(record: Record) -> Record {
        let fields = record
            .fields
            .into_iter()
            .map(|field| ModelField {
                shape: Self::read(field.shape),
                ..field
            })
            .collect();
        Record { fields, ..record }
    }

    fn read(shape: Shape) -> Shape {
        match shape {
            Shape::List(item) => Shape::List(Box::new(Self::read(*item))),
            Shape::Optional(inner) => Shape::Optional(Box::new(Self::read(*inner))),
            Shape::Model(name) => Self::named(name),
            plain => plain,
        }
    }

    fn named(name: String) -> Shape {
        match name.as_str() {
            "datetime" => Shape::DateTime,
            "date" => Shape::Date,
            "time" => Shape::Time,
            _ => Shape::Model(name),
        }
    }
}
