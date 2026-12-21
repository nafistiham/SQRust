use super::duplicate_group_by_column::comparison_key;
use super::{clause_position, start_of};
use sqlparser::ast::{Query, SetExpr, Spanned, Statement};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct DuplicateOrderByColumn;

impl Rule for DuplicateOrderByColumn {
    fn name(&self) -> &'static str {
        "Structure/DuplicateOrderByColumn"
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
    // Visit CTEs first.
    if let Some(with) = &query.with {
        for cte in &with.cte_tables {
            check_query(&cte.query, ctx, diags);
        }
    }

    // Check ORDER BY on this query level.
    if let Some(order_by) = &query.order_by {
        let mut seen: Vec<String> = Vec::new();
        for order_expr in &order_by.exprs {
            let normalized = comparison_key(&order_expr.expr);
            if seen.contains(&normalized) {
                let (line, col) = start_of(order_expr.expr.span())
                    .or_else(|| clause_position(ctx, query, "ORDER BY"))
                    .unwrap_or((1, 1));
                diags.push(Diagnostic {
                    rule: "Structure/DuplicateOrderByColumn",
                    message: format!(
                        "ORDER BY contains duplicate column '{}'; remove the redundant sort key",
                        order_expr.expr
                    ),
                    line,
                    col,
                });
                // Report once per ORDER BY clause (first duplicate found).
                break;
            }
            seen.push(normalized);
        }
    }

    // Recurse into the body to catch nested subqueries.
    check_set_expr(&query.body, ctx, diags);
}

fn check_set_expr(expr: &SetExpr, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    match expr {
        SetExpr::Select(_) => {
            // No nested queries directly inside a plain Select body that we
            // haven't already covered via check_query at the outer level.
        }
        SetExpr::Query(inner) => {
            check_query(inner, ctx, diags);
        }
        SetExpr::SetOperation { left, right, .. } => {
            check_set_expr(left, ctx, diags);
            check_set_expr(right, ctx, diags);
        }
        _ => {}
    }
}
