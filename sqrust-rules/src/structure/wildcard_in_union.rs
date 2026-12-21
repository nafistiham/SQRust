use super::start_of;
use sqrust_core::{Diagnostic, FileContext, Rule};
use sqlparser::ast::{Query, Select, SelectItem, SetExpr, Statement, With};

pub struct WildcardInUnion;

impl Rule for WildcardInUnion {
    fn name(&self) -> &'static str {
        "Structure/WildcardInUnion"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }
        let mut diags = Vec::new();
        for stmt in &ctx.statements {
            if let Statement::Query(q) = stmt {
                check_query(q, self.name(), &mut diags, false);
            }
        }
        diags
    }
}

/// `in_union` is true when this query is a branch of a UNION/INTERSECT/EXCEPT.
fn check_query(q: &Query, rule: &'static str, diags: &mut Vec<Diagnostic>, in_union: bool) {
    if let Some(With { cte_tables, .. }) = &q.with {
        for cte in cte_tables {
            check_query(&cte.query, rule, diags, false);
        }
    }
    check_set_expr(&q.body, rule, diags, in_union);
}

fn check_set_expr(body: &SetExpr, rule: &'static str, diags: &mut Vec<Diagnostic>, in_union: bool) {
    match body {
        SetExpr::Select(sel) if in_union => {
            if let Some((line, col)) = wildcard_position(sel) {
                diags.push(Diagnostic {
                    rule,
                    message: "SELECT * in a UNION/INTERSECT/EXCEPT branch is fragile; list columns explicitly".to_string(),
                    line,
                    col,
                });
            }
        }
        SetExpr::SetOperation { left, right, .. } => {
            check_set_expr(left, rule, diags, true);
            check_set_expr(right, rule, diags, true);
        }
        SetExpr::Query(q) => check_query(q, rule, diags, in_union),
        _ => {}
    }
}

/// The first `*` or `t.*` that `select` lists.
pub(super) fn wildcard_position(select: &Select) -> Option<(usize, usize)> {
    select.projection.iter().find_map(|item| match item {
        SelectItem::Wildcard(options) | SelectItem::QualifiedWildcard(_, options) => {
            start_of(options.wildcard_token.0.span)
        }
        _ => None,
    })
}
