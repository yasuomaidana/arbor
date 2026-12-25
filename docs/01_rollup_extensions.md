# Roll-up Extensions

## 1. Purpose

This document specifies two additions to `arbor-tree` for callers that aggregate values over hierarchies: roll-ups keyed by several dimensions at once, and tree membership that changes over time. `ROLL-1` is implemented; `ROLL-2` and `ROLL-3` are drafts.

## 2. Assessment Before These Extensions

1. Bottom-up roll-ups aggregate one value per node. A consumer that needs totals per node *and* per one or more independent keys (for example per category and per time bucket) must run one roll-up per key combination. `ROLL-1` removes this limit.
2. A node has one parent. Moving a node rewrites the tree, so a report "as of" an earlier date cannot be produced from the same forest.

## 3. Requirements

| ID | Priority | Crate | Status | Requirement |
|---|---|---|---|---|
| `ROLL-1` | medium | `arbor-tree` | implemented | Keyed roll-up: aggregate `(key, value)` pairs bottom-up, producing per node a map from key to aggregate |
| `ROLL-2` | medium | `arbor-tree` | draft | Effective-dated parent links and `forest_as_of(date)` |
| `ROLL-3` | low | `arbor-diesel` | draft | Recursive query variant filtering links by an effective date |

## 4. Specifications

### ROLL-1: Keyed roll-up

**Status:** implemented in `arbor-tree` (module `keyed`) since version 0.1.1.

**Request:** A roll-up taking, per node, an iterator of `(K, V)` where `K: Ord` and `V` is combined by a caller-supplied checked operation, returning for each node the combined values of its subtree per key.

**Acceptance criteria:**
- For each key, the root's value equals the combination of all values for that key in the tree.
- Results equal those of running the existing single-value roll-up once per key.
- Overflow in the combine operation is returned as an error, not a panic.

**API:**

| Item | Purpose |
|---|---|
| `keyed_rollup(&forest, pairs, combine)` | `pairs: Fn(&T) -> impl IntoIterator<Item = (K, V)>`, `combine: Fn(V, V) -> Option<V>`; returns `Result<BTreeMap<ID, BTreeMap<K, V>>, KeyedRollupError<ID, K>>` |
| `checked_sum_keyed_rollup(&forest, pairs)` | The same with `CheckedAdd::checked_add` as the combine operation |
| `KeyedRollupError { node_id, key }` | The first node, in post-order, and the key where `combine` returned `None` |

**Decisions:**
- Every node has an entry. It is empty when the subtree has no pairs, and a key that does not occur in the subtree is absent instead of zero, because a generic `V` has no zero.
- Combine order per node and key: the node's own values in iterator order, then each child's total in child order, with the accumulator on the left. `checked_sum_rollup` uses the same order, so both overflow on the same inputs. An intermediate overflow is an error even if later values would bring the total back into range.
- `KeyedRollupError` is a separate type. `TreeError` is not `#[non_exhaustive]`, so a new variant would be a breaking change.
- The traversal is iterative, so tree depth does not consume call stack. Time is `O(N log N + (P + E) log K)` for `N` nodes, `P` input pairs, `E` result entries and `K` distinct keys.

### ROLL-2: Effective-dated membership

**Request:** Parent links carry `valid_from` and optional `valid_to`. `forest_as_of(date)` returns the tree valid on that date. Overlapping links for one child are rejected; so is a link set that forms a cycle on any date.

**Acceptance criteria:**
- Building as-of two dates on either side of a move yields the two expected trees.
- Overlap and cycle errors name the offending node.
- A forest with no dated links behaves exactly as today.

### ROLL-3: Dated recursive query

**Request:** The descendant and ancestor queries accept an optional date bound applied to link validity columns, on all three backends.

**Acceptance criteria:** results equal `forest_as_of` on the same data for SQLite, PostgreSQL, and libSQL.
