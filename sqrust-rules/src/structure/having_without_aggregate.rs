use super::{any_expr, keywords_after};
use sqrust_core::{Diagnostic, FileContext, Rule};
use sqlparser::ast::{Expr, Query, Select, SelectItem, SetExpr, Statement, TableFactor};

pub struct HavingWithoutAggregate;

impl Rule for HavingWithoutAggregate {
    fn name(&self) -> &'static str {
        "Structure/HavingWithoutAggregate"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        let mut diags = Vec::new();

        for stmt in &ctx.statements {
            if let Statement::Query(query) = stmt {
                check_query(query, self.name(), ctx, &mut diags);
            }
        }

        diags
    }
}

// ── AST walking ───────────────────────────────────────────────────────────────

fn check_query(
    query: &Query,
    rule: &'static str,
    ctx: &FileContext,
    diags: &mut Vec<Diagnostic>,
) {
    // Visit CTEs.
    if let Some(with) = &query.with {
        for cte in &with.cte_tables {
            check_query(&cte.query, rule, ctx, diags);
        }
    }
    check_set_expr(&query.body, rule, ctx, diags);
}

fn check_set_expr(
    expr: &SetExpr,
    rule: &'static str,
    ctx: &FileContext,
    diags: &mut Vec<Diagnostic>,
) {
    match expr {
        SetExpr::Select(sel) => {
            check_select(sel, rule, ctx, diags);
        }
        SetExpr::Query(inner) => {
            check_query(inner, rule, ctx, diags);
        }
        SetExpr::SetOperation { left, right, .. } => {
            check_set_expr(left, rule, ctx, diags);
            check_set_expr(right, rule, ctx, diags);
        }
        _ => {}
    }
}

fn check_select(
    sel: &Select,
    rule: &'static str,
    ctx: &FileContext,
    diags: &mut Vec<Diagnostic>,
) {
    if let Some(having) = &sel.having {
        if !has_aggregate(having) && !any_expr(having, &|expr| is_aggregate_alias(expr, sel)) {
            let select = sel.select_token.0.span.start;
            let (line, col) = keywords_after(ctx, select, 0, "HAVING").unwrap_or((1, 1));
            diags.push(Diagnostic {
                rule,
                message: "HAVING clause contains no aggregate function; use WHERE instead"
                    .to_string(),
                line,
                col,
            });
        }
    }

    // Recurse into subqueries in the FROM clause.
    for table_with_joins in &sel.from {
        recurse_table_factor(&table_with_joins.relation, rule, ctx, diags);
        for join in &table_with_joins.joins {
            recurse_table_factor(&join.relation, rule, ctx, diags);
        }
    }
}

fn recurse_table_factor(
    tf: &TableFactor,
    rule: &'static str,
    ctx: &FileContext,
    diags: &mut Vec<Diagnostic>,
) {
    if let TableFactor::Derived { subquery, .. } = tf {
        check_query(subquery, rule, ctx, diags);
    }
}

/// True for the `n` in `SELECT COUNT(*) AS n ... HAVING n > 1`.
fn is_aggregate_alias(expr: &Expr, sel: &Select) -> bool {
    let Expr::Identifier(name) = expr else {
        return false;
    };
    sel.projection.iter().any(|item| match item {
        SelectItem::ExprWithAlias { expr, alias } => {
            alias.value.eq_ignore_ascii_case(&name.value) && has_aggregate(expr)
        }
        _ => false,
    })
}

const AGGREGATES: &[&str] = &[
    "ANY_VALUE",
    "APPROX_COUNT_DISTINCT",
    "ARRAY_AGG",
    "AVG",
    "BOOL_AND",
    "BOOL_OR",
    "COUNT",
    "COUNTIF",
    "COUNT_IF",
    "EVERY",
    "FIRST_VALUE",
    "GROUP_CONCAT",
    "LAST_VALUE",
    "LISTAGG",
    "MAX",
    "MEDIAN",
    "MIN",
    "PERCENTILE_CONT",
    "PERCENTILE_DISC",
    "STDDEV",
    "STDDEV_POP",
    "STDDEV_SAMP",
    "STRING_AGG",
    "SUM",
    "VARIANCE",
    "VAR_POP",
    "VAR_SAMP",
];

/// True if `expr` calls an aggregate function, such as in `COALESCE(SUM(x), 0)`.
pub(super) fn has_aggregate(expr: &Expr) -> bool {
    any_expr(expr, &|expr| match expr {
        Expr::Function(function) => function.name.0.last().is_some_and(|name| {
            AGGREGATES.contains(&name.value.to_ascii_uppercase().as_str())
        }),
        _ => false,
    })
}
