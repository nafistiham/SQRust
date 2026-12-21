use super::start_of;
use sqrust_core::{Diagnostic, FileContext, Rule};
use sqlparser::ast::{
    Expr, FunctionArgExpr, GroupByExpr, Query, Select, SelectItem, SetExpr,
    Statement, TableFactor, With,
};

pub struct UnqualifiedColumnInJoin;

impl Rule for UnqualifiedColumnInJoin {
    fn name(&self) -> &'static str {
        "Structure/UnqualifiedColumnInJoin"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }
        let mut diags = Vec::new();
        for stmt in &ctx.statements {
            if let Statement::Query(q) = stmt {
                check_query(q, self.name(), &mut diags);
            }
        }
        // `{{ surrogate_key(...) }}` writes an expression of its own.
        diags.retain(|d| !ctx.is_in_tag(d.line, d.col));
        diags
    }
}

fn check_query(q: &Query, rule: &'static str, diags: &mut Vec<Diagnostic>) {
    if let Some(With { cte_tables, .. }) = &q.with {
        for cte in cte_tables {
            check_query(&cte.query, rule, diags);
        }
    }
    check_set_expr(&q.body, rule, diags);
}

fn check_set_expr(body: &SetExpr, rule: &'static str, diags: &mut Vec<Diagnostic>) {
    match body {
        SetExpr::Select(s) => check_select(s, rule, diags),
        SetExpr::SetOperation { left, right, .. } => {
            check_set_expr(left, rule, diags);
            check_set_expr(right, rule, diags);
        }
        SetExpr::Query(q) => check_query(q, rule, diags),
        _ => {}
    }
}

fn check_select(sel: &Select, rule: &'static str, diags: &mut Vec<Diagnostic>) {
    // Recurse into subqueries in FROM clause regardless of join presence
    for twj in &sel.from {
        recurse_table_factor(&twj.relation, rule, diags);
        for join in &twj.joins {
            recurse_table_factor(&join.relation, rule, diags);
        }
    }

    // Only flag unqualified columns when there are explicit JOINs
    let has_joins = sel.from.iter().any(|twj| !twj.joins.is_empty());
    if !has_joins {
        return;
    }

    // Check SELECT projections
    for item in &sel.projection {
        match item {
            SelectItem::UnnamedExpr(e) | SelectItem::ExprWithAlias { expr: e, .. } => {
                find_unqualified(e, rule, diags);
            }
            SelectItem::Wildcard(_) | SelectItem::QualifiedWildcard(_, _) => {}
        }
    }

    // Check WHERE
    if let Some(w) = &sel.selection {
        find_unqualified(w, rule, diags);
    }

    // Check HAVING
    if let Some(h) = &sel.having {
        find_unqualified(h, rule, diags);
    }

    // Check GROUP BY
    if let GroupByExpr::Expressions(exprs, _) = &sel.group_by {
        for g in exprs.iter().filter(|g| !is_select_alias(g, sel)) {
            find_unqualified(g, rule, diags);
        }
    }
}

/// True for the `day` in `SELECT DATE(o.ts) AS day ... GROUP BY day`.
fn is_select_alias(expr: &Expr, sel: &Select) -> bool {
    let Expr::Identifier(name) = expr else {
        return false;
    };
    sel.projection.iter().any(|item| {
        matches!(item, SelectItem::ExprWithAlias { alias, .. }
            if alias.value.eq_ignore_ascii_case(&name.value))
    })
}

fn recurse_table_factor(tf: &TableFactor, rule: &'static str, diags: &mut Vec<Diagnostic>) {
    if let TableFactor::Derived { subquery, .. } = tf {
        check_query(subquery, rule, diags);
    }
}

fn find_unqualified(expr: &Expr, rule: &'static str, diags: &mut Vec<Diagnostic>) {
    match expr {
        Expr::Identifier(i) => {
            // Unqualified column reference — flag it
            if let Some((line, col)) = start_of(i.span) {
                diags.push(Diagnostic {
                    rule,
                    message: format!(
                        "Column '{}' is not qualified with a table name or alias; in a JOIN query, all columns should be table-qualified",
                        i.value
                    ),
                    line,
                    col,
                });
            }
        }
        Expr::CompoundIdentifier(_) => {} // Qualified — ok
        Expr::BinaryOp { left, right, .. } => {
            find_unqualified(left, rule, diags);
            find_unqualified(right, rule, diags);
        }
        Expr::UnaryOp { expr, .. } | Expr::Nested(expr) => {
            find_unqualified(expr, rule, diags);
        }
        Expr::Function(f) => {
            if let sqlparser::ast::FunctionArguments::List(arg_list) = &f.args {
                for arg in &arg_list.args {
                    if let sqlparser::ast::FunctionArg::Unnamed(arg_expr) = arg {
                        if let FunctionArgExpr::Expr(e) = arg_expr {
                            find_unqualified(e, rule, diags);
                        }
                    }
                }
            }
        }
        Expr::IsNull(e) | Expr::IsNotNull(e) => find_unqualified(e, rule, diags),
        Expr::Between { expr, low, high, .. } => {
            find_unqualified(expr, rule, diags);
            find_unqualified(low, rule, diags);
            find_unqualified(high, rule, diags);
        }
        Expr::InList { expr, list, .. } => {
            find_unqualified(expr, rule, diags);
            for e in list {
                find_unqualified(e, rule, diags);
            }
        }
        Expr::Case { operand, conditions, results, else_result } => {
            if let Some(e) = operand {
                find_unqualified(e, rule, diags);
            }
            for (c, r) in conditions.iter().zip(results.iter()) {
                find_unqualified(c, rule, diags);
                find_unqualified(r, rule, diags);
            }
            if let Some(e) = else_result {
                find_unqualified(e, rule, diags);
            }
        }
        _ => {}
    }
}
