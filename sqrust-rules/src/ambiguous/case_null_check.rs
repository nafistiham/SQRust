use super::{is_null, report_nodes};
use crate::tree::Node;
use sqlparser::ast::{BinaryOperator, Expr};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct CaseNullCheck;

const MESSAGE: &str = "CASE WHEN col = NULL will never match — use IS NULL or IS NOT NULL instead";

impl Rule for CaseNullCheck {
    fn name(&self) -> &'static str {
        "Ambiguous/CaseNullCheck"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        report_nodes(ctx, self.name(), MESSAGE, |node| match node {
            Node::When {
                operand: Some(_),
                condition,
            } => is_null(condition),
            Node::When {
                operand: None,
                condition,
            } => compares_with_null(condition),
            _ => false,
        })
    }
}

fn compares_with_null(condition: &Expr) -> bool {
    matches!(
        condition,
        Expr::BinaryOp { left, op: BinaryOperator::Eq | BinaryOperator::NotEq, right }
            if is_null(left) || is_null(right)
    )
}
