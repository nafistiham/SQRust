use super::starts_line;
use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct NoMultipleStatementsOnLine;

impl Rule for NoMultipleStatementsOnLine {
    fn name(&self) -> &'static str {
        "Layout/NoMultipleStatementsOnLine"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let tokens = ctx.tokens();
        (1..tokens.len())
            .filter(|&next| {
                tokens[next - 1].is_symbol(&ctx.source, ';') && !starts_line(ctx, next)
            })
            .map(|next| {
                let (line, col) = line_col(&ctx.source, tokens[next].start);
                Diagnostic {
                    rule: self.name(),
                    message: "Multiple statements on the same line; each statement should be on its own line".to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}
