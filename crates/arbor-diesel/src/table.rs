//! Lets a caller's own Diesel struct describe its hierarchies.

use std::fmt::{self, Debug};
use std::hash::Hash;
use std::marker::PhantomData;

use arbor_tree::{ArborNode, Tree};
use diesel::sql_types::{Nullable, SingleValue, SqlType, is_nullable};
use diesel::{Column, Expression};

use crate::persist::{PersistResult, TableConnection};
use crate::sql::{Direction, Hierarchy, Traversal, TraversalBackend};

/// A struct whose table stores a hierarchy.
///
/// With the `derive` feature, `#[derive(ArborTable)]` implements it from the struct's Diesel schema:
///
/// ```
/// # #[cfg(all(feature = "derive", feature = "sqlite"))] {
/// use arbor_diesel::ArborTable;
/// use arbor_tree::ArborNode;
/// use diesel::prelude::*;
///
/// diesel::table! {
///     folders (id) {
///         id -> Integer,
///         parent_id -> Nullable<Integer>,
///         drive -> Text,
///         deleted_at -> Nullable<Text>,
///     }
/// }
///
/// #[derive(Queryable, Selectable, ArborNode, ArborTable)]
/// #[diesel(table_name = folders)]
/// #[arbor(live_when_null = deleted_at)]
/// #[arbor(hierarchy(SHARED, scoped(drive = "shared")))]
/// struct Folder {
///     id: i32,
///     parent_id: Option<i32>,
/// }
///
/// let subtree = Folder::SHARED.descendants::<diesel::sqlite::Sqlite>(1);
/// let sql = diesel::debug_query(&subtree).to_string();
/// assert!(sql.contains("`drive` = ?") && sql.contains("`deleted_at` IS NULL"));
/// # }
/// ```
///
/// A column that is not in the schema does not compile:
///
/// ```compile_fail,E0425
/// use arbor_diesel::ArborTable;
/// use arbor_tree::ArborNode;
///
/// diesel::table! {
///     folders (id) { id -> Integer, parent_id -> Nullable<Integer>, }
/// }
///
/// #[derive(ArborNode, ArborTable)]
/// #[diesel(table_name = folders)]
/// #[arbor(live_when_null = removed_at)]
/// struct Folder {
///     id: i32,
///     parent_id: Option<i32>,
/// }
/// ```
pub trait ArborTable: ArborNode {
    /// The Diesel SQL type of the id column.
    type KeySqlType: SqlType<IsNull = is_nullable::NotNull> + SingleValue;

    /// The hierarchy described by the struct's own options.
    const HIERARCHY: TableHierarchy<Self>;

    /// See [`TableHierarchy::descendants`].
    fn descendants<DB>(start: Self::Id) -> TableTraversal<DB, Self>
    where
        DB: TraversalBackend<Self::KeySqlType, Self::Id>,
    {
        Self::HIERARCHY.descendants(start)
    }

    /// See [`TableHierarchy::ancestors`].
    fn ancestors<DB>(start: Self::Id) -> TableTraversal<DB, Self>
    where
        DB: TraversalBackend<Self::KeySqlType, Self::Id>,
    {
        Self::HIERARCHY.ancestors(start)
    }

    /// See [`TableHierarchy::load_subtree`].
    fn load_subtree<C>(conn: &mut C, start: Self::Id) -> PersistResult<Vec<Self>>
    where
        C: TableConnection<Self>,
    {
        Self::HIERARCHY.load_subtree(conn, start)
    }

    /// See [`TableHierarchy::load_ancestors`].
    fn load_ancestors<C>(conn: &mut C, start: Self::Id) -> PersistResult<Vec<Self>>
    where
        C: TableConnection<Self>,
    {
        Self::HIERARCHY.load_ancestors(conn, start)
    }

    /// See [`TableHierarchy::load_tree`].
    fn load_tree<C>(conn: &mut C, start: Self::Id) -> PersistResult<Option<Tree<Self>>>
    where
        C: TableConnection<Self>,
        Self::Id: Eq + Hash + Debug + ToString,
    {
        Self::HIERARCHY.load_tree(conn, start)
    }

    /// See [`TableHierarchy::load_forest`].
    fn load_forest<C>(conn: &mut C) -> PersistResult<Vec<Tree<Self>>>
    where
        C: TableConnection<Self>,
        Self::Id: Eq + Hash + Debug + ToString,
    {
        Self::HIERARCHY.load_forest(conn)
    }

    /// See [`TableHierarchy::reparent`].
    fn reparent<C>(conn: &mut C, node: Self::Id, new_parent: Option<Self::Id>) -> PersistResult<()>
    where
        C: TableConnection<Self>,
        Self::Id: PartialEq + ToString,
    {
        Self::HIERARCHY.reparent(conn, node, new_parent)
    }
}

/// The query over the hierarchy of the struct `T`; load it as `Vec<(Id, Option<Id>, i32)>`.
pub type TableTraversal<DB, T> = Traversal<DB, <T as ArborTable>::KeySqlType, <T as ArborNode>::Id>;

/// A [`Hierarchy`] of the table behind the struct `T`, so queries know the key and row types.
pub struct TableHierarchy<T> {
    hierarchy: Hierarchy,
    _marker: PhantomData<fn() -> T>,
}

impl<T> Clone for TableHierarchy<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for TableHierarchy<T> {}

impl<T> Debug for TableHierarchy<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("TableHierarchy")
            .field(&self.hierarchy)
            .finish()
    }
}

impl<T> TableHierarchy<T> {
    /// Ties `hierarchy` to the struct `T`.
    ///
    /// Use it to change options at run time: `TableHierarchy::<T>::new(T::HIERARCHY.hierarchy().max_depth(3))`.
    pub const fn new(hierarchy: Hierarchy) -> Self {
        Self {
            hierarchy,
            _marker: PhantomData,
        }
    }

    /// The untyped description.
    pub const fn hierarchy(self) -> Hierarchy {
        self.hierarchy
    }
}

impl<T: ArborTable> TableHierarchy<T> {
    /// `start` and its subtree as `(id, parent_id, depth)` rows ordered by depth.
    pub fn descendants<DB: TraversalBackend<T::KeySqlType, T::Id>>(
        self,
        start: T::Id,
    ) -> TableTraversal<DB, T> {
        self.hierarchy.traverse(start, Direction::Descendants)
    }

    /// `start` and its ancestors up to the root as `(id, parent_id, depth)` rows ordered by depth.
    pub fn ancestors<DB: TraversalBackend<T::KeySqlType, T::Id>>(
        self,
        start: T::Id,
    ) -> TableTraversal<DB, T> {
        self.hierarchy.traverse(start, Direction::Ancestors)
    }
}

/// Compiles only when `Parent` is the nullable form of `Id` in the same table.
#[doc(hidden)]
pub const fn check_parent_column<Id, Parent>()
where
    Id: Column,
    Parent: Column<Table = Id::Table> + Expression<SqlType = Nullable<<Id as Expression>::SqlType>>,
{
}
