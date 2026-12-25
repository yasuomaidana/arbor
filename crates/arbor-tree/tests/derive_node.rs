//! `#[derive(ArborNode)]` on structs of a caller.
#![cfg(feature = "derive")]

use arbor_tree::{ArborNode, Tree, TreeError};
use rstest::rstest;

#[derive(Debug, Clone, PartialEq, ArborNode)]
struct Unit<I: Clone> {
    #[arbor(id)]
    code: I,
    #[arbor(parent)]
    reports_to: Option<I>,
    people: u32,
}

fn unit(code: &'static str, reports_to: Option<&'static str>, people: u32) -> Unit<&'static str> {
    Unit {
        code,
        reports_to,
        people,
    }
}

#[rstest]
fn a_flat_node_carries_the_struct() {
    let sales = unit("sales", Some("company"), 7);
    let flat = sales.clone().into_flat_node();
    assert_eq!((flat.id, flat.parent_id), ("sales", Some("company")));
    assert_eq!(flat.data, sales);
}

#[rstest]
fn a_forest_of_structs_rolls_up() {
    let forest = Unit::build_forest([
        unit("company", None, 1),
        unit("sales", Some("company"), 7),
        unit("export", Some("sales"), 2),
    ])
    .expect("forest");
    assert_eq!(forest[0].checked_sum_rollup(&|u| u.people), Some(10));
    assert_eq!(
        forest[0].path_to(&"export"),
        Some(vec!["company", "sales", "export"])
    );
}

#[rstest]
fn a_missing_parent_is_reported() {
    let error = Unit::build_forest([unit("sales", Some("company"), 7)]).expect_err("no company");
    assert_eq!(
        error,
        TreeError::ParentNotFound {
            parent_id: "company".to_string()
        }
    );
}

macro_rules! define_struct {
    ($(#[$meta:meta])* struct $name:ident { $($field:ident : $ty:ty),* $(,)? }) => {
        $(#[$meta])*
        struct $name { $($field: $ty,)* }
    };
}

define_struct! {
    #[derive(ArborNode)]
    struct Generated { id: u32, parent_id: Option<u32> }
}

#[rstest]
fn a_struct_written_by_a_macro_can_be_derived() {
    let node = Generated {
        id: 2,
        parent_id: Some(1),
    };
    assert_eq!((node.node_id(), node.parent_node_id()), (&2, Some(&1)));
}

#[rstest]
fn a_tree_reads_the_fields_of_its_struct() {
    let forest: Vec<Tree<Unit<&'static str>>> =
        Unit::build_forest([unit("company", None, 1), unit("sales", Some("company"), 7)])
            .expect("forest");
    let company = &forest[0];
    assert_eq!((company.code, company.people), ("company", 1));
    assert_eq!(company.children[0].people, 7);
}
