# Changelog

All notable changes to `arbor-diesel` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.3.0] - 2026-12-27

### Changed

- Requires Diesel 2.4 and `diesel-cte-ext` 0.4. Both are part of the public API, so this is a breaking change. `diesel-cte-ext` 0.4 is pinned by commit until it is on crates.io, so this version is available from its git tag only.

## [0.2.0] - 2026-12-25

### Added

- `ArborTable` and `TableHierarchy`: recursive queries that take the key type from the table.
- Feature `derive`: `#[derive(ArborTable)]` builds the hierarchies from a struct's Diesel schema.
- `load_tree` (one node and its subtree) and `load_forest` (every tree) on `ArborTable` and `TableHierarchy`: the structs as nested trees.
- `load_subtree` and `load_ancestors`: the structs as lists. Every load is one query, with an error instead of a truncated tree.
- `reparent`: moves a node in one transaction and rejects a cycle, also one through rows that the filters hide. On PostgreSQL, moves within one table wait for each other.
- `PersistError` and `TableConnection`.
- The `diesel` crate is re-exported for the generated code.

### Changed

- Traversals order rows of equal depth by id.
- The crate can be published on crates.io. The published version leaves out the `libsql` feature, which needs a git dependency; the repository keeps it.

## [0.1.1] - 2026-12-25

### Changed

- Requires `arbor-tree` 0.1.1. The API and behaviour are unchanged; the version follows the workspace.

## [0.1.0] - 2026-11-14

### Added

- `Hierarchy`, `Scope`, `ScopeKey`, `Direction`, and `Traversal` for typed `WITH RECURSIVE` descendant and ancestor traversals on Diesel (`sqlite`, `postgres`, and `libsql` features).
- `creates_cycle` and `reached_depth_limit` helpers for database-backed cycle checks and depth truncation detection.
