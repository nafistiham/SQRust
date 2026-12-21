use super::implicit_cross_join::joins_by_comma;
use super::report_nodes;
use crate::tree::Node;
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct MixedJoinTypes;

const MESSAGE: &str =
    "Mixing JOIN with comma-separated tables in one FROM clause; JOIN binds first, so write every join out";

impl Rule for MixedJoinTypes {
    fn name(&self) -> &'static str {
        "Ambiguous/MixedJoinTypes"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        report_nodes(ctx, self.name(), MESSAGE, |node| match node {
            Node::From(select) => {
                joins_by_comma(select) && select.from.iter().any(|tables| !tables.joins.is_empty())
            }
            _ => false,
        })
    }
}
