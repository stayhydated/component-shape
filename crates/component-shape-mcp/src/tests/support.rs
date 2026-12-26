use serde_json::Value;

pub(super) fn schema(value: Value) -> crate::McpSchema {
    crate::McpSchema::new(value)
}

pub(super) fn normalize(schema: &Value, value: Value) -> Value {
    crate::normalize_value_against_schema("input", schema, value).expect("valid input")
}
