use super::*;
use quote::ToTokens as _;
use std::assert_matches;
use syn::parse::Parser as _;
use syn::parse_quote;

fn compact_type(ty: &Type) -> String {
    ty.to_token_stream()
        .to_string()
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .collect()
}

fn compact_path(path: &Path) -> String {
    path.to_token_stream()
        .to_string()
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .collect()
}

fn compact_tokens(tokens: TokenStream) -> String {
    tokens
        .to_string()
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .collect()
}

#[test]
fn shape_options_resolve_identifier_shape_and_suffix() {
    let options = ShapeOptions::from_shape(syn::parse_quote!(crate::EmailInputShape<_>));
    let field_type: Type = syn::parse_quote!(String);

    let resolved = options.resolve("email".to_string(), field_type);

    assert_eq!(
        compact_path(resolved.shape()),
        "crate::EmailInputShape<String>"
    );
    assert_eq!(resolved.component_suffix(), "input");
}

#[test]
fn shape_options_resolve_plain_constructor_expr_as_default_shape() {
    let expr: Expr = parse_quote!(crate::Input::<_>);
    let options = ShapeOptions::from_constructor_expr(expr, "expected component shape")
        .expect("plain shape expression should parse");
    let field_type: Type = syn::parse_quote!(crate::types::AccountCode);

    let resolved = options.resolve("account".to_string(), field_type);

    assert_eq!(
        compact_path(resolved.shape()),
        "crate::Input<crate::types::AccountCode>"
    );
    assert!(resolved.constructor_expr().is_none());
}

#[test]
fn component_shape_expression_parts_resolves_plain_shape_path() {
    let expr: Expr = parse_quote!(crate::Input::<_>);

    let parts = component_shape_expression_parts(&expr, "expected component shape")
        .expect("plain shape expression should parse");

    assert_eq!(compact_path(&parts.shape), "crate::Input<_>");
    assert!(!parts.configured);
    assert!(parts.constructor.is_none());
}

#[test]
fn component_shape_expression_parts_rewrites_configured_constructor() {
    let expr: Expr = parse_quote!(crate::Select::<_>.configured(value));

    let parts = component_shape_expression_parts(&expr, "expected component shape")
        .expect("configured shape expression should parse");

    assert_eq!(compact_path(&parts.shape), "crate::Select<_>");
    assert!(parts.configured);
    assert_eq!(
        compact_tokens(
            parts
                .constructor
                .expect("configured constructor should be retained")
                .to_token_stream()
        ),
        "crate::Select::<_>::configured(value)"
    );
}

#[test]
fn component_shape_expression_parts_rejects_trailing_dot_probe() {
    let result = crate::paths::component_shape_expression_parts_from_tokens(
        quote!(crate::Input::<_>.),
        Span::call_site(),
        "expected component shape",
    );
    assert!(result.is_err(), "trailing dot probe should fail");

    let error = result.err().expect("error should be available");
    assert_eq!(error.to_string(), "expected component shape");
}

#[test]
fn component_shape_expression_parts_rejects_named_marker_probe() {
    let expr: Expr = parse_quote!(crate::Input::<_>.raCompletionMarker);

    let result = component_shape_expression_parts(&expr, "expected component shape");
    assert!(result.is_err(), "named marker probe should fail");

    let error = result.err().expect("error should be available");
    assert_eq!(error.to_string(), "expected component shape");
}

#[test]
fn component_shape_expression_parts_rejects_associated_constructor_roots() {
    let expr: Expr = parse_quote!(crate::Shape::builder().x());

    let result = component_shape_expression_parts(&expr, "expected component shape");
    assert!(result.is_err(), "associated constructor root should fail");

    let error = result.err().expect("error should be available");
    assert_eq!(error.to_string(), "expected component shape");
}

#[test]
fn shape_options_resolve_dot_chain_constructor_expr() {
    let expr: Expr = parse_quote!(
        crate::select::Select::<_>
            .searchable(true)
            .placeholder("Country")
    );
    let options = ShapeOptions::from_constructor_expr(expr, "expected component shape")
        .expect("dot-chain shape expression should parse");
    let field_type: Type = syn::parse_quote!(String);

    let resolved = options.resolve("country".to_string(), field_type);

    assert_eq!(
        compact_path(resolved.shape()),
        "crate::select::Select<String>"
    );
    assert_eq!(
        compact_tokens(
            resolved
                .constructor_expr()
                .expect("configured constructor should be retained")
                .to_token_stream()
        ),
        "crate::select::Select::<String>::searchable(true).placeholder(\"Country\")"
    );
}

#[test]
fn shape_options_resolve_from_constructor_expr() {
    let expr: Expr = parse_quote!(
        crate::select::Select::<_>.from(
            crate::select::SelectArgs::builder()
                .searchable(true)
                .placeholder("Country")
                .build()
        )
    );
    let options = ShapeOptions::from_constructor_expr(expr, "expected component shape")
        .expect("configured shape expression should parse");
    let field_type: Type = syn::parse_quote!(String);

    let resolved = options.resolve("country".to_string(), field_type);

    assert_eq!(
        compact_path(resolved.shape()),
        "crate::select::Select<String>"
    );
    assert_eq!(
        compact_tokens(
            resolved
                .constructor_expr()
                .expect("configured constructor should be retained")
                .to_token_stream()
        ),
        "crate::select::Select::<String>::from(crate::select::SelectArgs::builder().searchable(true).placeholder(\"Country\").build())"
    );
}

#[test]
fn shape_path_from_constructor_expr_rejects_associated_constructor_exprs() {
    let expr: Expr = parse_quote!(crate::select::Select::<_>::searchable(true));

    let error = shape_path_from_constructor_expr(&expr, "expected component shape")
        .expect_err("associated constructor should fail");

    assert_eq!(error.to_string(), "expected component shape");
}

#[test]
fn shape_path_from_constructor_expr_rejects_method_chains() {
    let expr: Expr = parse_quote!(crate::select::Select::<_>::args().searchable(true));

    let error = shape_path_from_constructor_expr(&expr, "expected component shape")
        .expect_err("method chain should fail");

    assert_eq!(error.to_string(), "expected component shape");
}

#[test]
fn shape_path_from_constructor_expr_rejects_unanchored_call() {
    let expr: Expr = parse_quote!(searchable(true));

    let error = shape_path_from_constructor_expr(&expr, "expected component shape")
        .expect_err("unanchored call should fail");

    assert_eq!(error.to_string(), "expected component shape");
}

#[test]
fn substitutes_infer_in_arrays_slices_pointers_and_bare_fns() {
    let ty: Type = syn::parse_quote! {
        fn([_; 2], &[_], *const _, *mut _) -> Option<_>
    };
    let replacement: Type = syn::parse_quote!(String);

    let substituted = substitute_infer_in_type(&ty, &replacement);

    assert_eq!(
        compact_type(&substituted),
        "fn([String;2],&[String],*constString,*mutString)->Option<String>"
    );
}

#[test]
fn substitutes_infer_in_trait_objects_and_generic_constraints() {
    let ty: Type = syn::parse_quote! {
        dyn crate::Shape<Assoc: Iterator<Item = _>> + FnOnce(_) -> _
    };
    let replacement: Type = syn::parse_quote!(String);

    let substituted = substitute_infer_in_type(&ty, &replacement);

    assert_eq!(
        compact_type(&substituted),
        "dyncrate::Shape<Assoc:Iterator<Item=String>>+FnOnce(String)->String"
    );
}

#[test]
fn rust_metadata_helpers_emit_unchecked_wrapper_construction() {
    let rust_type =
        rust_type_metadata_tokens(quote!(component_shape::RustType), &parse_quote!(String));
    let rust_path = rust_path_metadata_tokens(
        quote!(component_shape::RustPath),
        &parse_quote!(crate::Input),
    );
    let rust_expr = rust_expr_metadata_tokens(
        quote!(component_shape::RustExpr),
        &parse_quote!(Some(Default::default())),
    );
    let optional_rust_expr = optional_rust_expr_metadata_tokens(
        quote!(component_shape::RustExpr),
        Some(&parse_quote!(42)),
    );
    let no_rust_expr = optional_rust_expr_metadata_tokens(quote!(component_shape::RustExpr), None);

    assert_eq!(
        compact_tokens(rust_type),
        "component_shape::RustType::from_macro_tokens_unchecked(\"String\")"
    );
    assert_eq!(
        compact_tokens(rust_path),
        "component_shape::RustPath::from_macro_tokens_unchecked(\"crate::Input\")"
    );
    assert_eq!(
        compact_tokens(rust_expr),
        "component_shape::RustExpr::from_macro_tokens_unchecked(\"Some(Default::default())\")"
    );
    assert_eq!(
        compact_tokens(optional_rust_expr),
        "::core::option::Option::Some(component_shape::RustExpr::from_macro_tokens_unchecked(\"42\"))"
    );
    assert_eq!(compact_tokens(no_rust_expr), "::core::option::Option::None");
}

#[test]
fn shape_path_from_expr_accepts_path_expressions() {
    let expr: Expr = parse_quote!(crate::Input::<_>);

    let path = shape_path_from_expr(&expr, "expected shape path").expect("path expression parses");

    assert_eq!(compact_path(&path), "crate::Input<_>");
}

#[test]
fn shape_path_from_expr_rejects_qualified_self_expressions() {
    for expr in [
        parse_quote!(<T as Shape>::Output),
        parse_quote!(<T>::Output),
    ] {
        let error = shape_path_from_expr(&expr, "expected shape path")
            .expect_err("qualified self expressions must not lose their self type");

        assert_eq!(error.to_string(), "expected shape path");
    }
}

#[test]
fn shape_path_from_expr_rejects_non_path_expressions() {
    let expr: Expr = parse_quote!(make_shape());

    let error = shape_path_from_expr(&expr, "expected shape path")
        .expect_err("call expression should fail");

    assert_eq!(error.to_string(), "expected shape path");
}

#[test]
fn parse_single_shape_path_rejects_extra_tokens() {
    let parser = |input: syn::parse::ParseStream<'_>| {
        parse_single_shape_path(input, "expected exactly one shape path")
    };

    let error = parser
        .parse2(quote!(crate::Input, value(type = String)))
        .expect_err("extra tokens should fail");

    assert_eq!(error.to_string(), "expected exactly one shape path");
}

#[test]
fn shape_type_assertion_tokens_include_field_specific_bounds() {
    let tokens = shape_type_assertion_tokens(
        "gpui_form",
        "email-address",
        &quote!(EmailInputShape),
        &quote!(String),
        Span::call_site(),
        [
            quote!(component_shape_gpui::DeclaredGpuiComponentShape),
            quote!(component_shape_gpui::GpuiComponentShape),
        ],
        quote!(component_shape_gpui::GpuiComponentShapeFor),
    );

    let tokens = compact_tokens(tokens);
    assert!(tokens.contains("constfn__gpui_form_assert_email_address_declared_shape<Shape>()"));
    assert!(tokens.contains("Shape:component_shape_gpui::DeclaredGpuiComponentShape"));
    assert!(tokens.contains("Shape:component_shape_gpui::GpuiComponentShape"));
    assert!(
        tokens
            .contains("constfn__gpui_form_assert_email_address_shape_compatibility<Shape,Field>()")
    );
    assert!(tokens.contains("Shape:component_shape_gpui::GpuiComponentShapeFor<Field>"));
    assert!(tokens.contains(
        "__gpui_form_assert_email_address_shape_compatibility::<EmailInputShape,String>()"
    ));
}

#[test]
fn block_shape_assertion_tokens_use_custom_suffixes() {
    let tokens = shape_type_assertion_block_tokens_with_suffixes(
        "form",
        "type",
        &quote!(InputShape),
        &quote!(String),
        Span::call_site(),
        [quote!(DeclaredShape)],
        quote!(ShapeFor),
        "declared",
        "compatible",
    );
    let tokens = compact_tokens(tokens);

    assert!(tokens.contains("fn__form_assert_type_declared<Shape>()"));
    assert!(tokens.contains("fn__form_assert_type_compatible<Shape,Field>()"));
    assert!(tokens.contains("Shape:ShapeFor<Field>"));
}

#[test]
fn identifier_helpers_handle_empty_numeric_raw_and_invalid_names() {
    assert_eq!(field_assertion_ident_fragment(""), "field");
    assert_eq!(field_assertion_ident_fragment("123-name"), "_123_name");
    assert_eq!(field_assertion_ident_fragment("r#type"), "type");
    assert!(validate_shape_field_suffix("input_2").is_ok());
    assert!(validate_shape_field_suffix("input-name").is_err());
}

#[test]
fn doc_description_trims_outer_blank_doc_lines() {
    let input: syn::ItemStruct = syn::parse_quote! {
        ///
        /// Search arguments.
        ///
        /// Includes pagination.
        ///
        struct Search;
    };

    assert_eq!(
        doc_description(&input.attrs),
        Some("Search arguments.\n\nIncludes pagination.".to_string())
    );
}

#[test]
fn doc_description_ignores_non_string_and_non_doc_attributes() {
    let input: syn::ItemStruct = syn::parse_quote! {
        #[allow(dead_code)]
        #[doc = 1]
        #[doc = concat!("generated", " docs")]
        #[doc(hidden)]
        struct Search;
    };

    assert_eq!(doc_description(&input.attrs), None);
}

#[test]
fn mcp_tool_metadata_tokens_prefers_explicit_description_over_docs() {
    let input: syn::ItemStruct = syn::parse_quote! {
        /// Inferred description.
        struct Search;
    };
    let mcp_crate: Path = syn::parse_quote!(gpui_form::mcp);

    let tokens = mcp_tool_metadata_tokens(
        &mcp_crate,
        &input.attrs,
        McpToolMetadataParts {
            name: Some("search"),
            title: Some("Search"),
            description: Some("Explicit description."),
            read_only: Some(true),
            destructive: Some(false),
            idempotent: Some(true),
            open_world: Some(false),
        },
        Span::call_site(),
    )
    .expect("metadata should be valid");
    let compact = compact_tokens(tokens);

    assert!(compact.contains("gpui_form::mcp::McpToolMetadata::new()"));
    assert!(compact.contains(".with_name(\"search\")"));
    assert!(compact.contains(".with_title(\"Search\")"));
    assert!(compact.contains(".with_description(\"Explicitdescription.\")"));
    assert!(compact.contains(".with_read_only_hint(true)"));
    assert!(compact.contains(".with_destructive_hint(false)"));
    assert!(compact.contains(".with_idempotent_hint(true)"));
    assert!(compact.contains(".with_open_world_hint(false)"));
    assert!(!compact.contains("Inferreddescription."));
}

#[test]
fn mcp_tool_metadata_tokens_validates_metadata() {
    let mcp_crate: Path = syn::parse_quote!(gpui_form::mcp);
    let error = mcp_tool_metadata_tokens(
        &mcp_crate,
        &[],
        McpToolMetadataParts {
            name: Some("bad name"),
            title: None,
            description: None,
            read_only: None,
            destructive: None,
            idempotent: None,
            open_world: None,
        },
        Span::call_site(),
    )
    .expect_err("invalid name should fail");

    assert!(error.to_string().contains("tool name"));

    let error = mcp_tool_metadata_tokens(
        &mcp_crate,
        &[],
        McpToolMetadataParts {
            name: None,
            title: None,
            description: None,
            read_only: Some(true),
            destructive: Some(true),
            idempotent: None,
            open_world: None,
        },
        Span::call_site(),
    )
    .expect_err("conflicting annotation hints should fail");

    assert!(
        error
            .to_string()
            .contains("cannot be both read-only and destructive"),
        "unexpected error: {error}"
    );

    for metadata in [
        McpToolMetadataParts {
            name: None,
            title: Some(" "),
            description: None,
            read_only: None,
            destructive: None,
            idempotent: None,
            open_world: None,
        },
        McpToolMetadataParts {
            name: None,
            title: None,
            description: Some(" "),
            read_only: None,
            destructive: None,
            idempotent: None,
            open_world: None,
        },
    ] {
        assert!(mcp_tool_metadata_tokens(&mcp_crate, &[], metadata, Span::call_site()).is_err());
    }
}

#[test]
fn mcp_input_shape_tokens_cover_all_shape_variants() {
    use component_shape::{McpInputShape, McpPrimitiveKind, McpRangeBoundKind};

    let component_shape_crate: Path = parse_quote!(component_shape);
    let primitive_cases = [
        (McpPrimitiveKind::Any, "any"),
        (McpPrimitiveKind::Boolean, "boolean"),
        (McpPrimitiveKind::Integer, "integer"),
        (McpPrimitiveKind::Number, "number"),
        (McpPrimitiveKind::Decimal, "decimal"),
        (McpPrimitiveKind::String, "string"),
        (McpPrimitiveKind::Date, "date"),
        (McpPrimitiveKind::DateTime, "date_time"),
    ];
    for (kind, constructor) in primitive_cases {
        assert_eq!(
            compact_tokens(mcp_input_shape_tokens(
                &component_shape_crate,
                McpInputShape::Scalar(kind)
            )),
            format!("component_shape::McpInput::{constructor}()")
        );

        let list = compact_tokens(mcp_input_shape_tokens(
            &component_shape_crate,
            McpInputShape::List(kind),
        ));
        let set = compact_tokens(mcp_input_shape_tokens(
            &component_shape_crate,
            McpInputShape::Set(kind),
        ));
        if kind == McpPrimitiveKind::Any {
            assert_eq!(
                list,
                "component_shape::McpInput::list(component_shape::McpPrimitiveKind::Any)"
            );
            assert_eq!(
                set,
                "component_shape::McpInput::set(component_shape::McpPrimitiveKind::Any)"
            );
        } else {
            assert_eq!(
                list,
                format!("component_shape::McpInput::{constructor}_list()")
            );
            assert_eq!(
                set,
                format!("component_shape::McpInput::{constructor}_set()")
            );
        }
    }

    let range_cases = [
        (McpRangeBoundKind::Integer, "integer_range"),
        (McpRangeBoundKind::Number, "number_range"),
        (McpRangeBoundKind::Decimal, "decimal_range"),
        (McpRangeBoundKind::Date, "date_range"),
        (McpRangeBoundKind::DateTime, "date_time_range"),
    ];
    for (kind, constructor) in range_cases {
        assert_eq!(
            compact_tokens(mcp_input_shape_tokens(
                &component_shape_crate,
                McpInputShape::Range(kind)
            )),
            format!("component_shape::McpInput::{constructor}()")
        );
    }
    assert_eq!(
        compact_tokens(mcp_input_shape_tokens(
            &component_shape_crate,
            McpInputShape::Unsupported
        )),
        "component_shape::McpInput::unsupported()"
    );
    assert_eq!(
        compact_tokens(mcp_input_shape_tokens(
            &component_shape_crate,
            McpInputShape::Object
        )),
        "component_shape::McpInput::object()"
    );
}

#[test]
fn inferred_mcp_input_shape_handles_scalar_wrappers() {
    let string_ty: Type = parse_quote!(std::borrow::Cow<'static, str>);
    let boxed_date_ty: Type = parse_quote!(Box<jiff::civil::Date>);
    let optional_decimal_ty: Type = parse_quote!(Option<std::sync::Arc<rust_decimal::Decimal>>);

    assert_eq!(
        inferred_mcp_input_shape_for_type(&string_ty),
        Some(component_shape::McpInputShape::Scalar(
            component_shape::McpPrimitiveKind::String
        ))
    );
    assert_eq!(
        inferred_mcp_input_shape_for_type(&boxed_date_ty),
        Some(component_shape::McpInputShape::Scalar(
            component_shape::McpPrimitiveKind::Date
        ))
    );
    assert_eq!(
        inferred_mcp_input_shape_for_type(&optional_decimal_ty),
        Some(component_shape::McpInputShape::Scalar(
            component_shape::McpPrimitiveKind::Decimal
        ))
    );
}

#[test]
fn inferred_mcp_input_shape_handles_collections_and_ranges() {
    let vec_ty: Type = parse_quote!(std::collections::VecDeque<String>);
    let wrapped_vec_ty: Type = parse_quote!(Vec<Box<String>>);
    let set_ty: Type = parse_quote!(std::collections::BTreeSet<jiff::civil::Date>);
    let map_ty: Type = parse_quote!(std::collections::HashMap<String, gpui_form::mcp::McpAny>);
    let json_map_ty: Type = parse_quote!(serde_json::Map<String, gpui_form::mcp::McpAny>);
    let any_value_ty: Type = parse_quote!(gpui_form::mcp::McpAny);
    let array_ty: Type = parse_quote!([u64; 3]);
    let slice_ty: Type = parse_quote!(&[bool]);
    let tuple_range_ty: Type = parse_quote!((Option<jiff::civil::Date>, Option<jiff::civil::Date>));
    let mcp_range_ty: Type = parse_quote!(gpui_form::mcp::McpRange<rust_decimal::Decimal>);

    assert_eq!(
        inferred_mcp_input_shape_for_type(&vec_ty),
        Some(component_shape::McpInputShape::List(
            component_shape::McpPrimitiveKind::String
        ))
    );
    assert_eq!(
        inferred_mcp_input_shape_for_type(&wrapped_vec_ty),
        Some(component_shape::McpInputShape::List(
            component_shape::McpPrimitiveKind::String
        ))
    );
    assert_eq!(
        inferred_mcp_input_shape_for_type(&set_ty),
        Some(component_shape::McpInputShape::Set(
            component_shape::McpPrimitiveKind::Date
        ))
    );
    assert_eq!(
        inferred_mcp_input_shape_for_type(&map_ty),
        Some(component_shape::McpInputShape::Object)
    );
    assert_eq!(
        inferred_mcp_input_shape_for_type(&json_map_ty),
        Some(component_shape::McpInputShape::Object)
    );
    assert_eq!(
        inferred_mcp_input_shape_for_type(&any_value_ty),
        Some(component_shape::McpInputShape::Scalar(
            component_shape::McpPrimitiveKind::Any
        ))
    );
    assert_eq!(
        inferred_mcp_input_shape_for_type(&array_ty),
        Some(component_shape::McpInputShape::List(
            component_shape::McpPrimitiveKind::Integer
        ))
    );
    assert_eq!(
        inferred_mcp_input_shape_for_type(&slice_ty),
        Some(component_shape::McpInputShape::List(
            component_shape::McpPrimitiveKind::Boolean
        ))
    );
    assert_eq!(
        inferred_mcp_input_shape_for_type(&tuple_range_ty),
        Some(component_shape::McpInputShape::Range(
            component_shape::McpRangeBoundKind::Date
        ))
    );
    assert_eq!(
        inferred_mcp_input_shape_for_type(&mcp_range_ty),
        Some(component_shape::McpInputShape::Range(
            component_shape::McpRangeBoundKind::Decimal
        ))
    );
}

#[test]
fn inferred_mcp_input_shape_covers_supported_and_rejected_boundaries() {
    use component_shape::{McpInputShape, McpPrimitiveKind, McpRangeBoundKind};

    let cases: Vec<(Type, Option<McpInputShape>)> = vec![
        (
            parse_quote!(f64),
            Some(McpInputShape::Scalar(McpPrimitiveKind::Number)),
        ),
        (
            parse_quote!(time::OffsetDateTime),
            Some(McpInputShape::Scalar(McpPrimitiveKind::DateTime)),
        ),
        (
            parse_quote!(std::collections::LinkedList<char>),
            Some(McpInputShape::List(McpPrimitiveKind::String)),
        ),
        (
            parse_quote!(std::collections::HashSet<PathBuf>),
            Some(McpInputShape::Set(McpPrimitiveKind::String)),
        ),
        (
            parse_quote!(std::collections::BTreeMap<Box<str>, bool>),
            Some(McpInputShape::Object),
        ),
        (
            parse_quote!(std::collections::HashMap<std::borrow::Cow<'static, str>, bool>),
            Some(McpInputShape::Object),
        ),
        (
            parse_quote!(Vec<std::borrow::Cow<'static, str>>),
            Some(McpInputShape::List(McpPrimitiveKind::String)),
        ),
        (
            parse_quote!(component_shape_mcp::McpRange<jiff::Timestamp>),
            Some(McpInputShape::Range(McpRangeBoundKind::DateTime)),
        ),
        (
            parse_quote!((Option<f32>, Option<f64>)),
            Some(McpInputShape::Range(McpRangeBoundKind::Number)),
        ),
        (parse_quote!((Option<u64>, Option<f64>)), None),
        (parse_quote!((Option<bool>, Option<bool>)), None),
        (parse_quote!(([u64; 1], Option<u64>)), None),
        (parse_quote!((<T as Trait>::Value, Option<u64>)), None),
        (parse_quote!((u64, Option<u64>)), None),
        (parse_quote!(Vec<Option<String>>), None),
        (parse_quote!(Vec), None),
        (parse_quote!(Box<'static>), None),
        (parse_quote!(Box<String, u8>), None),
        (parse_quote!(std::borrow::Cow), None),
        (parse_quote!(std::borrow::Cow<'static>), None),
        (parse_quote!(std::collections::HashMap<u64, String>), None),
        (
            parse_quote!(std::collections::HashMap<(String, String), String>),
            None,
        ),
        (parse_quote!(std::collections::HashMap), None),
        (
            parse_quote!(std::collections::HashMap<'static, String>),
            Some(McpInputShape::Object),
        ),
        (parse_quote!(component_shape_mcp::McpRange<bool>), None),
        (parse_quote!([[String; 1]; 1]), None),
        (
            parse_quote!((String)),
            Some(McpInputShape::Scalar(McpPrimitiveKind::String)),
        ),
        (parse_quote!(fn() -> String), None),
    ];

    for (ty, expected) in cases {
        assert_eq!(
            inferred_mcp_input_shape_for_type(&ty),
            expected,
            "type: {}",
            compact_type(&ty)
        );
    }

    assert_eq!(common_inferred_mcp_input_shape_for_types([]), None);
}

#[test]
fn common_inferred_mcp_input_shape_requires_agreement() {
    let string_ty: Type = parse_quote!(String);
    let string_ref_ty: Type = parse_quote!(&str);
    let number_ty: Type = parse_quote!(u64);

    assert_eq!(
        common_inferred_mcp_input_shape_for_types([&string_ty, &string_ref_ty]),
        Some(component_shape::McpInputShape::Scalar(
            component_shape::McpPrimitiveKind::String
        ))
    );
    assert_eq!(
        common_inferred_mcp_input_shape_for_types([&string_ty, &number_ty]),
        None
    );
}

#[test]
fn mcp_input_expr_tokens_support_constructor_shorthand() {
    let component_shape_crate: Path = parse_quote!(component_shape_gpui);
    let shorthand: Expr = parse_quote!(string_list);
    let explicit: Expr = parse_quote!(component_shape_gpui::McpInput::object());
    let invalid: Expr = parse_quote!(strings);

    assert_eq!(
        compact_tokens(mcp_input_expr_tokens(&component_shape_crate, &shorthand)),
        "component_shape_gpui::McpInput::string_list()"
    );
    assert_eq!(
        compact_tokens(mcp_input_expr_tokens(&component_shape_crate, &explicit)),
        "component_shape_gpui::McpInput::object()"
    );
    assert!(
        validate_mcp_input_expr(&invalid)
            .expect_err("unknown shorthand should fail")
            .to_string()
            .contains("unknown `mcp_input` shorthand `strings`")
    );
}

#[test]
fn mcp_input_shorthand_handles_calls_arguments_and_explicit_expressions() {
    let component_shape_crate: Path = parse_quote!(component_shape);
    let call: Expr = parse_quote!(string());
    let qualified: Expr = parse_quote!(component_shape::McpInput::string());
    let with_args: Expr = parse_quote!(string("unexpected"));
    let closure_call: Expr = parse_quote!((make_input())());
    let generic_shorthand: Expr = parse_quote!(string::<u8>);
    let literal: Expr = parse_quote!(42);

    assert_eq!(
        mcp_input_constructor_shorthand(&call)
            .expect("empty call shorthand should resolve")
            .to_string(),
        "string"
    );
    assert!(mcp_input_constructor_shorthand(&qualified).is_none());
    assert!(mcp_input_constructor_shorthand(&closure_call).is_none());
    assert!(mcp_input_constructor_shorthand(&generic_shorthand).is_none());
    assert!(mcp_input_constructor_shorthand(&literal).is_none());
    assert!(validate_mcp_input_expr(&qualified).is_ok());
    assert!(validate_mcp_input_expr(&closure_call).is_ok());
    assert!(validate_mcp_input_expr(&literal).is_ok());
    assert!(
        validate_mcp_input_expr(&with_args)
            .expect_err("constructor arguments should fail")
            .to_string()
            .contains("does not accept arguments")
    );
    assert_eq!(
        compact_tokens(mcp_input_expr_tokens(&component_shape_crate, &qualified)),
        "component_shape::McpInput::string()"
    );
    assert!(is_mcp_input_constructor("object"));
    assert!(!is_mcp_input_constructor("strings"));
}

#[test]
fn shape_paths_and_resolved_shape_accessors_cover_error_and_metadata_paths() {
    let qualified: syn::TypePath = parse_quote!(<T as Shape>::Output);
    assert!(shape_path_from_type_path(qualified).is_err());

    let plain: syn::TypePath = parse_quote!(crate::Input::<String>);
    assert_eq!(
        compact_path(&shape_path_from_type_path(plain).expect("plain type path should resolve")),
        "crate::Input<String>"
    );

    let parser = |input: syn::parse::ParseStream<'_>| {
        parse_single_shape_path(input, "expected exactly one shape path")
    };
    assert!(
        parser
            .parse2(quote!(<T as Shape>::Output))
            .expect_err("qualified self type should fail")
            .to_string()
            .contains("expected exactly one shape path")
    );

    let options =
        ShapeOptions::from_shape_with_span(parse_quote!(InputShape<_>), Span::call_site());
    let _ = options.span();
    let resolved = options.resolve("input".to_string(), parse_quote!(String));
    assert_matches!(resolved.constructor(), ComponentShapeConstructor::Default);
    assert_eq!(resolved.field_name(), "input");
    assert_eq!(compact_type(resolved.field_type()), "String");
    let _ = resolved.span();

    let tokens = tokens_with_span(&quote!((value, "literal")), Span::call_site());
    assert_eq!(compact_tokens(tokens), "(value,\"literal\")");
}
