# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.3.0] - 2026-12-27

### Changed

- `arbor-diesel`: requires Diesel 2.4 and `diesel-cte-ext` 0.4. Both are part of its public API, so this is a breaking change for its users. `diesel-cte-ext` 0.4 is not on crates.io yet and is pinned by commit; until it is published, this version is available from its git tag only.
- `arbor-diesel`: the `libsql` feature uses the Diesel 2.4 version of the `diesel-libsql` fork.

## [0.2.0] - 2026-12-25

### Added

- `arbor-diesel`: the `ArborTable` trait and `TableHierarchy`, which know the key type of a table, and the `derive` feature with `#[derive(ArborTable)]`.
- `arbor-diesel`: `load_tree` and `load_forest` return your structs as nested trees, `load_subtree` and `load_ancestors` as lists, each from one query. `reparent` moves a node without creating a cycle, also when moves run concurrently.
- `arbor-tree`: the `ArborNode` trait and `Tree<T>`, a tree of a caller's own struct whose fields are read directly, and the `derive` feature with `#[derive(ArborNode)]`.
- `arbor-derive`: new crate with the derive macros.

### Changed

- `arbor-diesel`: the crate can be published on crates.io. The published version leaves out the `libsql` feature, which needs a git dependency; the repository keeps it.

## [0.1.1] - 2026-12-25

### Added

- `arbor-tree`: rollups per node and key (`keyed_rollup`, `checked_sum_keyed_rollup`) over `(key, value)` pairs, and `KeyedRollupError`, which names the node and the key whose values could not be combined.

### Changed

- `arbor-diesel`: requires `arbor-tree` 0.1.1. Its API and behaviour are unchanged; it shares the workspace version.

## [0.1.0] - 2026-11-14

### Added

- `arbor-tree`: database-free acyclic tree structures (`FlatNode`, `TreeNode`), forest validation (`build_forest`), pre-order and post-order iterators, path and subtree lookups, re-parenting cycle guard (`would_create_cycle`), generic bottom-up rollups (`rollup`, `sum_rollup`, `checked_sum_rollup` via `CheckedAdd`), downward attribute inheritance (`inherit_by`), and multi-axis rank resolution (`resolve_by_rank`).
- `arbor-diesel`: typed `WITH RECURSIVE` descendant and ancestor CTE traversals (`Hierarchy`, `Scope`, `ScopeKey`, `Direction`, `Traversal`) built on `diesel` and `diesel-cte-ext`, supporting SQLite, PostgreSQL, and libSQL backends with depth and breadth bounds, soft-delete and active-flag filters, and statement-cache safety.
