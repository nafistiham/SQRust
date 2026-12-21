use super::report_nodes;
use crate::tree::Node;
use sqlparser::ast::{Expr, WindowType};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct WindowFunctionWithoutPartition;

const MESSAGE: &str =
    "Window function has ORDER BY but no PARTITION BY; all rows are treated as one partition";

impl Rule for WindowFunctionWithoutPartition {
    fn name(&self) -> &'static str {
        "Ambiguous/WindowFunctionWithoutPartition"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        report_nodes(ctx, self.name(), MESSAGE, |node| match node {
            Node::Expr(Expr::Function(function)) => matches!(
                &function.over,
                Some(WindowType::WindowSpec(window))
                    if window.partition_by.is_empty() && !window.order_by.is_empty()
            ),
            _ => false,
        })
    }
}
