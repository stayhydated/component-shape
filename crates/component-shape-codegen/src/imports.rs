//! Import planning for generated Rust code.
//!
//! [`ImportItem`] describes one `use` item, and [`ImportSet`] collects,
//! deduplicates, groups, and renders those items as deterministic `use`
//! statements.

use std::collections::BTreeMap;

use proc_macro2::TokenStream;
use quote::quote;
use syn::parse::Parser as _;

/// The alias applied to an imported item.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Alias {
    /// Wildcard discard: `use X as _`.
    Anonymous,
    /// Named rename: `use X as Foo`.
    Rename(&'static str),
}

/// A single item to be imported into generated code.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ImportItem {
    /// Full path to the imported item, e.g. `"gpui_kit::Render"`.
    pub path: &'static str,
    /// Optional alias applied to the import.
    pub alias: Option<Alias>,
}

impl ImportItem {
    /// An import with no alias.
    pub const fn path(path: &'static str) -> Self {
        Self { path, alias: None }
    }

    /// An import with an alias.
    pub const fn aliased(path: &'static str, alias: Alias) -> Self {
        Self {
            path,
            alias: Some(alias),
        }
    }
}

/// A deduplicated, ordered collection of [`ImportItem`]s.
#[derive(Default)]
pub struct ImportSet(std::collections::BTreeSet<ImportItem>);

impl ImportSet {
    /// Insert a single item.
    pub fn add(&mut self, item: ImportItem) {
        self.0.insert(item);
    }

    /// Insert a slice of items.
    pub fn extend_items(&mut self, items: &[ImportItem]) {
        self.0.extend(items.iter().cloned());
    }

    /// Insert an iterator of items.
    pub fn extend(&mut self, items: impl IntoIterator<Item = ImportItem>) {
        self.0.extend(items);
    }

    /// Render all imports as grouped `use parent::{a, b as c};` token streams.
    ///
    /// This is an infallible wrapper for generated-code call sites that use
    /// static, known-good paths. Use [`Self::try_to_token_stream`] when import
    /// paths may come from user input.
    pub fn to_token_stream(&self) -> TokenStream {
        self.try_to_token_stream()
            .expect("valid import paths and aliases in ImportSet")
    }

    /// Fallible version of [`Self::to_token_stream`].
    ///
    /// # Errors
    ///
    /// Returns a [`syn::Error`] for an invalid parent path, item name, or
    /// rename alias. Import paths cannot contain generic arguments.
    /// Bare imports are skipped.
    pub fn try_to_token_stream(&self) -> syn::Result<TokenStream> {
        let mut grouped: BTreeMap<&str, Vec<(&'static str, Option<&Alias>)>> = BTreeMap::new();

        for item in &self.0 {
            let (parent, name) = item.path.rsplit_once("::").unwrap_or(("", item.path));
            grouped
                .entry(parent)
                .or_default()
                .push((name, item.alias.as_ref()));
        }

        let mut tokens = TokenStream::new();
        for (parent, items) in &grouped {
            if parent.is_empty() {
                continue;
            }

            let parent_path = syn::Path::parse_mod_style
                .parse_str(parent)
                .map_err(|err| {
                    syn::Error::new(
                        proc_macro2::Span::call_site(),
                        format!("invalid import parent path `{parent}`: {err}"),
                    )
                })?;

            let mut item_tokens = Vec::with_capacity(items.len());
            for &(name, alias) in items {
                let name_ident = match name {
                    // A group can import its parent with `use module::{self, Item}`.
                    "self" => syn::Ident::new("self", proc_macro2::Span::call_site()),
                    _ => parse_import_ident(name, "name")?,
                };
                item_tokens.push(match alias {
                    Some(Alias::Anonymous | Alias::Rename("_")) => quote! { #name_ident as _ },
                    Some(Alias::Rename(alias)) => {
                        let alias_ident = parse_import_ident(alias, "alias")?;
                        quote! { #name_ident as #alias_ident }
                    },
                    None => quote! { #name_ident },
                });
            }

            // Rust requires braces around a `self` import even when it stands alone.
            if item_tokens.len() == 1 && items[0].0 != "self" {
                let single = &item_tokens[0];
                tokens.extend(quote! { use #parent_path::#single; });
            } else {
                tokens.extend(quote! { use #parent_path::{#(#item_tokens),*}; });
            }
        }

        Ok(tokens)
    }
}

fn parse_import_ident(value: &str, kind: &str) -> syn::Result<syn::Ident> {
    syn::parse_str(value).map_err(|err| {
        syn::Error::new(
            err.span(),
            format!("invalid import {kind} `{value}`: {err}"),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compact(tokens: TokenStream) -> String {
        tokens
            .to_string()
            .chars()
            .filter(|ch| !ch.is_whitespace())
            .collect()
    }

    #[test]
    fn deduplicates_imports() {
        let mut imports = ImportSet::default();
        imports.add(ImportItem::path("gpui_kit::Render"));
        imports.add(ImportItem::path("gpui_kit::Render"));

        assert_eq!(compact(imports.to_token_stream()), "usegpui_kit::Render;");
    }

    #[test]
    fn groups_deterministically_by_parent_module() {
        let mut imports = ImportSet::default();
        imports.add(ImportItem::path("gpui_kit::component::table::DataTable"));
        imports.add(ImportItem::path("gpui_kit::Window"));
        imports.add(ImportItem::path("gpui_kit::App"));
        imports.add(ImportItem::path("gpui_kit::component::table::TableState"));

        assert_eq!(
            compact(imports.to_token_stream()),
            "usegpui_kit::{App,Window};usegpui_kit::component::table::{DataTable,TableState};"
        );
    }

    #[test]
    fn renders_anonymous_and_rename_aliases() {
        let mut imports = ImportSet::default();
        imports.add(ImportItem::aliased(
            "gpui_kit::ParentElement",
            Alias::Anonymous,
        ));
        imports.add(ImportItem::aliased(
            "gpui_kit::AppContext",
            Alias::Rename("GpuiAppContext"),
        ));

        assert_eq!(
            compact(imports.to_token_stream()),
            "usegpui_kit::{AppContextasGpuiAppContext,ParentElementas_};"
        );
    }

    #[test]
    fn skips_bare_imports() {
        let mut imports = ImportSet::default();
        imports.add(ImportItem::path("AlreadyInScope"));
        imports.add(ImportItem::path("gpui_kit::Render"));

        assert_eq!(compact(imports.to_token_stream()), "usegpui_kit::Render;");
    }

    #[test]
    fn reports_invalid_parent_path() {
        let mut imports = ImportSet::default();
        imports.add(ImportItem::path("gpui_kit::123::Render"));

        let error = imports
            .try_to_token_stream()
            .expect_err("invalid import parent should fail");

        assert!(
            error
                .to_string()
                .contains("invalid import parent path `gpui_kit::123`"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn rejects_generic_arguments_in_import_parents() {
        for path in [
            "module::Input<String>::Item",
            "module::Input::<String>::Item",
        ] {
            let mut imports = ImportSet::default();
            imports.add(ImportItem::path(path));
            let error = imports
                .try_to_token_stream()
                .expect_err("use paths cannot have generic arguments");
            assert!(
                error.to_string().contains("invalid import parent path"),
                "{error}"
            );
        }
    }

    #[test]
    fn reports_invalid_item_names() {
        for name in ["module::bad-name", "module::", "module::123", "module::fn"] {
            let mut imports = ImportSet::default();
            imports.add(ImportItem::path(name));
            let error = imports
                .try_to_token_stream()
                .expect_err("invalid import item");
            assert!(error.to_string().contains("invalid import name"), "{error}");
        }
    }

    #[test]
    fn reports_invalid_rename_aliases() {
        for alias in ["bad-name", "", "123", "fn"] {
            let mut imports = ImportSet::default();
            imports.add(ImportItem::aliased("module::Item", Alias::Rename(alias)));
            let error = imports.try_to_token_stream().expect_err("invalid alias");
            assert!(
                error.to_string().contains("invalid import alias"),
                "{error}"
            );
        }
    }

    #[test]
    fn preserves_grouped_self_and_raw_identifiers() {
        let mut imports = ImportSet::default();
        imports.add(ImportItem::path("::std::fmt::Debug"));
        imports.add(ImportItem::path("module::self"));
        imports.add(ImportItem::aliased(
            "module::r#type",
            Alias::Rename("r#match"),
        ));
        let tokens = imports.try_to_token_stream().expect("valid imports");
        assert_eq!(
            compact(tokens),
            "use::std::fmt::Debug;usemodule::{r#typeasr#match,self};"
        );
    }

    #[test]
    fn braces_single_self_imports_and_preserves_underscore_renames() {
        let mut imports = ImportSet::default();
        imports.add(ImportItem::path("std::fmt::self"));
        imports.add(ImportItem::aliased("std::io::Read", Alias::Rename("_")));
        let tokens = imports.try_to_token_stream().expect("valid imports");
        assert_eq!(compact(tokens), "usestd::fmt::{self};usestd::io::Readas_;");
    }

    #[test]
    fn extends_imports_from_slices_and_iterators() {
        let mut imports = ImportSet::default();
        imports.extend_items(&[
            ImportItem::path("gpui_kit::App"),
            ImportItem::path("gpui_kit::Window"),
        ]);
        imports.extend([ImportItem::path("gpui_kit::Context")]);

        assert_eq!(
            compact(imports.to_token_stream()),
            "usegpui_kit::{App,Context,Window};"
        );
    }
}
