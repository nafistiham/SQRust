use super::unused_cte::{contains_word, is_name};
use super::{identifier_key, name_position, visit_query};
use sqlparser::ast::{Expr, Ident, Query, Select, SetExpr, Statement, TableFactor};
use sqrust_core::{Diagnostic, FileContext, Rule, TokenKind};
use std::collections::HashSet;
use std::slice;

/// Names used on their own, without a table before or a column after them.
type BareNames = HashSet<String>;

pub struct UnusedTableAlias;

impl Rule for UnusedTableAlias {
    fn name(&self) -> &'static str {
        "Lint/UnusedTableAlias"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }
        let mut diags = Vec::new();
        for stmt in &ctx.statements {
            if let Statement::Query(q) = stmt {
                check_query(q, ctx, &bare_names(q, ctx), &mut diags);
            }
        }
        diags
    }
}

fn check_query(q: &Query, ctx: &FileContext, bare: &BareNames, diags: &mut Vec<Diagnostic>) {
    if let Some(with) = &q.with {
        for cte in &with.cte_tables {
            check_query(&cte.query, ctx, bare, diags);
        }
    }
    check_set_expr(&q.body, ctx, bare, diags);
}

fn check_set_expr(
    expr: &SetExpr,
    ctx: &FileContext,
    bare: &BareNames,
    diags: &mut Vec<Diagnostic>,
) {
    match expr {
        SetExpr::Select(sel) => check_select(sel, ctx, bare, diags),
        SetExpr::Query(q) => check_query(q, ctx, bare, diags),
        SetExpr::SetOperation { left, right, .. } => {
            check_set_expr(left, ctx, bare, diags);
            check_set_expr(right, ctx, bare, diags);
        }
        _ => {}
    }
}

fn check_select(sel: &Select, ctx: &FileContext, bare: &BareNames, diags: &mut Vec<Diagnostic>) {
    for twj in &sel.from {
        check_table_factor(&twj.relation, ctx, bare, diags);
        for join in &twj.joins {
            check_table_factor(&join.relation, ctx, bare, diags);
        }
    }
}

fn check_table_factor(
    tf: &TableFactor,
    ctx: &FileContext,
    bare: &BareNames,
    diags: &mut Vec<Diagnostic>,
) {
    match tf {
        TableFactor::Table { alias, .. } => {
            if let Some(table_alias) = alias {
                check_alias_used(&table_alias.name, ctx, bare, diags);
            }
        }
        TableFactor::Derived {
            subquery, alias, ..
        } => {
            check_query(subquery, ctx, bare, diags);
            if let Some(table_alias) = alias {
                check_alias_used(&table_alias.name, ctx, bare, diags);
            }
        }
        _ => {}
    }
}

fn check_alias_used(
    alias: &Ident,
    ctx: &FileContext,
    bare: &BareNames,
    diags: &mut Vec<Diagnostic>,
) {
    let is_bare = bare.contains(&identifier_key(alias, ctx.dialect.as_deref()));
    if is_bare || is_qualifier(&alias.value, ctx) {
        return;
    }
    let (line, col) = name_position(ctx, slice::from_ref(alias));
    diags.push(Diagnostic {
        rule: "Lint/UnusedTableAlias",
        message: format!(
            "Table alias '{}' is defined but never used as a qualifier",
            alias.value
        ),
        line,
        col,
    });
}

/// `row_to_json(u)` reads whole rows of the table `u`, so an alias can be used
/// without a column.
fn bare_names(query: &Query, ctx: &FileContext) -> BareNames {
    let mut names = BareNames::new();
    visit_query(query, &mut |expr| {
        if let Expr::Identifier(name) = expr {
            names.insert(identifier_key(name, ctx.dialect.as_deref()));
        }
    });
    names
}

/// True if the file has `alias.`, or a macro that takes the alias by name, as in
/// `{{ dbt_utils.star(ref('orders'), relation_alias='o') }}`.
fn is_qualifier(alias: &str, ctx: &FileContext) -> bool {
    let tokens = ctx.tokens();
    tokens
        .iter()
        .enumerate()
        .any(|(i, token)| match token.kind {
            TokenKind::Jinja => contains_word(token.text(&ctx.source), alias),
            _ => {
                let next = tokens.get(i + 1);
                is_name(ctx, token, alias) && next.is_some_and(|t| t.is_symbol(&ctx.source, '.'))
            }
        })
}
