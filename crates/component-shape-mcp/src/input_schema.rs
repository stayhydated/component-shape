use super::*;

pub fn schema_for_input(input: McpInput) -> McpSchema {
    match input.input_shape() {
        McpInputShape::Unsupported => McpSchema::impossible(),
        McpInputShape::Scalar(kind) => schema_for_primitive(kind),
        McpInputShape::List(kind) => array_schema(schema_for_primitive(kind)),
        McpInputShape::Set(kind) => unique_array_schema(schema_for_primitive(kind)),
        McpInputShape::Range(kind) => range_schema(schema_for_range_bound(kind)),
        McpInputShape::Object => McpSchema::object(),
    }
}

/// Build a compact JSON descriptor for component-shape MCP input metadata.
///
/// Descriptor resources use this alongside full JSON Schema so clients can
/// display the intended component/control shape without reverse-engineering
/// schema details.
pub fn mcp_input_descriptor_value(input: McpInput) -> Value {
    match input.input_shape() {
        McpInputShape::Unsupported => json!({
            "supported": false,
            "shape": "unsupported",
        }),
        McpInputShape::Scalar(kind) => json!({
            "supported": true,
            "shape": "scalar",
            "primitive": kind.as_str(),
        }),
        McpInputShape::List(kind) => json!({
            "supported": true,
            "shape": "list",
            "items": kind.as_str(),
        }),
        McpInputShape::Set(kind) => json!({
            "supported": true,
            "shape": "set",
            "items": kind.as_str(),
        }),
        McpInputShape::Range(kind) => json!({
            "supported": true,
            "shape": "range",
            "bound": kind.as_str(),
        }),
        McpInputShape::Object => json!({
            "supported": true,
            "shape": "object",
        }),
    }
}

/// Attach generated validation metadata and supported JSON Schema hints.
pub fn apply_validation_schema_metadata(
    object: &mut Map<String, Value>,
    extension_key: &str,
    rules: &[McpValidationRule],
) {
    if !rules.is_empty() {
        object.insert(
            extension_key.to_string(),
            Value::Array(rules.iter().map(|rule| rule.to_value()).collect()),
        );
    }
    apply_validation_schema_hints(object, rules);
}

/// Reflect supported literal validation parameters into a JSON Schema object.
/// Length, nonempty and range hints preserve stricter bounds in any order.
/// This includes integral length limits expressed as JSON numbers such as 3.0.
/// Inclusive and exclusive range keywords apply together.
pub fn apply_validation_schema_hints(object: &mut Map<String, Value>, rules: &[McpValidationRule]) {
    for rule in rules {
        match rule.validator() {
            "LenValidation" => {
                let bound = |name| {
                    rule.params()
                        .iter()
                        .find(|param| param.name() == name)
                        .and_then(|param| param.literal_value())
                        .and_then(literal_to_u64)
                };
                apply_length_bounds(object, bound("min"), bound("max"));
            },
            "RangeValidation" => apply_range_validation_schema_hint(*rule, object),
            "NonEmptyValidation" => apply_length_bounds(object, Some(1), None),
            _ => {},
        }
    }
}

fn apply_length_bounds(object: &mut Map<String, Value>, min: Option<u64>, max: Option<u64>) {
    let (min_key, max_key) = match primary_schema_type(object) {
        Some("string") => ("minLength", "maxLength"),
        Some("array") => ("minItems", "maxItems"),
        _ => return,
    };
    if let Some(min) = min {
        tighten_bound(
            object,
            min_key,
            Value::from(min),
            std::cmp::Ordering::Greater,
        );
    }
    if let Some(max) = max {
        tighten_bound(object, max_key, Value::from(max), std::cmp::Ordering::Less);
    }
}

fn apply_range_validation_schema_hint(rule: McpValidationRule, object: &mut Map<String, Value>) {
    if !matches!(primary_schema_type(object), Some("integer" | "number")) {
        return;
    }
    let literal = |name| {
        rule.params()
            .iter()
            .find(|p| p.name() == name)
            .and_then(|p| p.literal_value())
    };
    for (name, flag, inclusive, exclusive, stronger) in [
        (
            "min",
            "exclusive_min",
            "minimum",
            "exclusiveMinimum",
            std::cmp::Ordering::Greater,
        ),
        (
            "max",
            "exclusive_max",
            "maximum",
            "exclusiveMaximum",
            std::cmp::Ordering::Less,
        ),
    ] {
        let Some(bound) = literal(name).and_then(literal_to_number_value) else {
            continue;
        };
        let keyword = if literal(flag).and_then(literal_to_bool) == Some(true) {
            exclusive
        } else {
            inclusive
        };
        tighten_bound(object, keyword, bound, stronger);
    }
}

fn tighten_bound(
    object: &mut Map<String, Value>,
    keyword: &str,
    bound: Value,
    stronger: std::cmp::Ordering,
) {
    if let Some(current) = object.get(keyword).and_then(number_order_key)
        && number_order_key(&bound).and_then(|key| key.partial_cmp(&current)) != Some(stronger)
    {
        return;
    }
    object.insert(keyword.to_string(), bound);
}

// Binary64 can round distinct integers above 2^53 to the same value. Break
// those ties using the exact integer, including for mixed integer/float bounds.
fn number_order_key(value: &Value) -> Option<(f64, i128)> {
    let number = value.as_number()?;
    let float = number.as_f64()?;
    Some((float, number.as_i128().unwrap_or(float as i128)))
}

fn primary_schema_type(object: &Map<String, Value>) -> Option<&str> {
    object.get("type").and_then(Value::as_str).or_else(|| {
        object
            .get("anyOf")
            .and_then(Value::as_array)
            .and_then(|schemas| schemas.iter().find_map(schema_type_from_value))
    })
}

fn schema_type_from_value(value: &Value) -> Option<&str> {
    match value {
        Value::Object(object) => object.get("type").and_then(Value::as_str),
        _ => None,
    }
}

fn literal_to_u64(literal: &str) -> Option<u64> {
    literal.parse::<u64>().ok()
}

fn literal_to_bool(literal: &str) -> Option<bool> {
    match literal {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

fn literal_to_number_value(literal: &str) -> Option<Value> {
    if let Ok(value) = literal.parse::<i64>() {
        return Some(Value::Number(value.into()));
    }
    if let Ok(value) = literal.parse::<u64>() {
        return Some(Value::Number(value.into()));
    }
    literal
        .parse::<f64>()
        .ok()
        .and_then(serde_json::Number::from_f64)
        .map(Value::Number)
}

pub fn range_schema(bound_schema: McpSchema) -> McpSchema {
    McpSchema::object()
        .with_properties(McpSchemaProperties::from([
            ("min".to_string(), nullable_schema(bound_schema.clone())),
            ("max".to_string(), nullable_schema(bound_schema)),
        ]))
        .with_additional_properties(false)
}

pub fn schema_for_primitive(kind: McpPrimitiveKind) -> McpSchema {
    match kind {
        McpPrimitiveKind::Any => McpSchema::any(),
        McpPrimitiveKind::Boolean => McpSchema::boolean(),
        McpPrimitiveKind::Integer => McpSchema::integer(),
        McpPrimitiveKind::Number => McpSchema::number(),
        McpPrimitiveKind::Decimal => McpSchema::any_of([McpSchema::number(), McpSchema::string()]),
        McpPrimitiveKind::String => McpSchema::string(),
        McpPrimitiveKind::Date => McpSchema::string().with_format(McpStringFormat::Date),
        McpPrimitiveKind::DateTime => McpSchema::string().with_format(McpStringFormat::DateTime),
    }
}

pub fn schema_for_range_bound(kind: McpRangeBoundKind) -> McpSchema {
    schema_for_primitive(kind.primitive_kind())
}

pub fn nullable_schema(schema: McpSchema) -> McpSchema {
    McpSchema::any_of([schema, McpSchema::null()])
}

/// Checks whether a typed input schema allows an explicit JSON null.
/// Null must satisfy every sibling type, constant, enumeration, negation and
/// composition constraint. Exactly one `oneOf` branch must accept null.
/// Adding annotations such as a description or default to an unconstrained
/// schema leaves it unconstrained.
pub fn schema_allows_null(schema: &McpSchema) -> bool {
    value_schema_allows_null(schema.as_value())
}

pub(crate) fn value_schema_allows_null(schema: &Value) -> bool {
    match schema {
        Value::Bool(value) => *value,
        Value::Object(object) => {
            let mut constrained = false;
            for (keyword, constraint) in object {
                let allows_null = match keyword.as_str() {
                    "type" => type_allows_null(constraint),
                    "const" => constraint.is_null(),
                    "enum" => constraint
                        .as_array()
                        .is_some_and(|values| values.iter().any(Value::is_null)),
                    "not" => !value_schema_allows_null(constraint),
                    "anyOf" => constraint
                        .as_array()
                        .is_some_and(|schemas| schemas.iter().any(value_schema_allows_null)),
                    "oneOf" => constraint.as_array().is_some_and(|schemas| {
                        schemas
                            .iter()
                            .filter(|schema| value_schema_allows_null(schema))
                            .take(2)
                            .count()
                            == 1
                    }),
                    "allOf" => constraint
                        .as_array()
                        .is_some_and(|schemas| schemas.iter().all(value_schema_allows_null)),
                    _ => continue,
                };
                if !allows_null {
                    return false;
                }
                constrained = true;
            }
            constrained
                || object.keys().all(|key| {
                    matches!(
                        key.as_str(),
                        "title"
                            | "description"
                            | "default"
                            | "examples"
                            | "deprecated"
                            | "readOnly"
                            | "writeOnly"
                            | "$comment"
                            | "minLength"
                            | "maxLength"
                            | "pattern"
                            | "format"
                            | "minimum"
                            | "maximum"
                            | "exclusiveMinimum"
                            | "exclusiveMaximum"
                            | "multipleOf"
                            | "items"
                            | "prefixItems"
                            | "minItems"
                            | "maxItems"
                            | "uniqueItems"
                            | "contains"
                            | "minContains"
                            | "maxContains"
                            | "unevaluatedItems"
                            | "properties"
                            | "patternProperties"
                            | "required"
                            | "additionalProperties"
                            | "minProperties"
                            | "maxProperties"
                            | "propertyNames"
                            | "dependentRequired"
                            | "dependentSchemas"
                            | "unevaluatedProperties"
                    ) || key.starts_with("x-")
                })
        },
        _ => false,
    }
}

fn type_allows_null(value: &Value) -> bool {
    match value {
        Value::String(value) => value == "null",
        Value::Array(values) => values
            .iter()
            .any(|value| matches!(value, Value::String(value) if value == "null")),
        _ => false,
    }
}
