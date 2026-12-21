use super::{display_name, name_position, repeated_names};
use sqlparser::ast::{Query, SelectItem, SetExpr, Statement, TableFactor};
use sqrust_core::{Diagnostic, FileContext, Rule};
use std::slice;

pub struct DuplicateAlias;

impl Rule for DuplicateAlias {
    fn name(&self) -> &'static str {
        "Lint/DuplicateAlias"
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
    // Check the optional WITH clause (CTEs)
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
            let aliases = sel.projection.iter().filter_map(|item| match item {
                SelectItem::ExprWithAlias { alias, .. } => Some(slice::from_ref(alias)),
                _ => None,
            });
            for alias in repeated_names(aliases, ctx.dialect.as_deref()) {
                let (line, col) = name_position(ctx, alias);
                diags.push(Diagnostic {
                    rule: "Lint/DuplicateAlias",
                    message: format!(
                        "Column alias '{}' is used more than once in this SELECT",
                        display_name(alias)
                    ),
                    line,
                    col,
                });
            }

            // Recurse into subqueries in the FROM clause.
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
        // Query expressions (subqueries as SetExpr::Query) — recurse.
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
