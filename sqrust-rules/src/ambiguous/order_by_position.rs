use super::diagnostics;
use super::group_by_position::find_positions;
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct OrderByPosition;

const MESSAGE: &str = "Avoid positional ORDER BY references; use column names";

impl Rule for OrderByPosition {
    fn name(&self) -> &'static str {
        "Ambiguous/OrderByPosition"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        diagnostics(ctx, self.name(), find_positions(ctx, "ORDER", MESSAGE))
    }
}
