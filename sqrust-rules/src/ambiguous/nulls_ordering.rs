use super::group_by_position::by_lists;
use super::{diagnostics, is_dialect};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct NullsOrdering;

const MESSAGE: &str =
    "ORDER BY without NULLS FIRST/NULLS LAST is ambiguous; NULL sort order varies by database";

impl Rule for NullsOrdering {
    fn name(&self) -> &'static str {
        "Ambiguous/NullsOrdering"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        // MySQL has no NULLS FIRST.
        if is_dialect(ctx, &["mysql"]) {
            return Vec::new();
        }
        let found = by_lists(ctx, "ORDER")
            .filter(|(_, items)| {
                let mut tokens = items.iter().copied().flatten();
                !tokens.any(|token| token.is_word(&ctx.source, "NULLS"))
            })
            .map(|(order, _)| (ctx.tokens()[order].start, MESSAGE.to_string()))
            .collect();
        diagnostics(ctx, self.name(), found)
    }
}
