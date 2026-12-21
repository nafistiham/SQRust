use super::select_column_per_line::{inline_commas, select_lists, SELECT_LIST_ENDS};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct SelectTargetNewLine;

impl Rule for SelectTargetNewLine {
    fn name(&self) -> &'static str {
        "Layout/SelectTargetNewLine"
    }

    /// `SelectColumnPerLine` reports the same lines and accepts a short list on
    /// the line of its `SELECT`.
    fn enabled_by_default(&self) -> bool {
        false
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        select_lists(ctx)
            .filter_map(|first| inline_commas(ctx, first, SELECT_LIST_ENDS).next())
            .map(|comma| {
                let (line, col) = ctx.line_col(ctx.tokens()[comma].end);
                Diagnostic {
                    rule: self.name(),
                    message:
                        "Multiple SELECT columns on the same line; put each column on its own line"
                            .to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}
