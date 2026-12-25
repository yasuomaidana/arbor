# arbor-derive

Derive macros for [`arbor-tree`](https://crates.io/crates/arbor-tree) and [`arbor-diesel`](https://crates.io/crates/arbor-diesel). Do not depend on this crate directly: enable the `derive` feature of those crates, which re-export each macro next to the trait it implements.

| Derive | Implements | Enable with |
|---|---|---|
| `ArborNode` | `arbor_tree::ArborNode`: the struct's id and parent, and forests of the struct | `arbor-tree/derive` |
| `ArborTable` | `arbor_diesel::ArborTable`: typed hierarchies and recursive queries from the Diesel schema | `arbor-diesel/derive` |

```rust,ignore
use arbor_tree::ArborNode;

#[derive(ArborNode)]
struct Category {
    id: String,
    #[arbor(parent)]
    parent_category: Option<String>,
    name: String,
}

let forest = Category::build_forest(categories)?;
```

## Field attributes

| Attribute | Meaning | Default |
|---|---|---|
| `#[arbor(id)]` | The field that identifies the node | the field named `id` |
| `#[arbor(parent)]` | The field with the parent's id, an `Option` of the id type | the field named `parent_id` |

## Struct attributes

| Attribute | Meaning | Default |
|---|---|---|
| `#[arbor(tree_crate = path)]` | Where the generated code finds `arbor-tree` | `::arbor_tree` |
| `#[arbor(diesel_crate = path)]` | Where the generated code finds `arbor-diesel` | `::arbor_diesel` |

`ArborTable` also reads `#[diesel(table_name = ...)]` and `#[diesel(column_name = ...)]`, and these options:

| Option | Meaning |
|---|---|
| `live_when_null = column` | Skip rows where the column is set (soft deletes) |
| `active_when_true = column` | Skip rows where the column is not true |
| `scoped(column = "value")` | Only rows with this value, for several trees in one table |
| `scope_key_or_global(column)` | Only shared rows (the column is null) |
| `scope_key_or_global(column = "value")` | Shared rows and rows with this value |
| `max_depth = n`, `max_breadth = n` | Limits of the recursion |
| `hierarchy(NAME, options...)` | Adds the constant `NAME`: the struct's options plus these. Repeatable |
| `table_sql_name = "name"` | Required when the table's `table!` uses `#[sql_name = "..."]` |

Clippy may report `duplicated_attributes` when two hierarchies repeat an option with the same value. Repeating it is correct: add `#[allow(clippy::duplicated_attributes)]` to the struct.
