//! Reads the struct-level `#[arbor(...)]` options.

use syn::{DeriveInput, Path, Result, parse_quote};

/// Options written on the struct itself.
pub struct StructOptions {
    /// Path of the `arbor-tree` crate.
    pub tree_crate: Path,
}

impl StructOptions {
    pub fn parse(input: &DeriveInput) -> Result<Self> {
        let mut options = Self {
            tree_crate: parse_quote!(::arbor_tree),
        };
        for attr in input.attrs.iter().filter(|a| a.path().is_ident("arbor")) {
            attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("tree_crate") {
                    options.tree_crate = meta.value()?.parse()?;
                    return Ok(());
                }
                Err(meta.error("unknown struct option: expected `tree_crate`"))
            })?;
        }
        Ok(options)
    }
}
