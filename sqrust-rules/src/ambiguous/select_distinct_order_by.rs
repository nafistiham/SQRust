use super::diagnostics;
use crate::tree::{Node, Tree};
use sqlparser::ast::{Distinct, Expr, Ident, SelectItem, SetExpr};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct SelectDistinctOrderBy;

impl Rule for SelectDistinctOrderBy {
    fn name(&self) -> &'static str {
        "Ambiguous/SelectDistinctOrderBy"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let mut found = Vec::new();
        Tree::new(ctx).walk(|node, at| {
            let Node::OrderBy(item, query) = node else {
                return;
            };
            let SetExpr::Select(select) = query.body.as_ref() else {
                return;
            };
            let Some(column) = column_name(&item.expr).and_then(|names| names.last()) else {
                return;
            };
            let is_distinct = matches!(select.distinct, Some(Distinct::Distinct));
            if is_distinct && !select.projection.iter().any(|i| selects(i, &item.expr)) {
                let message = format!(
                    "SELECT DISTINCT with ORDER BY column '{}' not in SELECT list \
                     — behavior is undefined or an error in most databases",
                    column.value.to_ascii_lowercase()
                );
                found.push((at, message));
            }
        });
        diagnostics(ctx, self.name(), found)
    }
}

/// True if a select item is the column, or has its name as an alias.
pub(super) fn selects(item: &SelectItem, column: &Expr) -> bool {
    match item {
        SelectItem::Wildcard(_) | SelectItem::QualifiedWildcard(..) => true,
        SelectItem::UnnamedExpr(expr) => is_same_column(expr, column),
        SelectItem::ExprWithAlias { expr, alias } => {
            let is_alias = matches!(
                column,
                Expr::Identifier(name) if name.value.eq_ignore_ascii_case(&alias.value)
            );
            is_alias || is_same_column(expr, column)
        }
    }
}

/// True if both are names of columns, and possibly of the same one. A table or
/// schema counts only if both have it.
fn is_same_column(a: &Expr, b: &Expr) -> bool {
    let (Some(a), Some(b)) = (column_name(a), column_name(b)) else {
        return false;
    };
    let mut pairs = a.iter().rev().zip(b.iter().rev());
    pairs.all(|(a, b)| a.value.eq_ignore_ascii_case(&b.value))
}

fn column_name(expr: &Expr) -> Option<&[Ident]> {
    match expr {
        Expr::Identifier(name) => Some(std::slice::from_ref(name)),
        Expr::CompoundIdentifier(names) => Some(names),
        _ => None,
    }
}
