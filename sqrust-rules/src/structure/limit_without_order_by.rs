use super::clause_position;
use sqlparser::ast::{Expr, Query, Select, SelectItem, SetExpr, Statement, TableFactor};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct LimitWithoutOrderBy;

impl Rule for LimitWithoutOrderBy {
    fn name(&self) -> &'static str {
        "Structure/LimitWithoutOrderBy"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        let mut diags = Vec::new();

        for stmt in &ctx.statements {
            collect_from_statement(stmt, ctx, &mut diags);
        }

        diags
    }
}

/// Recursively collect violations from a single top-level Statement.
fn collect_from_statement(stmt: &Statement, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    if let Statement::Query(query) = stmt {
        collect_from_query(query, ctx, diags);
    }
}

/// Recursively walk a Query, checking for LIMIT without ORDER BY.
fn collect_from_query(query: &Query, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    // Check this query's own LIMIT / ORDER BY.
    let has_limit = query.limit.is_some() || query.fetch.is_some();
    let has_order_by = query
        .order_by
        .as_ref()
        .map(|ob| !ob.exprs.is_empty())
        .unwrap_or(false);

    if has_limit && !has_order_by {
        let keyword = if query.limit.is_some() {
            "LIMIT"
        } else {
            "FETCH"
        };
        let (line, col) = clause_position(ctx, query, keyword).unwrap_or((1, 1));
        diags.push(Diagnostic {
            rule: "Structure/LimitWithoutOrderBy",
            message: "LIMIT without ORDER BY produces non-deterministic results".to_string(),
            line,
            col,
        });
    }

    collect_inside_query(query, ctx, diags);
}

/// Check the queries inside `query`, but not its own LIMIT.
fn collect_inside_query(query: &Query, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    if let Some(with) = &query.with {
        for cte in &with.cte_tables {
            collect_from_query(&cte.query, ctx, diags);
        }
    }

    // Recurse into the body (handles subqueries in FROM clauses, nested set
    // operations, etc.).
    collect_from_set_expr(&query.body, ctx, diags);
}

/// Recurse into a SetExpr, looking for nested Queries.
fn collect_from_set_expr(expr: &SetExpr, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    match expr {
        SetExpr::Select(select) => {
            collect_from_select(select, ctx, diags);
        }
        SetExpr::Query(inner) => {
            collect_from_query(inner, ctx, diags);
        }
        SetExpr::SetOperation { left, right, .. } => {
            collect_from_set_expr(left, ctx, diags);
            collect_from_set_expr(right, ctx, diags);
        }
        _ => {}
    }
}

/// Recurse into a SELECT, checking FROM clause subqueries and WHERE
/// expressions.
fn collect_from_select(select: &Select, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    // FROM clause — check Derived subqueries.
    for table_with_joins in &select.from {
        collect_from_table_factor(&table_with_joins.relation, ctx, diags);
        for join in &table_with_joins.joins {
            collect_from_table_factor(&join.relation, ctx, diags);
        }
    }

    // WHERE clause — check subquery expressions.
    if let Some(selection) = &select.selection {
        collect_from_expr(selection, ctx, diags);
    }

    // SELECT projection — check scalar subqueries.
    for item in &select.projection {
        if let SelectItem::UnnamedExpr(e) | SelectItem::ExprWithAlias { expr: e, .. } = item {
            collect_from_expr(e, ctx, diags);
        }
    }
}

/// Recurse into a TableFactor looking for Derived (subquery) tables.
fn collect_from_table_factor(factor: &TableFactor, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    if let TableFactor::Derived { subquery, .. } = factor {
        collect_from_query(subquery, ctx, diags);
    }
}

/// Recurse into an expression looking for subqueries.
fn collect_from_expr(expr: &Expr, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    match expr {
        Expr::Subquery(q) => collect_from_query(q, ctx, diags),
        Expr::InSubquery { subquery, .. } => collect_from_query(subquery, ctx, diags),
        // EXISTS asks whether there is a row, not which one.
        Expr::Exists { subquery, .. } => collect_inside_query(subquery, ctx, diags),
        Expr::BinaryOp { left, right, .. } => {
            collect_from_expr(left, ctx, diags);
            collect_from_expr(right, ctx, diags);
        }
        _ => {}
    }
}
