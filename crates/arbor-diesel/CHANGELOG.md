# Changelog

All notable changes to `arbor-diesel` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `ArborTable` and `TableHierarchy`: recursive queries that take the key type from the table.
- Feature `derive`: `#[derive(ArborTable)]` builds the hierarchies from a struct's Diesel schema.
- The `diesel` crate is re-exported for the generated code.

### Changed

- The crate can be published on crates.io. The published version leaves out the `libsql` feature, which needs a git dependency; the repository keeps it.

## [0.1.1] - 2026-12-25

### Changed

- Requires `arbor-tree` 0.1.1. The API and behaviour are unchanged; the version follows the workspace.

## [0.1.0] - 2026-11-14

### Added

- `Hierarchy`, `Scope`, `ScopeKey`, `Direction`, and `Traversal` for typed `WITH RECURSIVE` descendant and ancestor traversals on Diesel (`sqlite`, `postgres`, and `libsql` features).
- `creates_cycle` and `reached_depth_limit` helpers for database-backed cycle checks and depth truncation detection.
