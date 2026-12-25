//! Recursive traversals on a real libSQL connection (own process: see `common/mod.rs`).

#[path = "../../arbor-diesel/tests/common/mod.rs"]
mod common;

traversal_tests!(
    libsql,
    diesel_libsql::LibSql,
    <diesel_libsql::LibSqlConnection as diesel::Connection>::establish(":memory:").expect("libsql")
);

persistence_tests!(
    libsql_rows,
    <diesel_libsql::LibSqlConnection as diesel::Connection>::establish(":memory:").expect("libsql")
);
