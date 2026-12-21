use super::{display_name, name_position, repeated_names};
use sqlparser::ast::{Expr, Ident, Query, SelectItem, SetExpr, Statement, TableFactor};
use sqrust_core::{Diagnostic, FileContext, Rule};
use std::slice;

pub struct DuplicateSelectColumn;

impl Rule for DuplicateSelectColumn {
    fn name(&self) -> &'static str {
        "Lint/DuplicateSelectColumn"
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
    // Recurse into CTEs first.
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
            let columns = sel.projection.iter().filter_map(selected_name);
            for column in repeated_names(columns, ctx.dialect.as_deref()) {
                let (line, col) = name_position(ctx, column);
                diags.push(Diagnostic {
                    rule: "Lint/DuplicateSelectColumn",
                    message: format!(
                        "Column '{}' is selected more than once in this SELECT",
                        display_name(column)
                    ),
                    line,
                    col,
                });
            }

            // Recurse into subqueries in FROM clause.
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

/// The alias of a selected item, or else the column with its table: `o.id` and
/// `c.id` are different columns. Anything else, such as a function call, has no
/// name to compare.
fn selected_name(item: &SelectItem) -> Option<&[Ident]> {
    match item {
        SelectItem::ExprWithAlias { alias, .. } => Some(slice::from_ref(alias)),
        SelectItem::UnnamedExpr(Expr::Identifier(column)) => Some(slice::from_ref(column)),
        SelectItem::UnnamedExpr(Expr::CompoundIdentifier(parts)) => Some(parts),
        _ => None,
    }
}
