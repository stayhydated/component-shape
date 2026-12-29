# Schemas and decoding

Define a named argument struct with `McpToolInput` when a tool should publish
an object schema and decode the same contract into Rust.

```rust
# extern crate component_shape_mcp;
#[derive(component_shape_mcp::McpToolInput)]
#[serde(rename_all = "camelCase")]
# #[mcp(crate = component_shape_mcp)]
struct SearchArgs {
    #[serde(alias = "q")]
    query: String,
    page_size: Option<u32>,
}
```

The derive follows serde deserialize names and aliases, rejects unknown input
fields, and decodes each field through `McpToolValue`. It also implements
`McpJsonSchema`, so the argument type can be nested in another schema.

For a tool without arguments, use `()` or derive `McpToolInput` on a named
struct such as `struct Refresh {}`. If every field is skipped, the decoder
also accepts only an empty argument object. It initializes skipped fields
from their defaults and rejects callers that supply them.

For a top-level `McpToolInput`, omitting a `page: Option<u32>` field marked
`#[mcp(default = Some(1))]` selects page 1. Sending `"page": null` sets it to
`None`. Use `#[serde(default = "query_defaults")]` on the struct to initialize
omitted and skipped fields from `query_defaults()`. Field defaults override
those values. An explicit `#[mcp(required)]` still requires the field.

Bare `#[serde(default)]` on a top-level input lets the decoder default each
field independently, even when the struct has no `Default` implementation.
Serde itself calls the struct's `Default` implementation. To use that same
implementation in both decoders, write `#[serde(default = "Query::default")]`
on a struct named `Query`. Serde defaults on structs and fields also accept
qualified paths such as `<Query as Default>::default`. For generic inputs,
the derive adds a `Default` bound on the field type when it generates a
`Default::default()` call, including for skipped fields.

## Describe nested values

Derive `McpJsonSchema` for application-owned named structs, transparent
newtypes, and fieldless enums. Built-in implementations cover common
primitives, options, collections, arrays, tuples, sets, string-keyed maps,
references, `Cow<T>`, boxed values, `McpRange<T>`, and `McpAny`.

The derive honors deserialize-facing serde behavior:

- Renames and aliases become accepted input names. `serde(rename_all)` follows
  Serde's distinct field and enum-variant rules, including acronyms, digits, and
  underscores. When serialization and deserialization names differ, the schema
  uses the deserialization names.
- For a fieldless enum, the schema lists each visible variant's wire name
  followed by its aliases. The decoder maps each spelling to the same variant.
- `mcp(rename)` and `mcp(rename_all)` take precedence for MCP wire names and
  preserve MCP's word-based case conversion. Decoding translates those names to
  Serde's deserialization names.
- Deserialization-skipped fields are omitted.
- Defaulted and optional fields are not required. The standard `McpToolValue`
  decoder uses Serde for nested values. To default a nested `page: Option<u32>`
  to page 1, use `#[serde(default = "first_page")]` with a function
  `fn first_page() -> Option<u32> { Some(1) }`.
- `#[serde(flatten)]` fields are rejected; use an explicit nested field or
  implement a custom schema and decoder.
- Rust doc comments become descriptions unless an `mcp` description is set.

Use `#[mcp(crate = path::to::mcp)]` only when the dependency is renamed or
multiple MCP facade re-exports make the path ambiguous.

## Build custom schemas

Use typed builders such as `McpSchema::string()`,
`McpSchema::integer().with_minimum(0_u64)`, and
`McpSchema::object().with_properties(...)`. Reserve `McpSchema::new(...)`
for JSON Schema keywords that the typed builders do not cover.

For an array with a header and repeated rows, put the header schema in
`prefixItems` and the row schema in `items`. The decoder checks nested object
fields and resolves aliases using the schema at each position. Closed-object
checks also descend into arrays in `anyOf`, `oneOf`, and `allOf` branches.

Use `tuple_schema([])` for a fixed array that must be empty. To remove positional
constraints from an existing array, call `set_prefix_items([])`. This preserves
the `items` schema, which then applies to every element.

When several `anyOf` or `oneOf` branches describe objects or arrays, the decoder
uses the first branch that passes closed-object checks to resolve aliases.
For example, if only the second array branch accepts the first row, its aliases
apply to every row. Use distinct required keys to distinguish branches.
When a schema contains both `anyOf` and `oneOf`, the decoder selects each
branch from the original field names. It also applies aliases from sibling
`allOf` and `properties` entries. A nested nullable string branch cannot match
an object. An explicit `true` or `{}` branch accepts any value. If two keys
decode to the same field, the decoder reports `DuplicateField`.

For explicit null, the decoder checks `type`, `enum`, `const`, `not` and
composition constraints together. For example, adding `"enum": ["red"]` to
a nullable string schema excludes null. Exactly one `oneOf` alternative must
accept null. The object and array checks do not enforce full JSON Schema
validation or `oneOf` exclusivity.

An open object can require a key such as `id` without listing it in
`properties`. Supply that key by its exact name. Declare a property schema
when the key needs an alias.

Tool input schemas must describe a top-level object. Output schemas may
describe any JSON value. Use `McpInput::unsupported()` for a coarse shape
that should not advertise model input and `McpInput::any()` or `McpAny`
only for intentionally arbitrary JSON. A newtype wrapping `McpAny` still
accepts explicit JSON null when its doc comment adds a schema description.

## Decode untyped calls strictly

Custom untyped executors receive `McpToolCall`. Convert the call with
`into_arguments()`, consume known fields with
`take_required_tool_value::<T>` or `take_present_tool_value::<T>`, and call
`finish()?` to reject unknown fields. Prefer these schema-paired helpers over
taking raw JSON.
