//! Loading and moving whole rows, instantiated once per backend like `traversal_tests!`.

use arbor_diesel::ArborTable;
use arbor_tree::ArborNode;
use diesel::prelude::*;

/// Ids repeat between kinds, and `hidden` sits between `a` and `c`.
pub const SCHEMA: &str = "
    CREATE TABLE labels (
        id INTEGER NOT NULL,
        parent_id INTEGER,
        kind TEXT NOT NULL,
        name TEXT NOT NULL,
        deleted_at TEXT,
        PRIMARY KEY (id, kind)
    );
    INSERT INTO labels (id, parent_id, kind, name, deleted_at) VALUES
        (1, NULL, 'topic', 'a', NULL),
        (2, 1, 'topic', 'hidden', '2026-10-01'),
        (3, 2, 'topic', 'c', NULL),
        (4, 1, 'topic', 'd', NULL),
        (5, 4, 'topic', 'e', NULL),
        (1, NULL, 'place', 'x', NULL),
        (4, 1, 'place', 'y', NULL);
    CREATE TABLE rings (id INTEGER PRIMARY KEY, parent_id INTEGER);
    INSERT INTO rings VALUES (1, 2), (2, 1), (3, NULL);
";

diesel::table! {
    labels (id, kind) {
        id -> Integer,
        parent_id -> Nullable<Integer>,
        kind -> Text,
        name -> Text,
        deleted_at -> Nullable<Text>,
    }
}

diesel::table! {
    rings (id) {
        id -> Integer,
        parent_id -> Nullable<Integer>,
    }
}

#[derive(Debug, Clone, PartialEq, Queryable, Selectable, ArborNode, ArborTable)]
#[diesel(table_name = labels)]
#[allow(clippy::duplicated_attributes)] // two hierarchies share a scope
#[arbor(live_when_null = deleted_at)]
#[arbor(hierarchy(TOPICS, scoped(kind = "topic")))]
#[arbor(hierarchy(SHALLOW_TOPICS, scoped(kind = "topic"), max_depth = 1))]
pub struct Label {
    pub name: String,
    pub id: i32,
    pub parent_id: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Queryable, Selectable, ArborNode, ArborTable)]
#[diesel(table_name = rings)]
#[arbor(max_depth = 5)]
pub struct Ring {
    pub id: i32,
    pub parent_id: Option<i32>,
}

pub fn names(labels: &[Label]) -> Vec<&str> {
    labels.iter().map(|label| label.name.as_str()).collect()
}

#[macro_export]
macro_rules! persistence_tests {
    ($module:ident, $connect:expr) => {
        mod $module {
            use super::common::persistence::{Label, Ring, SCHEMA, labels, names};
            use arbor_diesel::{ArborTable, PersistError, TableConnection, TableHierarchy};
            use arbor_tree::TreeError;
            use diesel::connection::SimpleConnection;
            use diesel::prelude::*;
            use rstest::rstest;

            fn conn() -> impl TableConnection<Label> + TableConnection<Ring> {
                let mut conn = $connect;
                conn.batch_execute(SCHEMA).expect("schema");
                conn
            }

            fn topics(start: i32) -> Vec<Label> {
                Label::TOPICS
                    .load_subtree(&mut conn(), start)
                    .expect("subtree")
            }

            #[rstest]
            fn a_subtree_holds_whole_rows_of_its_scope() {
                let rows = topics(1);
                assert_eq!(names(&rows), vec!["a", "d", "e"]);
                assert_eq!((rows[1].id, rows[1].parent_id), (4, Some(1)));
                assert!(topics(99).is_empty(), "an unknown node has no rows");
                assert!(topics(2).is_empty(), "a deleted node has no rows");
            }

            #[rstest]
            fn ancestors_go_from_the_node_to_the_root() {
                let mut conn = conn();
                let above = Label::TOPICS
                    .load_ancestors(&mut conn, 5)
                    .expect("ancestors");
                assert_eq!(names(&above), vec!["e", "d", "a"]);
            }

            #[rstest]
            fn a_tree_nests_the_structs_under_the_requested_node() {
                let mut conn = conn();
                let tree = Label::TOPICS.load_tree(&mut conn, 4).expect("query");
                let tree = tree.expect("node 4");
                assert_eq!((tree.id, tree.parent_id), (4, None));
                assert_eq!(tree.name, "d");
                assert_eq!(tree.children[0].name, "e");
                let hidden = Label::TOPICS.load_tree(&mut conn, 2).expect("query");
                assert!(hidden.is_none());
            }

            #[rstest]
            fn a_forest_holds_every_visible_tree() {
                let mut conn = conn();
                Label::TOPICS.reparent(&mut conn, 5, None).expect("move");
                let forest = Label::TOPICS.load_forest(&mut conn).expect("forest");
                let roots: Vec<&str> = forest.iter().map(|tree| tree.name.as_str()).collect();
                assert_eq!(roots, vec!["a", "e"]);
                assert_eq!(forest[0].children.len(), 1, "the deleted child is left out");
                let rings = Ring::load_forest(&mut conn).expect("forest");
                assert_eq!(rings.len(), 1, "rows in a cycle hang under no root");
            }

            #[rstest]
            fn a_truncated_tree_is_an_error_and_a_full_one_is_not() {
                let mut conn = conn();
                let exact = Label::SHALLOW_TOPICS.load_subtree(&mut conn, 4);
                assert_eq!(names(&exact.expect("depth 1 is allowed")), vec!["d", "e"]);
                let error = Label::SHALLOW_TOPICS
                    .load_subtree(&mut conn, 1)
                    .expect_err("depth 2 is not");
                assert!(matches!(error, PersistError::DepthLimit { max_depth: 1 }));
            }

            #[rstest]
            fn stored_cycles_are_errors() {
                let mut conn = conn();
                let load = Ring::load_subtree(&mut conn, 1).expect_err("cycle");
                assert!(load.to_string().contains("max_depth = 5"), "{load}");
                let up = Ring::load_ancestors(&mut conn, 1).expect_err("cycle");
                assert!(matches!(up, PersistError::DepthLimit { .. }));
                let tree = Ring::load_tree(&mut conn, 1).expect_err("cycle");
                assert!(matches!(tree, PersistError::DepthLimit { .. }));
                let moved = Ring::reparent(&mut conn, 3, Some(1)).expect_err("cycle above 1");
                assert!(matches!(moved, PersistError::DepthLimit { .. }));
            }

            #[rstest]
            #[case::under_another_node(5, Some(1), vec!["a", "d", "e"], Some(1))]
            #[case::to_a_root(4, None, vec!["a"], None)]
            fn a_move_changes_only_the_node_of_its_scope(
                #[case] node: i32,
                #[case] parent: Option<i32>,
                #[case] left_under_a: Vec<&str>,
                #[case] stored: Option<i32>,
            ) {
                let mut conn = conn();
                Label::TOPICS
                    .reparent(&mut conn, node, parent)
                    .expect("move");
                let under_a = Label::TOPICS.load_subtree(&mut conn, 1).expect("subtree");
                assert_eq!(names(&under_a), left_under_a);
                let moved = Label::TOPICS.load_subtree(&mut conn, node).expect("node");
                assert_eq!(moved[0].parent_id, stored);
                let places = TableHierarchy::<Label>::new(
                    Label::HIERARCHY.hierarchy().scoped("kind", "place"),
                );
                let places = places.load_subtree(&mut conn, 1).expect("places");
                assert_eq!(names(&places), vec!["x", "y"], "the other scope is unchanged");
            }

            #[rstest]
            #[case::itself(4, 4)]
            #[case::below_itself(4, 5)]
            #[case::below_itself_through_a_deleted_row(1, 3)]
            fn a_move_that_closes_a_cycle_is_rejected(#[case] node: i32, #[case] parent: i32) {
                let mut conn = conn();
                let error = Label::TOPICS
                    .reparent(&mut conn, node, Some(parent))
                    .expect_err("cycle");
                assert!(
                    matches!(
                        error,
                        PersistError::Tree(TreeError::CycleDetected { ref node_id, .. })
                            if *node_id == node.to_string()
                    ),
                    "{error}"
                );
            }

            #[rstest]
            #[case::missing_node(99, Some(1), "99")]
            #[case::deleted_node(2, Some(4), "2")]
            #[case::missing_parent(4, Some(99), "99")]
            #[case::deleted_parent(5, Some(2), "2")]
            fn a_move_needs_visible_nodes(
                #[case] node: i32,
                #[case] parent: Option<i32>,
                #[case] missing: &str,
            ) {
                let mut conn = conn();
                let error = Label::TOPICS
                    .reparent(&mut conn, node, parent)
                    .expect_err("not visible");
                assert_eq!(error.to_string(), format!("node not found: {missing}"));
            }

            #[rstest]
            fn a_move_is_undone_with_the_callers_transaction() {
                let mut conn = $connect;
                conn.batch_execute(SCHEMA).expect("schema");
                let result = conn.transaction(|conn| {
                    Label::TOPICS.reparent(conn, 5, None)?;
                    Label::TOPICS.reparent(conn, 99, None)
                });
                assert!(matches!(result, Err(PersistError::NodeNotFound { .. })));
                let parent: Option<i32> = labels::table
                    .find((5, "topic"))
                    .select(labels::parent_id)
                    .first(&mut conn)
                    .expect("row");
                assert_eq!(parent, Some(4));
            }

            #[rstest]
            fn a_database_error_is_passed_on() {
                let mut conn = $connect;
                let error = Label::load_subtree(&mut conn, 1).expect_err("no such table");
                assert!(matches!(error, PersistError::Database(_)), "{error}");
            }
        }
    };
}
