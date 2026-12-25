# Changelog

All notable changes to `arbor-diesel` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.0] - 2026-12-25

### Added

- `ArborTable` and `TableHierarchy`: recursive queries that take the key type from the table.
- Feature `derive`: `#[derive(ArborTable)]` builds the hierarchies from a struct's Diesel schema.
- `load_subtree`, `load_ancestors` and `load_forest` on `ArborTable` and `TableHierarchy`: whole rows in one query, with an error instead of a truncated tree.
- `reparent`: moves a node in one transaction and rejects a cycle, also one through rows that the filters hide.
- `PersistError` and `TableConnection`.
- The `diesel` crate is re-exported for the generated code.

### Removed

- The `libsql` feature and the `diesel_libsql` re-export. libSQL still works: add `diesel-libsql` with its `cte-ext` feature to your own manifest. Without the git dependency the crate can be published on crates.io.

## [0.1.1] - 2026-12-25

### Changed

- Requires `arbor-tree` 0.1.1. The API and behaviour are unchanged; the version follows the workspace.

## [0.1.0] - 2026-11-14

### Added

- `Hierarchy`, `Scope`, `ScopeKey`, `Direction`, and `Traversal` for typed `WITH RECURSIVE` descendant and ancestor traversals on Diesel (`sqlite`, `postgres`, and `libsql` features).
- `creates_cycle` and `reached_depth_limit` helpers for database-backed cycle checks and depth truncation detection.
