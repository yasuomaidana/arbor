//! # arbor-diesel
//!
//! Typed `WITH RECURSIVE` descendant and ancestor traversals over adjacency-list tables for
//! Diesel, built on [`arbor_tree`] and [`diesel_cte_ext`].
//!
//! [`Hierarchy`] describes a table by hand. With the `derive` feature, `#[derive(ArborTable)]`
//! describes it from a Diesel struct (see the [`trait@ArborTable`] trait).
//!
//! Enable the `sqlite` or `postgres` feature to execute traversals on that backend. Any other
//! backend that implements [`diesel_cte_ext::RecursiveBackend`] works without a feature; libSQL
//! does through the `cte-ext` feature of `diesel-libsql`. In the git repository, the `libsql` feature
//! adds that crate; crates.io releases leave the feature out.

pub use arbor_tree;
pub use diesel;
// publish:skip-begin
#[cfg(feature = "libsql")]
pub use diesel_libsql;
// publish:skip-end

pub mod persist;
pub mod sql;
pub mod table;

/// Implements the [`trait@ArborTable`] trait for a Diesel struct.
#[cfg(feature = "derive")]
pub use arbor_derive::ArborTable;

pub use persist::{PersistError, PersistResult, TableConnection};
pub use sql::{
    Body, DEFAULT_MAX_DEPTH, Direction, Hierarchy, Scope, ScopeKey, Seed, Step, Traversal,
    TraversalBackend, creates_cycle, reached_depth_limit,
};
pub use table::{ArborTable, TableHierarchy, TableTraversal};

/// Compiles the examples of the README.
#[cfg(all(doctest, feature = "derive", feature = "sqlite"))]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;

// publish:skip-begin
/// Runs the guide in `docs/`, which is outside this package.
#[cfg(all(doctest, feature = "derive", feature = "sqlite"))]
#[doc = include_str!("../../../docs/03_loading_trees.md")]
struct LoadingTreesGuide;
// publish:skip-end
