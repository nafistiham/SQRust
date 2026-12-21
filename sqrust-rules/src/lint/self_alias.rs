use super::{identifier_key, name_position};
use sqlparser::ast::{Expr, Ident, Query, SelectItem, SetExpr, Statement, TableFactor};
use sqrust_core::{Diagnostic, FileContext, Rule};
use std::slice;

pub struct SelfAlias;

impl Rule for SelfAlias {
    fn name(&self) -> &'static str {
        "Lint/SelfAlias"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        let mut diags = Vec::new();
        for stmt in &ctx.statements {
            if let Statement::Query(query) = stmt {
                check_query(query, ctx, &mut diags);
            }
        }
        diags
    }
}

fn check_query(query: &Query, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    if let Some(with) = &query.with {
        for cte in &with.cte_tables {
            check_query(&cte.query, ctx, diags);
        }
    }
    check_set_expr(&query.body, ctx, diags);
}

fn check_set_expr(expr: &SetExpr, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    match expr {
        SetExpr::Select(sel) => {
            for item in &sel.projection {
                if let SelectItem::ExprWithAlias { expr, alias } = item {
                    let Some(column) = column_name(expr) else {
                        continue;
                    };
                    if names_output_the_same(column, alias, ctx.dialect.as_deref()) {
                        let (line, col) = name_position(ctx, slice::from_ref(alias));
                        diags.push(Diagnostic {
                            rule: "Lint/SelfAlias",
                            message: format!(
                                "Column '{}' is aliased to itself; \
                                 remove the redundant AS {} clause",
                                column.value, alias.value
                            ),
                            line,
                            col,
                        });
                    }
                }
            }

            for table in &sel.from {
                check_table_factor(&table.relation, ctx, diags);
                for join in &table.joins {
                    check_table_factor(&join.relation, ctx, diags);
                }
            }
        }
        SetExpr::SetOperation { left, right, .. } => {
            check_set_expr(left, ctx, diags);
            check_set_expr(right, ctx, diags);
        }
        SetExpr::Query(inner) => {
            check_query(inner, ctx, diags);
        }
        _ => {}
    }
}

fn check_table_factor(tf: &TableFactor, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    if let TableFactor::Derived { subquery, .. } = tf {
        check_query(subquery, ctx, diags);
    }
}

fn column_name(expr: &Expr) -> Option<&Ident> {
    match expr {
        Expr::Identifier(ident) => Some(ident),
        Expr::CompoundIdentifier(parts) => parts.last(),
        _ => None,
    }
}

/// True if the result has the same column name with the alias as without it.
/// MySQL, BigQuery and DuckDB ignore case when they look up a name but still
/// return it as written, so `id AS ID` has an effect there.
fn names_output_the_same(column: &Ident, alias: &Ident, dialect: Option<&str>) -> bool {
    match dialect {
        Some("mysql" | "bigquery" | "duckdb") => column.value == alias.value,
        _ => identifier_key(column, dialect) == identifier_key(alias, dialect),
    }
}
