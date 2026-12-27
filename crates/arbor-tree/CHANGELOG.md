# Changelog

All notable changes to `arbor-tree` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.3.0] - 2026-12-27

### Changed

- No change in this crate; it shares the workspace version.

## [0.2.0] - 2026-12-25

### Added

- `ArborNode`: a trait for structs that know their own id and their parent's id, with `into_flat_node` and `build_forest`.
- `Tree<T>`: a `TreeNode` that takes its id type from the struct.
- `TreeNode` dereferences to its `data`, so `node.name` reads a field of the struct.
- Feature `derive`: `#[derive(ArborNode)]`, from the new crate `arbor-derive`.

## [0.1.1] - 2026-12-25

### Added

- `keyed_rollup` and `checked_sum_keyed_rollup`: bottom-up aggregation of `(key, value)` pairs that returns the combined values per key for every node of a forest.
- `KeyedRollupError`, which names the node and the key whose values could not be combined.

## [0.1.0] - 2026-11-14

### Added

- `FlatNode` and `TreeNode` in-memory representations and `TreeNode::build_forest` with self-parent, missing-parent, and cycle validation.
- `PreOrderIter` and `PostOrderIter` pull-based tree iterators, `find_node`, `collect_descendant_ids`, and `path_to`.
- `would_create_cycle` re-parenting cycle guard.
- Generic `rollup`, `sum_rollup`, and `checked_sum_rollup` (`CheckedAdd`) bottom-up aggregations.
- `inherit_by` downward attribute inheritance and `resolve_by_rank` (`RankedCandidate`) multi-axis precedence resolution.
