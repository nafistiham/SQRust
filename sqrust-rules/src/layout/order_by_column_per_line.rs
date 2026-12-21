use super::select_column_per_line::inline_commas;
use super::{phrase_at, spans_lines};
use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct OrderByColumnPerLine;

/// What can follow the columns of an ORDER BY, window frames included.
const ORDER_BY_ENDS: &[&[&str]] = &[
    &["LIMIT"],
    &["OFFSET"],
    &["FETCH"],
    &["HAVING"],
    &["QUALIFY"],
    &["UNION"],
    &["INTERSECT"],
    &["EXCEPT"],
    &["ROWS"],
    &["RANGE"],
    &["GROUPS"],
    &["FOR"],
    &["WITH"],
    &["SELECT"],
];

impl Rule for OrderByColumnPerLine {
    fn name(&self) -> &'static str {
        "Layout/OrderByColumnPerLine"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let tokens = ctx.tokens();
        (0..tokens.len())
            .filter(|&i| phrase_at(ctx, i, &["ORDER", "BY"]) && spans_lines(ctx, i))
            .flat_map(|i| inline_commas(ctx, i + 2, ORDER_BY_ENDS))
            .map(|comma| {
                let (line, col) = line_col(&ctx.source, tokens[comma].start);
                Diagnostic {
                    rule: self.name(),
                    message: "In multi-line ORDER BY, each column should be on its own line"
                        .to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}
