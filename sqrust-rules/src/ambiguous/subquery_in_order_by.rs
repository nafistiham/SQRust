use super::{has_subquery, report_nodes};
use crate::tree::Node;
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct SubqueryInOrderBy;

const MESSAGE: &str = "Subquery in ORDER BY is ambiguous and potentially expensive";

impl Rule for SubqueryInOrderBy {
    fn name(&self) -> &'static str {
        "Ambiguous/SubqueryInOrderBy"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        report_nodes(
            ctx,
            self.name(),
            MESSAGE,
            |node| matches!(node, Node::OrderBy(item, _) if has_subquery(&item.expr)),
        )
    }
}
