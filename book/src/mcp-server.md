# Servers and stdio

Use one `McpServer` to compose generated registrars with application-owned
tools, resources, resource templates, and prompts. Duplicate tool names,
resource URIs, and prompt names fail registration instead of silently replacing
an existing entry.

`McpToolRegistry` owns reusable MCP definitions and handlers. Use
`McpServer::from_tool_registry` when the application builds that tool surface
independently. Registry clones share handler allocations, while each server
retains its own identity, resources, prompts, and transport lifecycle.

## Compose registrations

Start with `McpServer::builder(name, version)`. Chain generated registrars
through `register`, or add custom entries through the matching builder or
mutable-server methods.

The common definition helpers cover static integrations:

- `resource_definition` and `json_resource_result` for JSON resources.
- `resource_template_definition` for resource templates.
- `prompt_definition` and `text_prompt_result` for text prompts.

If multiple registrars share a batch of `McpJsonResourceSpec` values, use
`register_json_resource_specs_if_missing`. It registers the batch when all
URIs are new and reuses the existing resources when every URI is present.
A partial match or a repeated URI within the batch returns `DuplicateResource`
and leaves the server unchanged.

Use async resource, prompt, or tool handlers when the application must await
I/O.

To return application metadata such as a resource revision, set `meta` on the
handler result. The server passes those entries through in `_meta` on tool,
resource and prompt responses. It always supplies its own
`io.modelcontextprotocol/serverInfo` value.

## Exchange dates and instants

Enable `component-shape-mcp/jiff` for typed temporal fields. Use
`jiff::civil::Date` for calendar dates and `jiff::Timestamp` for RFC 3339
instants. Timestamp output normalizes to UTC; the input offset is not retained.
For `jiff::civil::DateTime`, send a wall-clock string without an offset.
It has no RFC 3339 format annotation; use `jiff::Timestamp` for a real instant.

## Choose a serving boundary

- Call `build()?` on a builder to obtain an `McpServer` for your transport.
- Call `serve_stdio().await` on a server or builder from an async application.
- Call `serve_stdio_blocking()` at a synchronous binary boundary; it creates
  its own Tokio runtime.

The stdio server uses newline-delimited JSON-RPC and delegates MCP lifecycle
handling to `rmcp`. Treat it as a long-lived host: the registry and stateful
handlers remain alive across calls until EOF, cancellation, or another
application-owned shutdown signal ends the transport. Serving one call and
then stopping is an explicit host policy.

## Smoke-test a binary

Use `McpStdioSmokeClient` for process-level tests that launch a real server
with piped stdin, stdout, and stderr. Exercise discovery, listing, resource
reads, and tool calls through the client. Use
`tool_call_structured_content` to read structured output without depending on
the protocol field spelling.

For a custom request, put extra metadata in the `_meta` object in `params`.
The smoke client sets the protocol version, client identity and capabilities.
Call `stderr()` to inspect the output captured so far, even while the child
process is running. Call `shutdown(timeout)` to close stdin and bound the wait
for a graceful exit.

Keep these tests at the application boundary. Use focused schema, decoding, and
registration tests for library-level behavior.
