use super::arithmetic_operator_padding::is_in_path;
use super::starts_line;
use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct ArithmeticOperatorAtLineEnd;

impl Rule for ArithmeticOperatorAtLineEnd {
    fn name(&self) -> &'static str {
        "Layout/ArithmeticOperatorAtLineEnd"
    }

    /// `*` is left out, since it can be the wildcard of `SELECT *`.
    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let tokens = ctx.tokens();
        (0..tokens.len())
            .filter(|&i| {
                ['+', '-', '/'].iter().any(|&c| tokens[i].is_symbol(&ctx.source, c))
                    && (i + 1 == tokens.len() || starts_line(ctx, i + 1))
                    && !is_in_path(ctx, i)
            })
            .map(|i| {
                let (line, col) = line_col(&ctx.source, tokens[i].start);
                Diagnostic {
                    rule: self.name(),
                    message: format!(
                        "Arithmetic operator '{}' at line end; move to start of next line for clarity",
                        tokens[i].text(&ctx.source)
                    ),
                    line,
                    col,
                }
            })
            .collect()
    }
}
