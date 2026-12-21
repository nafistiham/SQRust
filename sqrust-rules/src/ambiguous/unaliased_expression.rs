use super::report_nodes;
use crate::tree::Node;
use sqlparser::ast::{Expr, SelectItem};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct UnaliasedExpression;

const MESSAGE: &str = "Expression in SELECT should have an explicit alias";

impl Rule for UnaliasedExpression {
    fn name(&self) -> &'static str {
        "Ambiguous/UnaliasedExpression"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        report_nodes(ctx, self.name(), MESSAGE, |node| match node {
            Node::Item(SelectItem::UnnamedExpr(expr)) => {
                !matches!(expr, Expr::Identifier(_) | Expr::CompoundIdentifier(_))
            }
            _ => false,
        })
    }
}
