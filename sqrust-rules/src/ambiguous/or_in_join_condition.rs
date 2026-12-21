use super::report_nodes;
use crate::tree::{join_condition, Node};
use sqlparser::ast::{BinaryOperator, Expr};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct OrInJoinCondition;

const MESSAGE: &str =
    "OR condition in JOIN ON clause; this may produce unintended cross-join-like results";

impl Rule for OrInJoinCondition {
    fn name(&self) -> &'static str {
        "Ambiguous/OrInJoinCondition"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        // The walk comes to a join first, and to the OR in its condition later.
        let mut or_in_join = Vec::new();
        report_nodes(ctx, self.name(), MESSAGE, |node| match node {
            Node::Join(join, _) => {
                or_in_join.extend(join_condition(join).and_then(find_or));
                false
            }
            Node::Expr(expr) if or_in_join.last().is_some_and(|or| std::ptr::eq(*or, expr)) => {
                or_in_join.pop();
                true
            }
            _ => false,
        })
    }
}

fn find_or(condition: &Expr) -> Option<&Expr> {
    match condition {
        Expr::BinaryOp {
            op: BinaryOperator::Or,
            ..
        } => Some(condition),
        Expr::BinaryOp { left, right, .. } => find_or(left).or_else(|| find_or(right)),
        Expr::Nested(inner) | Expr::UnaryOp { expr: inner, .. } => find_or(inner),
        _ => None,
    }
}
