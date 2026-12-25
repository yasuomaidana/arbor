//! Bottom-up rollups keyed by a caller-defined dimension.

use std::collections::BTreeMap;
use std::fmt::Debug;
use std::hash::Hash;

use thiserror::Error;

use crate::node::{CheckedAdd, TreeNode};

/// The combine operation of a keyed rollup returned `None`, for example on overflow.
///
/// This is a type of its own rather than a [`TreeError`](crate::TreeError) variant: `TreeError` is
/// an exhaustive enum, so a new variant would break callers that match on it, and it could only
/// carry the node and the key as strings.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
#[error("Keyed rollup failed at node {node_id:?}: values for key {key:?} cannot be combined")]
#[non_exhaustive]
pub struct KeyedRollupError<ID, K> {
    /// The node whose own values or children's totals could not be combined.
    pub node_id: ID,
    /// The key whose values could not be combined.
    pub key: K,
}

/// Combines `(key, value)` pairs bottom-up and returns, for every node in `forest`, the combined
/// values of its whole subtree per key.
///
/// `pairs` yields a node's own pairs from its data; a key may repeat. `combine` merges two values
/// and returns `None` when it cannot, for example on overflow. For a single tree, pass
/// [`std::slice::from_ref`]`(&tree)`.
///
/// Every node has an entry, which is empty when its subtree has no pairs. A key that does not
/// occur in a subtree is absent from that entry, not zero. Both map levels iterate in key order.
/// Node IDs must be unique across the forest, which [`TreeNode::build_forest`] guarantees.
///
/// # Combine order
///
/// Per node and key, the accumulator is always the left operand. It starts from the node's own
/// values in iterator order, then takes each child's total in the order of
/// [`children`](TreeNode::children). An operation that is associative but not commutative
/// therefore combines values in pre-order. This is also the order of
/// [`TreeNode::checked_sum_rollup`], so both overflow on the same inputs.
///
/// # Errors
///
/// Returns [`KeyedRollupError`] for the first failure in post-order. Every intermediate result
/// must be representable, even if later values would bring the total back into range.
///
/// # Complexity
///
/// `O(N log N + (P + E) log K)` time for `N` nodes, `P` input pairs, `E` entries in the result
/// (at most `N * K`) and `K` distinct keys. Each result entry is cloned at most once. The
/// traversal is iterative, so the depth of the tree does not consume call stack.
///
/// ```
/// use arbor_tree::{FlatNode, TreeNode, keyed_rollup};
///
/// // The largest file per extension, for every directory.
/// let forest = TreeNode::build_forest(vec![
///     FlatNode { id: "root", parent_id: None, data: vec![("md", 3_u64)] },
///     FlatNode { id: "src", parent_id: Some("root"), data: vec![("rs", 20), ("rs", 50)] },
/// ])?;
/// let largest = keyed_rollup(&forest, |files| files.iter().copied(), |a, b| Some(a.max(b)))?;
/// assert_eq!(largest["root"]["rs"], 50);
/// assert_eq!(largest["src"].get("md"), None);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn keyed_rollup<'a, ID, T, K, V, I, P, C>(
    forest: &'a [TreeNode<ID, T>],
    pairs: P,
    combine: C,
) -> Result<BTreeMap<ID, BTreeMap<K, V>>, KeyedRollupError<ID, K>>
where
    ID: Clone + Ord + Hash + Debug + ToString,
    K: Clone + Ord,
    V: Clone,
    I: IntoIterator<Item = (K, V)>,
    P: Fn(&'a T) -> I,
    C: Fn(V, V) -> Option<V>,
{
    let mut totals: BTreeMap<ID, BTreeMap<K, V>> = BTreeMap::new();
    for node in forest.iter().flat_map(TreeNode::post_order_iter) {
        let own = pairs(&node.data).into_iter();
        // Post-order: every child's total is already complete.
        let from_children = node
            .children
            .iter()
            .filter_map(|child| totals.get(&child.id))
            .flatten()
            .map(|(key, value)| (key.clone(), value.clone()));
        let total =
            combine_by_key(own.chain(from_children), &combine).map_err(|key| KeyedRollupError {
                node_id: node.id.clone(),
                key,
            })?;
        totals.insert(node.id.clone(), total);
    }
    Ok(totals)
}

/// Folds `pairs` into one value per key, in iterator order. Fails with the key that `combine`
/// rejects.
fn combine_by_key<K: Ord, V>(
    pairs: impl Iterator<Item = (K, V)>,
    combine: impl Fn(V, V) -> Option<V>,
) -> Result<BTreeMap<K, V>, K> {
    let mut total = BTreeMap::new();
    for (key, value) in pairs {
        // Taking the entry out hands the accumulator to `combine` by value, without a clone.
        let (key, value) = match total.remove_entry(&key) {
            None => (key, value),
            Some((key, accumulated)) => match combine(accumulated, value) {
                Some(combined) => (key, combined),
                None => return Err(key),
            },
        };
        total.insert(key, value);
    }
    Ok(total)
}

/// [`keyed_rollup`] with checked addition: the subtree sum per node and key.
///
/// ```
/// use arbor_tree::{FlatNode, TreeNode, checked_sum_keyed_rollup};
///
/// // Bytes per extension, for every directory.
/// let forest = TreeNode::build_forest(vec![
///     FlatNode { id: "root", parent_id: None, data: vec![("md", 3_u64)] },
///     FlatNode { id: "src", parent_id: Some("root"), data: vec![("rs", 20), ("md", 4)] },
/// ])?;
/// let sizes = checked_sum_keyed_rollup(&forest, |files| files.iter().copied())?;
/// assert_eq!(sizes["root"]["md"], 7);
/// assert_eq!(sizes["src"]["md"], 4);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
///
/// Returns [`KeyedRollupError`] when a sum overflows; see [`keyed_rollup`].
pub fn checked_sum_keyed_rollup<'a, ID, T, K, V, I, P>(
    forest: &'a [TreeNode<ID, T>],
    pairs: P,
) -> Result<BTreeMap<ID, BTreeMap<K, V>>, KeyedRollupError<ID, K>>
where
    ID: Clone + Ord + Hash + Debug + ToString,
    K: Clone + Ord,
    V: Clone + CheckedAdd,
    I: IntoIterator<Item = (K, V)>,
    P: Fn(&'a T) -> I,
{
    keyed_rollup(forest, pairs, V::checked_add)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::FlatNode;
    use proptest::collection::{btree_map, vec};
    use proptest::prelude::*;
    use rstest::rstest;

    type Pairs<V> = Vec<(char, V)>;
    type Row<V> = (&'static str, Option<&'static str>, Pairs<V>);
    type Totals = Vec<(&'static str, Pairs<i64>)>;

    fn forest_of<ID, V>(
        rows: impl IntoIterator<Item = (ID, Option<ID>, Pairs<V>)>,
    ) -> Vec<TreeNode<ID, Pairs<V>>>
    where
        ID: Clone + Ord + Hash + Debug + ToString,
    {
        let flat = rows
            .into_iter()
            .map(|(id, parent_id, data)| FlatNode {
                id,
                parent_id,
                data,
            })
            .collect();
        TreeNode::build_forest(flat).unwrap()
    }

    // [AC-1] Hand-computed totals for every node, including nodes without pairs.
    #[rstest]
    #[case::empty_forest(vec![], vec![])]
    #[case::single_node(
        vec![("a", None, vec![('x', 5)])],
        vec![("a", vec![('x', 5)])]
    )]
    #[case::single_node_without_pairs(vec![("a", None, vec![])], vec![("a", vec![])])]
    #[case::repeated_key_in_one_node(
        vec![("a", None, vec![('x', 5), ('y', 1), ('x', -7)])],
        vec![("a", vec![('x', -2), ('y', 1)])]
    )]
    #[case::signed_amounts_over_several_keys(
        vec![
            ("a", None, vec![('x', 10)]),
            ("b", Some("a"), vec![('x', -4), ('y', 3)]),
            ("c", Some("b"), vec![('y', -3), ('z', 8)]),
            ("d", Some("a"), vec![('z', 1)]),
        ],
        vec![
            ("a", vec![('x', 6), ('y', 0), ('z', 9)]),
            ("b", vec![('x', -4), ('y', 0), ('z', 8)]),
            ("c", vec![('y', -3), ('z', 8)]),
            ("d", vec![('z', 1)]),
        ]
    )]
    #[case::missing_keys_pass_through_an_empty_node(
        vec![
            ("a", None, vec![]),
            ("b", Some("a"), vec![]),
            ("c", Some("b"), vec![('x', 2)]),
            ("d", Some("a"), vec![]),
        ],
        vec![("a", vec![('x', 2)]), ("b", vec![('x', 2)]), ("c", vec![('x', 2)]), ("d", vec![])]
    )]
    #[case::roots_do_not_share_totals(
        vec![
            ("r2", None, vec![('x', 1)]),
            ("r1", None, vec![('x', 100)]),
            ("c1", Some("r1"), vec![('x', 10)]),
        ],
        vec![("c1", vec![('x', 10)]), ("r1", vec![('x', 110)]), ("r2", vec![('x', 1)])]
    )]
    fn ac1_totals_for_every_node(#[case] rows: Vec<Row<i64>>, #[case] expected: Totals) {
        let totals =
            checked_sum_keyed_rollup(&forest_of(rows), |pairs| pairs.iter().copied()).unwrap();
        let listed: Totals = totals
            .into_iter()
            .map(|(id, per_key)| (id, per_key.into_iter().collect()))
            .collect();
        assert_eq!(listed, expected);
    }

    // [AC-3] Overflow is an error that names the node and the key.
    #[rstest]
    #[case::within_one_node(vec![("a", None, vec![('y', 1), ('x', 127), ('x', 1)])], "a", 'x')]
    #[case::node_plus_child(
        vec![("a", None, vec![('x', 127)]), ("b", Some("a"), vec![('x', 1)])],
        "a", 'x'
    )]
    #[case::across_children(
        vec![
            ("a", None, vec![]),
            ("b", Some("a"), vec![('y', -100)]),
            ("c", Some("a"), vec![('y', -100)]),
        ],
        "a", 'y'
    )]
    #[case::below_the_root(
        vec![
            ("a", None, vec![]),
            ("b", Some("a"), vec![('x', 100)]),
            ("c", Some("b"), vec![('x', 100)]),
        ],
        "b", 'x'
    )]
    #[case::only_an_intermediate_sum(
        vec![
            ("a", None, vec![('x', 100)]),
            ("b", Some("a"), vec![('x', 100)]),
            ("c", Some("a"), vec![('x', -100)]),
        ],
        "a", 'x'
    )]
    #[case::in_the_second_root(
        vec![("a", None, vec![('x', 127)]), ("b", None, vec![('x', 127), ('x', 127)])],
        "b", 'x'
    )]
    fn ac3_overflow_names_node_and_key(
        #[case] rows: Vec<Row<i8>>,
        #[case] node_id: &'static str,
        #[case] key: char,
    ) {
        let result = checked_sum_keyed_rollup(&forest_of(rows), |pairs| pairs.iter().copied());
        assert_eq!(result, Err(KeyedRollupError { node_id, key }));
    }

    #[rstest]
    fn error_message_names_node_and_key() {
        let error = KeyedRollupError {
            node_id: "src",
            key: ("rs", 2),
        };
        assert_eq!(
            error.to_string(),
            r#"Keyed rollup failed at node "src": values for key ("rs", 2) cannot be combined"#
        );
    }

    #[rstest]
    fn combines_own_values_first_then_children_in_order() {
        let forest = forest_of([
            ("a", None, vec![('x', "1"), ('x', "2")]),
            ("c", Some("a"), vec![('x', "3")]),
            ("d", Some("c"), vec![('x', "4")]),
            ("b", Some("a"), vec![('x', "5")]),
        ]);
        let joined = keyed_rollup(
            &forest,
            |pairs| pairs.iter().map(|(key, text)| (*key, text.to_string())),
            |left, right| Some(left + &right),
        )
        .unwrap();
        assert_eq!(joined["a"][&'x'], "12345");
        assert_eq!(joined["c"][&'x'], "34");
    }

    #[rstest]
    fn deep_trees_do_not_exhaust_the_stack() {
        const DEPTH: u32 = 100_000;
        let mut root = TreeNode {
            id: DEPTH,
            parent_id: None,
            data: (),
            depth: 0,
            children: vec![],
        };
        for id in (0..DEPTH).rev() {
            root = TreeNode {
                id,
                parent_id: None,
                data: (),
                depth: 0,
                children: vec![root],
            };
        }
        let counts =
            checked_sum_keyed_rollup(std::slice::from_ref(&root), |()| [('n', 1_u32)]).unwrap();
        assert_eq!(counts[&0][&'n'], DEPTH + 1);

        // Dropping a nested `TreeNode` recurses, so take the chain apart level by level.
        while let Some(child) = root.children.pop() {
            root = child;
        }
    }

    /// Rows for a random forest: each node picks an earlier node as its parent, or none.
    fn random_rows<V: Debug + Clone + 'static>(
        pairs: impl Strategy<Value = Pairs<V>>,
    ) -> impl Strategy<Value = Vec<(usize, Option<usize>, Pairs<V>)>> {
        vec((any::<prop::sample::Index>(), pairs), 1..40).prop_map(|nodes| {
            nodes
                .into_iter()
                .enumerate()
                .map(|(id, (pick, pairs))| (id, pick.index(id + 1).checked_sub(1), pairs))
                .collect()
        })
    }

    /// The existing single-value rollup, run for one key.
    fn single_rollup<V>(node: &TreeNode<usize, Pairs<V>>, key: char) -> Option<V>
    where
        V: Copy + CheckedAdd + std::iter::Sum,
    {
        node.checked_sum_rollup(&|pairs| {
            let own = pairs.iter().filter(|(k, _)| *k == key);
            own.map(|(_, value)| *value).sum()
        })
    }

    // [AC-1] [AC-2] Totals match a flat sum of the input and one single-value rollup per key.
    #[rstest]
    fn ac1_ac2_totals_match_flat_sums_and_single_rollups() {
        let pairs = vec((prop::char::range('a', 'd'), -1_000_i64..1_000), 0..6);
        proptest!(|(rows in random_rows(pairs))| {
            let forest = forest_of(rows.clone());
            let totals = checked_sum_keyed_rollup(&forest, |own| own.iter().copied()).unwrap();
            prop_assert_eq!(totals.len(), rows.len());

            for node in forest.iter().flat_map(TreeNode::pre_order_iter) {
                let mut flat = BTreeMap::new();
                for id in node.collect_descendant_ids() {
                    for (key, value) in &rows[id].2 {
                        *flat.entry(*key).or_insert(0) += value;
                    }
                }
                prop_assert_eq!(&totals[&node.id], &flat);
                for key in 'a'..='d' {
                    let expected = single_rollup(node, key).unwrap();
                    prop_assert_eq!(flat.get(&key).copied().unwrap_or(0), expected);
                }
            }
        });
    }

    // [AC-2] [AC-3] With values that often overflow, the keyed rollup fails exactly when a
    // single-value rollup does, and names the lowest node where that happens.
    #[rstest]
    fn ac2_ac3_overflow_matches_single_rollups() {
        let pairs = btree_map(prop::char::range('a', 'c'), any::<i8>(), 0..3)
            .prop_map(|own| own.into_iter().collect());
        proptest!(|(rows in random_rows(pairs))| {
            let forest = forest_of(rows);
            let nodes = || forest.iter().flat_map(TreeNode::pre_order_iter);
            match checked_sum_keyed_rollup(&forest, |own| own.iter().copied()) {
                Ok(totals) => for node in nodes() {
                    for key in 'a'..='c' {
                        let total = totals[&node.id].get(&key).copied().unwrap_or(0);
                        prop_assert_eq!(Some(total), single_rollup(node, key));
                    }
                },
                Err(error) => {
                    let node = nodes().find(|node| node.id == error.node_id).unwrap();
                    prop_assert_eq!(single_rollup(node, error.key), None);
                    for child in &node.children {
                        prop_assert!(single_rollup(child, error.key).is_some());
                    }
                }
            }
        });
    }
}
