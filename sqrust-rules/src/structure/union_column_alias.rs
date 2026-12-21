use super::{offset_of, start_of};
use sqlparser::ast::{
    Ident, Query, Select, SelectItem, SetExpr, SetOperator, SetQuantifier, Statement,
};
use sqrust_core::{line_col, Diagnostic, FileContext, Rule, Token, TokenKind};

pub struct UnionColumnAlias;

impl Rule for UnionColumnAlias {
    fn name(&self) -> &'static str {
        "Structure/UnionColumnAlias"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        let mut diags = Vec::new();

        for stmt in &ctx.statements {
            if let Statement::Query(query) = stmt {
                check_query(query, ctx, &mut diags);
            }
        }

        diags
    }
}

fn check_query(query: &Query, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    // Check CTEs.
    if let Some(with) = &query.with {
        for cte in &with.cte_tables {
            check_query(&cte.query, ctx, diags);
        }
    }

    check_set_expr(&query.body, ctx, diags);
}

fn check_set_expr(expr: &SetExpr, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    match expr {
        SetExpr::Select(_) => {}
        SetExpr::Query(inner) => {
            check_query(inner, ctx, diags);
        }
        SetExpr::SetOperation {
            op,
            left,
            right,
            set_quantifier,
        } => {
            if *op == SetOperator::Union && !matches_by_name(set_quantifier) {
                // `right` is always a non-first branch in sqlparser-rs UNION chains.
                collect_aliases_from_non_first_branch(right, ctx, diags);
                // Recurse into `left` — may contain more UNION operations.
                check_set_expr(left, ctx, diags);
            } else {
                // INTERSECT / EXCEPT / BY NAME — just recurse without flagging.
                check_set_expr(left, ctx, diags);
                check_set_expr(right, ctx, diags);
            }
        }
        _ => {}
    }
}

/// Collect all aliases from a non-first UNION branch's SELECT projection.
fn collect_aliases_from_non_first_branch(
    expr: &SetExpr,
    ctx: &FileContext,
    diags: &mut Vec<Diagnostic>,
) {
    match expr {
        SetExpr::Select(sel) => {
            for item in &sel.projection {
                if let SelectItem::ExprWithAlias { alias, .. } = item {
                    let (line, col) = alias_position(ctx, sel, alias).unwrap_or((1, 1));
                    diags.push(Diagnostic {
                        rule: "Structure/UnionColumnAlias",
                        message: "Column alias in non-first UNION branch is ignored — aliases only apply to the first SELECT"
                            .to_string(),
                        line,
                        col,
                    });
                }
            }
        }
        SetExpr::Query(inner) => {
            // Wrapped query — check its body.
            collect_aliases_from_non_first_branch(&inner.body, ctx, diags);
        }
        // Here the aliases pair up the columns of this branch's own parts.
        SetExpr::SetOperation { set_quantifier, .. } if matches_by_name(set_quantifier) => {
            check_set_expr(expr, ctx, diags);
        }
        // Nested set operations in non-first branch — recurse.
        SetExpr::SetOperation {
            op, left, right, ..
        } => {
            if *op == SetOperator::Union {
                collect_aliases_from_non_first_branch(right, ctx, diags);
                collect_aliases_from_non_first_branch(left, ctx, diags);
            } else {
                collect_aliases_from_non_first_branch(left, ctx, diags);
                collect_aliases_from_non_first_branch(right, ctx, diags);
            }
        }
        _ => {}
    }
}

/// True for `UNION BY NAME`, which pairs columns by alias and not by position.
fn matches_by_name(quantifier: &SetQuantifier) -> bool {
    matches!(
        quantifier,
        SetQuantifier::ByName | SetQuantifier::AllByName | SetQuantifier::DistinctByName
    )
}

fn alias_position(ctx: &FileContext, sel: &Select, alias: &Ident) -> Option<(usize, usize)> {
    start_of(alias.span)
        .or_else(|| string_alias_position(ctx, sel, alias))
        .or_else(|| start_of(sel.select_token.0.span))
}

/// The parser gives no position for an alias that is a string, as in
/// `SELECT 1 AS 'x'`.
fn string_alias_position(ctx: &FileContext, sel: &Select, alias: &Ident) -> Option<(usize, usize)> {
    let source = &ctx.source;
    let select = offset_of(ctx.sql(), sel.select_token.0.span.start)?;
    let tokens = &ctx.tokens()[ctx.tokens().partition_point(|t| t.start < select)..];
    let is_alias = |token: &Token| {
        token.kind == TokenKind::String
            && token.text(source).trim_matches(['\'', '"']) == alias.value
    };
    // In `SELECT 'x' AS 'x'` the first one is a value. AS may be left out.
    let after_as = tokens
        .windows(2)
        .find(|pair| pair[0].is_word(source, "AS") && is_alias(&pair[1]));
    let token = after_as
        .map(|pair| &pair[1])
        .or_else(|| tokens.iter().find(|t| is_alias(t)))?;
    Some(line_col(source, token.start))
}
