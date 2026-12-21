use super::lowercase_words;
use crate::ambiguous::diagnostics;
use sqrust_core::{apply_edits, Diagnostic, FileContext, Rule};
use std::ops::Range;

/// SQL boolean/null literals that must be written in UPPERCASE (SQLFluff CP04).
///
/// Flags `true`, `false`, and `null` (in any capitalisation) that are not
/// already fully uppercase.  Occurrences inside string literals, comments, or
/// quoted identifiers are ignored, and so is a column that shares the name, as
/// in `t.null`.
pub struct Literals;

/// The three literals we care about, stored in their canonical uppercase form.
const LITERALS: &[&str] = &["TRUE", "FALSE", "NULL"];

impl Rule for Literals {
    fn name(&self) -> &'static str {
        "Capitalisation/Literals"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let found = find_literals(ctx).map(|(range, literal)| {
            let word = &ctx.source[range.clone()];
            (
                range.start,
                format!("Literal '{word}' should be '{literal}'"),
            )
        });
        diagnostics(ctx, self.name(), found.collect())
    }

    fn fix(&self, ctx: &FileContext) -> Option<String> {
        apply_edits(&ctx.source, &find_literals(ctx).collect::<Vec<_>>())
    }
}

/// Every literal that isn't uppercase, with its uppercase form.
fn find_literals(ctx: &FileContext) -> impl Iterator<Item = (Range<usize>, &'static str)> + '_ {
    lowercase_words(ctx, LITERALS).map(|(i, literal)| {
        let token = &ctx.tokens()[i];
        (token.start..token.end, literal)
    })
}
