use super::duplicate_group_by_column::comparison_key;
use super::having_without_aggregate::has_aggregate;
use super::{child_exprs, keywords_after};
use sqlparser::ast::{
    Distinct, Expr, GroupByExpr, Query, Select, SelectItem, SetExpr, Statement, TableFactor, Value,
};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct DistinctGroupBy;

impl Rule for DistinctGroupBy {
    fn name(&self) -> &'static str {
        "Structure/DistinctGroupBy"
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

fn check_query(query: &Query, rule: &'static str, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    // Visit CTEs in source order first.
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

fn check_select(sel: &Select, rule: &'static str, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    if matches!(sel.distinct, Some(Distinct::Distinct)) && lists_all_grouping_keys(sel) {
        let select = sel.select_token.0.span.start;
        let (line, col) = keywords_after(ctx, select, 0, "DISTINCT").unwrap_or((1, 1));
        diags.push(Diagnostic {
            rule,
            message:
                "SELECT DISTINCT with GROUP BY is redundant; GROUP BY already deduplicates rows"
                    .to_string(),
            line,
            col,
        });
    }

    // Recurse into subqueries in the FROM clause.
    for table in &sel.from {
        recurse_table_factor(&table.relation, rule, ctx, diags);
        for join in &table.joins {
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

// ── helpers ───────────────────────────────────────────────────────────────────

/// True if no two groups can give the same row, which holds when every grouping
/// key is in the SELECT list. A ROLLUP or CUBE adds rows beyond the groups.
fn lists_all_grouping_keys(sel: &Select) -> bool {
    match &sel.group_by {
        GroupByExpr::Expressions(keys, modifiers) if modifiers.is_empty() => {
            !keys.is_empty() && keys.iter().all(|key| is_listed(key, keys, sel))
        }
        _ => false,
    }
}

fn is_listed(key: &Expr, keys: &[Expr], sel: &Select) -> bool {
    sel.projection
        .iter()
        .enumerate()
        .any(|(i, item)| match item {
            SelectItem::UnnamedExpr(expr) => is_same(key, expr) || is_position(key, i + 1),
            SelectItem::ExprWithAlias { expr, alias } => {
                // `GROUP BY x` means a column x before it means an alias x. It has to
                // be the alias if `expr` could not be selected otherwise.
                let is_alias = is_same(key, &Expr::Identifier(alias.clone()))
                    && !has_aggregate(expr)
                    && has_ungrouped_column(expr, keys);
                is_same(key, expr) || is_position(key, i + 1) || is_alias
            }
            SelectItem::QualifiedWildcard(..) | SelectItem::Wildcard(_) => false,
        })
}

/// True if `expr` uses a column that is not, or not part of, a grouping key.
fn has_ungrouped_column(expr: &Expr, keys: &[Expr]) -> bool {
    if keys.iter().any(|key| is_same(key, expr)) {
        return false;
    }
    matches!(expr, Expr::Identifier(_) | Expr::CompoundIdentifier(_))
        || child_exprs(expr)
            .into_iter()
            .any(|child| has_ungrouped_column(child, keys))
}

fn is_same(a: &Expr, b: &Expr) -> bool {
    comparison_key(a) == comparison_key(b)
}

/// True for the 2 in `GROUP BY 2`, if `position` is 2.
fn is_position(key: &Expr, position: usize) -> bool {
    matches!(key, Expr::Value(Value::Number(n, _)) if n.parse() == Ok(position))
}
