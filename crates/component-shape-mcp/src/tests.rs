#[cfg(feature = "derive")]
use super::McpToolInput as _;
use super::{
    McpAny, McpInput, McpJsonSchema as _, McpRange, McpServer, McpValidationParam,
    McpValidationRule, McpValidationScope, McpValidationTarget, McpValidationTypeArgMode,
    ToolDefinition,
};
use serde_json::{Value, json};

#[cfg(feature = "derive")]
mod derive;
mod koruma;
mod metadata;
mod output_schema;
mod properties;
mod protocol;
mod registry_server;
mod resource_prompt;
mod schema;
#[cfg(feature = "derive")]
mod serde_names;
mod support;
mod tool_value;
mod validation;

use support::schema;
