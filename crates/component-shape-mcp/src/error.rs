use super::*;

/// Typed setup, decoding, validation, and handler error used by MCP helpers.
#[derive(Clone, Debug, Eq, thiserror::Error, PartialEq)]
pub enum McpToolError {
    /// Tool arguments were omitted or supplied as a non-object JSON value.
    #[error("tool arguments must be a JSON object")]
    ArgumentsMustBeObject,
    /// A required tool argument field is missing.
    #[error("missing required field `{field}`")]
    MissingField { field: String },
    /// A non-nullable tool argument field was supplied as JSON null.
    #[error("field `{field}` does not accept null")]
    UnexpectedNull { field: String },
    /// A field was supplied by multiple accepted wire names.
    #[error("field `{field}` was provided more than once")]
    DuplicateField { field: String },
    /// A field could not be decoded into its typed Rust value.
    #[error("failed to decode field `{field}`: {message}")]
    DecodeField { field: String, message: String },
    /// A raw argument field remains after typed decoding finishes.
    #[error("unknown field `{field}`")]
    UnknownField { field: String },
    /// A field value is outside the accepted schema or enum values.
    #[error("unknown value `{value}` for field `{field}`")]
    InvalidFieldValue { field: String, value: String },
    /// Validation rejected a value or metadata object.
    #[error("validation failed: {message}")]
    Validation {
        message: String,
        details: Vec<Value>,
    },
    /// A handler returned structured content that does not match its output schema.
    #[error("tool `{name}` returned invalid structured content: {message}")]
    InvalidToolOutput { name: String, message: String },
    /// A value conversion failed.
    #[error("conversion failed: {message}")]
    Conversion { message: String },
    /// A handler returned an application-level failure.
    #[error("handler failed: {message}")]
    Handler { message: String },
    /// A schema or metadata definition is invalid.
    #[error("invalid {label}: {message}")]
    InvalidSchema { label: String, message: String },
    /// A tool with the same name is already registered.
    #[error("tool `{name}` is already registered")]
    DuplicateTool { name: String },
    /// A requested tool name is not registered.
    #[error("unknown tool `{name}`")]
    UnknownTool { name: String },
    /// A resource with the same URI is already registered.
    #[error("resource `{uri}` is already registered")]
    DuplicateResource { uri: String },
    /// A requested resource URI is not registered.
    #[error("unknown resource `{uri}`")]
    UnknownResource { uri: String },
    /// A prompt with the same name is already registered.
    #[error("prompt `{name}` is already registered")]
    DuplicatePrompt { name: String },
    /// A requested prompt name is not registered.
    #[error("unknown prompt `{name}`")]
    UnknownPrompt { name: String },
}

impl McpToolError {
    /// Stable machine-readable error kind used in MCP structured error content.
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::ArgumentsMustBeObject => "arguments_must_be_object",
            Self::MissingField { .. } => "missing_field",
            Self::UnexpectedNull { .. } => "unexpected_null",
            Self::DuplicateField { .. } => "duplicate_field",
            Self::DecodeField { .. } => "decode_field",
            Self::UnknownField { .. } => "unknown_field",
            Self::InvalidFieldValue { .. } => "invalid_field_value",
            Self::Validation { .. } => "validation",
            Self::InvalidToolOutput { .. } => "invalid_tool_output",
            Self::Conversion { .. } => "conversion",
            Self::Handler { .. } => "handler",
            Self::InvalidSchema { .. } => "invalid_schema",
            Self::DuplicateTool { .. } => "duplicate_tool",
            Self::UnknownTool { .. } => "unknown_tool",
            Self::DuplicateResource { .. } => "duplicate_resource",
            Self::UnknownResource { .. } => "unknown_resource",
            Self::DuplicatePrompt { .. } => "duplicate_prompt",
            Self::UnknownPrompt { .. } => "unknown_prompt",
        }
    }

    /// Build the `structured_content.error` object for this typed MCP error.
    pub fn to_structured_value(&self) -> Value {
        let mut object = Map::new();
        object.insert("kind".to_string(), json!(self.kind()));
        object.insert("message".to_string(), json!(self.to_string()));

        match self {
            Self::ArgumentsMustBeObject => {},
            Self::MissingField { field }
            | Self::UnexpectedNull { field }
            | Self::DuplicateField { field }
            | Self::UnknownField { field } => {
                object.insert("field".to_string(), json!(field));
            },
            Self::DecodeField { field, message } => {
                object.insert("field".to_string(), json!(field));
                object.insert("detail".to_string(), json!(message));
            },
            Self::InvalidFieldValue { field, value } => {
                object.insert("field".to_string(), json!(field));
                object.insert("value".to_string(), json!(value));
            },
            Self::Validation { message, details } => {
                object.insert("detail".to_string(), json!(message));
                if !details.is_empty() {
                    object.insert("details".to_string(), json!(details));
                }
            },
            Self::InvalidToolOutput { name, message } => {
                object.insert("name".to_string(), json!(name));
                object.insert("detail".to_string(), json!(message));
            },
            Self::Conversion { message } | Self::Handler { message } => {
                object.insert("detail".to_string(), json!(message));
            },
            Self::InvalidSchema { label, message } => {
                object.insert("label".to_string(), json!(label));
                object.insert("detail".to_string(), json!(message));
            },
            Self::DuplicateTool { name } | Self::UnknownTool { name } => {
                object.insert("name".to_string(), json!(name));
            },
            Self::DuplicateResource { uri } | Self::UnknownResource { uri } => {
                object.insert("uri".to_string(), json!(uri));
            },
            Self::DuplicatePrompt { name } | Self::UnknownPrompt { name } => {
                object.insert("name".to_string(), json!(name));
            },
        }

        Value::Object(object)
    }

    /// Build a missing-field error.
    pub fn missing_field(field: impl Into<String>) -> Self {
        Self::MissingField {
            field: field.into(),
        }
    }

    /// Build a field decoding error.
    pub fn decode(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self::DecodeField {
            field: field.into(),
            message: message.into(),
        }
    }

    /// Build an invalid field value error.
    pub fn invalid_field_value(field: impl Into<String>, value: impl Into<String>) -> Self {
        Self::InvalidFieldValue {
            field: field.into(),
            value: value.into(),
        }
    }

    /// Build a validation error with a text message.
    pub fn validation(message: impl Into<String>) -> Self {
        Self::Validation {
            message: message.into(),
            details: Vec::new(),
        }
    }

    /// Build a validation error from text details.
    pub fn validation_details(details: impl IntoIterator<Item = impl Into<String>>) -> Self {
        let details = details.into_iter().map(Into::into).collect::<Vec<_>>();
        Self::Validation {
            message: details.join("; "),
            details: details.into_iter().map(Value::String).collect(),
        }
    }

    /// Build a validation error with machine-readable structured details.
    pub fn validation_structured_details(
        message: impl Into<String>,
        details: impl IntoIterator<Item = Value>,
    ) -> Self {
        Self::Validation {
            message: message.into(),
            details: details.into_iter().collect(),
        }
    }

    /// Build a conversion error.
    pub fn conversion(message: impl Into<String>) -> Self {
        Self::Conversion {
            message: message.into(),
        }
    }

    /// Build an invalid tool-output error.
    pub fn invalid_tool_output(name: impl Into<String>, message: impl Into<String>) -> Self {
        Self::InvalidToolOutput {
            name: name.into(),
            message: message.into(),
        }
    }

    /// Build a handler error.
    pub fn handler(message: impl Into<String>) -> Self {
        Self::Handler {
            message: message.into(),
        }
    }

    /// Build an invalid schema or metadata error.
    pub fn invalid_schema(label: impl Into<String>, message: impl Into<String>) -> Self {
        Self::InvalidSchema {
            label: label.into(),
            message: message.into(),
        }
    }

    /// Build a duplicate tool registration error.
    pub fn duplicate_tool(name: impl Into<String>) -> Self {
        Self::DuplicateTool { name: name.into() }
    }

    /// Build a duplicate resource registration error.
    pub fn duplicate_resource(uri: impl Into<String>) -> Self {
        Self::DuplicateResource { uri: uri.into() }
    }

    /// Build an unknown resource lookup error.
    pub fn unknown_resource(uri: impl Into<String>) -> Self {
        Self::UnknownResource { uri: uri.into() }
    }

    /// Build a duplicate prompt registration error.
    pub fn duplicate_prompt(name: impl Into<String>) -> Self {
        Self::DuplicatePrompt { name: name.into() }
    }

    /// Build an unknown prompt lookup error.
    pub fn unknown_prompt(name: impl Into<String>) -> Self {
        Self::UnknownPrompt { name: name.into() }
    }
}

pub(crate) fn reject_unknown_arguments(arguments: McpToolArguments) -> Result<(), McpToolError> {
    if let Some(field) = arguments.keys().next() {
        return Err(McpToolError::UnknownField {
            field: field.clone(),
        });
    }
    Ok(())
}

pub(crate) fn validate_value_against_closed_schema(
    field: &str,
    schema: &Value,
    value: &Value,
) -> Result<(), McpToolError> {
    if !value.is_object() && !value.is_array() {
        return Ok(());
    }

    let Value::Object(schema) = schema else {
        return Ok(());
    };

    for keyword in ["anyOf", "oneOf"] {
        if let Some(schemas) = schema.get(keyword).and_then(Value::as_array) {
            validate_value_against_any_closed_schema(field, schemas, value)?;
        }
    }
    if let Some(schemas) = schema.get("allOf").and_then(Value::as_array) {
        for schema in applicable_closed_schemas(schemas, value) {
            validate_value_against_closed_schema(field, schema, value)?;
        }
    }

    if let Some(object_value) = value.as_object() {
        validate_closed_object_fields(field, schema, object_value)?;
    } else if let Some(array_value) = value.as_array() {
        let item_schema = array_item_schema(schema);
        for (index, item) in array_value.iter().enumerate() {
            if let Some(schema) = item_schema(index) {
                validate_value_against_closed_schema(&format!("{field}[{index}]"), schema, item)?;
            }
        }
    }

    Ok(())
}

fn validate_value_against_any_closed_schema(
    field: &str,
    schemas: &[Value],
    value: &Value,
) -> Result<(), McpToolError> {
    let mut first_error = None;
    for schema in applicable_closed_schemas(schemas, value) {
        match validate_value_against_closed_schema(field, schema, value) {
            Ok(()) => return Ok(()),
            Err(error) if first_error.is_none() => first_error = Some(error),
            Err(_) => {},
        }
    }

    first_error.map_or(Ok(()), Err)
}

fn applicable_closed_schemas<'a>(
    schemas: &'a [Value],
    value: &Value,
) -> impl Iterator<Item = &'a Value> {
    schemas
        .iter()
        .filter(move |schema| closed_schema_applies_to_value(schema, value))
}

fn closed_schema_applies_to_value(schema: &Value, value: &Value) -> bool {
    let Value::Object(schema) = schema else {
        return matches!(schema, Value::Bool(true));
    };
    if schema.is_empty() {
        return true;
    }

    let direct = match value {
        Value::Object(_) => {
            type_includes(schema, "object")
                || schema.contains_key("properties")
                || schema.contains_key("required")
                || schema.contains_key("additionalProperties")
        },
        Value::Array(_) => {
            type_includes(schema, "array")
                || schema.contains_key("items")
                || schema.contains_key("prefixItems")
        },
        _ => return false,
    };
    // A nullable scalar is itself a composite, but cannot accept an object or array.
    direct
        || ["anyOf", "oneOf", "allOf"].into_iter().any(|keyword| {
            schema
                .get(keyword)
                .and_then(Value::as_array)
                .is_some_and(|branches| {
                    branches
                        .iter()
                        .any(|branch| closed_schema_applies_to_value(branch, value))
                })
        })
}

pub(crate) fn type_includes(schema: &Map<String, Value>, expected: &str) -> bool {
    match schema.get("type") {
        Some(Value::String(value)) => value == expected,
        Some(Value::Array(values)) => values
            .iter()
            .any(|value| matches!(value, Value::String(value) if value == expected)),
        _ => false,
    }
}

fn property_wire_names(properties: Option<&Map<String, Value>>) -> BTreeMap<&str, &str> {
    let mut wire_names = BTreeMap::new();
    if let Some(properties) = properties {
        for (property, property_schema) in properties {
            wire_names.insert(property.as_str(), property.as_str());
            if let Some(aliases) = property_schema
                .get("x-mcpAliases")
                .and_then(Value::as_array)
            {
                for alias in aliases.iter().filter_map(Value::as_str) {
                    wire_names.insert(alias, property.as_str());
                }
            }
        }
    }
    wire_names
}

fn validate_closed_object_fields(
    field: &str,
    schema: &Map<String, Value>,
    value: &Map<String, Value>,
) -> Result<(), McpToolError> {
    let properties = schema.get("properties").and_then(Value::as_object);
    let wire_names = property_wire_names(properties);

    if let Some(required) = schema.get("required").and_then(Value::as_array) {
        for required in required.iter().filter_map(Value::as_str) {
            let present = value.contains_key(required)
                || value.keys().any(|name| {
                    wire_names
                        .get(name.as_str())
                        .is_some_and(|property| *property == required)
                });
            if !present {
                return Err(McpToolError::MissingField {
                    field: nested_field_name(field, required),
                });
            }
        }
    }

    let rejects_additional = rejects_additional_properties(schema);
    let additional_schema = additional_properties_schema(schema);
    let mut seen = BTreeSet::new();
    for (name, nested_value) in value {
        let Some(property) = wire_names.get(name.as_str()).copied() else {
            if rejects_additional {
                return Err(McpToolError::UnknownField {
                    field: nested_field_name(field, name),
                });
            }
            if let Some(additional_schema) = additional_schema {
                validate_value_against_closed_schema(
                    &nested_field_name(field, name),
                    additional_schema,
                    nested_value,
                )?;
            }
            continue;
        };
        if !seen.insert(property) {
            return Err(McpToolError::DuplicateField {
                field: nested_field_name(field, property),
            });
        }
        if let Some(property_schema) = properties.and_then(|properties| properties.get(property)) {
            validate_value_against_closed_schema(
                &nested_field_name(field, property),
                property_schema,
                nested_value,
            )?;
        }
    }

    Ok(())
}

fn rejects_additional_properties(schema: &Map<String, Value>) -> bool {
    schema
        .get("additionalProperties")
        .is_some_and(|value| matches!(value, Value::Bool(false)))
}

fn additional_properties_schema(schema: &Map<String, Value>) -> Option<&Value> {
    match schema.get("additionalProperties") {
        Some(Value::Bool(_)) | None => None,
        Some(schema) => Some(schema),
    }
}

fn nested_field_name(parent: &str, child: &str) -> String {
    if parent.is_empty() {
        child.to_string()
    } else {
        format!("{parent}.{child}")
    }
}

pub(crate) fn normalize_value_against_schema(
    field: &str,
    schema: &Value,
    value: Value,
) -> Result<Value, McpToolError> {
    normalize_value(field, [schema], value)
}

fn normalize_value<'a>(
    field: &str,
    schemas: impl IntoIterator<Item = &'a Value>,
    value: Value,
) -> Result<Value, McpToolError> {
    // Select every applicable schema against the original wire names. Rewriting
    // a key between branches could turn it into an unrelated field's alias.
    let mut selected = Vec::new();
    for schema in schemas {
        collect_normalization_schemas(schema, &value, &mut selected);
    }
    normalize_selected(field, &selected, value)
}

fn normalize_selected(
    field: &str,
    selected: &[&Map<String, Value>],
    value: Value,
) -> Result<Value, McpToolError> {
    if selected.is_empty() {
        return Ok(value);
    }
    match value {
        Value::Object(value) => normalize_object_value(field, selected, value),
        Value::Array(values) => values
            .into_iter()
            .enumerate()
            .map(|(index, item)| {
                let schemas = selected
                    .iter()
                    .filter_map(|schema| array_item_schema(schema)(index));
                normalize_value(&format!("{field}[{index}]"), schemas, item)
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Value::Array),
        Value::String(value) => {
            let decoded = selected
                .iter()
                .find_map(|schema| enum_decode_alias_target(schema, &value));
            Ok(Value::String(decoded.map(str::to_owned).unwrap_or(value)))
        },
        value => Ok(value),
    }
}

fn collect_normalization_schemas<'a>(
    schema: &'a Value,
    value: &Value,
    selected: &mut Vec<&'a Map<String, Value>>,
) {
    let Some(schema) = schema.as_object() else {
        return;
    };
    for keyword in ["anyOf", "oneOf"] {
        let Some(schemas) = schema.get(keyword).and_then(Value::as_array) else {
            continue;
        };
        let mut candidates = schemas
            .iter()
            .filter(|schema| schema_applies_to_value_for_normalization(schema, value))
            .peekable();
        while let Some(candidate) = candidates.next() {
            // Validation already accepted a branch. Only disambiguate competing
            // shapes, so nullable containers avoid a second recursive walk.
            if candidates.peek().is_none()
                || validate_value_against_closed_schema("", candidate, value).is_ok()
            {
                collect_normalization_schemas(candidate, value, selected);
                break;
            }
        }
    }
    if let Some(schemas) = schema.get("allOf").and_then(Value::as_array) {
        for branch in schemas {
            if schema_applies_to_value_for_normalization(branch, value) {
                collect_normalization_schemas(branch, value, selected);
            }
        }
    }
    let applies = match value {
        Value::Object(_) => {
            schema.contains_key("properties") || additional_properties_schema(schema).is_some()
        },
        Value::Array(_) => schema.contains_key("prefixItems") || schema.contains_key("items"),
        Value::String(_) => schema.contains_key("x-mcpEnumDecodeAliases"),
        _ => false,
    };
    if applies {
        selected.push(schema);
    }
}

fn schema_applies_to_value_for_normalization(schema: &Value, value: &Value) -> bool {
    let Value::Object(schema_object) = schema else {
        return matches!(schema, Value::Bool(true));
    };

    if schema_object.is_empty() {
        return true;
    }
    match value {
        Value::Array(_) | Value::Object(_) => closed_schema_applies_to_value(schema, value),
        _ if schema_object.contains_key("anyOf")
            || schema_object.contains_key("oneOf")
            || schema_object.contains_key("allOf") => true,
        Value::Null => value_schema_allows_null(schema),
        Value::Bool(_) => type_includes(schema_object, "boolean"),
        Value::Number(number) if number.is_i64() || number.is_u64() => {
            type_includes(schema_object, "integer") || type_includes(schema_object, "number")
        },
        Value::Number(_) => type_includes(schema_object, "number"),
        Value::String(value) => {
            type_includes(schema_object, "string")
                || schema_object
                    .get("enum")
                    .and_then(Value::as_array)
                    .is_some_and(|values| {
                        values
                            .iter()
                            .any(|candidate| matches!(candidate, Value::String(candidate) if candidate == value))
                    })
                || enum_decode_alias_target(schema_object, value).is_some()
        },
    }
}

fn normalize_object_value(
    field: &str,
    schemas: &[&Map<String, Value>],
    value: Map<String, Value>,
) -> Result<Value, McpToolError> {
    let rules: Vec<_> = schemas
        .iter()
        .map(|schema| {
            let properties = schema.get("properties").and_then(Value::as_object);
            (
                property_wire_names(properties),
                properties,
                additional_properties_schema(schema),
            )
        })
        .collect();
    let mut normalized = Map::new();
    for (name, nested_value) in value {
        let mut decode_name = None;
        let mut nested_schemas = Vec::new();
        for (wire_names, properties, additional) in &rules {
            if let Some(&property) = wire_names.get(name.as_str()) {
                let property_schema = properties
                    .and_then(|properties| properties.get(property))
                    .expect("wire name should refer to an existing schema property");
                decode_name.get_or_insert(
                    property_schema
                        .get("x-mcpDecodeName")
                        .and_then(Value::as_str)
                        .unwrap_or(property),
                );
                nested_schemas.push(property_schema);
            } else if let Some(schema) = additional {
                nested_schemas.push(*schema);
            }
        }
        let key = decode_name.map(str::to_owned).unwrap_or(name);
        let path = nested_field_name(field, &key);
        if normalized.contains_key(&key) {
            return Err(McpToolError::DuplicateField { field: path });
        }
        normalized.insert(key, normalize_value(&path, nested_schemas, nested_value)?);
    }
    Ok(Value::Object(normalized))
}

// Both decoding passes must use the same schema at each index.
fn array_item_schema<'a>(schema: &'a Map<String, Value>) -> impl Fn(usize) -> Option<&'a Value> {
    let prefix = schema.get("prefixItems").and_then(Value::as_array);
    let items = schema.get("items");
    move |index| prefix.and_then(|schemas| schemas.get(index)).or(items)
}

fn enum_decode_alias_target<'a>(schema: &'a Map<String, Value>, value: &str) -> Option<&'a str> {
    schema
        .get("x-mcpEnumDecodeAliases")
        .and_then(Value::as_object)
        .and_then(|aliases| aliases.get(value))
        .and_then(Value::as_str)
}
