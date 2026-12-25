//! # arbor-diesel
//!
//! Typed `WITH RECURSIVE` descendant and ancestor traversals over adjacency-list tables for
//! Diesel, built on [`arbor_tree`] and [`diesel_cte_ext`].
//!
//! Enable the `sqlite` or `postgres` feature to execute traversals on that backend. Any other
//! backend that implements [`diesel_cte_ext::RecursiveBackend`] works without a feature; libSQL
//! does through the `cte-ext` feature of `diesel-libsql`. In the git repository, the `libsql` feature
//! adds that crate; crates.io releases leave the feature out.

pub use arbor_tree;
// publish:skip-begin
#[cfg(feature = "libsql")]
pub use diesel_libsql;
// publish:skip-end

pub mod sql;

pub use sql::{
    Body, DEFAULT_MAX_DEPTH, Direction, Hierarchy, Scope, ScopeKey, Seed, Step, Traversal,
    TraversalBackend, creates_cycle, reached_depth_limit,
};
