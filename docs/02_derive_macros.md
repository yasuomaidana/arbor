# Derive Macros

## 1. Purpose

A caller that stores a tree in a table repeats itself: a struct, a `Hierarchy` constant with the same column names as strings, a conversion to `FlatNode`, and queries that load the rows. This document specifies two derives that produce these from the struct, in the style of Diesel's own derives.

**Status:** implemented since version 0.2.0.

## 2. Requirements

| ID | Crate | Requirement |
|---|---|---|
| `DERIVE-1` | `arbor-diesel` | Publishable on crates.io, with libSQL still supported in the repository |
| `DERIVE-2` | `arbor-tree`, `arbor-derive` | `ArborNode`: struct to `FlatNode` and to a forest |
| `DERIVE-3` | `arbor-diesel`, `arbor-derive` | `ArborTable`: hierarchies and recursive queries from the struct's Diesel schema |
| `DERIVE-4` | `arbor-diesel` | Persistence: load whole rows, and move a node without creating a cycle |

## 3. Specifications

### DERIVE-1: Publishable `arbor-diesel`

The `libsql` feature needs a git fork, and crates.io takes no git dependencies. The feature stays in the repository, marked with `publish:skip`, and `scripts/publish.sh` leaves the marked parts out of the packages. The queries are generic over `RecursiveBackend`, which the fork implements itself, so users of the crates.io release add the fork to their own manifest. Remove the marks when a `diesel-libsql` release has `cte-ext`.

### DERIVE-2: `ArborNode`

```rust,ignore
#[derive(ArborNode)]
struct Category { id: String, #[arbor(parent)] parent_id: Option<String>, name: String }
```

- The id is the field marked `#[arbor(id)]`, else the field named `id`. The parent is the field marked `#[arbor(parent)]`, else the field named `parent_id`; its type is `Option` of the id type.
- Acceptance: a missing id or parent, a field marked twice, an unknown option, an enum and a tuple struct are compile errors that point at the cause.

### DERIVE-3: `ArborTable`

```rust,ignore
#[derive(Queryable, Selectable, ArborNode, ArborTable)]
#[diesel(table_name = crate::schema::category_nodes)]
#[arbor(live_when_null = deleted_at, max_depth = 32)]
#[arbor(hierarchy(CATALOG, scoped(domain = "catalog")))]
struct Category { /* ... */ }
```

- Struct options: `live_when_null = column`, `active_when_true = column`, `scoped(column = "value")`, `scope_key_or_global(column)` or `(column = "value")`, `max_depth = n`, `max_breadth = n`. They form the default hierarchy.
- `hierarchy(NAME, options...)` is repeatable. Each adds the constant `NAME`, which starts from the struct options and applies its own.
- Column names and the SQL type of the key come from the Diesel schema, so a wrong column does not compile. The parent column must be the nullable form of the id column.
- Acceptance: the rows equal those of the hand-written `Hierarchy` on SQLite, libSQL and PostgreSQL.

### DERIVE-4: Persistence

| Function | Result |
|---|---|
| `load_subtree(conn, id)` | The node and its descendants as structs, by depth |
| `load_ancestors(conn, id)` | The node and its ancestors as structs, from the node to the root |
| `load_tree(conn, id)` | The subtree as nested structs (`Tree<T>`); `None` when the node is not visible |
| `load_forest(conn)` | Every tree of the hierarchy, from the visible nodes without a parent |
| `reparent(conn, id, new_parent)` | Moves the node in one transaction |

- [Loading Trees](03_loading_trees.md) shows them in use, starting from a search.
- Each load is one query, so its rows come from one snapshot.
- A tree deeper than `max_depth` is an error, not a shorter result.
- The cycle check of `reparent` ignores the soft-delete, active and scope-key filters and `max_breadth`: a hidden row is still part of the parent chain. It keeps `scoped`, which tells trees in one table apart.
- `reparent` rejects a node or new parent that the filters hide.
- Concurrent moves must not form a cycle together. SQLite and libSQL let one transaction write at a time. On PostgreSQL, `reparent` first takes a transaction-level advisory lock keyed by the table name, so it reads after the previous move has finished. Moves in other tables do not wait.
- `REPEATABLE READ` keeps reading from its first snapshot, so the lock cannot help there and `reparent` returns an error. `READ COMMITTED` and `SERIALIZABLE` work.
- An `UPDATE` of the parent column outside `reparent` bypasses the lock.
- The lock needs the `postgres` feature of `arbor-diesel`; without it the crate cannot recognise the backend.

## 4. Decisions

- A Diesel struct maps one row, which holds only the parent's id, so a row struct cannot contain its parent or children. `Tree<T>` adds the nesting: it holds `children` and reads the fields of `T` directly.
- Logic lives in traits and functions; the derives only emit short impls. The `Hierarchy` builder stays.
- A `macro_rules!` table definition was rejected because it would repeat Diesel's `table!`.
- Inserts and deletes stay with Diesel.
