//! Loads whole rows of a hierarchy and moves nodes within it.

#[cfg(feature = "postgres")]
use std::any::TypeId;
use std::fmt::Debug;
use std::hash::Hash;

use arbor_tree::{ArborNode, FlatNode, Tree, TreeError, TreeNode};
use diesel::connection::Connection;
use diesel::query_builder::{QueryFragment, QueryId};
use diesel::query_dsl::methods::LoadQuery;
use diesel::{QueryResult, RunQueryDsl, Selectable};

use crate::sql::rows::{IsRepeatableRead, LockMoves, RowTraversal, SetParent, traverse_rows};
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
    /// The move was requested in a PostgreSQL `REPEATABLE READ` transaction, which cannot see a
    /// concurrent move and so cannot rule out a cycle.
    #[error("a move needs READ COMMITTED or SERIALIZABLE isolation, not REPEATABLE READ")]
    RepeatableRead,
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
        start: Option<T::Id>,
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

    #[doc(hidden)]
    fn arbor_lock_moves(&mut self, table: &'static str) -> PersistResult<()>;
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
    C::Backend: TraversalBackend<T::KeySqlType, T::Id> + 'static,
    T: ArborTable + Selectable<C::Backend>,
    crate::sql::Seed<T::KeySqlType, T::Id>: QueryFragment<C::Backend>,
    crate::sql::Step<T::KeySqlType>: QueryFragment<C::Backend>,
    crate::sql::rows::RowBody<T::SelectExpression>: QueryFragment<C::Backend>,
    Rows<C::Backend, T>: for<'q> LoadQuery<'q, C, (T, i32)>,
    TableTraversal<C::Backend, T>: for<'q> LoadQuery<'q, C, Link<T>>,
    SetParent<T::KeySqlType, T::Id>: QueryFragment<C::Backend> + QueryId,
    LockMoves: QueryFragment<C::Backend>,
{
    fn arbor_rows(
        &mut self,
        hierarchy: Hierarchy,
        start: Option<T::Id>,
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

    fn arbor_lock_moves(&mut self, table: &'static str) -> PersistResult<()> {
        if !is_postgres::<C::Backend>() {
            return Ok(());
        }
        if self.execute_returning_count(&IsRepeatableRead)? > 0 {
            return Err(PersistError::RepeatableRead);
        }
        self.execute_returning_count(&LockMoves { table })?;
        Ok(())
    }
}

/// SQLite and libSQL let one transaction write at a time, so only PostgreSQL needs the lock.
#[cfg(feature = "postgres")]
fn is_postgres<DB: 'static>() -> bool {
    TypeId::of::<DB>() == TypeId::of::<diesel::pg::Pg>()
}

/// The PostgreSQL backend type is only known with the `postgres` feature.
#[cfg(not(feature = "postgres"))]
#[allow(clippy::extra_unused_type_parameters)] // Same signature as with the feature.
const fn is_postgres<DB: 'static>() -> bool {
    false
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

    /// The node `start` with its whole subtree nested under it, or `None` when it is not visible.
    ///
    /// Every node reads the struct's fields directly: `tree.name`, `tree.children[0].name`.
    pub fn load_tree<C>(self, conn: &mut C, start: T::Id) -> PersistResult<Option<Tree<T>>>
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
        Ok(TreeNode::build_forest(nodes)?.pop())
    }

    /// Every tree of the hierarchy: each visible node without a parent, with its subtree.
    ///
    /// Nodes under a hidden parent are not reached, and neither are rows that form a cycle.
    pub fn load_forest<C>(self, conn: &mut C) -> PersistResult<Vec<Tree<T>>>
    where
        C: TableConnection<T>,
        T::Id: Eq + Hash + Debug + ToString,
    {
        let rows = self.load_rows(conn, None, Direction::Descendants)?;
        Ok(T::build_forest(rows)?)
    }

    /// Moves `node` under `new_parent`, or makes it a root, in one transaction.
    ///
    /// Both nodes must be visible through the hierarchy's filters. The cycle check follows the
    /// stored parents even through rows that the filters hide. Only the parent column changes.
    ///
    /// Concurrent moves cannot form a cycle together. SQLite and libSQL let one transaction write at
    /// a time. On PostgreSQL, moves within one table wait for each other with an
    /// advisory lock that ends with the transaction. A `REPEATABLE READ` transaction could not see
    /// the move it waited for, so it gets [`PersistError::RepeatableRead`]. An `UPDATE` of the parent
    /// column that does not go through this function is not covered.
    ///
    /// The lock needs the `postgres` feature of this crate: enabling PostgreSQL only on `diesel` and
    /// `diesel-cte-ext` compiles, but moves are then not protected from each other.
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
        start: impl Into<Option<T::Id>>,
        direction: Direction,
    ) -> PersistResult<Vec<T>> {
        let hierarchy = self.hierarchy();
        let rows = conn.arbor_rows(one_level_deeper(hierarchy), start.into(), direction)?;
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
        // Before any read: what follows must see the moves that finished while this one waited.
        conn.arbor_lock_moves(self.hierarchy().table)?;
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
