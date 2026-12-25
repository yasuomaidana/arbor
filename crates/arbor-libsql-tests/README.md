# arbor-libsql-tests

Runs the traversal tests of [`arbor-diesel`](../arbor-diesel) on a real libSQL connection. It is never published.

It is a separate crate for two reasons:

- crates.io rejects git dependencies, and the `cte-ext` feature of `diesel-libsql` only exists in a git fork today;
- libSQL and SQLite resolve to the same `sqlite3_*` symbols, so their tests must not share a process.

The crate is not a default workspace member. Run it with `cargo test -p arbor-libsql-tests`.
