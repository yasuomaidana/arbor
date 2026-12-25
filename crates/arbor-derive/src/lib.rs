#![doc = include_str!("../README.md")]

use proc_macro::TokenStream;
use syn::{DeriveInput, parse_macro_input};

mod fields;
mod node;
mod options;
mod table;
#[cfg(test)]
mod test_support;

/// Implements `arbor_tree::ArborNode` for a struct with named fields.
///
/// The id is the field marked `#[arbor(id)]`, else the field named `id`. The parent is the field
/// marked `#[arbor(parent)]`, else the field named `parent_id`.
#[proc_macro_derive(ArborNode, attributes(arbor))]
pub fn derive_arbor_node(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    node::expand(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Implements `arbor_diesel::ArborTable` for a Diesel struct that also implements `ArborNode`.
///
/// It reads the table from `#[diesel(table_name = ...)]` and the hierarchy options from
/// `#[arbor(...)]`; the crate's documentation lists them.
#[proc_macro_derive(ArborTable, attributes(arbor, diesel))]
pub fn derive_arbor_table(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    table::expand(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}
