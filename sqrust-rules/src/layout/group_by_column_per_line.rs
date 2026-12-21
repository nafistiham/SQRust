use super::select_column_per_line::inline_commas;
use super::{phrase_at, spans_lines};
use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct GroupByColumnPerLine;

/// What can follow the columns of a GROUP BY.
const GROUP_BY_ENDS: &[&[&str]] = &[
    &["HAVING"],
    &["WINDOW"],
    &["QUALIFY"],
    &["ORDER"],
    &["LIMIT"],
    &["UNION"],
    &["INTERSECT"],
    &["EXCEPT"],
    &["WITH"],
    &["SELECT"],
];

impl Rule for GroupByColumnPerLine {
    fn name(&self) -> &'static str {
        "Layout/GroupByColumnPerLine"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let tokens = ctx.tokens();
        (0..tokens.len())
            .filter(|&i| phrase_at(ctx, i, &["GROUP", "BY"]) && spans_lines(ctx, i))
            .flat_map(|i| inline_commas(ctx, i + 2, GROUP_BY_ENDS))
            .map(|comma| {
                let (line, col) = line_col(&ctx.source, tokens[comma].start);
                Diagnostic {
                    rule: self.name(),
                    message: "In multi-line GROUP BY, each column should be on its own line"
                        .to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}
