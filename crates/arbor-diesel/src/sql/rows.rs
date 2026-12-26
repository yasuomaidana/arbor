//! Statements over whole rows: loading them along a traversal, and changing a node's parent.

use std::marker::PhantomData;

use diesel::backend::Backend;
use diesel::query_builder::{AstPass, Query, QueryFragment, QueryId};
use diesel::serialize::ToSql;
use diesel::sql_types::{HasSqlType, Integer, Text};
use diesel::{Expression, QueryResult};
use diesel_cte_ext::builders::with_recursive;
use diesel_cte_ext::cte::WithRecursive;
use diesel_cte_ext::{RecursiveBackend, RecursiveParts};

use super::filters::{Qualifier, push_filters};
use super::{CTE, CTE_COLUMNS, Direction, Hierarchy, Seed, Step};

/// A traversal that loads `(selection, depth)` for every visited row.
pub(crate) type RowTraversal<DB, ST, K, S> =
    WithRecursive<DB, (), Seed<ST, K>, Step<ST>, RowBody<S>>;

/// Builds the traversal from `start`, or from every root; `selection` must be columns of the hierarchy's table.
pub(crate) fn traverse_rows<DB, ST, K, S>(
    hierarchy: Hierarchy,
    start: Option<K>,
    direction: Direction,
    selection: S,
) -> RowTraversal<DB, ST, K, S>
where
    DB: RecursiveBackend,
    Seed<ST, K>: QueryFragment<DB>,
    Step<ST>: QueryFragment<DB>,
    RowBody<S>: QueryFragment<DB>,
{
    let seed = Seed {
        hierarchy,
        start,
        _marker: PhantomData,
    };
    let step = Step {
        hierarchy,
        direction,
        _marker: PhantomData,
    };
    let body = RowBody {
        hierarchy,
        selection,
    };
    with_recursive::<DB, (), _, _, _, _>(CTE, CTE_COLUMNS, RecursiveParts::new(seed, step, body))
}

/// Body: `SELECT selection, c.depth FROM table INNER JOIN arbor_tree c ON id = c.node_id [filters]`.
///
/// The filters are repeated because an id can be unique only within a scope.
#[derive(Debug, Clone)]
pub struct RowBody<S> {
    hierarchy: Hierarchy,
    selection: S,
}

impl<S: 'static> QueryId for RowBody<S> {
    type QueryId = ();
    const HAS_STATIC_QUERY_ID: bool = false;
}

impl<S: Expression> Query for RowBody<S> {
    type SqlType = (S::SqlType, Integer);
}

impl<DB, S> QueryFragment<DB> for RowBody<S>
where
    DB: Backend + HasSqlType<Text>,
    S: QueryFragment<DB>,
    str: ToSql<Text, DB>,
{
    fn walk_ast<'b>(&'b self, mut out: AstPass<'_, 'b, DB>) -> QueryResult<()> {
        out.unsafe_to_cache_prepared();
        let h = &self.hierarchy;
        let table = Qualifier::Table(h.table);
        out.push_sql("SELECT ");
        self.selection.walk_ast(out.reborrow())?;
        out.push_sql(", c.");
        out.push_identifier("depth")?;
        out.push_sql(" FROM ");
        out.push_identifier(h.table)?;
        out.push_sql(" INNER JOIN ");
        out.push_identifier(CTE)?;
        out.push_sql(" c ON ");
        table.push_column(h.id, &mut out)?;
        out.push_sql(" = c.");
        out.push_identifier("node_id")?;
        push_filters(h, table, &mut out)?;
        out.push_sql(" ORDER BY c.");
        out.push_identifier("depth")?;
        out.push_sql(", ");
        table.push_column(h.id, &mut out)
    }
}

/// Asks PostgreSQL to run the moves within one table one at a time, until the transaction ends.
#[derive(Debug, Clone, Copy, QueryId)]
pub struct LockMoves {
    pub(crate) table: &'static str,
}

impl<DB> QueryFragment<DB> for LockMoves
where
    DB: Backend + HasSqlType<Text>,
    str: ToSql<Text, DB>,
{
    fn walk_ast<'b>(&'b self, mut out: AstPass<'_, 'b, DB>) -> QueryResult<()> {
        out.push_sql("SELECT pg_advisory_xact_lock(hashtextextended(");
        out.push_bind_param::<Text, str>(self.table)?;
        out.push_sql(", 0))");
        Ok(())
    }
}

/// Returns one row when a PostgreSQL transaction keeps reading from its first snapshot.
#[derive(Debug, Clone, Copy, QueryId)]
pub struct IsRepeatableRead;

impl<DB: Backend> QueryFragment<DB> for IsRepeatableRead {
    fn walk_ast<'b>(&'b self, mut out: AstPass<'_, 'b, DB>) -> QueryResult<()> {
        out.push_sql("SELECT 1 WHERE current_setting('transaction_isolation') = 'repeatable read'");
        Ok(())
    }
}

/// `UPDATE table SET parent = $parent WHERE id = $node [filters]`.
#[derive(Debug, Clone)]
pub struct SetParent<ST, K> {
    hierarchy: Hierarchy,
    node: K,
    parent: Option<K>,
    _marker: PhantomData<ST>,
}

impl<ST, K> SetParent<ST, K> {
    pub(crate) fn new(hierarchy: Hierarchy, node: K, parent: Option<K>) -> Self {
        Self {
            hierarchy,
            node,
            parent,
            _marker: PhantomData,
        }
    }
}

impl<ST, K> QueryId for SetParent<ST, K> {
    type QueryId = ();
    const HAS_STATIC_QUERY_ID: bool = false;
}

impl<DB, ST, K> QueryFragment<DB> for SetParent<ST, K>
where
    DB: Backend + HasSqlType<ST> + HasSqlType<Text>,
    K: ToSql<ST, DB>,
    str: ToSql<Text, DB>,
{
    fn walk_ast<'b>(&'b self, mut out: AstPass<'_, 'b, DB>) -> QueryResult<()> {
        out.unsafe_to_cache_prepared();
        let h = &self.hierarchy;
        out.push_sql("UPDATE ");
        out.push_identifier(h.table)?;
        out.push_sql(" SET ");
        out.push_identifier(h.parent)?;
        out.push_sql(" = ");
        match &self.parent {
            Some(parent) => out.push_bind_param::<ST, K>(parent)?,
            None => out.push_sql("NULL"),
        }
        out.push_sql(" WHERE ");
        out.push_identifier(h.id)?;
        out.push_sql(" = ");
        out.push_bind_param::<ST, K>(&self.node)?;
        push_filters(h, Qualifier::None, &mut out)
    }
}
