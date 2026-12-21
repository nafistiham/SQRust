use sqrust_core::{apply_edits, line_spans, Diagnostic, FileContext, Region, Rule};
use std::ops::Range;

pub struct TrailingWhitespace;

impl Rule for TrailingWhitespace {
    fn name(&self) -> &'static str {
        "Layout/TrailingWhitespace"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        find_trailing(ctx)
            .map(|range| {
                let (line, col) = ctx.line_col(range.start);
                Diagnostic {
                    rule: self.name(),
                    message: "Trailing whitespace".to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }

    fn fix(&self, ctx: &FileContext) -> Option<String> {
        let edits: Vec<_> = find_trailing(ctx).map(|range| (range, "")).collect();
        apply_edits(&ctx.source, &edits)
    }
}

/// The whitespace at the end of each line, except where the line ends inside a
/// string. There it is part of the value.
fn find_trailing(ctx: &FileContext) -> impl Iterator<Item = Range<usize>> + '_ {
    line_spans(&ctx.source).filter_map(|line| {
        let text = &ctx.source[line.start..line.end];
        let trimmed = line.start + text.trim_end().len();
        let in_string = line.end > line.start
            && ctx
                .skip_map()
                .region(line.end - 1)
                .is_some_and(Region::is_verbatim);
        (trimmed < line.end && !in_string).then_some(trimmed..line.end)
    })
}
