use std::collections::HashSet;

use super::{any_expr, start_of};
use sqlparser::ast::{
    Expr, GroupByExpr, Ident, Query, Select, SelectItem, SetExpr, Statement, TableFactor,
};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct LateralColumnAlias;

impl Rule for LateralColumnAlias {
    fn name(&self) -> &'static str {
        "Structure/LateralColumnAlias"
    }

    /// `Lint/ColumnAliasInWhere` reports the same for `WHERE`. In `GROUP BY` and
    /// `HAVING` many databases allow an alias.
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
                check_query(query, self.name(), &mut diags);
            }
        }

        diags
    }
}

// ── AST walking ───────────────────────────────────────────────────────────────

fn check_query(query: &Query, rule: &'static str, diags: &mut Vec<Diagnostic>) {
    if let Some(with) = &query.with {
        for cte in &with.cte_tables {
            check_query(&cte.query, rule, diags);
        }
    }

    check_set_expr(&query.body, rule, diags);
}

fn check_set_expr(expr: &SetExpr, rule: &'static str, diags: &mut Vec<Diagnostic>) {
    match expr {
        SetExpr::Select(sel) => {
            check_select(sel, rule, diags);
        }
        SetExpr::Query(inner) => {
            check_query(inner, rule, diags);
        }
        SetExpr::SetOperation { left, right, .. } => {
            check_set_expr(left, rule, diags);
            check_set_expr(right, rule, diags);
        }
        _ => {}
    }
}

fn check_select(sel: &Select, rule: &'static str, diags: &mut Vec<Diagnostic>) {
    // Collect all aliases defined in the SELECT projection. The status in
    // `SELECT UPPER(status) AS status ... WHERE status = 'x'` is the column.
    let aliases: HashSet<String> = sel
        .projection
        .iter()
        .filter_map(|item| {
            let SelectItem::ExprWithAlias { expr, alias } = item else {
                return None;
            };
            let hides_column = any_expr(expr, &|e| is_column(e, &alias.value));
            (!hides_column).then(|| alias.value.to_ascii_lowercase())
        })
        .collect();

    if aliases.is_empty() {
        // No aliases — nothing can be a lateral alias reference.
        // Still recurse into subqueries in FROM.
        recurse_from(sel, rule, diags);
        return;
    }

    // Check WHERE clause.
    if let Some(selection) = &sel.selection {
        collect_lateral_alias_refs(selection, &aliases, rule, diags);
    }

    // Check GROUP BY expressions.
    if let GroupByExpr::Expressions(exprs, _) = &sel.group_by {
        for expr in exprs {
            collect_lateral_alias_refs(expr, &aliases, rule, diags);
        }
    }

    // Check HAVING clause.
    if let Some(having) = &sel.having {
        collect_lateral_alias_refs(having, &aliases, rule, diags);
    }

    // Recurse into subqueries in the FROM clause.
    recurse_from(sel, rule, diags);
}

fn recurse_from(sel: &Select, rule: &'static str, diags: &mut Vec<Diagnostic>) {
    for twj in &sel.from {
        recurse_table_factor(&twj.relation, rule, diags);
        for join in &twj.joins {
            recurse_table_factor(&join.relation, rule, diags);
        }
    }
}

fn recurse_table_factor(tf: &TableFactor, rule: &'static str, diags: &mut Vec<Diagnostic>) {
    if let TableFactor::Derived { subquery, .. } = tf {
        check_query(subquery, rule, diags);
    }
}

/// True for the column `name`, with or without a table before it.
fn is_column(expr: &Expr, name: &str) -> bool {
    let column = match expr {
        Expr::Identifier(column) => Some(column),
        Expr::CompoundIdentifier(parts) => parts.last(),
        _ => None,
    };
    column.is_some_and(|column| column.value.eq_ignore_ascii_case(name))
}

// ── Lateral alias detection ───────────────────────────────────────────────────

/// Recursively walks `expr` and emits a Diagnostic for every unquoted
/// identifier that matches one of the SELECT-list aliases.
fn collect_lateral_alias_refs(
    expr: &Expr,
    aliases: &HashSet<String>,
    rule: &'static str,
    diags: &mut Vec<Diagnostic>,
) {
    match expr {
        Expr::Identifier(ident) => {
            check_ident(ident, aliases, rule, diags);
        }
        Expr::BinaryOp { left, right, .. } => {
            collect_lateral_alias_refs(left, aliases, rule, diags);
            collect_lateral_alias_refs(right, aliases, rule, diags);
        }
        Expr::UnaryOp { expr: inner, .. } => {
            collect_lateral_alias_refs(inner, aliases, rule, diags);
        }
        Expr::Nested(inner) => {
            collect_lateral_alias_refs(inner, aliases, rule, diags);
        }
        Expr::IsNull(inner) | Expr::IsNotNull(inner) => {
            collect_lateral_alias_refs(inner, aliases, rule, diags);
        }
        Expr::Between {
            expr: e, low, high, ..
        } => {
            collect_lateral_alias_refs(e, aliases, rule, diags);
            collect_lateral_alias_refs(low, aliases, rule, diags);
            collect_lateral_alias_refs(high, aliases, rule, diags);
        }
        Expr::InList { expr: e, list, .. } => {
            collect_lateral_alias_refs(e, aliases, rule, diags);
            for item in list {
                collect_lateral_alias_refs(item, aliases, rule, diags);
            }
        }
        Expr::Case {
            operand,
            conditions,
            results,
            else_result,
        } => {
            if let Some(op) = operand {
                collect_lateral_alias_refs(op, aliases, rule, diags);
            }
            for cond in conditions {
                collect_lateral_alias_refs(cond, aliases, rule, diags);
            }
            for res in results {
                collect_lateral_alias_refs(res, aliases, rule, diags);
            }
            if let Some(else_e) = else_result {
                collect_lateral_alias_refs(else_e, aliases, rule, diags);
            }
        }
        Expr::Function(func) => {
            if let sqlparser::ast::FunctionArguments::List(list) = &func.args {
                for arg in &list.args {
                    let fae = match arg {
                        sqlparser::ast::FunctionArg::Named { arg, .. }
                        | sqlparser::ast::FunctionArg::ExprNamed { arg, .. }
                        | sqlparser::ast::FunctionArg::Unnamed(arg) => arg,
                    };
                    if let sqlparser::ast::FunctionArgExpr::Expr(e) = fae {
                        collect_lateral_alias_refs(e, aliases, rule, diags);
                    }
                }
            }
        }
        // Do not descend into subqueries here — they have their own scope.
        _ => {}
    }
}

fn check_ident(
    ident: &Ident,
    aliases: &HashSet<String>,
    rule: &'static str,
    diags: &mut Vec<Diagnostic>,
) {
    // Only flag unquoted identifiers (quote_style is None).
    if ident.quote_style.is_some() {
        return;
    }

    let name_lower = ident.value.to_ascii_lowercase();
    if !aliases.contains(&name_lower) {
        return;
    }

    let (line, col) = start_of(ident.span).unwrap_or((1, 1));

    diags.push(Diagnostic {
        rule,
        message: format!(
            "Column alias '{}' used in WHERE/GROUP BY/HAVING — lateral column aliases are not supported by most databases",
            ident.value
        ),
        line,
        col,
    });
}
