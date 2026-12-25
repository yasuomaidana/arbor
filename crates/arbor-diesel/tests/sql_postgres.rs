//! Traversals, persistence and concurrent moves on a real PostgreSQL server.
//!
//! Needs `ARBOR_TEST_POSTGRES_URL`, the URL of a database where the tests may create schemas.
#![cfg(all(feature = "postgres", feature = "derive"))]

mod common;

use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;

use arbor_diesel::{ArborTable, PersistError, PersistResult};
use arbor_tree::TreeError;
use common::persistence::Ring;
use diesel::connection::SimpleConnection;
use diesel::prelude::*;
use rstest::rstest;

fn connect(search_path: &str) -> PgConnection {
    let url = std::env::var("ARBOR_TEST_POSTGRES_URL").expect("set ARBOR_TEST_POSTGRES_URL");
    let mut conn = PgConnection::establish(&url).expect("postgres");
    conn.batch_execute(&format!("SET search_path TO {search_path}"))
        .expect("search path");
    conn
}

// Tables created in `pg_temp` belong to one connection, so the tests do not see each other's.
traversal_tests!(postgres, diesel::pg::Pg, super::connect("pg_temp"));
persistence_tests!(postgres_rows, super::connect("pg_temp"));

/// Creates a schema with two root nodes, 1 and 2, that several connections can use.
fn shared_schema(name: &str) -> String {
    let schema = format!("arbor_{name}_{}", std::process::id());
    connect("public")
        .batch_execute(&format!(
            "CREATE SCHEMA {schema};
             CREATE TABLE {schema}.rings (id INTEGER PRIMARY KEY, parent_id INTEGER);
             INSERT INTO {schema}.rings VALUES (1, NULL), (2, NULL);"
        ))
        .expect("schema");
    schema
}

fn drop_schema(schema: &str) {
    connect("public")
        .batch_execute(&format!("DROP SCHEMA {schema} CASCADE"))
        .expect("drop");
}

/// Moves 2 under 1 on another connection and sends the result.
fn move_2_under_1(schema: &str, isolation: &'static str) -> Receiver<PersistResult<()>> {
    let (sender, receiver) = channel();
    let mut conn = connect(schema);
    thread::spawn(move || {
        conn.batch_execute(&format!(
            "SET default_transaction_isolation = '{isolation}'"
        ))
        .expect("isolation");
        let result = Ring::reparent(&mut conn, 2, Some(1));
        sender.send(result).expect("send");
    });
    receiver
}

#[rstest]
#[case::read_committed("read committed")]
#[case::serializable("serializable")]
fn opposite_concurrent_moves_cannot_form_a_cycle(#[case] isolation: &'static str) {
    let schema = shared_schema(&isolation.replace(' ', "_"));
    let mut conn = connect(&schema);
    conn.batch_execute(&format!(
        "SET default_transaction_isolation = '{isolation}'"
    ))
    .expect("isolation");
    let other = conn
        .transaction(|conn| {
            Ring::reparent(conn, 1, Some(2))?;
            let other = move_2_under_1(&schema, isolation);
            let early = other.recv_timeout(Duration::from_millis(500));
            assert!(early.is_err(), "the second move waits: {early:?}");
            Ok::<_, PersistError>(other)
        })
        .expect("first move");
    let second = other.recv_timeout(Duration::from_secs(10)).expect("second");
    let error = second.expect_err("the second move would close a cycle");
    if isolation == "read committed" {
        assert!(
            matches!(error, PersistError::Tree(TreeError::CycleDetected { .. })),
            "{error}"
        );
    }
    let roots = Ring::load_forest(&mut conn).expect("still a tree");
    assert_eq!((roots.len(), roots[0].id), (1, 2));
    drop_schema(&schema);
}

#[rstest]
fn a_repeatable_read_move_is_refused() {
    let schema = shared_schema("repeatable");
    let mut conn = connect(&schema);
    let error = conn
        .build_transaction()
        .repeatable_read()
        .run(|conn| Ring::reparent(conn, 1, Some(2)))
        .expect_err("stale reads");
    assert!(matches!(error, PersistError::RepeatableRead), "{error}");
    Ring::reparent(&mut conn, 1, Some(2)).expect("allowed outside of it");
    drop_schema(&schema);
}
