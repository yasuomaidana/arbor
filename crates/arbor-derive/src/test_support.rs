//! Runs an expansion on source text, for the unit tests.

use proc_macro2::TokenStream;
use syn::{DeriveInput, Result};

type Expand = fn(&DeriveInput) -> Result<TokenStream>;

fn run(expand: Expand, input: &str) -> Result<TokenStream> {
    expand(&syn::parse_str(input).expect("valid Rust"))
}

/// The generated code without whitespace.
pub fn tokens_of(expand: Expand, input: &str) -> String {
    let code = run(expand, input).expect("expands").to_string();
    code.split_whitespace().collect()
}

/// The message of the compile error that the input causes.
pub fn error_of(expand: Expand, input: &str) -> String {
    run(expand, input).expect_err("is rejected").to_string()
}
