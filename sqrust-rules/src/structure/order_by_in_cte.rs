use super::{clause_position, start_of};
use sqlparser::ast::{Cte, Distinct, Query, SetExpr, Statement};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct OrderByInCte;

impl Rule for OrderByInCte {
    fn name(&self) -> &'static str {
        "Structure/OrderByInCte"
    }

    /// `OrderByInSubquery` reports the same, and other subqueries too.
    fn enabled_by_default(&self) -> bool {
        false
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
    // Check CTEs at this level.
    if let Some(with) = &query.with {
        for cte in &with.cte_tables {
            check_cte(cte, ctx, diags);
        }
    }

    // Recurse into the body to catch nested queries / subqueries.
    check_set_expr(&query.body, ctx, diags);
}

/// Check a CTE's inner query. Flag an ORDER BY that only sorts, then recurse for
/// nested CTEs.
fn check_cte(cte: &Cte, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    let query = &cte.query;
    if let Some(order_by) = &query.order_by {
        if !order_by.exprs.is_empty() && !order_decides_rows(query) {
            let (line, col) = clause_position(ctx, query, "ORDER BY")
                .or_else(|| start_of(cte.alias.name.span))
                .unwrap_or((1, 1));
            diags.push(Diagnostic {
                rule: "Structure/OrderByInCte",
                message: format!(
                    "ORDER BY inside CTE '{}' has no guaranteed effect — remove it or move to the outer query",
                    cte.alias.name.value
                ),
                line,
                col,
            });
        }
    }

    // Recurse into nested CTEs inside this CTE body.
    if let Some(with) = &query.with {
        for nested_cte in &with.cte_tables {
            check_cte(nested_cte, ctx, diags);
        }
    }

    // Recurse into body for any further nested queries.
    check_set_expr(&query.body, ctx, diags);
}

fn check_set_expr(expr: &SetExpr, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    match expr {
        SetExpr::Select(_) => {
            // Plain SELECT — no nested queries to recurse into at this level.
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

/// True if ORDER BY decides which rows `query` returns, and not just their
/// order: before a LIMIT, OFFSET, FETCH or TOP, and with DISTINCT ON, which
/// keeps the first row of each group.
pub(super) fn order_decides_rows(query: &Query) -> bool {
    let is_cut = query.limit.is_some() || query.offset.is_some() || query.fetch.is_some();
    let by_select = match query.body.as_ref() {
        SetExpr::Select(select) => {
            select.top.is_some() || matches!(select.distinct, Some(Distinct::On(_)))
        }
        _ => false,
    };
    is_cut || !query.limit_by.is_empty() || by_select
}
