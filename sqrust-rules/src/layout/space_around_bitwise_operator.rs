use super::arithmetic_operator_padding::{has_operand_before, has_spaces_around, touches_symbol};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct SpaceAroundBitwiseOperator;

const BITWISE_OPERATORS: &[char] = &['&', '|', '^', '~'];

/// Characters that form a longer operator with one next to them, as in `||`,
/// `&&` and `~*`.
const OPERATORS: &str = "&|^~*<>=!@#/%+-";

impl Rule for SpaceAroundBitwiseOperator {
    fn name(&self) -> &'static str {
        "Layout/SpaceAroundBitwiseOperator"
    }

    /// `~` in front of its only operand needs no space.
    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let tokens = ctx.tokens();
        (0..tokens.len())
            .filter(|&i| {
                BITWISE_OPERATORS
                    .iter()
                    .any(|&c| tokens[i].is_symbol(&ctx.source, c))
                    && !touches_symbol(ctx, i, OPERATORS)
                    && has_operand_before(ctx, i)
                    && !has_spaces_around(&ctx.source, tokens[i].start, tokens[i].end)
            })
            .map(|i| {
                let (line, col) = ctx.line_col(tokens[i].start);
                Diagnostic {
                    rule: self.name(),
                    message: format!(
                        "Missing space around bitwise operator '{}'",
                        tokens[i].text(&ctx.source)
                    ),
                    line,
                    col,
                }
            })
            .collect()
    }
}
