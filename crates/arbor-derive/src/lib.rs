#![doc = include_str!("../README.md")]

use proc_macro::TokenStream;
use syn::{DeriveInput, parse_macro_input};

mod fields;
mod node;
mod options;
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
