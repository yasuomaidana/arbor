# arbor-diesel

Typed `WITH RECURSIVE` descendant and ancestor traversals for adjacency-list hierarchies on [Diesel](https://diesel.rs), built on [`arbor-tree`](https://crates.io/crates/arbor-tree) and [`diesel-cte-ext`](https://crates.io/crates/diesel-cte-ext).

## Features

| Feature | Backend | Description |
|---|---|---|
| `derive` | any | `#[derive(ArborTable)]`; also enables `arbor-tree/derive` |
| `sqlite` | `diesel::sqlite::Sqlite` | Recursive CTE traversal on SQLite connections |
| `postgres` | `diesel::pg::Pg` | Recursive CTE traversal on PostgreSQL connections |

### libSQL

The traversals work on every backend that implements `diesel_cte_ext::RecursiveBackend`, libSQL included. Its `diesel-libsql` crate only has that support in a git fork (upstream PRs `yackey-labs/diesel-libsql#5` and `#6`), and crates.io takes no git dependencies. So:

- **From git**, enable the `libsql` feature of `arbor-diesel`, which adds and re-exports the fork.
- **From crates.io**, that feature does not exist. Add the fork to your own manifest. Version 0.2, for Diesel 2.3, needs this tag:

```toml
diesel-libsql = { git = "https://github.com/yasuomaidana/diesel-libsql", tag = "v0.1.5-fork.1", features = ["cte-ext"] }
```

The fork for Diesel 2.4 is the tag `v0.3.0-fork.1`.

## Quick Example

```toml
[dependencies]
arbor-tree = { git = "https://github.com/yasuomaidana/arbor", tag = "v0.3.0", features = ["derive"] }
arbor-diesel = { git = "https://github.com/yasuomaidana/arbor", tag = "v0.3.0", features = ["derive", "sqlite"] }
```

Version 0.3 needs Diesel 2.4 and is available from git only, until `diesel-cte-ext` 0.4 is on crates.io. For Diesel 2.3, use version `0.2` from crates.io.

```rust
use arbor_diesel::ArborTable;
use arbor_tree::{ArborNode, Tree};
use diesel::prelude::*;

diesel::table! {
    category_nodes (id) {
        id -> Text,
        parent_id -> Nullable<Text>,
        domain -> Text,
        name -> Text,
        items -> BigInt,
        deleted_at -> Nullable<Text>,
    }
}

#[derive(Queryable, Selectable, ArborNode, ArborTable)]
#[diesel(table_name = category_nodes)]
#[arbor(live_when_null = deleted_at, max_depth = 32)]
#[arbor(hierarchy(CATALOG, scoped(domain = "catalog")))]
struct Category {
    id: String,
    parent_id: Option<String>,
    name: String,
    items: i64,
}

// `Tree<Category>` reads the struct's fields directly and holds the nested trees in `children`.
fn print(tree: &Tree<Category>) {
    println!("{}{}: {} items", "  ".repeat(tree.depth), tree.name, tree.items);
    tree.children.iter().for_each(print);
}

fn reorganise(conn: &mut SqliteConnection) -> Result<(), arbor_diesel::PersistError> {
    // Search with Diesel, then load the nested tree with one recursive query.
    let found = category_nodes::table
        .filter(category_nodes::domain.eq("catalog"))
        .filter(category_nodes::name.eq("Electronics"))
        .select(category_nodes::id)
        .first::<String>(conn)
        .optional()?;
    if let Some(id) = found
        && let Some(tree) = Category::CATALOG.load_tree(conn, id)?
    {
        print(&tree);
        println!("total: {:?}", tree.checked_sum_rollup(&|c| c.items));
    }

    // Or load every tree.
    Category::CATALOG.load_forest(conn)?.iter().for_each(print);

    // Rejected if `laptops` is above `computers`, also when another move runs at the same time.
    Category::CATALOG.reparent(conn, "laptops".to_string(), Some("computers".to_string()))
}
```

| Function | Result |
|---|---|
| `load_subtree(conn, id)` | The node and its descendants as structs, by depth |
| `load_ancestors(conn, id)` | The node and its ancestors as structs, from the node to the root |
| `load_tree(conn, id)` | The node with its subtree nested in it, as `Option<Tree<T>>` |
| `load_forest(conn)` | Every tree of the hierarchy, as `Vec<Tree<T>>` |
| `reparent(conn, id, new_parent)` | Moves the node in one transaction, or reports the cycle |
| `descendants::<DB>(id)`, `ancestors::<DB>(id)` | The query for `(id, parent_id, depth)` rows |

[Loading Trees](https://github.com/yasuomaidana/arbor/blob/main/docs/03_loading_trees.md) is a complete program: search by name, breadcrumbs, filtered trees and several matches.

The functions exist on the struct for its default hierarchy, and on each named one such as `Category::CATALOG`. The [`arbor-derive`](https://crates.io/crates/arbor-derive) README lists the attributes.

## Without Macros

```rust,ignore
use arbor_diesel::sql::{Hierarchy, creates_cycle, reached_depth_limit};
use diesel::RunQueryDsl;
use diesel::sql_types::Text;

const CATALOG_NODES: Hierarchy = Hierarchy::new("category_nodes", "id", "parent_id")
    .scoped("domain", "catalog")
    .scope_key_or_global("scope_key", Some("org_a"))
    .active_when_true("is_active")
    .live_when_null("deleted_at");

let subtree: Vec<(String, Option<String>, i32)> = CATALOG_NODES
    .descendants::<diesel::sqlite::Sqlite, Text, _>("electronics".to_string())
    .load(&mut conn)?;

let ancestors: Vec<(String, Option<String>, i32)> = CATALOG_NODES
    .ancestors::<diesel::sqlite::Sqlite, Text, _>("ultrabooks".to_string())
    .load(&mut conn)?;

assert!(!creates_cycle(&"engineering".to_string(), &ancestors));
assert!(!reached_depth_limit(&CATALOG_NODES, &subtree));
```

## Safety & Execution Guarantees

1. **Injection-safe.** Table and column names are `&'static str` constants emitted through the backend's identifier quoting. Start IDs, discriminator values, and scope keys are bound parameters.
2. **Bounded termination.** Every traversal stops at `max_depth` (default `64`), preventing infinite recursion on cyclic data. `reached_depth_limit` detects when a result set reached the configured depth ceiling.
3. **No partial trees.** The `load_*` functions fail with `PersistError::DepthLimit` when a tree is deeper than `max_depth`.
4. **Safe moves.** The cycle check of `reparent` follows stored parents through soft-deleted, inactive and out-of-scope-key rows. Concurrent moves cannot form a cycle together: on PostgreSQL (enable the `postgres` feature of this crate), moves within one table wait for each other, and a `REPEATABLE READ` transaction gets an error because it could not see the other move. An `UPDATE` of the parent column outside `reparent` is not covered.
5. **Prepared-statement cache isolation.** Because the generated SQL depends on the runtime `Hierarchy` descriptor, traversal query fragments opt out of Diesel's type-keyed prepared-statement cache so queries across different tables or filters never collide.
6. **One SQLite flavor per process.** Plain `diesel::sqlite` and `diesel_libsql` resolve to the same `sqlite3_*` symbols; run their integration tests in separate binaries.
