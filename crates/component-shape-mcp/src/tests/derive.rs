use super::*;

#[test]
fn json_schema_derive_builds_object_schema() {
    #[derive(crate::McpJsonSchema)]
    #[allow(dead_code)]
    struct SearchArgs {
        #[mcp(rename = "q", alias = "query", description = "Search text")]
        query: String,
        page: Option<u32>,
        #[serde(skip)]
        internal: String,
    }

    let schema = SearchArgs::json_schema();

    assert_eq!(schema["type"], "object");
    assert_eq!(schema["properties"]["q"]["type"], "string");
    assert_eq!(schema["properties"]["q"]["description"], "Search text");
    assert_eq!(schema["properties"]["q"]["x-mcpAliases"], json!(["query"]));
    assert_eq!(schema["properties"]["q"]["x-mcpDecodeName"], "query");
    assert_eq!(schema["properties"]["page"]["anyOf"][0]["type"], "integer");
    assert_eq!(schema["required"], json!(["q"]));
    assert!(schema["properties"].get("internal").is_none());
}

#[test]
fn derive_schema_follows_serde_deserialize_metadata() {
    #[derive(crate::McpJsonSchema)]
    #[allow(dead_code)]
    #[serde(rename_all = "camelCase")]
    struct SearchArgs {
        created_at: String,
        #[serde(rename(deserialize = "q", serialize = "query"))]
        query: String,
        #[serde(default)]
        page_size: u32,
        #[serde(skip_deserializing)]
        cache_key: String,
    }

    let schema = SearchArgs::json_schema();
    let properties = schema["properties"].as_object().unwrap();
    assert_eq!(properties.len(), 3);
    assert_eq!(properties["createdAt"]["type"], "string");
    assert_eq!(properties["q"]["type"], "string");
    assert_eq!(properties["pageSize"]["type"], "integer");
    assert_eq!(schema["required"], json!(["createdAt", "q"]));
}

#[test]
fn json_schema_derive_infers_doc_descriptions() {
    /// Search arguments sent to the tool.
    #[derive(crate::McpJsonSchema)]
    #[allow(dead_code)]
    struct SearchArgs {
        /// Full text query.
        query: String,
    }

    let schema = SearchArgs::json_schema();

    assert_eq!(schema["description"], "Search arguments sent to the tool.");
    assert_eq!(
        schema["properties"]["query"]["description"],
        "Full text query."
    );
}

#[test]
fn json_schema_derive_builds_enum_schema() {
    /// Issue state.
    #[derive(crate::McpJsonSchema)]
    #[allow(dead_code)]
    #[serde(rename_all = "kebab-case")]
    enum IssueState {
        Open,
        #[serde(alias = "reviewing")]
        InReview,
        #[mcp(rename = "done", alias = "resolved")]
        Closed,
        #[serde(other)]
        Unknown,
    }

    let schema = IssueState::json_schema();

    assert_eq!(schema["type"], "string");
    assert_eq!(schema["description"], "Issue state.");
    assert_eq!(
        schema["enum"],
        json!(["open", "in-review", "reviewing", "done", "resolved"])
    );
    assert_eq!(schema["x-mcpEnumDecodeAliases"]["done"], "closed");
    assert_eq!(schema["x-mcpEnumDecodeAliases"]["resolved"], "closed");
}

#[test]
fn enum_schema_works_when_the_enum_shadows_vec() {
    use crate::McpToolValue as _;

    #[derive(Debug, serde::Deserialize, Eq, crate::McpJsonSchema, PartialEq)]
    enum Vec {
        Row,
        #[mcp(alias = "col")]
        Column,
    }

    assert_eq!(Vec::json_schema()["enum"], json!(["Row", "Column", "col"]));
    assert_eq!(
        Vec::from_tool_value("axis", json!("col")).unwrap(),
        Vec::Column
    );
}

#[test]
fn tool_input_derive_builds_schema_and_decodes_strict_arguments() {
    fn default_limit() -> usize {
        25
    }

    #[derive(Debug, crate::McpToolInput, PartialEq)]
    #[allow(dead_code)]
    #[serde(rename_all = "camelCase")]
    struct SearchInput {
        #[serde(rename(deserialize = "q"), alias = "queryText")]
        query: String,
        page_size: Option<u32>,
        #[serde(default = "default_limit")]
        limit: usize,
        #[serde(skip)]
        internal: String,
    }

    let schema = SearchInput::input_schema();
    assert_eq!(schema["type"], "object");
    assert_eq!(schema["properties"]["q"]["type"], "string");
    assert_eq!(
        schema["properties"]["q"]["x-mcpAliases"],
        json!(["queryText"])
    );
    assert_eq!(
        schema["properties"]["pageSize"]["anyOf"][0]["type"],
        "integer"
    );
    assert_eq!(schema["required"], json!(["q"]));
    assert!(schema["properties"].get("internal").is_none());
    assert_eq!(SearchInput::json_schema(), schema);

    let input = SearchInput::from_tool_call(
        crate::McpToolCall::from_value(Some(json!({
            "queryText": "rust",
            "pageSize": 2
        })))
        .expect("tool call should normalize"),
    )
    .expect("input should decode");

    assert_eq!(
        input,
        SearchInput {
            query: "rust".to_string(),
            page_size: Some(2),
            limit: 25,
            internal: String::new(),
        }
    );
}

#[test]
fn tool_input_derive_uses_custom_tool_value_decoders() {
    #[derive(Debug, PartialEq)]
    struct SlashSeparatedTags(Vec<String>);

    impl crate::McpToolValue for SlashSeparatedTags {
        fn tool_value_schema() -> crate::McpSchema {
            schema(json!({ "type": "string" }))
        }

        fn from_tool_value(field: &str, value: Value) -> Result<Self, crate::McpToolError> {
            let raw = value.as_str().ok_or_else(|| {
                crate::McpToolError::decode(field, "expected slash-separated tags")
            })?;
            Ok(Self(
                raw.split('/')
                    .map(str::trim)
                    .filter(|tag| !tag.is_empty())
                    .map(ToString::to_string)
                    .collect(),
            ))
        }
    }

    #[derive(Debug, crate::McpToolInput, PartialEq)]
    struct TagInput {
        tags: SlashSeparatedTags,
    }

    assert_eq!(
        TagInput::input_schema()["properties"]["tags"]["type"],
        "string"
    );

    let input = TagInput::from_tool_call(
        crate::McpToolCall::from_value(Some(json!({
            "tags": "alpha / beta"
        })))
        .expect("tool call should normalize"),
    )
    .expect("custom tool value should decode");

    assert_eq!(
        input,
        TagInput {
            tags: SlashSeparatedTags(vec!["alpha".to_string(), "beta".to_string()])
        }
    );

    let error = TagInput::from_tool_call(
        crate::McpToolCall::from_value(Some(json!({
            "tags": ["alpha"]
        })))
        .expect("tool call should normalize"),
    )
    .expect_err("custom tool value should reject invalid JSON");

    assert_eq!(
        error,
        crate::McpToolError::DecodeField {
            field: "tags".to_string(),
            message: "expected slash-separated tags".to_string(),
        }
    );
}

#[test]
fn tool_input_derive_rejects_missing_duplicate_and_unknown_fields() {
    #[derive(Debug, crate::McpToolInput, PartialEq)]
    #[allow(dead_code)]
    struct SearchInput {
        #[serde(alias = "queryText")]
        query: String,
    }

    let missing = SearchInput::from_tool_call(
        crate::McpToolCall::from_value(Some(json!({}))).expect("tool call should normalize"),
    )
    .expect_err("required field should be enforced");
    assert_eq!(
        missing,
        crate::McpToolError::MissingField {
            field: "query".to_string()
        }
    );

    let duplicate = SearchInput::from_tool_call(
        crate::McpToolCall::from_value(Some(json!({
            "query": "rust",
            "queryText": "go"
        })))
        .expect("tool call should normalize"),
    )
    .expect_err("duplicate aliases should be rejected");
    assert_eq!(
        duplicate,
        crate::McpToolError::DuplicateField {
            field: "query".to_string()
        }
    );

    let unknown = SearchInput::from_tool_call(
        crate::McpToolCall::from_value(Some(json!({
            "query": "rust",
            "extra": true
        })))
        .expect("tool call should normalize"),
    )
    .expect_err("unknown fields should be rejected");
    assert_eq!(
        unknown,
        crate::McpToolError::UnknownField {
            field: "extra".to_string()
        }
    );
}

#[test]
fn derives_accept_named_structs_with_no_visible_fields() {
    #[derive(crate::McpJsonSchema)]
    struct Empty {}

    #[derive(Debug, crate::McpToolInput)]
    struct Internal {
        #[mcp(skip)]
        verbose: bool,
    }

    let empty_object = json!({
        "type": "object",
        "properties": {},
        "required": [],
        "additionalProperties": false,
    });
    assert_eq!(Empty::json_schema().as_value(), &empty_object);
    assert_eq!(Internal::input_schema().as_value(), &empty_object);

    let input = Internal::from_tool_call(crate::McpToolCall::empty()).unwrap();
    assert!(!input.verbose);
    let call = crate::McpToolCall::from_value(Some(json!({ "verbose": true }))).unwrap();
    assert_eq!(
        Internal::from_tool_call(call).unwrap_err(),
        crate::McpToolError::UnknownField {
            field: "verbose".to_owned(),
        }
    );
}

#[test]
fn unit_tool_input_accepts_only_empty_arguments() {
    assert_eq!(
        <() as crate::McpToolInput>::input_schema()["properties"],
        json!({})
    );
    assert_eq!(
        <() as crate::McpToolInput>::from_tool_call(crate::McpToolCall::empty()),
        Ok(())
    );
    assert_eq!(
        <() as crate::McpToolInput>::from_tool_call(
            crate::McpToolCall::from_value(Some(json!({ "extra": true })))
                .expect("tool call should normalize")
        ),
        Err(crate::McpToolError::UnknownField {
            field: "extra".to_string()
        })
    );
}

#[test]
fn optional_field_defaults_distinguish_omission_from_explicit_null() {
    fn default_limit() -> Option<u32> {
        Some(25)
    }

    #[derive(crate::McpToolInput)]
    struct Query {
        #[serde(default = "default_limit", alias = "size")]
        limit: Option<u32>,
        #[mcp(default = Some(1))]
        page: Option<u32>,
    }

    let decode = |arguments| {
        let call = crate::McpToolCall::from_value(Some(arguments)).unwrap();
        let query = Query::from_tool_call(call).unwrap();
        (query.limit, query.page)
    };

    assert_eq!(decode(json!({})), (Some(25), Some(1)));
    assert_eq!(decode(json!({"size": null, "page": null})), (None, None));
    assert_eq!(decode(json!({"limit": 10, "page": 2})), (Some(10), Some(2)));
}

#[test]
fn custom_container_defaults_match_serde() {
    #[derive(Debug, serde::Deserialize, crate::McpJsonSchema, PartialEq)]
    struct Region(String);

    #[derive(Debug, serde::Deserialize, crate::McpToolInput, PartialEq)]
    #[serde(default = "query_defaults")]
    struct Query {
        #[serde(alias = "q")]
        query: String,
        region: Region,
        page: Option<u32>,
        #[serde(default)]
        offset: usize,
        #[serde(skip)]
        source: String,
    }

    fn query_defaults() -> Query {
        Query {
            query: "all".into(),
            region: Region("global".into()),
            page: Some(1),
            offset: 10,
            source: "internal".into(),
        }
    }

    for args in [
        json!({}),
        json!({"q": "rust", "page": null}),
        json!({"query": "books", "page": 3, "offset": 20}),
    ] {
        let expected: Query = serde_json::from_value(args.clone()).unwrap();
        let call = crate::McpToolCall::from_value(Some(args)).unwrap();
        assert_eq!(Query::from_tool_call(call).unwrap(), expected);
    }
}

#[test]
fn custom_container_defaults_preserve_required_and_unknown_field_checks() {
    #[derive(Debug, crate::McpToolInput)]
    #[serde(default = "Self::defaults")]
    struct Request {
        #[mcp(required)]
        id: u32,
    }

    impl Request {
        fn defaults() -> Self {
            Self { id: 0 }
        }
    }

    assert_eq!(Request::input_schema()["required"], json!(["id"]));
    assert_eq!(
        Request::from_tool_call(crate::McpToolCall::empty()).unwrap_err(),
        crate::McpToolError::missing_field("id"),
    );
    let call = crate::McpToolCall::from_value(Some(json!({"id": 1, "other": 2}))).unwrap();
    assert!(matches!(
        Request::from_tool_call(call),
        Err(crate::McpToolError::UnknownField { .. })
    ));
    let call = crate::McpToolCall::from_value(Some(json!({"id": 1}))).unwrap();
    assert_eq!(Request::from_tool_call(call).unwrap().id, 1);
}

#[test]
fn nested_values_use_serde_field_defaults() {
    fn first_page() -> Option<u32> {
        Some(1)
    }

    #[derive(serde::Deserialize, crate::McpJsonSchema)]
    struct Pagination {
        #[serde(default = "first_page")]
        page: Option<u32>,
    }

    #[derive(crate::McpToolInput)]
    struct Query {
        pagination: Pagination,
    }

    let decode = |pagination: Value| {
        let call =
            crate::McpToolCall::from_value(Some(json!({ "pagination": pagination }))).unwrap();
        Query::from_tool_call(call).unwrap().pagination.page
    };
    assert_eq!(decode(json!({})), Some(1));
    assert_eq!(decode(json!({ "page": null })), None);
}

#[test]
fn bare_container_default_does_not_require_default_on_the_input() {
    #[derive(crate::McpToolInput)]
    #[serde(default)]
    struct Query {
        page: u32,
    }
    let query = Query::from_tool_call(crate::McpToolCall::empty()).unwrap();
    assert_eq!(query.page, 0);
}

#[test]
fn explicit_struct_default_matches_serde() {
    #[derive(Debug, serde::Deserialize, crate::McpToolInput, PartialEq)]
    #[serde(default = "Query::default")]
    struct Query {
        page: u32,
    }
    impl Default for Query {
        fn default() -> Self {
            Self { page: 1 }
        }
    }
    let expected: Query = serde_json::from_value(json!({})).unwrap();
    assert_eq!(expected.page, 1);
    assert_eq!(
        Query::from_tool_call(crate::McpToolCall::empty()).unwrap(),
        expected
    );
}

#[test]
fn qualified_container_and_field_default_paths_match_serde() {
    #[derive(Debug, serde::Deserialize, crate::McpToolInput, PartialEq)]
    #[serde(default = "<Query as Default>::default")]
    struct Query {
        page: u32,
        #[serde(default = "<u32 as Default>::default")]
        offset: u32,
    }

    impl Default for Query {
        fn default() -> Self {
            Self {
                page: 1,
                offset: 10,
            }
        }
    }

    let expected: Query = serde_json::from_value(json!({})).unwrap();
    assert_eq!(expected, Query { page: 1, offset: 0 });
    assert_eq!(
        Query::from_tool_call(crate::McpToolCall::empty()).unwrap(),
        expected
    );
}

#[test]
fn generic_defaults_require_only_the_defaulted_field_type() {
    struct Marker;

    #[derive(crate::McpToolInput)]
    struct Query<T, U, V> {
        #[serde(default)]
        value: T,
        #[mcp(skip, default)]
        internal: U,
        #[serde(skip, default)]
        marker: std::marker::PhantomData<V>,
    }

    let input = Query::<u32, String, Marker>::from_tool_call(crate::McpToolCall::empty()).unwrap();
    assert_eq!(input.value, 0);
    assert!(input.internal.is_empty());
}
