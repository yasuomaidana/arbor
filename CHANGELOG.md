# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.0] - 2026-12-25

### Added

- `arbor-tree`: the `ArborNode` trait, which builds forests of a caller's own struct, and the `derive` feature with `#[derive(ArborNode)]`.
- `arbor-diesel`: the `ArborTable` trait and `TableHierarchy`, which know the key type of a table, and the `derive` feature with `#[derive(ArborTable)]`.
- `arbor-diesel`: `load_subtree`, `load_ancestors` and `load_forest` load whole rows in one query, and `reparent` moves a node without creating a cycle.
- `arbor-derive`: new crate with the derive macros.

### Removed

- `arbor-diesel`: the `libsql` feature and the `diesel_libsql` re-export. libSQL still works: add `diesel-libsql` with its `cte-ext` feature to your own manifest. Without the git dependency the crate can be published on crates.io.

## [0.1.1] - 2026-12-25

### Added

- `arbor-tree`: rollups per node and key (`keyed_rollup`, `checked_sum_keyed_rollup`) over `(key, value)` pairs, and `KeyedRollupError`, which names the node and the key whose values could not be combined.

### Changed

- `arbor-diesel`: requires `arbor-tree` 0.1.1. Its API and behaviour are unchanged; it shares the workspace version.

## [0.1.0] - 2026-11-14

### Added

- `arbor-tree`: database-free acyclic tree structures (`FlatNode`, `TreeNode`), forest validation (`build_forest`), pre-order and post-order iterators, path and subtree lookups, re-parenting cycle guard (`would_create_cycle`), generic bottom-up rollups (`rollup`, `sum_rollup`, `checked_sum_rollup` via `CheckedAdd`), downward attribute inheritance (`inherit_by`), and multi-axis rank resolution (`resolve_by_rank`).
- `arbor-diesel`: typed `WITH RECURSIVE` descendant and ancestor CTE traversals (`Hierarchy`, `Scope`, `ScopeKey`, `Direction`, `Traversal`) built on `diesel` and `diesel-cte-ext`, supporting SQLite, PostgreSQL, and libSQL backends with depth and breadth bounds, soft-delete and active-flag filters, and statement-cache safety.
