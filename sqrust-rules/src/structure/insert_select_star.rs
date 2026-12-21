use super::wildcard_in_union::wildcard_position;
use sqrust_core::{Diagnostic, FileContext, Rule};
use sqlparser::ast::{SetExpr, Statement};

pub struct InsertSelectStar;

impl Rule for InsertSelectStar {
    fn name(&self) -> &'static str {
        "Structure/InsertSelectStar"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        // Skip files that failed to parse — AST may be incomplete.
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        let mut diags = Vec::new();

        for stmt in &ctx.statements {
            let Statement::Insert(insert) = stmt else {
                continue;
            };
            let source = insert.source.as_ref();
            if let Some((line, col)) = source.and_then(|query| find_wildcard(&query.body)) {
                diags.push(Diagnostic {
                    rule: self.name(),
                    message: "INSERT ... SELECT * is fragile — the column order of the source \
                              table may change silently. Specify explicit columns instead"
                        .to_string(),
                    line,
                    col,
                });
            }
        }

        diags
    }
}

/// The position of the first wildcard (`*` or `table.*`) that supplies the
/// inserted rows, in any branch of a UNION. One in a derived table doesn't
/// decide the columns, so it is left alone.
fn find_wildcard(body: &SetExpr) -> Option<(usize, usize)> {
    match body {
        SetExpr::Select(sel) => wildcard_position(sel),
        SetExpr::Query(inner) => find_wildcard(&inner.body),
        SetExpr::SetOperation { left, right, .. } => {
            find_wildcard(left).or_else(|| find_wildcard(right))
        }
        _ => None,
    }
}
