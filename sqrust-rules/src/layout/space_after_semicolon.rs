use super::starts_line;
use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct SpaceAfterSemicolon;

impl Rule for SpaceAfterSemicolon {
    fn name(&self) -> &'static str {
        "Layout/SpaceAfterSemicolon"
    }

    /// `NoMultipleStatementsOnLine` reports the same lines.
    fn enabled_by_default(&self) -> bool {
        false
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let tokens = ctx.tokens();
        (1..tokens.len())
            .filter(|&next| {
                tokens[next - 1].is_symbol(&ctx.source, ';') && !starts_line(ctx, next)
            })
            .map(|next| {
                let (line, col) = line_col(&ctx.source, tokens[next - 1].start);
                Diagnostic {
                    rule: self.name(),
                    message: "Semicolon must be followed by a newline or end of file; each statement should be on its own line".to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}
