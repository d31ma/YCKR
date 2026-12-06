use serde_json::{Map, Value};

pub(crate) struct JsonMerge;

impl JsonMerge {
    pub(crate) fn merged(base: Value, overlay: Value) -> Value {
        Self::merge_values(base, overlay)
    }

    fn merge_values(base: Value, overlay: Value) -> Value {
        match (base, overlay) {
            (Value::Object(base), Value::Object(overlay)) => {
                Value::Object(Self::merge_objects(base, overlay))
            }
            (_, overlay) => overlay,
        }
    }

    fn merge_objects(
        mut base: Map<String, Value>,
        overlay: Map<String, Value>,
    ) -> Map<String, Value> {
        for (key, value) in overlay {
            let earlier = base.remove(&key).unwrap_or(Value::Null);
            base.insert(key, Self::merge_values(earlier, value));
        }
        base
    }
}
