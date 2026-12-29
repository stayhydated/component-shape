# component-shape-mcp

[![Codecov: component-shape-mcp][codecov-badge]][codecov]
[![crates.io: component-shape-mcp][crate-badge]][crate]

`component-shape-mcp` provides typed JSON Schema, strict argument decoding, tool
registries, structured results, composed servers, and stdio transport for Rust
applications exposing MCP tools. Depend on this protocol-facing crate directly;
this crate re-exports shared `McpInput` metadata from the
[component-shape project][project].
Applications choose Koruma domain rules and own authorization and handler policy.

Requires Rust 1.101 or newer. Use the `component_shape_mcp::rmcp` re-export
for the same RMCP types as the server.

## Overview

- Pair nested schemas with decoding through `McpJsonSchema` and `McpToolValue`;
  derive `McpToolInput` for named top-level argument structs.
  For tools without arguments, use `()` or derive `McpToolInput` on a named
  struct such as `struct Refresh {}`.
  Defaults on optional fields apply when the caller omits the field.
  Field defaults take precedence over a custom Serde container default.
  Bare `#[serde(default)]` on a top-level input defaults each field independently.
  Use `#[serde(default = "Query::default")]` to invoke the struct's `Default`
  implementation. Use Serde defaults for nested values.
  Documented `McpAny` newtypes accept all JSON values, including null.
  For mixed arrays, closed-object checks and alias decoding use `prefixItems`
  first and `items` for the remaining elements.
  Use `tuple_schema([])` when only an empty array is valid.
  For competing object or array branches in `anyOf` and `oneOf`, aliases follow
  the first branch that passes closed-object checks.
  The decoder uses the original field names across sibling `anyOf`, `oneOf`,
  `allOf`, and `properties` keywords. Two keys that decode to the same field
  produce a duplicate-field error.
  Explicit null must satisfy all supported constraints in the schema.
- Register typed handlers, or execute Koruma rules before dispatch with
  `add_koruma_tool` and `add_koruma_tool_async`.
  Length and range hints preserve stricter string, array, and numeric bounds.
  This includes whole-number length limits written as `3.0`.
- Use `call_tool` for blocking calls. It handles synchronous results and
  rejected inputs inline. Only an accepted async call needs a worker thread.
  In async code, use `call_tool_async` to await the handler directly.
- Validate successful structured output against compiled schemas with bundled
  references and no external retrieval. Formats remain annotations.
- Compose tools, resources, and prompts through `McpServer`; serve stdio at the
  application's synchronous or asynchronous boundary.
  Protocol responses retain handler `_meta` entries alongside the server identity.
  Use `register_json_resource_specs_if_missing` to reuse a complete set of
  resource URIs. Partial sets and duplicate URIs in the batch return an error.
- Use `McpStdioSmokeClient::request` to send application `_meta` entries and
  `stderr()` to inspect diagnostics while the server runs.

See the [API reference][api] for schema semantics, domain-issue conversion, and
server lifecycle details.

## Features

The default feature set enables `derive`.

| Feature | Default | Purpose |
| --- | --- | --- |
| `jiff` | No | Implements `McpJsonSchema` for Jiff `civil::Date`, `civil::DateTime`, and `Timestamp`. |
| `derive` | Yes | Re-exports `McpJsonSchema` and `McpToolInput` from `component-shape-mcp-macros`. |
| `rust_decimal` | No | Implements decimal schema metadata for `rust_decimal::Decimal`. |

Use `jiff::Timestamp` for RFC 3339 instants and `jiff::civil::Date` for
dates. For `jiff::civil::DateTime`, send a wall-clock value without an offset.
For a real instant use `jiff::Timestamp`, which serializes in UTC; the
original offset and named zone are not part of the timestamp wire value.

## Example

With the default `derive` feature, register and call a [typed echo tool][example]
in process.

```rust
use component_shape_mcp::{
    McpServer, McpToolError, McpToolInput, serde_json::json,
    tool_definition_for_input, tool_structured_result,
};

#[derive(McpToolInput)]
struct EchoInput {
    value: String,
}

fn main() -> Result<(), McpToolError> {
    let mut server = McpServer::new("echo-server", "1.0.0");
    server.add_typed_tool(
        tool_definition_for_input::<EchoInput>("echo", None, None, None)?,
        |input: EchoInput| tool_structured_result(json!({ "value": input.value })),
    )?;

    let result = server.call_tool("echo", Some(json!({ "value": "typed" })));
    assert_eq!(result.is_error, Some(false));
    assert_eq!(result.structured_content, Some(json!({ "value": "typed" })));
    Ok(())
}
```

The call returns the echoed value in structured content. Unknown arguments are
rejected before the handler runs.

[codecov-badge]: https://codecov.io/gh/stayhydated/component-shape/branch/master/graph/badge.svg?component=component-shape-mcp
[codecov]: https://codecov.io/gh/stayhydated/component-shape
[crate-badge]: https://img.shields.io/crates/v/component-shape-mcp.svg?label=component-shape-mcp
[crate]: https://crates.io/crates/component-shape-mcp
[project]: https://github.com/stayhydated/component-shape
[api]: https://docs.rs/component-shape-mcp
[example]: https://github.com/stayhydated/component-shape/blob/master/crates/component-shape-mcp/src/tests/registry_server.rs
