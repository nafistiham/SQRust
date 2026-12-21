use super::clause_position;
use super::order_by_in_cte::order_decides_rows;
use sqlparser::ast::{Expr, Query, Select, SelectItem, SetExpr, Statement, TableFactor};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct OrderByInSubquery;

impl Rule for OrderByInSubquery {
    fn name(&self) -> &'static str {
        "Structure/OrderByInSubquery"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        let mut diags = Vec::new();

        for stmt in &ctx.statements {
            if let Statement::Query(query) = stmt {
                // Walk the top-level query, but exempt it from the check.
                // CTEs inside WITH are inner queries → checked.
                // The body of the top-level query is walked for subqueries,
                // but the top-level query itself (query.order_by) is not flagged.
                check_top_level_query(query, ctx, &mut diags);
            }
        }

        diags
    }
}

// ── AST walking ───────────────────────────────────────────────────────────────

/// Walk the top-level query:
/// - CTEs are inner queries → pass to `check_inner_query`
/// - The body is walked for nested subqueries
fn check_top_level_query(query: &Query, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    // Walk CTEs — each CTE body is an inner query.
    if let Some(with) = &query.with {
        for cte in &with.cte_tables {
            check_inner_query(&cte.query, ctx, diags);
        }
    }

    // Walk the body for any nested subqueries (not the top-level body itself).
    check_set_expr_for_subqueries(&query.body, ctx, diags);
}

/// Check an inner (subquery) Query: flag if it has an ORDER BY that only sorts,
/// then recurse into its own subqueries.
fn check_inner_query(query: &Query, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    if let Some(order_by) = &query.order_by {
        if !order_by.exprs.is_empty() && !order_decides_rows(query) {
            let (line, col) = clause_position(ctx, query, "ORDER BY").unwrap_or((1, 1));
            diags.push(Diagnostic {
                rule: "Structure/OrderByInSubquery",
                message: "ORDER BY in subquery without LIMIT has no effect on the final result"
                    .to_string(),
                line,
                col,
            });
        }
    }

    // Recurse into CTEs of this inner query.
    if let Some(with) = &query.with {
        for cte in &with.cte_tables {
            check_inner_query(&cte.query, ctx, diags);
        }
    }

    // Recurse into the body for further nested subqueries.
    check_set_expr_for_subqueries(&query.body, ctx, diags);
}

/// Walk a SetExpr looking for subqueries inside it (not the SetExpr itself).
fn check_set_expr_for_subqueries(expr: &SetExpr, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    match expr {
        SetExpr::Select(sel) => check_select_for_subqueries(sel, ctx, diags),
        SetExpr::Query(inner) => check_inner_query(inner, ctx, diags),
        SetExpr::SetOperation { left, right, .. } => {
            check_set_expr_for_subqueries(left, ctx, diags);
            check_set_expr_for_subqueries(right, ctx, diags);
        }
        _ => {}
    }
}

/// Walk a SELECT clause looking for subqueries in FROM, WHERE, and projections.
fn check_select_for_subqueries(sel: &Select, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    for twj in &sel.from {
        // Derived table (subquery in FROM).
        check_table_factor(&twj.relation, ctx, diags);
        for join in &twj.joins {
            check_table_factor(&join.relation, ctx, diags);
        }
    }

    // WHERE clause.
    if let Some(selection) = &sel.selection {
        check_expr(selection, ctx, diags);
    }

    // SELECT list.
    for item in &sel.projection {
        if let SelectItem::UnnamedExpr(e) | SelectItem::ExprWithAlias { expr: e, .. } = item {
            check_expr(e, ctx, diags);
        }
    }
}

fn check_table_factor(tf: &TableFactor, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    if let TableFactor::Derived { subquery, .. } = tf {
        check_inner_query(subquery, ctx, diags);
    }
}

fn check_expr(expr: &Expr, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    match expr {
        Expr::Subquery(q) => check_inner_query(q, ctx, diags),
        Expr::InSubquery { subquery, .. } => check_inner_query(subquery, ctx, diags),
        Expr::Exists { subquery, .. } => check_inner_query(subquery, ctx, diags),
        Expr::BinaryOp { left, right, .. } => {
            check_expr(left, ctx, diags);
            check_expr(right, ctx, diags);
        }
        _ => {}
    }
}
