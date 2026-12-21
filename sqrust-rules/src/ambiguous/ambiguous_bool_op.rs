use super::report_nodes;
use crate::tree::Node;
use sqlparser::ast::{BinaryOperator, Expr};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct AmbiguousBoolOp;

const MESSAGE: &str = "AND and OR mixed without parentheses; add parentheses to clarify precedence";

impl Rule for AmbiguousBoolOp {
    fn name(&self) -> &'static str {
        "Ambiguous/AmbiguousBoolOp"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        report_nodes(
            ctx,
            self.name(),
            MESSAGE,
            |node| matches!(node, Node::Expr(expr) if mixes_and_with_or(expr)),
        )
    }
}

/// True for an AND directly inside an OR, or the other way around. Parentheses
/// would be a node in between.
fn mixes_and_with_or(expr: &Expr) -> bool {
    let Expr::BinaryOp { left, op, right } = expr else {
        return false;
    };
    let other = match op {
        BinaryOperator::And => BinaryOperator::Or,
        BinaryOperator::Or => BinaryOperator::And,
        _ => return false,
    };
    let is_other = |side: &Expr| matches!(side, Expr::BinaryOp { op, .. } if *op == other);
    is_other(left) || is_other(right)
}
