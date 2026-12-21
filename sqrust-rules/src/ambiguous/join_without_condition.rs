use super::implicit_cross_join::is_correlated;
use super::report_nodes;
use crate::tree::{join_constraint, Node};
use sqlparser::ast::{JoinConstraint, JoinOperator};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct JoinWithoutCondition;

const MESSAGE: &str = "JOIN without ON or USING condition; this will produce a cross join";

impl Rule for JoinWithoutCondition {
    fn name(&self) -> &'static str {
        "Ambiguous/JoinWithoutCondition"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        report_nodes(ctx, self.name(), MESSAGE, |node| {
            let Node::Join(join, select) = node else {
                return false;
            };
            // An ASOF join has its MATCH_CONDITION.
            let is_asof = matches!(join.join_operator, JoinOperator::AsOf { .. });
            matches!(join_constraint(join), Some(JoinConstraint::None))
                && !is_asof
                && !is_correlated(&join.relation, select)
        })
    }
}
