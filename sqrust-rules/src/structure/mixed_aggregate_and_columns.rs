use super::{any_expr, start_of};
use sqrust_core::{Diagnostic, FileContext, Rule};
use sqlparser::ast::{
    Expr, GroupByExpr, Query, Select, SelectItem, SetExpr, Statement, TableFactor,
};

pub struct MixedAggregateAndColumns;

impl Rule for MixedAggregateAndColumns {
    fn name(&self) -> &'static str {
        "Structure/MixedAggregateAndColumns"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        let mut diags = Vec::new();

        for stmt in &ctx.statements {
            if let Statement::Query(query) = stmt {
                check_query(query, &mut diags);
            }
        }

        diags
    }
}

// ── AST walking ───────────────────────────────────────────────────────────────

fn check_query(query: &Query, diags: &mut Vec<Diagnostic>) {
    // Visit CTEs.
    if let Some(with) = &query.with {
        for cte in &with.cte_tables {
            check_query(&cte.query, diags);
        }
    }

    check_set_expr(&query.body, diags);
}

fn check_set_expr(expr: &SetExpr, diags: &mut Vec<Diagnostic>) {
    match expr {
        SetExpr::Select(sel) => {
            check_select(sel, diags);
        }
        SetExpr::Query(inner) => {
            check_query(inner, diags);
        }
        SetExpr::SetOperation { left, right, .. } => {
            check_set_expr(left, diags);
            check_set_expr(right, diags);
        }
        _ => {}
    }
}

fn check_select(sel: &Select, diags: &mut Vec<Diagnostic>) {
    // Determine if this SELECT has no GROUP BY clause.
    let has_group_by = match &sel.group_by {
        // GROUP BY ALL is an explicit group-by; skip.
        GroupByExpr::All(_) => true,
        // Empty expressions list means no GROUP BY.
        GroupByExpr::Expressions(exprs, _) => !exprs.is_empty(),
    };

    if !has_group_by {
        // Scan projection for both aggregate functions and bare column references.
        let mut has_aggregate = false;
        let mut has_bare_column = false;

        for item in &sel.projection {
            let expr = match item {
                SelectItem::UnnamedExpr(e) => e,
                SelectItem::ExprWithAlias { expr: e, .. } => e,
                // Wildcard / QualifiedWildcard are not bare column refs for this rule.
                _ => continue,
            };
            scan_projection_expr(expr, &mut has_aggregate, &mut has_bare_column);
        }

        if has_aggregate && has_bare_column {
            let (line, col) = start_of(sel.select_token.0.span).unwrap_or((1, 1));
            diags.push(Diagnostic {
                rule: "Structure/MixedAggregateAndColumns",
                message:
                    "SELECT mixes aggregate functions and non-aggregated columns without GROUP BY"
                        .to_string(),
                line,
                col,
            });
        }
    }

    // Always recurse into subqueries in FROM/JOIN.
    for twj in &sel.from {
        check_table_factor(&twj.relation, diags);
        for join in &twj.joins {
            check_table_factor(&join.relation, diags);
        }
    }

    // Recurse into subquery expressions in WHERE and SELECT projection.
    if let Some(selection) = &sel.selection {
        recurse_expr(selection, diags);
    }

    for item in &sel.projection {
        if let SelectItem::UnnamedExpr(e) | SelectItem::ExprWithAlias { expr: e, .. } = item {
            recurse_expr(e, diags);
        }
    }
}

fn check_table_factor(tf: &TableFactor, diags: &mut Vec<Diagnostic>) {
    if let TableFactor::Derived { subquery, .. } = tf {
        check_query(subquery, diags);
    }
}

fn recurse_expr(expr: &Expr, diags: &mut Vec<Diagnostic>) {
    match expr {
        Expr::Subquery(q) => check_query(q, diags),
        Expr::InSubquery { subquery, .. } => check_query(subquery, diags),
        Expr::Exists { subquery, .. } => check_query(subquery, diags),
        Expr::BinaryOp { left, right, .. } => {
            recurse_expr(left, diags);
            recurse_expr(right, diags);
        }
        _ => {}
    }
}

// ── aggregate / column detection ──────────────────────────────────────────────

/// Known aggregate function names (lower-cased).
const AGGREGATE_FUNCTIONS: &[&str] = &[
    "count",
    "sum",
    "avg",
    "min",
    "max",
    "count_if",
    "array_agg",
    "string_agg",
    "group_concat",
    "every",
    "any_value",
];

fn is_aggregate_call(expr: &Expr) -> bool {
    let Expr::Function(func) = expr else {
        return false;
    };
    let name = func
        .name
        .0
        .last()
        .map(|i| i.value.to_ascii_lowercase())
        .unwrap_or_default();
    // With OVER it is a window function, which keeps every row.
    func.over.is_none() && AGGREGATE_FUNCTIONS.contains(&name.as_str())
}

/// Scan a top-level projection expression to classify it as an aggregate call
/// and/or a bare column reference. Does NOT descend into subqueries.
fn scan_projection_expr(expr: &Expr, has_aggregate: &mut bool, has_bare_column: &mut bool) {
    match expr {
        Expr::Function(_) => {
            // `SUM(SUM(x)) OVER ()` has an aggregate inside the window function.
            if any_expr(expr, &is_aggregate_call) {
                *has_aggregate = true;
            }
            // Function arguments are not bare column refs in the projection sense,
            // because a column inside COUNT(id) is an aggregated column.
        }
        Expr::Identifier(_) | Expr::CompoundIdentifier(_) => {
            *has_bare_column = true;
        }
        Expr::Nested(inner) => {
            scan_projection_expr(inner, has_aggregate, has_bare_column);
        }
        Expr::BinaryOp { left, right, .. } => {
            scan_projection_expr(left, has_aggregate, has_bare_column);
            scan_projection_expr(right, has_aggregate, has_bare_column);
        }
        Expr::UnaryOp { expr: inner, .. } => {
            scan_projection_expr(inner, has_aggregate, has_bare_column);
        }
        Expr::Cast { expr: inner, .. } => {
            scan_projection_expr(inner, has_aggregate, has_bare_column);
        }
        // Literals, typed strings, wildcards, etc. are neither aggregates nor bare columns.
        _ => {}
    }
}
