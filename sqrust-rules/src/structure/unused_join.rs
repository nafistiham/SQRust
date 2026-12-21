use std::collections::HashSet;

use super::correlated_subquery::{expr_uses, join_conditions, relation_uses, select_exprs};
use super::{any_expr, start_of};
use sqlparser::ast::{
    Expr, Function, FunctionArg, FunctionArgExpr, FunctionArguments, Ident, Join, OrderByExpr,
    Query, Select, SelectItem, SetExpr, Spanned, Statement, TableFactor,
};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct UnusedJoin;

impl Rule for UnusedJoin {
    fn name(&self) -> &'static str {
        "Structure/UnusedJoin"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }
        let mut diags = Vec::new();
        for stmt in &ctx.statements {
            if let Statement::Query(q) = stmt {
                check_query(q, &mut diags);
            }
        }
        diags
    }
}

// ── AST walking ───────────────────────────────────────────────────────────────

fn check_query(q: &Query, diags: &mut Vec<Diagnostic>) {
    if let Some(with) = &q.with {
        for cte in &with.cte_tables {
            check_query(&cte.query, diags);
        }
    }

    let sort_keys = q
        .order_by
        .as_ref()
        .map_or(&[][..], |order_by| &order_by.exprs);
    check_set_expr(&q.body, sort_keys, diags);
}

fn check_set_expr(expr: &SetExpr, sort_keys: &[OrderByExpr], diags: &mut Vec<Diagnostic>) {
    match expr {
        SetExpr::Select(sel) => check_select(sel, sort_keys, diags),
        SetExpr::Query(inner) => check_query(inner, diags),
        SetExpr::SetOperation { left, right, .. } => {
            check_set_expr(left, sort_keys, diags);
            check_set_expr(right, sort_keys, diags);
        }
        _ => {}
    }
}

fn check_select(sel: &Select, sort_keys: &[OrderByExpr], diags: &mut Vec<Diagnostic>) {
    for twj in &sel.from {
        for join in &twj.joins {
            if let Some(name) = table_factor_ref_name(&join.relation) {
                if !is_used(name, join, sel, sort_keys) {
                    // A file name such as `JOIN 'a.csv'` has no position.
                    let (line, col) = start_of(join.relation.span())
                        .or_else(|| start_of(sel.select_token.0.span))
                        .unwrap_or((1, 1));
                    diags.push(Diagnostic {
                        rule: "Structure/UnusedJoin",
                        message: format!(
                            "JOIN table '{}' is never referenced in query output; \
                             the join may be unnecessary",
                            name
                        ),
                        line,
                        col,
                    });
                }
            }

            // Recurse into derived subqueries inside the JOIN.
            recurse_table_factor(&join.relation, diags);
        }

        // Recurse into derived subqueries in the primary FROM table.
        recurse_table_factor(&twj.relation, diags);
    }
}

fn recurse_table_factor(tf: &TableFactor, diags: &mut Vec<Diagnostic>) {
    if let TableFactor::Derived { subquery, .. } = tf {
        check_query(subquery, diags);
    }
}

// ── use of a joined table ─────────────────────────────────────────────────────

/// True if anything but the condition of `join` itself refers to the joined
/// table, called `name`: a clause of the query or another table in FROM.
fn is_used(name: &str, join: &Join, sel: &Select, sort_keys: &[OrderByExpr]) -> bool {
    let names = HashSet::from([name.to_lowercase()]);
    let mut exprs = select_exprs(sel);
    exprs.extend(sort_keys.iter().map(|key| &key.expr));

    sel.projection.iter().any(|item| is_wildcard_of(item, name))
        || exprs.iter().any(|expr| expr_uses(expr, &names))
        || exprs
            .iter()
            .any(|expr| any_expr(expr, &|e| may_come_from(e, name, sel)))
        || sel.from.iter().any(|twj| {
            let mut others = twj.joins.iter().filter(|other| !std::ptr::eq(*other, join));
            relation_uses(&twj.relation, &names)
                || others.any(|other| {
                    let mut conditions = join_conditions(other).into_iter();
                    relation_uses(&other.relation, &names)
                        || conditions.any(|condition| expr_uses(condition, &names))
                })
        })
}

/// True for `*`, and for the `c.*` of the table called `name`.
fn is_wildcard_of(item: &SelectItem, name: &str) -> bool {
    match item {
        SelectItem::Wildcard(_) => true,
        SelectItem::QualifiedWildcard(table, _) => is_named(table.0.last(), name),
        SelectItem::UnnamedExpr(_) | SelectItem::ExprWithAlias { .. } => false,
    }
}

/// True for a name without a table, which may be a column of the joined one or,
/// as in `TO_JSON(c)`, the table itself. Only an alias of the query's own is
/// certain not to be. Also true for `COUNT(c.*)`.
fn may_come_from(expr: &Expr, name: &str, sel: &Select) -> bool {
    match expr {
        Expr::Identifier(column) => !sel.projection.iter().any(|item| {
            matches!(item, SelectItem::ExprWithAlias { alias, .. } if alias.value == column.value)
        }),
        Expr::Function(Function { args: FunctionArguments::List(list), .. }) => {
            list.args.iter().any(|arg| {
                matches!(arg, FunctionArg::Unnamed(FunctionArgExpr::QualifiedWildcard(table))
                    if is_named(table.0.last(), name))
            })
        }
        _ => false,
    }
}

fn is_named(ident: Option<&Ident>, name: &str) -> bool {
    ident.is_some_and(|ident| ident.value.eq_ignore_ascii_case(name))
}

fn table_factor_ref_name(tf: &TableFactor) -> Option<&str> {
    match tf {
        TableFactor::Table { name, alias, .. } => {
            let alias = alias.as_ref().map(|alias| &alias.name);
            alias.or(name.0.last()).map(|ident| ident.value.as_str())
        }
        TableFactor::Derived { alias, .. } => alias.as_ref().map(|a| a.name.value.as_str()),
        _ => None,
    }
}
