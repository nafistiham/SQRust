use super::{is_null, report_nodes};
use crate::tree::Node;
use sqlparser::ast::SelectItem;
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct SelectNullExpression;

const MESSAGE: &str = "Selecting a literal NULL without an alias; add an alias to clarify intent";

impl Rule for SelectNullExpression {
    fn name(&self) -> &'static str {
        "Ambiguous/SelectNullExpression"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        report_nodes(
            ctx,
            self.name(),
            MESSAGE,
            |node| matches!(node, Node::Item(SelectItem::UnnamedExpr(expr)) if is_null(expr)),
        )
    }
}
