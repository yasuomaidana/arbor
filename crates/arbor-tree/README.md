# arbor-tree

Database-free acyclic trees and forest algorithms for Rust. `arbor-tree` operates on any adjacency-list hierarchy (`id` plus nullable `parent_id`): category taxonomies, file trees, org charts, and component trees.

## Capabilities

| Area | API | Feature |
|---|---|---|
| **Forests** | `FlatNode`, `TreeNode`, `TreeNode::build_forest` (rejects self-parents, missing parents, and cycles), `find_node`, `collect_descendant_ids`, `path_to` | always |
| **Iterators** | `PreOrderIter` (`pre_order_iter`), `PostOrderIter` (`post_order_iter`) | always |
| **Cycle guard** | `would_create_cycle(pairs, node_id, new_parent_id)` before a re-parenting mutation | always |
| **Rollups** | `rollup` (generic bottom-up fold), `sum_rollup` (generic over `Add + Sum`), `checked_sum_rollup` (generic over `CheckedAdd`, returns `None` on overflow) | always |
| **Keyed rollups** | `keyed_rollup(forest, pairs, combine)` and `checked_sum_keyed_rollup(forest, pairs)`: subtree totals per node and per key (`KeyedRollupError` names the node and key on overflow) | always |
| **Inheritance & Precedence** | `inherit_by(forest, attrs)` and `resolve_by_rank(candidates)` (`RankedCandidate`) | always |
| **Your own structs** | `ArborNode`: `build_forest` gives a `Tree<YourStruct>`, whose nodes read your fields directly and hold `children` | always; `#[derive(ArborNode)]` with `derive` |
| **TypeScript bindings** | `ts-rs` derives on `FlatNode`, `TreeNode`, and `TreeError` | `to-typescript` |

## Your Own Structs

With the `derive` feature a struct becomes a node; its fields stay available in every rollup:

```rust
use arbor_tree::ArborNode;

#[derive(ArborNode)]
struct Folder { id: u32, parent_id: Option<u32>, bytes: u64 }

let forest = Folder::build_forest([
    Folder { id: 1, parent_id: None, bytes: 10 },
    Folder { id: 2, parent_id: Some(1), bytes: 32 },
])?;
assert_eq!(forest[0].checked_sum_rollup(&|folder| folder.bytes), Some(42));
# Ok::<(), arbor_tree::TreeError>(())
```

## Quick Example

```rust
use arbor_tree::{FlatNode, TreeNode, checked_sum_keyed_rollup, would_create_cycle};

let flat = vec![
    FlatNode { id: "root", parent_id: None, data: 10_i64 },
    FlatNode { id: "child_a", parent_id: Some("root"), data: 25_i64 },
    FlatNode { id: "child_b", parent_id: Some("root"), data: 15_i64 },
];

let forest = TreeNode::build_forest(flat)?;
assert_eq!(forest[0].sum_rollup(&|v| *v), 50);
assert_eq!(forest[0].checked_sum_rollup(&|v| *v), Some(50));

// Totals per node and per key, here split into even and odd values.
let by_parity = checked_sum_keyed_rollup(&forest, |v| [(v % 2 == 0, *v)])?;
assert_eq!(by_parity["root"][&true], 10);
assert_eq!(by_parity["root"][&false], 40);

let pairs = vec![("root", None), ("child_a", Some("root"))];
assert!(would_create_cycle(&pairs, &"root", &Some("child_a")));
# Ok::<(), Box<dyn std::error::Error>>(())
```
