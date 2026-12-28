# Getting started

Use Rust 1.101 or newer, then add the narrowest crate that owns your integration.
All crates use edition 2024.
The framework-neutral and MCP crates use version 0.8. For GPUI Kit 1.0,
add `component-shape-gpui` 0.9.

## Framework-neutral metadata

```toml
[dependencies]
component-shape = "0.8"
```

Implement `ComponentShapeMetadata` on a shape type. Add
`ComponentShapeFor<Value>` for each value the shape supports. Continue with
[Framework-neutral shapes](framework-neutral-shapes.md).

## GPUI declarations

```toml
[dependencies]
component-shape-gpui = "0.9"
gpui-kit = "=1.0.0"
```

The GPUI crate re-exports the shared framework-neutral traits and uses the
`gpui-kit` facade for GPUI types and components. Choose the derive for an owned
component or `component_shape!` for a local wrapper around external types.
Continue with [GPUI shapes](gpui-shapes.md).

## MCP integrations

```toml
[dependencies]
component-shape-mcp = "0.8"
```

The default features export the `McpJsonSchema` and `McpToolInput` derives.
Use `default-features = false` when an integration only consumes coarse
`McpInput` metadata or implements schema contracts manually. Continue with
[MCP integration](mcp-integration.md).

## Check the integration

From your workspace root, replace `<package-name>` with the package that owns
the new dependency:

```sh
cargo check -p <package-name>
```

A successful check confirms that the selected crate and its public contracts
resolve in that package.
