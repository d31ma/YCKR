use crate::shape::Shape;
use crate::whole_number_range::WholeNumberRange;
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumberLimit {
    Whole(WholeNumberRange),
    SmallFloat,
}

impl NumberLimit {
    pub fn of(extension: &str, type_text: &str) -> Option<Self> {
        WholeNumberRange::of(extension, type_text)
            .map(Self::Whole)
            .or_else(|| Self::small_float(extension, type_text))
    }

    fn small_float(extension: &str, type_text: &str) -> Option<Self> {
        let name = WholeNumberRange::innermost_name(extension, type_text);
        Self::small_float_names(extension)
            .contains(&name)
            .then_some(Self::SmallFloat)
    }

    fn small_float_names(extension: &str) -> &'static [&'static str] {
        match extension {
            "go" | "fs" => &["float32", "single"],
            "rs" => &["f32"],
            "cs" => &["float", "Single"],
            "java" | "groovy" | "kt" => &["float", "Float"],
            "cpp" | "hpp" => &["float"],
            _ => &[],
        }
    }

    pub fn expected(self, shape: &Shape, value: &Value) -> Option<String> {
        self.expected_whole(shape, value)
            .or_else(|| self.expected_float(shape, value))
    }

    fn expected_whole(self, shape: &Shape, value: &Value) -> Option<String> {
        match (self, shape) {
            (Self::Whole(range), Shape::Integer) => range.expected(value),
            _ => None,
        }
    }

    fn expected_float(self, shape: &Shape, value: &Value) -> Option<String> {
        match (self, shape) {
            (Self::SmallFloat, Shape::Number) => Self::expected_small_float(value),
            _ => None,
        }
    }

    fn expected_small_float(value: &Value) -> Option<String> {
        value
            .as_f64()
            .filter(|number| Self::is_past_small_float(*number))
            .map(|_| format!("a number from {:e} to {:e}", f32::MIN, f32::MAX))
    }

    #[allow(clippy::cast_possible_truncation)]
    fn is_past_small_float(number: f64) -> bool {
        (number as f32).is_infinite()
    }
}
