use super::{is_null, report_nodes};
use crate::tree::Node;
use sqlparser::ast::Expr;
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct BetweenNullBoundary;

const MESSAGE: &str =
    "BETWEEN with a NULL boundary always evaluates to NULL — the condition is never TRUE";

impl Rule for BetweenNullBoundary {
    fn name(&self) -> &'static str {
        "Ambiguous/BetweenNullBoundary"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        report_nodes(ctx, self.name(), MESSAGE, |node| match node {
            Node::Expr(Expr::Between { low, high, .. }) => is_null(low) || is_null(high),
            _ => false,
        })
    }
}
