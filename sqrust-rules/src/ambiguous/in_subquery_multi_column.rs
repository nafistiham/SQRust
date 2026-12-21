use super::diagnostics;
use crate::tree::{Node, Tree};
use sqlparser::ast::{Expr, SelectItem, SetExpr};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct InSubqueryMultiColumn;

impl Rule for InSubqueryMultiColumn {
    fn name(&self) -> &'static str {
        "Ambiguous/InSubqueryMultiColumn"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let mut found = Vec::new();
        Tree::new(ctx).walk(|node, at| {
            let Node::Expr(Expr::InSubquery { expr, subquery, .. }) = node else {
                return;
            };
            // `(a, b) IN (SELECT a, b ...)` compares whole rows.
            let is_row = matches!(expr.as_ref(), Expr::Tuple(_));
            let columns = count_columns(&subquery.body);
            if !is_row && columns > 1 {
                let message = format!(
                    "IN subquery selects {columns} columns — \
                     an IN subquery must return exactly one column for portability"
                );
                found.push((at, message));
            }
        });
        diagnostics(ctx, self.name(), found)
    }
}

/// How many columns a query is known to have. A `*` doesn't count.
fn count_columns(body: &SetExpr) -> usize {
    match body {
        SetExpr::Select(select) => {
            let is_column = |item: &&SelectItem| {
                matches!(
                    item,
                    SelectItem::UnnamedExpr(_) | SelectItem::ExprWithAlias { .. }
                )
            };
            select.projection.iter().filter(is_column).count()
        }
        SetExpr::SetOperation { left, .. } => count_columns(left),
        SetExpr::Query(query) => count_columns(&query.body),
        _ => 0,
    }
}
