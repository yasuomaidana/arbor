//! `#[derive(ArborNode)]`.

use proc_macro2::{Span, TokenStream};
use quote::{quote, quote_spanned};
use syn::spanned::Spanned;
use syn::{DeriveInput, Result};

use crate::fields::NodeFields;
use crate::options::StructOptions;

pub fn expand(input: &DeriveInput) -> Result<TokenStream> {
    let StructOptions { tree_crate, .. } = StructOptions::parse(input)?;
    let NodeFields { id, parent } = NodeFields::find(input)?;
    let name = &input.ident;
    let (id_name, id_type) = (&id.ident, &id.ty);
    let parent_name = &parent.ident;
    // Located at the field, so a parent that is not an `Option` of the id type is reported there.
    // Resolved at the call site, so `self` is found when a macro wrote the struct.
    let at_parent = parent.ty.span().resolved_at(Span::call_site());
    let parent_ref = quote_spanned! { at_parent =>
        ::core::option::Option::as_ref(&self.#parent_name)
    };
    let (impl_generics, type_generics, where_clause) = input.generics.split_for_impl();
    Ok(quote! {
        #[automatically_derived]
        impl #impl_generics #tree_crate::ArborNode for #name #type_generics #where_clause {
            type Id = #id_type;

            fn node_id(&self) -> &Self::Id {
                &self.#id_name
            }

            fn parent_node_id(&self) -> ::core::option::Option<&Self::Id> {
                #parent_ref
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::expand;
    use crate::test_support::{error_of, tokens_of};
    use rstest::rstest;

    #[rstest]
    #[case::by_name("struct N { id: u32, parent_id: Option<u32> }", "id", "parent_id")]
    #[case::by_attribute(
        "struct N { #[arbor(id)] key: u32, #[arbor(parent)] up: Option<u32>, id: u8 }",
        "key",
        "up"
    )]
    fn picks_the_id_and_parent_fields(#[case] input: &str, #[case] id: &str, #[case] parent: &str) {
        let code = tokens_of(expand, input);
        assert!(code.contains(&format!("&self.{id}}}")), "{code}");
        assert!(code.contains(&format!("as_ref(&self.{parent})")), "{code}");
        assert!(code.contains("impl::arbor_tree::ArborNodeforN"), "{code}");
    }

    #[rstest]
    fn keeps_generics_and_the_crate_override() {
        let code = tokens_of(
            expand,
            "#[arbor(tree_crate = my::tree)]
             struct N<I: Clone> where I: Eq { id: I, parent_id: Option<I> }",
        );
        assert!(
            code.contains("impl<I:Clone>my::tree::ArborNodeforN<I>whereI:Eq"),
            "{code}"
        );
    }

    #[rstest]
    #[case::no_id("struct N { parent_id: Option<u32> }", "no id field")]
    #[case::no_parent("struct N { id: u32 }", "no parent field")]
    #[case::two_ids(
        "struct N { #[arbor(id)] a: u32, #[arbor(id)] b: u32, parent_id: Option<u32> }",
        "already on another field"
    )]
    #[case::unknown_field_option(
        "struct N { #[arbor(key)] id: u32, parent_id: Option<u32> }",
        "unknown field option"
    )]
    #[case::unknown_struct_option(
        "#[arbor(colour = red)] struct N { id: u32, parent_id: Option<u32> }",
        "unknown struct option"
    )]
    #[case::tuple_struct("struct N(u32, Option<u32>);", "named fields")]
    #[case::an_enum("enum N { A }", "named fields")]
    fn explains_what_is_wrong(#[case] input: &str, #[case] message: &str) {
        let error = error_of(expand, input);
        assert!(error.contains(message), "{error}");
    }
}
