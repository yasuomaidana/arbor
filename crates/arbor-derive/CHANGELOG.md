# Changelog

All notable changes to `arbor-derive` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.3.0] - 2026-12-27

### Changed

- No change in this crate; it shares the workspace version.

## [0.2.0] - 2026-12-25

### Added

- `#[derive(ArborNode)]` implements `arbor_tree::ArborNode` for a struct with named fields.
- `#[derive(ArborTable)]` implements `arbor_diesel::ArborTable` from a struct's Diesel schema.
