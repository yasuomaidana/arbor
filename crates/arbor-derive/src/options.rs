//! Reads the struct-level `#[arbor(...)]` options, shared by both derives.

use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::meta::ParseNestedMeta;
use syn::parse::Parse;
use syn::spanned::Spanned;
use syn::{DeriveInput, Ident, LitInt, LitStr, Path, Result, Token, parse_quote};

/// Options written on the struct itself.
pub struct StructOptions {
    /// Path of the `arbor-tree` crate.
    pub tree_crate: Path,
    /// Path of the `arbor-diesel` crate.
    pub diesel_crate: Path,
    /// The table's name in SQL when it differs from the name of its Diesel module.
    pub table_sql_name: Option<LitStr>,
    /// Options of the default hierarchy.
    pub default: Vec<HierarchyOption>,
    /// Additional hierarchies in the same table.
    pub named: Vec<NamedHierarchy>,
}

/// `hierarchy(NAME, options...)`.
pub struct NamedHierarchy {
    pub name: Ident,
    pub options: Vec<HierarchyOption>,
}

/// One call on the `Hierarchy` builder: `.method(column, argument)`.
pub struct HierarchyOption {
    pub method: Ident,
    pub column: Option<Ident>,
    pub argument: Option<TokenStream>,
}

impl StructOptions {
    pub fn parse(input: &DeriveInput) -> Result<Self> {
        let mut options = Self {
            tree_crate: parse_quote!(::arbor_tree),
            diesel_crate: parse_quote!(::arbor_diesel),
            table_sql_name: None,
            default: Vec::new(),
            named: Vec::new(),
        };
        for attr in input.attrs.iter().filter(|a| a.path().is_ident("arbor")) {
            attr.parse_nested_meta(|meta| options.read(&meta))?;
        }
        Ok(options)
    }

    fn read(&mut self, meta: &ParseNestedMeta) -> Result<()> {
        match option_name(meta).as_str() {
            "tree_crate" => assign(meta, &mut self.tree_crate),
            "diesel_crate" => assign(meta, &mut self.diesel_crate),
            "table_sql_name" => {
                let name = self
                    .table_sql_name
                    .insert(LitStr::new("", meta.path.span()));
                assign(meta, name)
            }
            "hierarchy" => NamedHierarchy::parse(meta).map(|named| self.named.push(named)),
            _ => HierarchyOption::parse(meta).map(|option| self.default.push(option)),
        }
    }
}

/// Reads `= value` into `target`.
fn assign<T: Parse>(meta: &ParseNestedMeta, target: &mut T) -> Result<()> {
    *target = meta.value()?.parse()?;
    Ok(())
}

impl NamedHierarchy {
    fn parse(meta: &ParseNestedMeta) -> Result<Self> {
        let mut name = None;
        let mut options = Vec::new();
        let parsed = meta.parse_nested_meta(|inner| {
            if name.is_none() {
                name = Some(inner.path.require_ident()?.clone());
            } else {
                options.push(HierarchyOption::parse(&inner)?);
            }
            Ok(())
        });
        // Without a name, say how to write one instead of repeating the parser's message.
        let name = name.ok_or_else(|| meta.error("expected `hierarchy(NAME, options...)`"))?;
        parsed?;
        Ok(Self { name, options })
    }
}

impl HierarchyOption {
    fn parse(meta: &ParseNestedMeta) -> Result<Self> {
        match option_name(meta).as_str() {
            "live_when_null" | "active_when_true" => Self::flag(meta),
            "max_depth" | "max_breadth" => Self::limit(meta),
            "scoped" => Self::scoped(meta),
            "scope_key_or_global" => Self::scope_key(meta),
            _ => Err(meta.error(UNKNOWN_OPTION)),
        }
    }

    /// `option = column`
    fn flag(meta: &ParseNestedMeta) -> Result<Self> {
        Self::call(meta, Some(meta.value()?.parse()?), None)
    }

    /// `option = number`
    fn limit(meta: &ParseNestedMeta) -> Result<Self> {
        let limit: LitInt = meta.value()?.parse()?;
        Self::call(meta, None, Some(limit.into_token_stream()))
    }

    fn scoped(meta: &ParseNestedMeta) -> Result<Self> {
        let (column, value) = column_and_value(meta)?;
        let value = value.ok_or_else(|| meta.error("expected `scoped(column = \"value\")`"))?;
        Self::call(meta, Some(column), Some(value.into_token_stream()))
    }

    fn scope_key(meta: &ParseNestedMeta) -> Result<Self> {
        let (column, key) = column_and_value(meta)?;
        let key = match key {
            Some(key) => quote!(::core::option::Option::Some(#key)),
            None => quote!(::core::option::Option::None),
        };
        Self::call(meta, Some(column), Some(key))
    }

    /// The options are named after the builder methods they call.
    fn call(
        meta: &ParseNestedMeta,
        column: Option<Ident>,
        argument: Option<TokenStream>,
    ) -> Result<Self> {
        Ok(Self {
            method: meta.path.require_ident()?.clone(),
            column,
            argument,
        })
    }
}

const UNKNOWN_OPTION: &str = "unknown struct option: expected `hierarchy`, `live_when_null`, \
    `active_when_true`, `scoped`, `scope_key_or_global`, `max_depth`, `max_breadth`, \
    `table_sql_name`, `tree_crate` or `diesel_crate`";

fn option_name(meta: &ParseNestedMeta) -> String {
    meta.path
        .get_ident()
        .map(ToString::to_string)
        .unwrap_or_default()
}

/// Reads `(column)` or `(column = "value")`.
fn column_and_value(meta: &ParseNestedMeta) -> Result<(Ident, Option<LitStr>)> {
    let content;
    syn::parenthesized!(content in meta.input);
    let column = content.parse()?;
    let value = if content.peek(Token![=]) {
        content.parse::<Token![=]>()?;
        Some(content.parse()?)
    } else {
        None
    };
    if content.is_empty() {
        Ok((column, value))
    } else {
        Err(content.error("expected one column"))
    }
}
