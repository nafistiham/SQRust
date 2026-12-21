use super::{is_named, report_nodes};
use crate::tree::{arguments, Node};
use sqlparser::ast::Expr;
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct CoalesceWithSingleArg;

const MESSAGE: &str =
    "COALESCE with a single argument is equivalent to the argument itself — add a fallback value or remove COALESCE";

impl Rule for CoalesceWithSingleArg {
    fn name(&self) -> &'static str {
        "Ambiguous/CoalesceWithSingleArg"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        report_nodes(ctx, self.name(), MESSAGE, |node| match node {
            Node::Expr(Expr::Function(function)) => {
                is_named(function, "COALESCE") && arguments(function).count() == 1
            }
            _ => false,
        })
    }
}
