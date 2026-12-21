use super::report_nodes;
use crate::tree::Node;
use sqlparser::ast::JoinOperator;
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct FullOuterJoin;

const MESSAGE: &str =
    "FULL OUTER JOIN may produce unintentionally large results; verify this is intentional";

impl Rule for FullOuterJoin {
    fn name(&self) -> &'static str {
        "Ambiguous/FullOuterJoin"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        report_nodes(ctx, self.name(), MESSAGE, |node| match node {
            Node::Join(join, _) => matches!(join.join_operator, JoinOperator::FullOuter(_)),
            _ => false,
        })
    }
}
