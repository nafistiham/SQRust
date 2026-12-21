use super::{identifier_key, name_position, visit_expr};
use sqlparser::ast::{Expr, Ident, Query, Select, SelectItem, SetExpr, Statement, With};
use sqrust_core::{Diagnostic, FileContext, Rule};
use std::collections::HashSet;
use std::slice;

pub struct ColumnAliasInWhere;

impl Rule for ColumnAliasInWhere {
    fn name(&self) -> &'static str {
        "Lint/ColumnAliasInWhere"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }
        let mut diags = Vec::new();
        for stmt in &ctx.statements {
            check_stmt(stmt, ctx, &mut diags);
        }
        diags
    }
}

fn check_stmt(stmt: &Statement, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    if let Statement::Query(q) = stmt {
        check_query(q, ctx, diags);
    }
}

fn check_query(q: &Query, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    if let Some(With { cte_tables, .. }) = &q.with {
        for cte in cte_tables {
            check_query(&cte.query, ctx, diags);
        }
    }
    check_set_expr(&q.body, ctx, diags);
}

fn check_set_expr(body: &SetExpr, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    match body {
        SetExpr::Select(s) => check_select(s, ctx, diags),
        SetExpr::SetOperation { left, right, .. } => {
            check_set_expr(left, ctx, diags);
            check_set_expr(right, ctx, diags);
        }
        SetExpr::Query(q) => check_query(q, ctx, diags),
        _ => {}
    }
}

fn check_select(sel: &Select, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    let dialect = ctx.dialect.as_deref();
    let aliases: HashSet<String> = sel
        .projection
        .iter()
        .filter_map(|item| match item {
            SelectItem::ExprWithAlias { expr, alias } if !reads_column(expr, alias, dialect) => {
                Some(identifier_key(alias, dialect))
            }
            _ => None,
        })
        .collect();

    if aliases.is_empty() {
        return;
    }

    // Walk WHERE for identifiers matching aliases
    if let Some(where_expr) = &sel.selection {
        find_alias_refs(where_expr, &aliases, ctx, diags);
    }
}

/// True if the expression uses a column with the alias's name. Then the `WHERE`
/// in `SELECT LOWER(email) AS email FROM t WHERE email = 'x'` reads that column,
/// which is fine.
fn reads_column(expr: &Expr, alias: &Ident, dialect: Option<&str>) -> bool {
    let key = identifier_key(alias, dialect);
    let mut found = false;
    visit_expr(expr, &mut |expr| {
        let column = match expr {
            Expr::Identifier(column) => Some(column),
            Expr::CompoundIdentifier(parts) => parts.last(),
            _ => None,
        };
        found |= column.is_some_and(|column| identifier_key(column, dialect) == key);
    });
    found
}

fn find_alias_refs(
    expr: &Expr,
    aliases: &HashSet<String>,
    ctx: &FileContext,
    diags: &mut Vec<Diagnostic>,
) {
    match expr {
        Expr::Identifier(ident) => {
            if aliases.contains(&identifier_key(ident, ctx.dialect.as_deref())) {
                let (line, col) = name_position(ctx, slice::from_ref(ident));
                diags.push(Diagnostic {
                    rule: "Lint/ColumnAliasInWhere",
                    message: format!(
                        "Column alias '{}' is used in WHERE clause; aliases are not available in WHERE (evaluated before SELECT)",
                        ident.value
                    ),
                    line,
                    col,
                });
            }
        }
        Expr::BinaryOp { left, right, .. } => {
            find_alias_refs(left, aliases, ctx, diags);
            find_alias_refs(right, aliases, ctx, diags);
        }
        Expr::UnaryOp { expr, .. } | Expr::Nested(expr) => {
            find_alias_refs(expr, aliases, ctx, diags);
        }
        Expr::Between {
            expr, low, high, ..
        } => {
            find_alias_refs(expr, aliases, ctx, diags);
            find_alias_refs(low, aliases, ctx, diags);
            find_alias_refs(high, aliases, ctx, diags);
        }
        Expr::InList { expr, list, .. } => {
            find_alias_refs(expr, aliases, ctx, diags);
            for e in list {
                find_alias_refs(e, aliases, ctx, diags);
            }
        }
        Expr::IsNull(e) | Expr::IsNotNull(e) => {
            find_alias_refs(e, aliases, ctx, diags);
        }
        Expr::Like { expr, pattern, .. } | Expr::ILike { expr, pattern, .. } => {
            find_alias_refs(expr, aliases, ctx, diags);
            find_alias_refs(pattern, aliases, ctx, diags);
        }
        _ => {}
    }
}
