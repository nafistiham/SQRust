use super::{has_subquery, report_nodes};
use crate::tree::Node;
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct SubqueryInGroupBy;

const MESSAGE: &str = "Subquery in GROUP BY is non-standard and unsupported by most databases";

impl Rule for SubqueryInGroupBy {
    fn name(&self) -> &'static str {
        "Ambiguous/SubqueryInGroupBy"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        report_nodes(
            ctx,
            self.name(),
            MESSAGE,
            |node| matches!(node, Node::GroupBy(expr) if has_subquery(expr)),
        )
    }
}
