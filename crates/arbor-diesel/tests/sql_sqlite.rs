//! Recursive traversals on a real SQLite connection.
#![cfg(feature = "sqlite")]

mod common;

traversal_tests!(
    sqlite,
    diesel::sqlite::Sqlite,
    <diesel::sqlite::SqliteConnection as diesel::Connection>::establish(":memory:")
        .expect("sqlite")
);

#[cfg(feature = "derive")]
persistence_tests!(
    sqlite_rows,
    <diesel::sqlite::SqliteConnection as diesel::Connection>::establish(":memory:")
        .expect("sqlite")
);
