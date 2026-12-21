use super::report_nodes;
use crate::tree::Node;
use sqlparser::ast::{Expr, SelectItem, SetExpr};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct ExistsSelectList;

const MESSAGE: &str =
    "SELECT list inside EXISTS is ignored — use EXISTS (SELECT 1 ...) or EXISTS (SELECT * ...) for clarity";

impl Rule for ExistsSelectList {
    fn name(&self) -> &'static str {
        "Ambiguous/ExistsSelectList"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        report_nodes(ctx, self.name(), MESSAGE, |node| match node {
            Node::Expr(Expr::Exists { subquery, .. }) => match subquery.body.as_ref() {
                SetExpr::Select(select) => select.projection.iter().any(is_column),
                _ => false,
            },
            _ => false,
        })
    }
}

fn is_column(item: &SelectItem) -> bool {
    match item {
        SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. } => {
            matches!(expr, Expr::Identifier(_) | Expr::CompoundIdentifier(_))
        }
        _ => false,
    }
}
