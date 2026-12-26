# arbor-derive

Derive macros for [`arbor-tree`](https://crates.io/crates/arbor-tree). Do not depend on this crate directly: enable the `derive` feature of `arbor-tree`, which re-exports the macro next to the trait it implements.

| Derive | Implements | Enable with |
|---|---|---|
| `ArborNode` | `arbor_tree::ArborNode`: the struct's id and parent, and forests of the struct | `arbor-tree/derive` |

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
