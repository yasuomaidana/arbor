# Roll-up Extensions

## 1. Purpose

This document specifies two additions to `arbor-tree` for callers that aggregate values over hierarchies: roll-ups keyed by several dimensions at once, and tree membership that changes over time. No tickets exist yet.

## 2. Assessment of the Current Implementation

1. Bottom-up roll-ups aggregate one value per node. A consumer that needs totals per node *and* per one or more independent keys (for example per category and per time bucket) must run one roll-up per key combination.
2. A node has one parent. Moving a node rewrites the tree, so a report "as of" an earlier date cannot be produced from the same forest.

## 3. Requirements

| ID | Priority | Crate | Requirement |
|---|---|---|---|
| `ROLL-1` | medium | `arbor-tree` | Keyed roll-up: aggregate `(key, value)` pairs bottom-up, producing per node a map from key to aggregate |
| `ROLL-2` | medium | `arbor-tree` | Effective-dated parent links and `forest_as_of(date)` |
| `ROLL-3` | low | `arbor-diesel` | Recursive query variant filtering links by an effective date |

## 4. Specifications

### ROLL-1: Keyed roll-up

**Request:** A roll-up taking, per node, an iterator of `(K, V)` where `K: Ord` and `V` is combined by a caller-supplied checked operation, returning for each node the combined values of its subtree per key.

**Acceptance criteria:**
- For each key, the root's value equals the combination of all leaves' values for that key.
- Results equal those of running the existing single-value roll-up once per key.
- Overflow in the combine operation is returned as an error, not a panic.

### ROLL-2: Effective-dated membership

**Request:** Parent links carry `valid_from` and optional `valid_to`. `forest_as_of(date)` returns the tree valid on that date. Overlapping links for one child are rejected; so is a link set that forms a cycle on any date.

**Acceptance criteria:**
- Building as-of two dates on either side of a move yields the two expected trees.
- Overlap and cycle errors name the offending node.
- A forest with no dated links behaves exactly as today.

### ROLL-3: Dated recursive query

**Request:** The descendant and ancestor queries accept an optional date bound applied to link validity columns, on all three backends.

**Acceptance criteria:** results equal `forest_as_of` on the same data for SQLite, PostgreSQL, and libSQL.
