use super::{child_exprs, start_of, subquery_of};
use sqrust_core::{Diagnostic, FileContext, Rule};
use sqlparser::ast::{Expr, Function, Query, Select, SetExpr, Spanned, Statement, TableFactor};

pub struct AggregateInWhere;

/// Aggregate function names (uppercased) that are forbidden in a WHERE clause.
const AGGREGATES: &[&str] = &[
    "COUNT",
    "SUM",
    "AVG",
    "MIN",
    "MAX",
    "ARRAY_AGG",
    "STRING_AGG",
    "GROUP_CONCAT",
    "EVERY",
    "COUNT_IF",
    "ANY_VALUE",
];

impl Rule for AggregateInWhere {
    fn name(&self) -> &'static str {
        "Structure/AggregateInWhere"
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
    // Check the WHERE clause for aggregate functions.
    if let Some(selection) = &sel.selection {
        collect_aggregates_in_expr(selection, diags);
    }

    // Recurse into subqueries in the FROM clause.
    for table_with_joins in &sel.from {
        recurse_table_factor(&table_with_joins.relation, diags);
        for join in &table_with_joins.joins {
            recurse_table_factor(&join.relation, diags);
        }
    }
}

fn recurse_table_factor(tf: &TableFactor, diags: &mut Vec<Diagnostic>) {
    if let TableFactor::Derived { subquery, .. } = tf {
        check_query(subquery, diags);
    }
}

// ── Aggregate detection in expressions ───────────────────────────────────────

/// Reports every aggregate function call inside `expr`, but not one that is an
/// argument of another: the outer call is what sits in WHERE.
fn collect_aggregates_in_expr(expr: &Expr, diags: &mut Vec<Diagnostic>) {
    match expr {
        Expr::Function(func) if is_aggregate(func) => {
            let (line, col) = start_of(func.span()).unwrap_or((1, 1));
            diags.push(Diagnostic {
                rule: "Structure/AggregateInWhere",
                message: "Aggregate function in WHERE clause; use HAVING instead".to_string(),
                line,
                col,
            });
        }
        _ => {
            for child in child_exprs(expr) {
                collect_aggregates_in_expr(child, diags);
            }
            if let Some(query) = subquery_of(expr) {
                check_query(query, diags);
            }
        }
    }
}

fn is_aggregate(func: &Function) -> bool {
    func.name
        .0
        .last()
        .is_some_and(|name| AGGREGATES.contains(&name.value.to_ascii_uppercase().as_str()))
}
