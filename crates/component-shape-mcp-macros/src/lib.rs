use proc_macro::TokenStream;
#[cfg(not(test))]
use proc_macro_crate::{FoundCrate, crate_name};
use quote::quote;
use std::collections::BTreeMap;
use syn::{
    Attribute, Data, DeriveInput, Expr, Fields, GenericArgument, Ident, LitBool, LitStr, Path,
    PathArguments, Type, ext::IdentExt as _, parse_macro_input, parse_quote, spanned::Spanned as _,
};

mod crate_paths;
mod json_schema;
mod options;
mod tool_input;

use crate_paths::*;
use json_schema::*;
use options::*;
use tool_input::*;

/// Derive JSON Schema metadata for structs, transparent newtypes, and
/// fieldless enums used in MCP tool schemas.
///
/// Serde names follow its deserialize-facing field and variant rules. Explicit
/// MCP names take precedence and are translated back during typed decoding.
/// A named struct with no visible fields describes a closed, empty object.
/// Fieldless enum schemas list each visible variant's wire name followed
/// by its aliases, in declaration order.
#[proc_macro_derive(McpJsonSchema, attributes(mcp, serde))]
pub fn derive_mcp_json_schema(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    match expand_mcp_json_schema(input) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}

/// Derive a top-level MCP input schema and strict MCP argument decoding for a
/// named tool input struct.
///
/// An empty named struct or one with every field skipped accepts only an
/// empty argument object. Skipped fields still receive their defaults.
///
/// Serde names follow its deserialize-facing field rules. Explicit MCP names
/// take precedence without changing Serde's field names.
/// A container-level `#[serde(default = "path")]` initializes the input once.
/// Supplied values and explicit field defaults override that initializer.
/// Bare `#[serde(default)]` defaults each field independently. Use an explicit
/// path such as `#[serde(default = "Query::default")]` for the struct's own defaults.
/// Serde defaults accept qualified paths on both structs and fields. Generated
/// `Default::default()` calls require `Default` on the field type.
#[proc_macro_derive(McpToolInput, attributes(mcp, serde))]
pub fn derive_mcp_tool_input(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    match expand_mcp_tool_input(input) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}

#[cfg(test)]
mod tests;
