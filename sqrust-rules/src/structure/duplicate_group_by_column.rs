use super::{keywords_after, start_of};
use sqlparser::ast::{Expr, GroupByExpr, Query, Select, SetExpr, Spanned, Statement};
use sqrust_core::{Diagnostic, FileContext, Rule, SkipMap};

pub struct DuplicateGroupByColumn;

impl Rule for DuplicateGroupByColumn {
    fn name(&self) -> &'static str {
        "Structure/DuplicateGroupByColumn"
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
    // Visit CTEs first.
    if let Some(with) = &query.with {
        for cte in &with.cte_tables {
            check_query(&cte.query, ctx, diags);
        }
    }

    check_set_expr(&query.body, ctx, diags);
}

fn check_set_expr(expr: &SetExpr, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    match expr {
        SetExpr::Select(sel) => {
            check_select(sel, ctx, diags);
        }
        SetExpr::Query(inner) => {
            check_query(inner, ctx, diags);
        }
        SetExpr::SetOperation { left, right, .. } => {
            check_set_expr(left, ctx, diags);
            check_set_expr(right, ctx, diags);
        }
        _ => {}
    }
}

fn check_select(sel: &Select, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    if let GroupByExpr::Expressions(exprs, _) = &sel.group_by {
        let mut seen: Vec<String> = Vec::new();
        for expr in exprs {
            let normalized = comparison_key(expr);
            if seen.contains(&normalized) {
                let select = sel.select_token.0.span.start;
                let (line, col) = start_of(expr.span())
                    .or_else(|| keywords_after(ctx, select, 0, "GROUP BY"))
                    .unwrap_or((1, 1));
                diags.push(Diagnostic {
                    rule: "Structure/DuplicateGroupByColumn",
                    message: format!(
                        "GROUP BY contains duplicate column '{}'; remove the redundant grouping key",
                        expr
                    ),
                    line,
                    col,
                });
                // Report once per GROUP BY clause (first duplicate found).
                break;
            }
            seen.push(normalized);
        }
    }
    // GroupByExpr::All — skip; not a column list we can meaningfully deduplicate.
}

/// The text of `expr` to compare it by. Case is ignored except in strings and
/// quoted names, where `"Name"` and `"name"` differ.
pub(super) fn comparison_key(expr: &Expr) -> String {
    let text = expr.to_string();
    let skip = SkipMap::build(&text, None);
    let fold = |(i, c): (usize, char)| {
        if skip.is_code(i) {
            c.to_ascii_lowercase()
        } else {
            c
        }
    };
    text.char_indices().map(fold).collect()
}
