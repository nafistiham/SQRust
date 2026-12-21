use super::{is_comparison, report_nodes};
use crate::tree::Node;
use sqlparser::ast::Expr;
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct ChainedComparisons;

const MESSAGE: &str = "Chained comparison 'a < b < c' is ambiguous; use 'a < b AND b < c' instead";

impl Rule for ChainedComparisons {
    fn name(&self) -> &'static str {
        "Ambiguous/ChainedComparisons"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        report_nodes(
            ctx,
            self.name(),
            MESSAGE,
            |node| matches!(node, Node::Expr(expr) if compares_a_comparison(expr)),
        )
    }
}

fn compares_a_comparison(expr: &Expr) -> bool {
    let Expr::BinaryOp { left, op, .. } = expr else {
        return false;
    };
    is_comparison(op) && matches!(left.as_ref(), Expr::BinaryOp { op, .. } if is_comparison(op))
}
