//! `#[derive(ArborTable)]`.

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{DeriveInput, Error, Field, Ident, LitStr, Path, Result};

use crate::fields::NodeFields;
use crate::options::{HierarchyOption, NamedHierarchy, StructOptions};

pub fn expand(input: &DeriveInput) -> Result<TokenStream> {
    let options = StructOptions::parse(input)?;
    let fields = NodeFields::find(input)?;
    let table = table_path(input)?;
    let krate = &options.diesel_crate;
    let (id, parent) = (column_name(fields.id)?, column_name(fields.parent)?);
    let sql_name = sql_name(&options, &table)?;
    let calls = builder_calls(&options.default, krate, &table);
    let constants = options
        .named
        .iter()
        .map(|named| named_constant(named, input, krate, &table));
    let name = &input.ident;
    let (impl_generics, type_generics, where_clause) = input.generics.split_for_impl();
    let id_name = quote!(<#table::#id as #krate::diesel::Column>::NAME);
    let parent_name = quote!(<#table::#parent as #krate::diesel::Column>::NAME);
    Ok(quote! {
        #[automatically_derived]
        impl #impl_generics #krate::ArborTable for #name #type_generics #where_clause {
            type KeySqlType = <#table::#id as #krate::diesel::Expression>::SqlType;

            const HIERARCHY: #krate::TableHierarchy<Self> = {
                #krate::table::check_parent_column::<#table::#id, #table::#parent>();
                #krate::TableHierarchy::new(
                    #krate::Hierarchy::new(#sql_name, #id_name, #parent_name) #(#calls)*
                )
            };
        }

        #[automatically_derived]
        #[allow(dead_code)]
        impl #impl_generics #name #type_generics #where_clause {
            #(#constants)*
        }
    })
}

fn named_constant(
    named: &NamedHierarchy,
    input: &DeriveInput,
    krate: &Path,
    table: &Path,
) -> TokenStream {
    let NamedHierarchy { name, options } = named;
    let visibility = &input.vis;
    let calls = builder_calls(options, krate, table);
    let doc = format!("The `{name}` hierarchy of [`{}`].", input.ident);
    quote! {
        #[doc = #doc]
        #visibility const #name: #krate::TableHierarchy<Self> = #krate::TableHierarchy::new(
            <Self as #krate::ArborTable>::HIERARCHY.hierarchy() #(#calls)*
        );
    }
}

/// The `Hierarchy` builder calls that the options stand for.
fn builder_calls<'a>(
    options: &'a [HierarchyOption],
    krate: &'a Path,
    table: &'a Path,
) -> impl Iterator<Item = TokenStream> + 'a {
    options.iter().map(move |option| {
        let method = &option.method;
        let column = option
            .column
            .iter()
            .map(|name| quote!(<#table::#name as #krate::diesel::Column>::NAME));
        let arguments = column.chain(option.argument.clone());
        quote!(.#method(#(#arguments),*))
    })
}

/// Reads one `#[diesel(name = value)]` option; the others belong to Diesel's own derives.
fn diesel_option<T: syn::parse::Parse>(
    attributes: &[syn::Attribute],
    name: &str,
) -> Result<Option<T>> {
    let mut found = None;
    for attr in attributes.iter().filter(|a| a.path().is_ident("diesel")) {
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident(name) {
                found = Some(meta.value()?.parse()?);
                return Ok(());
            }
            skip_value(&meta)
        })?;
    }
    Ok(found)
}

/// Moves past `(...)` or `= value`, up to the next comma.
fn skip_value(meta: &syn::meta::ParseNestedMeta) -> Result<()> {
    while !meta.input.is_empty() && !meta.input.peek(syn::Token![,]) {
        meta.input.parse::<proc_macro2::TokenTree>()?;
    }
    Ok(())
}

fn table_path(input: &DeriveInput) -> Result<Path> {
    diesel_option(&input.attrs, "table_name")?.ok_or_else(|| {
        Error::new_spanned(
            &input.ident,
            "ArborTable needs `#[diesel(table_name = path::to::table)]`",
        )
    })
}

/// The Diesel column of a field: `#[diesel(column_name = ...)]`, else the field's name.
fn column_name(field: &Field) -> Result<Ident> {
    let renamed = diesel_option(&field.attrs, "column_name")?;
    Ok(renamed
        .or_else(|| field.ident.clone())
        .unwrap_or_else(|| format_ident!("id")))
}

fn sql_name(options: &StructOptions, table: &Path) -> Result<LitStr> {
    if let Some(name) = &options.table_sql_name {
        return Ok(name.clone());
    }
    let last = table
        .segments
        .last()
        .ok_or_else(|| Error::new_spanned(table, "expected the path of a Diesel table"))?;
    Ok(LitStr::new(
        last.ident.to_string().trim_start_matches("r#"),
        last.ident.span(),
    ))
}

#[cfg(test)]
mod tests {
    use super::expand;
    use crate::test_support::{error_of, tokens_of};
    use rstest::rstest;

    const FIELDS: &str = "struct N { id: u32, parent_id: Option<u32> }";

    fn with_options(options: &str) -> String {
        format!("#[diesel(table_name = schema::nodes)] {options} {FIELDS}")
    }

    #[rstest]
    #[case::live(
        "#[arbor(live_when_null = gone)]",
        ".live_when_null(<schema::nodes::goneas::arbor_diesel::diesel::Column>::NAME)"
    )]
    #[case::active(
        "#[arbor(active_when_true = on)]",
        ".active_when_true(<schema::nodes::onas"
    )]
    #[case::scoped("#[arbor(scoped(kind = \"a\"))]", "::NAME,\"a\")")]
    #[case::global(
        "#[arbor(scope_key_or_global(owner))]",
        "::core::option::Option::None)"
    )]
    #[case::scope_key(
        "#[arbor(scope_key_or_global(owner = \"a\"))]",
        "::core::option::Option::Some(\"a\"))"
    )]
    #[case::bounds(
        "#[arbor(max_depth = 9, max_breadth = 3)]",
        ".max_depth(9).max_breadth(3)"
    )]
    #[case::table_name("", "Hierarchy::new(\"nodes\",")]
    #[case::other_table_name("#[arbor(table_sql_name = \"Nodes\")]", "Hierarchy::new(\"Nodes\",")]
    #[case::crate_override("#[arbor(diesel_crate = my::sql)]", "implmy::sql::ArborTableforN")]
    #[case::named_hierarchy(
        "#[arbor(hierarchy(MAIN, max_depth = 2))]",
        "constMAIN:::arbor_diesel::TableHierarchy<Self>"
    )]
    fn options_become_builder_calls(#[case] options: &str, #[case] expected: &str) {
        let code = tokens_of(expand, &with_options(options));
        assert!(code.contains(expected), "{code}");
    }

    #[rstest]
    fn reads_diesel_attributes_of_other_derives() {
        let code = tokens_of(
            expand,
            "#[diesel(primary_key(id, kind), table_name = nodes, check_for_backend(X))]
             struct N { #[diesel(column_name = node_key)] id: u32, parent_id: Option<u32> }",
        );
        assert!(
            code.contains("check_parent_column::<nodes::node_key,nodes::parent_id>"),
            "{code}"
        );
    }

    #[rstest]
    #[case::unknown("#[arbor(colour = red)]", "unknown struct option")]
    #[case::unknown_in_hierarchy("#[arbor(hierarchy(A, colour = red))]", "unknown struct option")]
    #[case::unnamed_hierarchy("#[arbor(hierarchy())]", "hierarchy(NAME")]
    #[case::scope_without_value("#[arbor(scoped(kind))]", "scoped(column = \"value\")")]
    #[case::two_columns("#[arbor(scoped(kind = \"a\", b = \"c\"))]", "expected one column")]
    fn rejects_bad_options(#[case] options: &str, #[case] message: &str) {
        let error = error_of(expand, &with_options(options));
        assert!(error.contains(message), "{error}");
    }

    #[rstest]
    fn needs_a_table() {
        assert!(error_of(expand, FIELDS).contains("table_name"));
    }
}
