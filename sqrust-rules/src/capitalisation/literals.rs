use sqrust_core::{apply_edits, is_word_byte, line_col, Diagnostic, FileContext, Rule};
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
        find_literals(ctx)
            .into_iter()
            .map(|(range, literal)| {
                let (line, col) = line_col(&ctx.source, range.start);
                Diagnostic {
                    rule: self.name(),
                    message: format!("Literal '{}' should be '{}'", &ctx.source[range], literal),
                    line,
                    col,
                }
            })
            .collect()
    }

    fn fix(&self, ctx: &FileContext) -> Option<String> {
        apply_edits(&ctx.source, &find_literals(ctx))
    }
}

/// Every literal that isn't uppercase, with its uppercase form.
fn find_literals(ctx: &FileContext) -> Vec<(Range<usize>, &'static str)> {
    let bytes = ctx.source.as_bytes();
    let skip = ctx.skip_map();
    let is_word = |i: usize| skip.is_code(i) && is_word_byte(bytes[i]);

    let mut found = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if !is_word(i) {
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len() && is_word(i) {
            i += 1;
        }
        let word = &ctx.source[start..i];
        let is_column = start > 0 && bytes[start - 1] == b'.';
        let literal = LITERALS.iter().find(|l| l.eq_ignore_ascii_case(word));
        if let Some(&literal) = literal {
            if !is_column && word != literal {
                found.push((start..i, literal));
            }
        }
    }
    found
}
