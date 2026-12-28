# component-shape-gpui

[![Codecov: component-shape-gpui][codecov-badge]][codecov]
[![crates.io: component-shape-gpui][crate-badge]][crate]

`component-shape-gpui` is the GPUI facade in the [component-shape project][project]
for declaring component shapes, constructing their state, rendering them, and
binding value changes. Depend on it directly for GPUI integrations; it re-exports
the shared metadata and both declaration macros.

Requires Rust 1.101 or newer and uses GPUI Kit 1.0.

## Example

Declare a state-only [`InputShape`][example] to publish `String` compatibility
and a stable `input` suffix without opening a GPUI window. Omitting `component`
selects the non-rendering contract.

```rust
use component_shape_gpui::{ComponentShapeFor, McpInput, component_shape};

pub struct InputState;

impl InputState {
    fn new(_window: &mut gpui_kit::Window, _cx: &mut gpui_kit::Context<'_, Self>) -> Self {
        Self
    }
}

component_shape! {
    pub struct InputShape {
        state = InputState;
        value = String;
        field_suffix = "input";
    }
}

fn main() {
    assert_eq!(<InputShape as ComponentShapeFor<String>>::MCP_INPUT, McpInput::string());
}
```

Use `#[derive(GpuiComponentShape)]` for an owned rendered component. The derive
uses the annotated type as the default renderer and publishes
`RenderCapability::Component` even when you omit `component`. Add
`value_binding` to delegate to `GpuiComponentStateValueBinding<T>` on the state.
Its seed method receives the current value as `core::option::Option<&T>`.
See the [API reference][api] for builders, render contracts, and value binding.

[codecov-badge]: https://codecov.io/gh/stayhydated/component-shape/branch/master/graph/badge.svg?component=component-shape-gpui
[codecov]: https://codecov.io/gh/stayhydated/component-shape
[crate-badge]: https://img.shields.io/crates/v/component-shape-gpui.svg?label=component-shape-gpui
[crate]: https://crates.io/crates/component-shape-gpui
[project]: https://github.com/stayhydated/component-shape
[example]: https://github.com/stayhydated/component-shape/blob/master/crates/component-shape-gpui/tests/ui/basic_shape.rs
[api]: https://docs.rs/component-shape-gpui
