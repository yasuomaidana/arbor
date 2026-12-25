//! Compiles only when a PostgreSQL connection can run the derived persistence functions.
#![cfg(all(feature = "postgres", feature = "derive"))]

use arbor_diesel::{ArborTable, TableConnection};
use arbor_tree::ArborNode;
use diesel::prelude::*;

diesel::table! {
    regions (id) {
        id -> BigInt,
        parent_id -> Nullable<BigInt>,
    }
}

#[derive(Queryable, Selectable, ArborNode, ArborTable)]
#[diesel(table_name = regions)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct Region {
    pub id: i64,
    pub parent_id: Option<i64>,
}

const fn runs_on<C: TableConnection<Region>>() {}

const _: () = runs_on::<diesel::pg::PgConnection>();
