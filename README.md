# arbor

Generic, application-agnostic acyclic trees and typed recursive-CTE SQL traversals for Rust.

`arbor` works on any adjacency-list hierarchy (a node `id` plus a nullable `parent_id`): category taxonomies, file and directory trees, organizational charts, and nested component hierarchies.

## Crates

| Crate | Description | Dependencies |
|---|---|---|
| [`arbor-tree`](crates/arbor-tree) | Database-free in-memory forests (`FlatNode`, `TreeNode`), cycle guards (`would_create_cycle`), pre/post-order iterators, generic bottom-up rollups (`rollup`, `sum_rollup`, `checked_sum_rollup`), rollups per node and key (`keyed_rollup`), downward attribute inheritance (`inherit_by`), multi-axis rank resolution (`resolve_by_rank`), and trees of your own structs (`ArborNode`, `Tree<T>`). | `serde`, `thiserror`, optional `ts-rs` |
| [`arbor-derive`](crates/arbor-derive) | The derive macros behind the `derive` features. Use it through `arbor-tree` and `arbor-diesel`. | `syn`, `quote`, `proc-macro2` |
| [`arbor-diesel`](crates/arbor-diesel) | Typed `WITH RECURSIVE` descendant and ancestor traversals (`Hierarchy`, `ArborTable`), loading of whole rows and safe moves on Diesel, built on `diesel-cte-ext`. | `arbor-tree`, `diesel`, `diesel-cte-ext` |

## Feature Table

| Crate | Feature | Default | What it enables |
|---|---|---|---|
| `arbor-tree` | `derive` | No | `#[derive(ArborNode)]` |
| `arbor-tree` | `to-typescript` | No | `ts-rs` TypeScript type export derives on `FlatNode`, `TreeNode`, and `TreeError` |
| `arbor-diesel` | `derive` | No | `#[derive(ArborTable)]`; also enables `arbor-tree/derive` |
| `arbor-diesel` | `sqlite` | No | Recursive CTE execution on `diesel::sqlite::Sqlite` |
| `arbor-diesel` | `postgres` | No | Recursive CTE execution on `diesel::pg::Pg` |
| `arbor-diesel` | `libsql` | No | Recursive CTE execution on `diesel_libsql::LibSql`. Only from git: crates.io releases leave it out |

## Quick Start

### Derive it from your structs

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

[Loading Trees](docs/03_loading_trees.md) shows breadcrumbs, filtered trees and what to do with several matches. A column that is not in the Diesel schema does not compile. [`arbor-derive`](crates/arbor-derive) lists every option. Without a database, `#[derive(ArborNode)]` alone gives a struct `build_forest`.

### In-memory trees (`arbor-tree`)

```rust
use arbor_tree::{FlatNode, TreeNode, inherit_by, would_create_cycle};

let flat_nodes = vec![
    FlatNode { id: "root", parent_id: None, data: 100_u64 },
    FlatNode { id: "docs", parent_id: Some("root"), data: 250_u64 },
    FlatNode { id: "readme", parent_id: Some("docs"), data: 50_u64 },
];

let forest = TreeNode::build_forest(flat_nodes)?;
assert_eq!(forest[0].checked_sum_rollup(&|size| *size), Some(400));
assert_eq!(forest[0].path_to(&"readme"), Some(vec!["root", "docs", "readme"]));

let pairs = vec![("root", None), ("docs", Some("root")), ("readme", Some("docs"))];
assert!(would_create_cycle(&pairs, &"root", &Some("readme")));
# Ok::<(), arbor_tree::TreeError>(())
```

### Hand-written hierarchies (`arbor-diesel`)

```rust,ignore
use arbor_diesel::sql::{Hierarchy, creates_cycle, reached_depth_limit};
use diesel::RunQueryDsl;
use diesel::sql_types::Text;

const CATEGORIES: Hierarchy = Hierarchy::new("category_nodes", "id", "parent_id")
    .scoped("domain", "catalog")
    .scope_key_or_global("scope_key", Some("scope_a"))
    .active_when_true("is_active")
    .live_when_null("deleted_at");

let subtree: Vec<(String, Option<String>, i32)> = CATEGORIES
    .descendants::<diesel::sqlite::Sqlite, Text, _>("electronics".to_string())
    .load(&mut conn)?;

let ancestors: Vec<(String, Option<String>, i32)> = CATEGORIES
    .ancestors::<diesel::sqlite::Sqlite, Text, _>("all_in_one".to_string())
    .load(&mut conn)?;

assert!(!creates_cycle(&"engineering".to_string(), &ancestors));
assert!(!reached_depth_limit(&CATEGORIES, &subtree));
```

## Implemented vs planned

| Capability | Status | Notes |
|---|---|---|
| Derive macros (`ArborNode`, `ArborTable`) | **Implemented** | Typed hierarchies from the Diesel schema; several per table |
| Nested trees of your structs (`load_tree`, `load_forest`) and lists (`load_subtree`, `load_ancestors`) | **Implemented** | One query; an error instead of a truncated tree |
| Moving a node (`reparent`) | **Implemented** | One transaction with a cycle check, safe with concurrent moves |
| Adjacency-list forest construction & cycle detection (`FlatNode`, `TreeNode::build_forest`) | **Implemented** | Rejects self-parents, missing parents, and attached or detached cycles |
| Pre-order & post-order pull iterators (`PreOrderIter`, `PostOrderIter`) | **Implemented** | Zero-allocation borrowing iterators |
| Re-parenting cycle guard (`would_create_cycle`, `creates_cycle`) | **Implemented** | Available both in memory and over SQL ancestor query results |
| Generic bottom-up rollups (`rollup`, `sum_rollup`, `checked_sum_rollup`) | **Implemented** | Generic over numeric types (`Add + Sum` and `CheckedAdd`) |
| Keyed rollups (`keyed_rollup`, `checked_sum_keyed_rollup`) | **Implemented** | Totals per node and per key in one pass, with a caller-supplied checked combine operation |
| Downward attribute inheritance & multi-axis precedence (`inherit_by`, `resolve_by_rank`) | **Implemented** | Deterministic resolution by `(axis_rank ASC, depth ASC, specificity DESC)` |
| Typed `WITH RECURSIVE` SQL traversals (`Hierarchy::descendants`, `Hierarchy::ancestors`) | **Implemented** | Supports discriminator scope, scope key or global visibility, active flag, soft-delete, max depth, and max breadth |
| SQLite & libSQL recursive CTE integration tests | **Implemented** | Tested in isolated binaries (`sql_sqlite`, `sql_libsql`) |
| PostgreSQL recursive CTE support | **Implemented** | Integration-tested (`sql_postgres`) |
| `libsql` feature on crates.io | **Planned** | Waiting for a `diesel-libsql` release with `cte-ext`. Until then use the feature from git, or add the fork to your own manifest |

## Documentation

- [Architecture & Design Overview](docs/00_overview.md)
- [Loading Trees from a Database](docs/03_loading_trees.md): search by name, breadcrumbs, filtered trees
- [Recursive CTE Traversals](docs/cte_hierarchies.md)
- [Derive Macros](docs/02_derive_macros.md)
- [Forest Rollups and Attribute Inheritance](docs/tree_aggregation.md)
- [Rollup Extensions](docs/01_rollup_extensions.md): keyed rollups, and the draft for effective-dated membership

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.
