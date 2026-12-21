use super::diagnostics;
use super::group_by_position::{by_lists, has_direction};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct ImplicitOrderDirection;

const MESSAGE: &str = "ORDER BY expression has no explicit direction — add ASC or DESC to make sort order unambiguous";

impl Rule for ImplicitOrderDirection {
    fn name(&self) -> &'static str {
        "Ambiguous/ImplicitOrderDirection"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let found = by_lists(ctx, "ORDER")
            .flat_map(|(_, items)| items)
            .filter(|item| has_direction(ctx, item) == Some(false))
            .map(|item| (item[0].start, MESSAGE.to_string()))
            .collect();
        diagnostics(ctx, self.name(), found)
    }
}
