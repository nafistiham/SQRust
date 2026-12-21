use super::having_without_aggregate::has_aggregate;
use super::keywords_after;
use sqrust_core::{Diagnostic, FileContext, Rule};
use sqlparser::ast::{Query, Select, SelectItem, SetExpr, Statement, TableFactor};

pub struct HavingWithoutSelectAgg;

impl Rule for HavingWithoutSelectAgg {
    fn name(&self) -> &'static str {
        "Structure/HavingWithoutSelectAgg"
    }

    /// Filtering groups by a value that isn't selected is ordinary SQL.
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
        // Only flag if HAVING contains aggregate(s) but SELECT has none.
        if has_aggregate(having) && !select_has_aggregate(sel) {
            let select = sel.select_token.0.span.start;
            let (line, col) = keywords_after(ctx, select, 0, "HAVING").unwrap_or((1, 1));
            diags.push(Diagnostic {
                rule,
                message: "HAVING uses aggregate function(s) but SELECT list has no aggregates \
                          — consider selecting the value that the groups are filtered by"
                    .to_string(),
                line,
                col,
            });
        }
    }

    // Recurse into subqueries in FROM.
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

// ── aggregate detection ───────────────────────────────────────────────────────

/// Returns `true` if any item in the SELECT projection contains an aggregate call.
fn select_has_aggregate(sel: &Select) -> bool {
    for item in &sel.projection {
        let expr = match item {
            SelectItem::UnnamedExpr(e) => e,
            SelectItem::ExprWithAlias { expr: e, .. } => e,
            _ => continue,
        };
        if has_aggregate(expr) {
            return true;
        }
    }
    false
}
