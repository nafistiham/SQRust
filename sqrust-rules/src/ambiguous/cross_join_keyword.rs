use super::implicit_cross_join::is_correlated;
use super::report_nodes;
use crate::tree::Node;
use sqlparser::ast::JoinOperator;
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct CrossJoinKeyword;

const MESSAGE: &str = "CROSS JOIN produces a Cartesian product; verify this is intentional";

impl Rule for CrossJoinKeyword {
    fn name(&self) -> &'static str {
        "Ambiguous/CrossJoinKeyword"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        report_nodes(ctx, self.name(), MESSAGE, |node| match node {
            Node::Join(join, select) => {
                matches!(join.join_operator, JoinOperator::CrossJoin)
                    && !is_correlated(&join.relation, select)
            }
            _ => false,
        })
    }
}
