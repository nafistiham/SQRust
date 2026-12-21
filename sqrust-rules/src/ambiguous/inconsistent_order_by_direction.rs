use super::diagnostics;
use super::group_by_position::{by_lists, has_direction};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct InconsistentOrderByDirection;

const MESSAGE: &str =
    "ORDER BY mixes explicit direction (ASC/DESC) with implicit; specify direction for all columns";

impl Rule for InconsistentOrderByDirection {
    fn name(&self) -> &'static str {
        "Ambiguous/InconsistentOrderByDirection"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let found = by_lists(ctx, "ORDER")
            .filter(|(_, items)| {
                let has_item = |direction| {
                    let mut items = items.iter();
                    items.any(|item| has_direction(ctx, item) == Some(direction))
                };
                has_item(true) && has_item(false)
            })
            .map(|(order, _)| (ctx.tokens()[order].start, MESSAGE.to_string()))
            .collect();
        diagnostics(ctx, self.name(), found)
    }
}
