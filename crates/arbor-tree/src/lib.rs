//! # arbor-tree
//!
//! General-purpose acyclic trees, independent of any storage backend or application domain:
//!
//! 1. **In-memory forests** ([`FlatNode`], [`TreeNode`]): build and validate a forest from
//!    adjacency-list rows, iterate in pre-order or post-order, find nodes, collect subtrees, and
//!    compute the path from a root.
//! 2. **Cycle guards** ([`would_create_cycle`]) for re-parenting checks before a write.
//! 3. **Rollups** ([`TreeNode::rollup`], [`TreeNode::sum_rollup`],
//!    [`TreeNode::checked_sum_rollup`]): generic bottom-up folds and numeric subtree sums.
//!    [`keyed_rollup`] and [`checked_sum_keyed_rollup`] do the same per node *and* per key.
//! 4. **Inheritance & Precedence** ([`inherit_by`], [`resolve_by_rank`]): the attributes each node
//!    inherits from its ancestors, and multi-axis winning attribute resolution by rank, depth, and
//!    specificity.
//! 5. **Your own structs** ([`ArborNode`]): build forests of a struct that knows its id and its
//!    parent's id, as a [`Tree`] of that struct. The `derive` feature implements the trait with `#[derive(ArborNode)]`.

pub mod arbor_node;
pub mod error;
pub mod inherit;
pub mod keyed;
pub mod node;

/// Implements the [`trait@ArborNode`] trait for a struct with named fields.
#[cfg(feature = "derive")]
pub use arbor_derive::ArborNode;
pub use arbor_node::{ArborNode, Tree};
pub use error::TreeError;
pub use inherit::{RankedCandidate, inherit_by, resolve_by_rank};
pub use keyed::{KeyedRollupError, checked_sum_keyed_rollup, keyed_rollup};
pub use node::{CheckedAdd, FlatNode, PostOrderIter, PreOrderIter, TreeNode, would_create_cycle};

/// Compiles the examples of the README.
#[cfg(all(doctest, feature = "derive"))]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;
