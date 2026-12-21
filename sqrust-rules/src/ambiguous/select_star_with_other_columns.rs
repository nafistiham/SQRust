use super::report_nodes;
use crate::tree::Node;
use sqlparser::ast::SelectItem;
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct SelectStarWithOtherColumns;

const MESSAGE: &str =
    "Avoid mixing SELECT * with explicit columns; either use * alone or list all columns explicitly";

impl Rule for SelectStarWithOtherColumns {
    fn name(&self) -> &'static str {
        "Ambiguous/SelectStarWithOtherColumns"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        report_nodes(ctx, self.name(), MESSAGE, |node| match node {
            Node::Select(select) => {
                select.projection.iter().any(is_wildcard)
                    && !select.projection.iter().all(is_wildcard)
            }
            _ => false,
        })
    }
}

fn is_wildcard(item: &SelectItem) -> bool {
    matches!(
        item,
        SelectItem::Wildcard(_) | SelectItem::QualifiedWildcard(..)
    )
}
