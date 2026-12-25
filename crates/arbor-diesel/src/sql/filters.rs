//! The row filters of a [`Hierarchy`], shared by every query over its table.

use diesel::QueryResult;
use diesel::backend::Backend;
use diesel::query_builder::AstPass;
use diesel::serialize::ToSql;
use diesel::sql_types::{HasSqlType, Text};

use super::{Hierarchy, Scope, ScopeKey};

/// How a query names the hierarchy's table in front of a column.
#[derive(Clone, Copy)]
pub(super) enum Qualifier {
    /// No prefix.
    None,
    /// The alias `t` of the recursive step.
    Alias,
    /// The table's own name.
    Table(&'static str),
}

impl Qualifier {
    pub(super) fn push_column<DB: Backend>(
        self,
        column: &str,
        out: &mut AstPass<'_, '_, DB>,
    ) -> QueryResult<()> {
        match self {
            Self::None => {}
            Self::Alias => out.push_sql("t."),
            Self::Table(name) => {
                out.push_identifier(name)?;
                out.push_sql(".");
            }
        }
        out.push_identifier(column)
    }
}

pub(super) fn push_filters<'b, DB>(
    hierarchy: &'b Hierarchy,
    table: Qualifier,
    out: &mut AstPass<'_, 'b, DB>,
) -> QueryResult<()>
where
    DB: Backend + HasSqlType<Text>,
    str: ToSql<Text, DB>,
{
    push_scope_filter(&hierarchy.scope, table, out)?;
    push_flag_filters(hierarchy.live_column, hierarchy.active_column, table, out)?;
    push_scope_key_filter(&hierarchy.scope_key, table, out)
}

fn push_scope_filter<'b, DB>(
    scope: &'b Option<Scope>,
    table: Qualifier,
    out: &mut AstPass<'_, 'b, DB>,
) -> QueryResult<()>
where
    DB: Backend + HasSqlType<Text>,
    str: ToSql<Text, DB>,
{
    if let Some(s) = scope {
        out.push_sql(" AND ");
        table.push_column(s.column, out)?;
        out.push_sql(" = ");
        out.push_bind_param::<Text, str>(s.value)?;
    }
    Ok(())
}

fn push_flag_filters<'b, DB>(
    live_column: Option<&'static str>,
    active_column: Option<&'static str>,
    table: Qualifier,
    out: &mut AstPass<'_, 'b, DB>,
) -> QueryResult<()>
where
    DB: Backend,
{
    if let Some(column) = live_column {
        out.push_sql(" AND ");
        table.push_column(column, out)?;
        out.push_sql(" IS NULL");
    }
    if let Some(column) = active_column {
        out.push_sql(" AND ");
        table.push_column(column, out)?;
        out.push_sql(" IS TRUE");
    }
    Ok(())
}

fn push_scope_key_filter<'b, DB>(
    scope_key: &'b Option<ScopeKey>,
    table: Qualifier,
    out: &mut AstPass<'_, 'b, DB>,
) -> QueryResult<()>
where
    DB: Backend + HasSqlType<Text>,
    str: ToSql<Text, DB>,
{
    let Some(key_filter) = scope_key else {
        return Ok(());
    };
    out.push_sql(" AND ");
    match key_filter.scope_key {
        Some(key) => {
            out.push_sql("(");
            table.push_column(key_filter.column, out)?;
            out.push_sql(" IS NULL OR ");
            table.push_column(key_filter.column, out)?;
            out.push_sql(" = ");
            out.push_bind_param::<Text, str>(key)?;
            out.push_sql(")");
        }
        None => {
            table.push_column(key_filter.column, out)?;
            out.push_sql(" IS NULL");
        }
    }
    Ok(())
}
