---
name: use-component-shape-mcp
description: "Build, review, or document component-shape-mcp integrations: paired schemas and argument decoding, typed tools, registries, structured results, composed servers, and stdio. Use the framework-neutral skill for coarse McpInput metadata alone."
---

# Use component shape MCP

## Route the task

Use this skill for protocol-facing code built with `component-shape-mcp`.
Coarse `McpInput` metadata belongs in `component-shape`, and GPUI declarations
belong in `component-shape-gpui`; use their dedicated skills when available.
Use Koruma as the canonical domain validator. The consumer chooses rules and
owns authorization and handler policy; the MCP registry executes chosen Koruma
rules for validated typed registrations.

Inside this repository, read `AGENTS.md` first. Keep public contracts and
rustdoc in `crates/component-shape-mcp`, derive implementation in
`crates/component-shape-mcp-macros`, and user workflows in the MCP chapters
under `book/src`.

## Choose the contract

- Use `McpInput` and `schema_for_input` for coarse component metadata.
- Use `McpJsonSchema` for precise nested Rust schemas.
- Use `McpToolValue` when a value needs paired schema and strict decoding.
- Use `McpToolInput` for a named top-level argument struct.
- For tools without arguments, use `()` or derive `McpToolInput` on an empty
  named struct. If all fields are skipped, test that the decoder accepts
  `{}` and rejects callers that supply a skipped field.
- Use `McpRange<T>` for typed minimum/maximum objects.
- Use `McpAny` only for intentionally unconstrained JSON. A description on a
  newtype wrapping `McpAny` still permits explicit null.
- Use `tuple_schema([])` for an empty array. Calling `set_prefix_items([])`
  clears positional schemas and keeps the existing `items` constraint.

The default crate features include the derives.

## Register a typed tool

```rust
#[derive(component_shape_mcp::McpToolInput)]
struct SearchArgs {
    query: String,
}

fn main() -> Result<(), component_shape_mcp::McpToolError> {
    let mut tools = component_shape_mcp::McpToolRegistry::new();
    let tool = component_shape_mcp::tool_definition_for_input::<SearchArgs>(
        "search",
        Some("Search".to_owned()),
        None,
        None,
    )?;

    tools.add_typed_tool(tool, |args: SearchArgs| {
        component_shape_mcp::tool_structured_result(
            component_shape_mcp::serde_json::json!({ "query": args.query }),
        )
    })?;

    let server = component_shape_mcp::McpServer::from_tool_registry(
        "search-server",
        "1.0.0",
        tools,
    );
    assert_eq!(server.tool_count(), 1);
    Ok(())
}
```

Follow serde deserialize names, aliases, skips, and defaults. For a fieldless
enum, check the advertised names and decode an alias through `McpToolValue`.
Test omission and explicit null separately for optional `Option<T>` fields.
Only omission uses the field default. For `#[serde(default = "path")]`, compare
omitted and skipped fields against Serde. Field defaults take precedence.
For top-level `McpToolInput`, bare `#[serde(default)]` defaults each field
independently. Use `#[serde(default = "Query::default")]` to invoke the struct's
`Default` implementation. Qualified paths such as `<Query as Default>::default`
also work. For a generic field, check the field type implements `Default` when
the decoder calls `Default::default()`. Use Serde attributes for nested value
defaults.

The derives reject `#[serde(flatten)]`; use explicit nested fields or a custom schema and
decoder. Use `#[mcp(crate = facade::mcp)]` only for a renamed dependency or
ambiguous facades.

For mixed arrays, use `prefixItems` for fixed positions and `items` for the
remaining elements. Test aliases at the boundary. For open objects, use exact
names for required keys that have no schema in `properties`.
Distinguish `anyOf` and `oneOf` object branches with required keys. Test shared
aliases against each branch because the first branch that passes closed-object
checks determines how the decoder resolves them.
Test aliases across sibling `properties`, `anyOf`, `oneOf` and `allOf` entries.
Verify that branch selection uses the original field names and that two keys
decoding to the same field produce `DuplicateField`.
Check that explicit null satisfies every constraint, including exactly one
branch of `oneOf`.

For an untyped handler, convert `McpToolCall` with `into_arguments()`,
consume fields through the typed `take_*` helpers, and call `finish()?` to
reject unknown fields.

## Execute domain validation

Derive `koruma::Koruma` alongside `McpToolInput` for inputs with domain rules.
Use `McpToolRegistry::add_koruma_tool` or `add_koruma_tool_async`; server builders
provide `koruma_tool` and `koruma_tool_async`. Strict decoding precedes Koruma
validation, and failures stop handler dispatch and async future creation.

The integration uses `koruma-core::ValidateExt` and `ValidationIssues`. Add the
Koruma facade and collection when deriving rules or choosing built-in validators.
Use `validate_koruma(&input)` for an untyped integration's reconstructed value,
`koruma_validation_error(&error)` for errors, or `McpValidationIssue::from(&issue)`
to preserve canonical issue scope, source field, label, index, validator, and
typed runtime parameters. A failed error with no issues still fails at form scope.
Keep static schema descriptors as descriptive metadata; runtime rules execute
through Koruma. Shared core metadata remains independent of protocol and GPUI.
Use `apply_validation_schema_hints` to combine length, nonempty, and range rules.
The strictest bounds for each keyword apply regardless of rule order.
Check custom schemas with whole-number length limits such as `3.0` too.

## Enforce schema and result rules

Publish object-shaped tool inputs; outputs may describe any JSON value. Prefer
typed `McpSchema` builders and reserve `McpSchema::new(...)` for unsupported
keywords.

Keep application-owned names, text, icons, and annotation hints in
`McpToolMetadata`. Let registration validate typed and raw definitions.

Return `structured_content` matching a declared output schema on success. Use
`McpToolError` or `validation_issues_error` for structured failures that
clients can inspect without parsing display text.

## Compose and serve

Use `McpToolRegistry` when tool definitions and handlers are assembled
independently from a server. Clone the registry to share handler allocations
and install it in `McpServer::from_tool_registry`. Keep resources, prompts,
server identity, and transport lifecycle in `McpServer`.
Set application-specific `_meta` entries on handler results. Leave
`io.modelcontextprotocol/serverInfo` to the server.

For local calls, use `call_tool_async` from async code. Blocking `call_tool`
finishes synchronous results and input errors inline, and starts a worker
thread with a Tokio runtime only when a handler returns a future.

Use `McpServer::builder(name, version)` to combine generated registrars,
custom tools, resources, templates, and prompts. Propagate duplicate-name and
duplicate-URI errors.
Use `register_json_resource_specs_if_missing` for shared JSON resource batches.
Keep URIs distinct even when the whole batch is already registered. Test
that a partial match fails without adding any resources.

Call `build()?` on a builder when the caller owns transport. Call
`serve_stdio().await` in an async application or `serve_stdio_blocking()` at a
synchronous binary boundary. The blocking method creates a Tokio runtime.
Use `McpStdioSmokeClient` only for process-level tests over real
stdin and stdout. Send custom `_meta` fields with `request` and use `stderr()`
for live diagnostics.

## Coordinate changes

When editing this repository, align public rustdoc, focused schema or server
tests, derive tests, MCP book chapters, the crate README, and this skill when
user-visible behavior changes. Prefer the narrowest test that proves schema, decoding,
registration, result, or stdio behavior. In a consumer, update its affected
integration and tests. For review requests, report needed changes without
applying them.
