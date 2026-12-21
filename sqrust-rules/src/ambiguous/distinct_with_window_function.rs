use super::{parts, report_nodes};
use crate::tree::Node;
use sqlparser::ast::{Expr, SelectItem};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct DistinctWithWindowFunction;

const MESSAGE: &str =
    "DISTINCT with window functions may produce unexpected results — window functions run before DISTINCT is applied";

impl Rule for DistinctWithWindowFunction {
    fn name(&self) -> &'static str {
        "Ambiguous/DistinctWithWindowFunction"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        report_nodes(ctx, self.name(), MESSAGE, |node| match node {
            Node::Select(select) => {
                select.distinct.is_some() && select.projection.iter().any(has_window_function)
            }
            _ => false,
        })
    }
}

fn has_window_function(item: &SelectItem) -> bool {
    match item {
        SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. } => parts(expr)
            .iter()
            .any(|part| matches!(part, Expr::Function(function) if function.over.is_some())),
        _ => false,
    }
}
