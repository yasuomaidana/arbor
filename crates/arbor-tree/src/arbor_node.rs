//! Lets a caller's own struct act as a tree node.

use std::fmt::Debug;
use std::hash::Hash;

use crate::error::TreeError;
use crate::node::{FlatNode, TreeNode};

/// A tree of the caller's own struct: a [`TreeNode`] whose id type comes from `T`.
///
/// The struct's fields are read directly, and `children` holds the nested trees:
///
/// ```
/// # #[cfg(feature = "derive")] {
/// use arbor_tree::{ArborNode, Tree};
///
/// #[derive(ArborNode)]
/// struct Folder { id: u32, parent_id: Option<u32>, name: &'static str }
///
/// fn outline(tree: &Tree<Folder>) -> String {
///     let inner: Vec<String> = tree.children.iter().map(outline).collect();
///     format!("{}({})", tree.name, inner.join(" "))
/// }
///
/// let forest = Folder::build_forest([
///     Folder { id: 1, parent_id: None, name: "home" },
///     Folder { id: 2, parent_id: Some(1), name: "docs" },
/// ]).unwrap();
/// assert_eq!(outline(&forest[0]), "home(docs())");
/// # }
/// ```
pub type Tree<T> = TreeNode<<T as ArborNode>::Id, T>;

/// A type that knows its own id and its parent's id.
///
/// With the `derive` feature, `#[derive(ArborNode)]` implements it:
///
/// ```
/// # #[cfg(feature = "derive")] {
/// use arbor_tree::ArborNode;
///
/// #[derive(ArborNode)]
/// struct Folder {
///     id: u32,
///     #[arbor(parent)]
///     inside: Option<u32>,
///     bytes: u64,
/// }
///
/// let folders = vec![
///     Folder { id: 1, inside: None, bytes: 10 },
///     Folder { id: 2, inside: Some(1), bytes: 32 },
/// ];
/// let forest = Folder::build_forest(folders).unwrap();
/// assert_eq!(forest[0].checked_sum_rollup(&|folder| folder.bytes), Some(42));
/// # }
/// ```
///
/// The parent field must be an `Option` of the id type:
///
/// ```compile_fail,E0308
/// use arbor_tree::ArborNode;
///
/// #[derive(ArborNode)]
/// struct Folder {
///     id: u32,
///     parent_id: u32,
/// }
/// ```
pub trait ArborNode: Sized {
    /// The type that identifies a node.
    type Id: Clone;

    /// This node's id.
    fn node_id(&self) -> &Self::Id;

    /// The parent's id, or `None` for a root.
    fn parent_node_id(&self) -> Option<&Self::Id>;

    /// Wraps the value in a [`FlatNode`] that carries it as `data`.
    fn into_flat_node(self) -> FlatNode<Self::Id, Self> {
        FlatNode {
            id: self.node_id().clone(),
            parent_id: self.parent_node_id().cloned(),
            data: self,
        }
    }

    /// Builds a validated forest whose nodes carry the values, like [`TreeNode::build_forest`].
    fn build_forest(nodes: impl IntoIterator<Item = Self>) -> Result<Vec<Tree<Self>>, TreeError>
    where
        Self::Id: Eq + Hash + Debug + ToString,
    {
        TreeNode::build_forest(nodes.into_iter().map(Self::into_flat_node).collect())
    }
}
