//! The tables of `common/mod.rs` as derived structs.

use arbor_diesel::{ArborTable, Hierarchy};
use arbor_tree::ArborNode;
use diesel::prelude::*;
use rstest::rstest;

use super::{
    ACTIVE_CATALOG, BREADTH_CATALOG, CATALOG, CATEGORIES, GLOBAL_CATALOG, ORDER, SCOPE_A_CATALOG,
};

diesel::table! {
    category_nodes (id) {
        id -> Text,
        parent_id -> Nullable<Text>,
        domain -> Text,
        scope_key -> Nullable<Text>,
        is_active -> Bool,
        deleted_at -> Nullable<Text>,
    }
}

diesel::table! {
    #[sql_name = "order"]
    orders (key) {
        key -> Text,
        up -> Nullable<Text>,
    }
}

#[derive(Debug, Clone, PartialEq, Queryable, Selectable, ArborNode, ArborTable)]
#[diesel(table_name = category_nodes)]
#[arbor(hierarchy(CATALOG, scoped(domain = "catalog"), live_when_null = deleted_at))]
#[arbor(hierarchy(
    ACTIVE,
    scoped(domain = "catalog"),
    live_when_null = deleted_at,
    active_when_true = is_active
))]
#[arbor(hierarchy(
    SCOPE_A,
    scoped(domain = "catalog"),
    live_when_null = deleted_at,
    scope_key_or_global(scope_key = "scope_a")
))]
#[arbor(hierarchy(
    GLOBAL,
    scoped(domain = "catalog"),
    live_when_null = deleted_at,
    scope_key_or_global(scope_key)
))]
#[arbor(hierarchy(
    NARROW,
    scoped(domain = "catalog"),
    live_when_null = deleted_at,
    max_breadth = 1
))]
pub struct Category {
    pub id: String,
    pub parent_id: Option<String>,
    pub domain: String,
}

#[derive(Debug, Clone, PartialEq, Queryable, Selectable, ArborNode, ArborTable)]
#[diesel(table_name = orders)]
#[arbor(table_sql_name = "order", max_depth = 7)]
pub struct Order {
    #[arbor(id)]
    #[diesel(column_name = key)]
    pub code: String,
    #[arbor(parent)]
    pub up: Option<String>,
}

/// A derived hierarchy is the same value as the hand-written one, so it runs the same queries.
#[rstest]
#[case::default(Category::HIERARCHY.hierarchy(), CATEGORIES)]
#[case::catalog(Category::CATALOG.hierarchy(), CATALOG)]
#[case::active(Category::ACTIVE.hierarchy(), ACTIVE_CATALOG)]
#[case::scope_a(Category::SCOPE_A.hierarchy(), SCOPE_A_CATALOG)]
#[case::global(Category::GLOBAL.hierarchy(), GLOBAL_CATALOG)]
#[case::narrow(Category::NARROW.hierarchy(), BREADTH_CATALOG)]
#[case::renamed(Order::HIERARCHY.hierarchy(), ORDER.max_depth(7))]
fn derived_hierarchies_equal_the_hand_written_ones(
    #[case] derived: Hierarchy,
    #[case] by_hand: Hierarchy,
) {
    assert_eq!(derived, by_hand);
}

#[rstest]
fn a_typed_hierarchy_prints_its_description() {
    let printed = format!("{:?}", Order::HIERARCHY.clone());
    assert!(
        printed.starts_with("TableHierarchy(Hierarchy { table: \"order\""),
        "{printed}"
    );
}
