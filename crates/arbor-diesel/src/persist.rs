//! Loads whole rows of a hierarchy and moves nodes within it.

use std::fmt::Debug;
use std::hash::Hash;

use arbor_tree::{ArborNode, FlatNode, TreeError, TreeNode};
use diesel::connection::Connection;
use diesel::query_builder::{QueryFragment, QueryId};
use diesel::query_dsl::methods::LoadQuery;
use diesel::{QueryResult, RunQueryDsl, Selectable};

use crate::sql::rows::{RowTraversal, SetParent, traverse_rows};
use crate::sql::{Direction, Hierarchy, TraversalBackend, creates_cycle};
use crate::table::{ArborTable, TableHierarchy, TableTraversal};

/// Why a hierarchy could not be loaded or changed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum PersistError {
    /// The database reported an error.
    #[error(transparent)]
    Database(#[from] diesel::result::Error),
    /// The rows do not form a tree, or the change would break it.
    #[error(transparent)]
    Tree(#[from] TreeError),
    /// The node does not exist, or the hierarchy's filters hide it.
    #[error("node not found: {node_id}")]
    NodeNotFound {
        /// The requested node.
        node_id: String,
    },
    /// The tree is deeper than the hierarchy allows, or its rows form a cycle.
    #[error("the tree is deeper than max_depth = {max_depth}, or contains a cycle")]
    DepthLimit {
        /// The limit of the hierarchy.
        max_depth: i32,
    },
}

/// The result of loading or changing a hierarchy.
pub type PersistResult<T> = Result<T, PersistError>;

/// A connection that can load and move the rows of `T`.
///
/// It is implemented for every Diesel connection whose backend supports recursive queries and can
/// load `T`, and has no methods to call directly.
pub trait TableConnection<T: ArborTable>: Connection {
    #[doc(hidden)]
    fn arbor_rows(
        &mut self,
        hierarchy: Hierarchy,
        start: T::Id,
        direction: Direction,
    ) -> QueryResult<Vec<(T, i32)>>;

    #[doc(hidden)]
    fn arbor_links(
        &mut self,
        hierarchy: Hierarchy,
        start: T::Id,
        direction: Direction,
    ) -> QueryResult<Vec<Link<T>>>;

    #[doc(hidden)]
    fn arbor_set_parent(
        &mut self,
        hierarchy: Hierarchy,
        node: T::Id,
        parent: Option<T::Id>,
    ) -> QueryResult<usize>;
}

/// The `(id, parent_id, depth)` row of a node.
type Link<T> = (<T as ArborNode>::Id, Option<<T as ArborNode>::Id>, i32);

type Rows<DB, T> = RowTraversal<
    DB,
    <T as ArborTable>::KeySqlType,
    <T as ArborNode>::Id,
    <T as Selectable<DB>>::SelectExpression,
>;

impl<C, T> TableConnection<T> for C
where
    C: Connection,
    C::Backend: TraversalBackend<T::KeySqlType, T::Id>,
    T: ArborTable + Selectable<C::Backend>,
    crate::sql::Seed<T::KeySqlType, T::Id>: QueryFragment<C::Backend>,
    crate::sql::Step<T::KeySqlType>: QueryFragment<C::Backend>,
    crate::sql::rows::RowBody<T::SelectExpression>: QueryFragment<C::Backend>,
    Rows<C::Backend, T>: for<'q> LoadQuery<'q, C, (T, i32)>,
    TableTraversal<C::Backend, T>: for<'q> LoadQuery<'q, C, Link<T>>,
    SetParent<T::KeySqlType, T::Id>: QueryFragment<C::Backend> + QueryId,
{
    fn arbor_rows(
        &mut self,
        hierarchy: Hierarchy,
        start: T::Id,
        direction: Direction,
    ) -> QueryResult<Vec<(T, i32)>> {
        let query: Rows<C::Backend, T> =
            traverse_rows(hierarchy, start, direction, T::construct_selection());
        query.load(self)
    }

    fn arbor_links(
        &mut self,
        hierarchy: Hierarchy,
        start: T::Id,
        direction: Direction,
    ) -> QueryResult<Vec<Link<T>>> {
        let query: TableTraversal<C::Backend, T> = hierarchy.traverse(start, direction);
        query.load(self)
    }

    fn arbor_set_parent(
        &mut self,
        hierarchy: Hierarchy,
        node: T::Id,
        parent: Option<T::Id>,
    ) -> QueryResult<usize> {
        let update = SetParent::<T::KeySqlType, T::Id>::new(hierarchy, node, parent);
        self.execute_returning_count(&update)
    }
}

impl<T: ArborTable> TableHierarchy<T> {
    /// `start` and its descendants, ordered by depth and id. Empty when `start` is not visible.
    ///
    /// Fails with [`PersistError::DepthLimit`] instead of returning part of a tree that is deeper
    /// than `max_depth`. `max_breadth` still limits the children that are loaded.
    pub fn load_subtree<C: TableConnection<T>>(
        self,
        conn: &mut C,
        start: T::Id,
    ) -> PersistResult<Vec<T>> {
        self.load_rows(conn, start, Direction::Descendants)
    }

    /// `start` and its ancestors, from the node up to the root. Empty when `start` is not visible.
    ///
    /// The position in the result is the distance from `start`. A filtered ancestor ends the chain.
    pub fn load_ancestors<C: TableConnection<T>>(
        self,
        conn: &mut C,
        start: T::Id,
    ) -> PersistResult<Vec<T>> {
        self.load_rows(conn, start, Direction::Ancestors)
    }

    /// The subtree of `start` as a forest with `start` as its root. Empty when it is not visible.
    pub fn load_forest<C>(
        self,
        conn: &mut C,
        start: T::Id,
    ) -> PersistResult<Vec<TreeNode<T::Id, T>>>
    where
        C: TableConnection<T>,
        T::Id: Eq + Hash + Debug + ToString,
    {
        let rows = self.load_subtree(conn, start)?;
        let mut nodes: Vec<FlatNode<T::Id, T>> = rows.into_iter().map(T::into_flat_node).collect();
        if let Some(root) = nodes.first_mut() {
            // Its parent is outside the subtree.
            root.parent_id = None;
        }
        Ok(TreeNode::build_forest(nodes)?)
    }

    /// Moves `node` under `new_parent`, or makes it a root, in one transaction.
    ///
    /// Both nodes must be visible through the hierarchy's filters. The cycle check follows the
    /// stored parents even through rows that the filters hide. Only the parent column changes.
    ///
    /// Two concurrent moves can each pass the check and together form a cycle when the database
    /// lets their transactions overlap, as PostgreSQL does by default. Run concurrent moves in
    /// serializable transactions.
    pub fn reparent<C>(
        self,
        conn: &mut C,
        node: T::Id,
        new_parent: Option<T::Id>,
    ) -> PersistResult<()>
    where
        C: TableConnection<T>,
        T::Id: PartialEq + ToString,
    {
        conn.transaction(|conn| {
            self.require_visible(conn, &node)?;
            if let Some(parent) = &new_parent {
                self.check_move(conn, &node, parent)?;
            }
            conn.arbor_set_parent(self.hierarchy(), node, new_parent)?;
            Ok(())
        })
    }

    fn load_rows<C: TableConnection<T>>(
        self,
        conn: &mut C,
        start: T::Id,
        direction: Direction,
    ) -> PersistResult<Vec<T>> {
        let hierarchy = self.hierarchy();
        let rows = conn.arbor_rows(one_level_deeper(hierarchy), start, direction)?;
        check_depth(hierarchy, rows.iter().map(|(_, depth)| *depth))?;
        Ok(rows.into_iter().map(|(row, _)| row).collect())
    }

    fn require_visible<C>(self, conn: &mut C, node: &T::Id) -> PersistResult<()>
    where
        C: TableConnection<T>,
        T::Id: ToString,
    {
        let only_the_node = self.hierarchy().max_depth(0);
        let found = conn.arbor_links(only_the_node, node.clone(), Direction::Ancestors)?;
        if found.is_empty() {
            return Err(PersistError::NodeNotFound {
                node_id: node.to_string(),
            });
        }
        Ok(())
    }

    fn check_move<C>(self, conn: &mut C, node: &T::Id, parent: &T::Id) -> PersistResult<()>
    where
        C: TableConnection<T>,
        T::Id: PartialEq + ToString,
    {
        self.require_visible(conn, parent)?;
        let stored = without_visibility(self.hierarchy());
        let ancestors = conn.arbor_links(
            one_level_deeper(stored),
            parent.clone(),
            Direction::Ancestors,
        )?;
        if creates_cycle(node, &ancestors) {
            return Err(TreeError::CycleDetected {
                node_id: node.to_string(),
                parent_id: parent.to_string(),
            }
            .into());
        }
        check_depth(stored, ancestors.iter().map(|(_, _, depth)| *depth))
    }
}

/// Reads one level more than allowed, which tells a full tree from a truncated one.
const fn one_level_deeper(hierarchy: Hierarchy) -> Hierarchy {
    hierarchy.max_depth(hierarchy.max_depth.saturating_add(1))
}

fn check_depth(hierarchy: Hierarchy, mut depths: impl Iterator<Item = i32>) -> PersistResult<()> {
    let max_depth = hierarchy.max_depth;
    if depths.any(|depth| depth > max_depth) {
        return Err(PersistError::DepthLimit { max_depth });
    }
    Ok(())
}

/// The stored parent links: every filter is dropped except the scope, which separates trees.
const fn without_visibility(hierarchy: Hierarchy) -> Hierarchy {
    Hierarchy {
        live_column: None,
        active_column: None,
        scope_key: None,
        max_breadth: None,
        ..hierarchy
    }
}
