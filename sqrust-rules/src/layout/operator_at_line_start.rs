use super::starts_line;
use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct OperatorAtLineStart;

impl Rule for OperatorAtLineStart {
    fn name(&self) -> &'static str {
        "Layout/OperatorAtLineStart"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let tokens = ctx.tokens();
        (0..tokens.len())
            .filter(|&i| i + 1 == tokens.len() || starts_line(ctx, i + 1))
            .filter_map(|i| {
                let operator = ["AND", "OR"]
                    .into_iter()
                    .find(|word| tokens[i].is_word(&ctx.source, word))?;
                let (line, col) = line_col(&ctx.source, tokens[i].start);
                Some(Diagnostic {
                    rule: self.name(),
                    message: format!("{operator} at end of line; prefer leading operators \u{2014} move {operator} to the start of the next line"),
                    line,
                    col,
                })
            })
            .collect()
    }
}
