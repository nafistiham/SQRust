use super::diagnostics;
use super::group_by_position::{by_lists, is_position};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct InconsistentColumnReference;

impl Rule for InconsistentColumnReference {
    fn name(&self) -> &'static str {
        "Ambiguous/InconsistentColumnReference"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let mut found = Vec::new();
        for keyword in ["GROUP", "ORDER"] {
            for (start, items) in by_lists(ctx, keyword) {
                let positions = items.iter().filter(|item| is_position(ctx, item)).count();
                if positions > 0 && positions < items.len() {
                    let message = format!(
                        "{keyword} BY mixes positional column references (e.g. 1) \
                         with named references; use one style consistently"
                    );
                    found.push((ctx.tokens()[start].start, message));
                }
            }
        }
        diagnostics(ctx, self.name(), found)
    }
}
