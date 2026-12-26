# Loading Trees from a Database

How to find a node and load its tree with `arbor-diesel`. The program below runs as a documentation test on SQLite.

## 1. Choose a function

| You want | Use |
|---|---|
| One node with everything below it, nested | `load_tree(conn, id)` |
| Every tree of the hierarchy, nested | `load_forest(conn)` |
| The path from a node up to its root | `load_ancestors(conn, id)` |
| A node and its descendants as a flat list | `load_subtree(conn, id)` |
| To find the starting node by name or any other column | A normal Diesel query for its id, then one of the above |
| Only the branches that contain a match | `load_forest(conn)`, then prune in memory |

A search and a load are separate on purpose: Diesel already searches well, and the loader only needs an id.

## 2. Complete example

```rust
use arbor_diesel::{ArborTable, PersistError};
use arbor_tree::{ArborNode, Tree};
use diesel::connection::SimpleConnection;
use diesel::prelude::*;

diesel::table! {
    categories (id) {
        id -> Integer,
        parent_id -> Nullable<Integer>,
        name -> Text,
        deleted_at -> Nullable<Text>,
    }
}

#[derive(Queryable, Selectable, ArborNode, ArborTable)]
#[diesel(table_name = categories)]
#[arbor(live_when_null = deleted_at)]
struct Category {
    id: i32,
    parent_id: Option<i32>,
    name: String,
}

/// Finds a category by its exact name and loads its tree.
fn tree_named(
    conn: &mut SqliteConnection,
    name: &str,
) -> Result<Option<Tree<Category>>, PersistError> {
    let id = categories::table
        .filter(categories::name.eq(name))
        .filter(categories::deleted_at.is_null())
        .order(categories::id)
        .select(categories::id)
        .first::<i32>(conn)
        .optional()?;
    match id {
        Some(id) => Category::load_tree(conn, id),
        None => Ok(None),
    }
}

/// `["Electronics", "Computers", "Laptops"]` for the category `Laptops`.
fn breadcrumb(conn: &mut SqliteConnection, id: i32) -> Result<Vec<String>, PersistError> {
    let path = Category::load_ancestors(conn, id)?;
    Ok(path.into_iter().rev().map(|category| category.name).collect())
}

/// Keeps the matching categories and the branches that lead to them.
fn keep_matches(tree: &mut Tree<Category>, text: &str) -> bool {
    tree.children.retain_mut(|child| keep_matches(child, text));
    tree.name.contains(text) || !tree.children.is_empty()
}

/// One line per category, indented by its depth.
fn outline(tree: &Tree<Category>) -> String {
    tree.pre_order_iter()
        .map(|node| format!("{}{}\n", "  ".repeat(node.depth), node.name))
        .collect()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut conn = SqliteConnection::establish(":memory:")?;
    conn.batch_execute(
        "CREATE TABLE categories (
             id INTEGER PRIMARY KEY, parent_id INTEGER, name TEXT NOT NULL, deleted_at TEXT);
         INSERT INTO categories (id, parent_id, name) VALUES
             (1, NULL, 'Electronics'), (2, 1, 'Computers'), (3, 2, 'Laptops'),
             (4, 1, 'Phones'), (5, NULL, 'Books');",
    )?;

    // Search by name, then load the nested tree.
    let computers = tree_named(&mut conn, "Computers")?.expect("in the table");
    assert_eq!(outline(&computers), "Computers\n  Laptops\n");
    assert_eq!(computers.children[0].name, "Laptops");
    assert!(tree_named(&mut conn, "Garden")?.is_none());

    // The path above a node.
    assert_eq!(breadcrumb(&mut conn, 3)?, ["Electronics", "Computers", "Laptops"]);

    // Every tree, and a search inside trees that are already loaded.
    let mut forest = Category::load_forest(&mut conn)?;
    assert_eq!(forest.len(), 2);
    let phones = forest[0].pre_order_iter().find(|node| node.name == "Phones");
    assert_eq!(phones.map(|node| node.id), Some(4));

    // Only the branches that contain a match, as in a filtered tree view.
    forest.retain_mut(|tree| keep_matches(tree, "Lap"));
    assert_eq!(outline(&forest[0]), "Electronics\n  Computers\n    Laptops\n");
    assert_eq!(forest.len(), 1);
    Ok(())
}
```

## 3. What to expect

- **Repeat the filters in your search.** The loader applies the hierarchy's filters (here `deleted_at`), but your own search does not. If the search finds a hidden node, `load_tree` returns `None`.
- **Named hierarchies** have the same functions: `Category::CATALOG.load_tree(conn, id)`. Search in the same scope, for example with `domain = "catalog"`.
- **Several matches:** `load_tree` runs one query per call, and a match below another match is loaded twice. For more than a few matches, load the forest once and prune it.
- **The loaded node is a root:** its `depth` is 0 and its `parent_id` is `None`, even when the table has a parent for it. `tree.data.parent_id` keeps the stored value.
- **Depth limit:** a tree deeper than `max_depth` (64 by default) is a `PersistError::DepthLimit`, never a shorter tree.
- **`load_forest` starts at the visible nodes without a parent**, so it leaves out nodes below a hidden parent.
- **Order:** siblings come by id. Sort `children` yourself for another order.

To move a node, use `reparent`: see [Derive Macros](02_derive_macros.md). For totals over a loaded tree, see [Forest Rollups](tree_aggregation.md).
