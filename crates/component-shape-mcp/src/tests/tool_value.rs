use super::*;

#[test]
fn explicit_any_value_accepts_unconstrained_json() {
    for raw in [
        Value::Null,
        json!(true),
        json!(42),
        json!("text"),
        json!(["nested", null]),
        json!({ "nested": { "value": true } }),
    ] {
        let decoded = <McpAny as crate::McpToolValue>::from_tool_value("payload", raw.clone())
            .expect("McpAny should accept any JSON value");

        assert_eq!(decoded.into_value(), raw);
    }
}

#[test]
fn tool_value_trait_pairs_schema_and_strict_decode() {
    let schema = <McpRange<u32> as crate::McpToolValue>::tool_value_schema();
    assert_eq!(schema["type"], "object");
    assert_eq!(schema["properties"]["min"]["anyOf"][0]["type"], "integer");

    let value = <McpRange<u32> as crate::McpToolValue>::from_tool_value(
        "window",
        json!({ "min": 1, "max": null }),
    )
    .expect("range value should decode");
    assert_eq!(value, McpRange::new(Some(1), None));

    let error = <String as crate::McpToolValue>::from_tool_value("title", Value::Null)
        .expect_err("null should not decode as a present string");
    assert_eq!(
        error,
        crate::McpToolError::UnexpectedNull {
            field: "title".to_string(),
        }
    );

    let value = <Option<String> as crate::McpToolValue>::from_tool_value("title", Value::Null)
        .expect("nullable schema should decode null");
    assert_eq!(value, None);
}

#[cfg(feature = "derive")]
#[test]
fn tool_value_trait_enforces_closed_object_schema_before_serde() {
    #[derive(Debug, serde::Deserialize, crate::McpJsonSchema, PartialEq)]
    struct Preferences {
        #[mcp(rename = "email", alias = "emailUpdates")]
        email_updates: bool,
        #[serde(default)]
        topics: Vec<String>,
    }

    let value = <Preferences as crate::McpToolValue>::from_tool_value(
        "preferences",
        json!({
            "email": true,
            "topics": ["rust"]
        }),
    )
    .expect("alias should decode through serde after schema validation");
    assert_eq!(
        value,
        Preferences {
            email_updates: true,
            topics: vec!["rust".to_string()],
        }
    );

    let error = <Preferences as crate::McpToolValue>::from_tool_value(
        "preferences",
        json!({
            "email": true,
            "emailUpdates": false
        }),
    )
    .expect_err("primary and alias should be rejected as duplicate input");
    assert_eq!(
        error,
        crate::McpToolError::DuplicateField {
            field: "preferences.email".to_string(),
        }
    );

    let error = <Preferences as crate::McpToolValue>::from_tool_value(
        "preferences",
        json!({
            "email": true,
            "unexpected": true
        }),
    )
    .expect_err("unknown nested field should be rejected before serde");
    assert_eq!(
        error,
        crate::McpToolError::UnknownField {
            field: "preferences.unexpected".to_string(),
        }
    );

    let error = <Preferences as crate::McpToolValue>::from_tool_value("preferences", json!({}))
        .expect_err("missing required nested field should be rejected before serde");
    assert_eq!(
        error,
        crate::McpToolError::MissingField {
            field: "preferences.email".to_string(),
        }
    );
}

#[cfg(feature = "derive")]
#[test]
fn tool_value_trait_normalizes_mcp_enum_aliases_before_serde() {
    #[derive(Debug, serde::Deserialize, crate::McpJsonSchema, PartialEq)]
    enum IssueState {
        Open,
        #[mcp(rename = "in-review", alias = "reviewing")]
        InReview,
    }

    let value = <IssueState as crate::McpToolValue>::from_tool_value("state", json!("reviewing"))
        .expect("mcp enum alias should decode");

    assert_eq!(value, IssueState::InReview);
}

#[cfg(feature = "derive")]
#[test]
fn tool_value_trait_applies_string_keyed_object_value_schemas() {
    #[derive(Debug, serde::Deserialize, crate::McpJsonSchema, PartialEq)]
    enum IssueState {
        Open,
        #[mcp(rename = "in-review", alias = "reviewing")]
        InReview,
    }

    let states =
        <std::collections::BTreeMap<String, IssueState> as crate::McpToolValue>::from_tool_value(
            "states",
            json!({
                "issue": "reviewing"
            }),
        )
        .expect("additional property values should be normalized through their schema");
    let expected = std::collections::BTreeMap::from([("issue".to_string(), IssueState::InReview)]);
    assert_eq!(states, expected);

    #[derive(Debug, serde::Deserialize, crate::McpJsonSchema, PartialEq)]
    struct Preferences {
        #[mcp(rename = "email", alias = "emailUpdates")]
        email_updates: bool,
    }

    let error =
        <std::collections::BTreeMap<String, Preferences> as crate::McpToolValue>::from_tool_value(
            "preferences",
            json!({
                "team": {
                    "email": true,
                    "unexpected": true
                }
            }),
        )
        .expect_err("nested unknown fields should be rejected through additionalProperties schema");
    assert_eq!(
        error,
        crate::McpToolError::UnknownField {
            field: "preferences.team.unexpected".to_string(),
        }
    );

    let error =
        <std::collections::BTreeMap<String, Preferences> as crate::McpToolValue>::from_tool_value(
            "preferences",
            json!({
                "team": {}
            }),
        )
        .expect_err(
            "nested required fields should be enforced through additionalProperties schema",
        );
    assert_eq!(
        error,
        crate::McpToolError::MissingField {
            field: "preferences.team.email".to_string(),
        }
    );
}

#[test]
fn mcp_tool_call_normalizes_arguments() {
    let call = crate::McpToolCall::from_value(None).expect("missing arguments are empty");
    assert!(call.arguments().is_empty());

    let call = crate::McpToolCall::from_value(Some(json!({ "value": 42 })))
        .expect("object arguments are accepted");
    assert_eq!(call.arguments()["value"], 42);

    let error = crate::McpToolCall::from_value(Some(json!(42)))
        .expect_err("non-object arguments should fail");
    assert_eq!(error, crate::McpToolError::ArgumentsMustBeObject);
}

#[test]
fn mcp_arguments_decodes_tool_values_and_rejects_unknown_fields() {
    let call = crate::McpToolCall::from_value(Some(json!({
        "name": "Ada",
        "nickname": null,
        "limit": 2,
        "unused": true
    })))
    .expect("object arguments are accepted");
    let mut arguments = call.into_arguments();

    let name = arguments
        .take_required_tool_value::<String>("name")
        .expect("name should decode");
    let nickname = arguments
        .take_present_tool_value::<Option<String>>("nickname")
        .expect("nickname should decode");
    let limit = arguments
        .take_present_tool_value::<usize>("limit")
        .expect("limit should decode");

    assert_eq!(name, "Ada");
    assert_eq!(nickname, Some(None));
    assert_eq!(limit, Some(2));
    assert_eq!(
        arguments.finish(),
        Err(crate::McpToolError::UnknownField {
            field: "unused".to_string()
        })
    );
}

#[test]
fn tool_value_usize_rejects_negative_values() {
    assert_eq!(
        <usize as crate::McpToolValue>::from_tool_value("limit", json!(10))
            .expect("usize should decode"),
        10
    );

    let error = <usize as crate::McpToolValue>::from_tool_value("limit", json!(-1))
        .expect_err("negative should fail");
    assert!(matches!(error, crate::McpToolError::DecodeField { field, .. } if field == "limit"));
}

#[test]
fn closed_schema_validation_covers_composites_arrays_and_nested_objects() {
    let object_a = json!({
        "type": "object",
        "required": ["a"],
        "additionalProperties": false,
        "properties": { "a": { "type": "integer" } }
    });
    let object_b = json!({
        "type": ["null", "object"],
        "required": ["b"],
        "additionalProperties": false,
        "properties": { "b": { "type": "integer" } }
    });

    for schema in [
        json!({ "anyOf": [false, object_a, object_b] }),
        json!({ "oneOf": [object_a, object_b] }),
    ] {
        crate::validate_value_against_closed_schema("input", &schema, &json!({ "b": 1 }))
            .expect("one applicable object branch should accept the value");
        assert!(
            crate::validate_value_against_closed_schema("input", &schema, &json!({ "c": 1 }))
                .is_err()
        );
    }

    let all_of = json!({
        "allOf": [
            { "type": "object", "required": ["a"] },
            { "type": "object", "required": ["b"] }
        ]
    });
    crate::validate_value_against_closed_schema("", &all_of, &json!({ "a": 1, "b": 2 }))
        .expect("all object branches should accept the value");

    let array = json!({
        "anyOf": [{ "type": "array" }],
        "items": {
            "type": "object",
            "required": ["value"],
            "additionalProperties": false,
            "properties": { "value": { "type": "string" } }
        },
        "prefixItems": [
            {
                "type": "object",
                "required": ["value"],
                "additionalProperties": false,
                "properties": { "value": { "type": "string" } }
            }
        ]
    });
    crate::validate_value_against_closed_schema("items", &array, &json!([{ "value": "ok" }]))
        .expect("nested array objects should validate");
    assert!(
        crate::validate_value_against_closed_schema("items", &array, &json!([{ "extra": true }]))
            .is_err()
    );

    assert!(crate::validate_value_against_closed_schema("value", &json!(true), &json!(1)).is_ok());
    assert!(crate::validate_value_against_closed_schema("value", &json!({}), &Value::Null).is_ok());
}

#[test]
fn mixed_arrays_decode_prefix_and_trailing_aliases_by_position() {
    #[derive(Debug, serde::Deserialize)]
    struct Rows(Vec<Value>);

    impl crate::McpJsonSchema for Rows {
        fn json_schema() -> crate::McpSchema {
            let row = |name: &str| {
                json!({
                    "type": "object",
                    "properties": { (name): { "x-mcpAliases": ["value"] } },
                    "required": [name],
                    "additionalProperties": false
                })
            };
            schema(json!({
                "type": "array",
                "prefixItems": [row("header")],
                "items": row("body")
            }))
        }
    }

    let rows = <Rows as crate::McpToolValue>::from_tool_value(
        "rows",
        json!([{ "value": 1 }, { "value": 2 }]),
    )
    .expect("each position should normalize its own alias");
    assert_eq!(rows.0, [json!({"header": 1}), json!({"body": 2})]);

    let error = <Rows as crate::McpToolValue>::from_tool_value(
        "rows",
        json!([{ "header": 1 }, { "body": 2, "extra": 3 }]),
    )
    .expect_err("only trailing rows use the body schema");
    assert_eq!(
        error,
        crate::McpToolError::UnknownField {
            field: "rows[1].extra".to_string(),
        }
    );
}

#[test]
fn composite_arrays_check_closed_item_fields() {
    let rows = json!({
        "type": "array",
        "items": { "type": "object", "additionalProperties": false }
    });
    for keyword in ["anyOf", "oneOf", "allOf"] {
        let schema = json!({ (keyword): [rows] });
        assert_eq!(
            crate::validate_value_against_closed_schema("rows", &schema, &json!([{"extra": 1}])),
            Err(crate::McpToolError::UnknownField {
                field: "rows[0].extra".to_string()
            }),
            "{keyword}"
        );
    }
}

#[test]
fn open_objects_can_require_fields_outside_properties() {
    let schema = json!({
        "properties": { "name": { "x-mcpAliases": ["label"] } },
        "required": ["name", "id"]
    });
    crate::validate_value_against_closed_schema("row", &schema, &json!({"label": "one", "id": 1}))
        .expect("an undeclared required key is allowed on an open object");
    assert_eq!(
        crate::validate_value_against_closed_schema("row", &schema, &json!({"label": "one"})),
        Err(crate::McpToolError::MissingField {
            field: "row.id".to_string()
        })
    );
}

#[test]
fn composite_aliases_follow_the_first_branch_that_accepts_the_fields() {
    #[derive(Debug, serde::Deserialize)]
    struct Payload<const ARRAY: bool>(Value);

    impl<const ARRAY: bool> crate::McpJsonSchema for Payload<ARRAY> {
        fn json_schema() -> crate::McpSchema {
            let branch = |name: &str| {
                let object = json!({
                    "type": "object",
                    "properties": {
                        (name): { "x-mcpAliases": ["shared", format!("{name}Alias")] }
                    },
                    "required": [name],
                    "additionalProperties": false
                });
                if ARRAY {
                    json!({ "type": "array", "items": object })
                } else {
                    object
                }
            };
            let branches = [branch("first"), branch("second")];
            if ARRAY {
                schema(json!({ "oneOf": branches }))
            } else {
                schema(json!({ "anyOf": branches }))
            }
        }
    }

    let object =
        <Payload<false> as crate::McpToolValue>::from_tool_value("data", json!({"shared": 1}))
            .expect("equally applicable branches keep declaration order");
    assert_eq!(object.0, json!({"first": 1}));

    let second =
        <Payload<false> as crate::McpToolValue>::from_tool_value("data", json!({"secondAlias": 1}))
            .expect("only the second object accepts this alias");
    assert_eq!(second.0, json!({"second": 1}));

    let array = <Payload<true> as crate::McpToolValue>::from_tool_value(
        "rows",
        json!([{"second": 1}, {"shared": 2}]),
    )
    .expect("the first row selects the second array branch");
    assert_eq!(array.0, json!([{"second": 1}, {"second": 2}]));
}

#[cfg(feature = "derive")]
#[test]
fn documented_any_newtype_accepts_explicit_null() {
    /// Arbitrary JSON supplied by the caller.
    #[derive(serde::Deserialize, crate::McpJsonSchema)]
    struct Payload(McpAny);

    assert_eq!(
        Payload::json_schema()["description"],
        "Arbitrary JSON supplied by the caller."
    );
    let payload = <Payload as crate::McpToolValue>::from_tool_value("data", Value::Null)
        .expect("documentation must not change the values accepted by McpAny");
    assert_eq!(payload.0.into_value(), Value::Null);
}

#[test]
fn explicit_null_must_satisfy_every_sibling_constraint() {
    #[derive(Debug, serde::Deserialize)]
    struct Color(Option<String>);

    impl crate::McpJsonSchema for Color {
        fn json_schema() -> crate::McpSchema {
            crate::nullable_schema(crate::McpSchema::string()).with_enum_values(["red"])
        }
    }

    let decode = |value| <Color as crate::McpToolValue>::from_tool_value("color", value);
    assert_eq!(decode(json!("red")).unwrap().0.as_deref(), Some("red"));
    assert_eq!(
        decode(Value::Null).unwrap_err(),
        crate::McpToolError::UnexpectedNull {
            field: "color".into()
        }
    );
}

#[test]
fn unconstrained_alternatives_accept_fields_outside_a_closed_branch() {
    let closed = json!({"type":"object", "additionalProperties":false});
    for open in [json!(true), json!({})] {
        let schema = json!({"anyOf": [closed, open]});
        let value = json!({"free": 7});
        crate::validate_value_against_closed_schema("input", &schema, &value).unwrap();
        assert_eq!(super::support::normalize(&schema, value.clone()), value);
    }
}

#[test]
fn nullable_scalar_branches_do_not_mask_closed_object_fields() {
    #[derive(Debug, serde::Deserialize)]
    struct Payload(Value);

    impl crate::McpJsonSchema for Payload {
        fn json_schema() -> crate::McpSchema {
            crate::McpSchema::any_of([
                Option::<String>::json_schema(),
                schema(json!({
                    "type": "object",
                    "properties": {"name": {"x-mcpAliases": ["n"]}},
                    "required": ["name"],
                    "additionalProperties": false
                })),
            ])
        }
    }

    let decode = |value| <Payload as crate::McpToolValue>::from_tool_value("input", value);
    assert_eq!(decode(Value::Null).unwrap().0, Value::Null);
    assert_eq!(decode(json!("Ada")).unwrap().0, "Ada");
    assert_eq!(decode(json!({"n":"Ada"})).unwrap().0, json!({"name":"Ada"}));
    assert_eq!(
        decode(json!({"n":"Ada", "extra":1})).unwrap_err(),
        crate::McpToolError::UnknownField {
            field: "input.extra".into()
        }
    );
}

#[test]
fn branches_cannot_reinterpret_decoded_names_or_overwrite_fields() {
    let schema = json!({
        "anyOf": [{"properties": {"first": {"x-mcpAliases": ["q"]}}}],
        "oneOf": [{"properties": {"second": {"x-mcpAliases": ["first"]}}}]
    });
    assert_eq!(
        super::support::normalize(&schema, json!({"q": 1, "second": 2})),
        json!({"first": 1, "second": 2})
    );
    let collision = json!({
        "anyOf": [{"properties": {"first": {"x-mcpAliases": ["q"]}}}],
        "oneOf": [{"properties": {"first": {"x-mcpAliases": ["r"]}}}]
    });
    assert_eq!(
        crate::normalize_value_against_schema("input", &collision, json!({"q": 1, "r": 2})),
        Err(crate::McpToolError::DuplicateField {
            field: "input.first".into()
        })
    );
}

#[test]
fn mixed_composites_resolve_each_branch_using_original_names() {
    #[derive(Debug, serde::Deserialize, PartialEq)]
    struct Search {
        term: String,
        limit: u32,
        page: u32,
    }

    impl crate::McpJsonSchema for Search {
        fn json_schema() -> crate::McpSchema {
            schema(json!({
                "anyOf": [{
                    "properties": {"term": {"x-mcpAliases": ["q"]}},
                    "required": ["term"]
                }],
                "oneOf": [{
                    "properties": {"limit": {"x-mcpAliases": ["size"]}},
                    "required": ["q", "limit"]
                }, {
                    "required": ["fallback"]
                }],
                "allOf": [{
                    "properties": {"page": {"x-mcpAliases": ["p"]}},
                    "required": ["page"]
                }]
            }))
        }
    }

    let decode = |input| <Search as crate::McpToolValue>::from_tool_value("input", input);
    assert_eq!(
        decode(json!({"q":"rust", "size":3, "p":2})).unwrap(),
        Search {
            term: "rust".into(),
            limit: 3,
            page: 2
        }
    );
    assert_eq!(
        decode(json!({"q":"rust", "size":3, "p":2, "page":3})).unwrap_err(),
        crate::McpToolError::DuplicateField {
            field: "input.page".into()
        }
    );
}

#[test]
fn composite_inputs_normalize_sibling_and_branch_properties() {
    #[derive(Debug, serde::Deserialize, PartialEq)]
    struct Query {
        term: String,
        limit: u32,
    }

    impl crate::McpJsonSchema for Query {
        fn json_schema() -> crate::McpSchema {
            schema(json!({
                "type": "object",
                "properties": {
                    "query": {"type": "string", "x-mcpAliases": ["q"], "x-mcpDecodeName": "term"}
                },
                "required": ["query"],
                "allOf": [{
                    "properties": {"limit": {"type": "integer", "x-mcpAliases": ["size"]}},
                    "required": ["limit"]
                }]
            }))
        }
    }

    let input =
        <Query as crate::McpToolValue>::from_tool_value("input", json!({"q": "rust", "size": 3}))
            .expect("both aliases were accepted by the closed-object checks");
    assert_eq!(
        input,
        Query {
            term: "rust".into(),
            limit: 3
        }
    );
}
